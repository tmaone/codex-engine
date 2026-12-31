//! `codex elevated` handlers — list, check, exec, allow, deny, config (§19.7; M6; ORD-148).

use codex_elevated::{AllowlistEntry, ElevatedOp, ElevatedServer, load_config, save_config};
use codex_proto::{CodexError, ErrorCode, ErrorPayload};

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

fn validation_err(message: String) -> CodexError {
    CodexError::Coded(ErrorPayload::new(ErrorCode::Validation, message))
}

fn parse_op(op_json: &str) -> Result<ElevatedOp, CodexError> {
    serde_json::from_str(op_json)
        .map_err(|e| validation_err(format!("Invalid operation JSON: {e}")))
}

fn op_name(op: &ElevatedOp) -> &'static str {
    match op {
        ElevatedOp::WriteFile { .. } => "write_file",
        ElevatedOp::CreateDir { .. } => "create_dir",
        ElevatedOp::Systemctl { .. } => "systemctl",
        ElevatedOp::Launchctl { .. } => "launchctl",
        ElevatedOp::InstallPackage { .. } => "install_package",
        ElevatedOp::RemovePackage { .. } => "remove_package",
        ElevatedOp::Custom { .. } => "custom",
    }
}

/// Run the `codex elevated` subcommand.
pub(crate) async fn run_elevated(cmd: crate::cli::ElevatedCommand) -> Result<String, CodexError> {
    match cmd {
        crate::cli::ElevatedCommand::List => run_elevated_list().await,
        crate::cli::ElevatedCommand::Check { op } => run_elevated_check(&op).await,
        crate::cli::ElevatedCommand::Exec { op } => run_elevated_exec(&op).await,
        crate::cli::ElevatedCommand::Allow { op, description } => {
            run_elevated_allow(&op, &description).await
        }
        crate::cli::ElevatedCommand::Deny { op } => run_elevated_deny(&op).await,
        crate::cli::ElevatedCommand::Config => run_elevated_config().await,
        crate::cli::ElevatedCommand::Install { yes, json } => run_elevated_install(yes, json),
        crate::cli::ElevatedCommand::Status { json } => run_elevated_status(json),
        crate::cli::ElevatedCommand::Remove { yes, json } => run_elevated_remove(yes, json),
    }
}

// ---- the installation of the helper and its sudoers rule (T191, convergence F) ----
//
// Layout: the helper at `<root>/libexec/codex-elevated` (0755, root-owned when installed for
// real) and the sudoers rule at `<root>/etc/sudoers.d/codex-elevated` (0440, root-owned) naming
// *that* path — a helper the installing user could rewrite would be root escalation, so the real
// install runs `sudo -n install -o root` and refuses with the exact commands when sudo is not
// available. `CODEX_ELEVATED_ROOT` (default `/`) is the hermetic seam: a temp prefix needs no
// sudo and the same code paths run.

/// The install root: `CODEX_ELEVATED_ROOT` (tests), else `/`.
fn elevated_root() -> PathBuf {
    match std::env::var_os("CODEX_ELEVATED_ROOT") {
        Some(value) if !value.is_empty() => PathBuf::from(value),
        _ => PathBuf::from("/"),
    }
}

fn helper_dest(root: &Path) -> PathBuf {
    root.join("libexec").join("codex-elevated")
}

fn sudoers_dest(root: &Path) -> PathBuf {
    root.join("etc").join("sudoers.d").join("codex-elevated")
}

fn sudoers_content(helper: &Path) -> String {
    format!(
        "# codex-elevated — the allowlisted helper (§19.7); installed by `codex trust elevated install`\n\
         # Only this root-owned helper may run as root without a password; the allowlist is its own config.\n\
         ALL ALL=(root) NOPASSWD: {}\n",
        helper.display()
    )
}

/// The group an installed root-owned file belongs to (macOS `wheel`, Linux `root`).
fn root_group() -> &'static str {
    if cfg!(target_os = "macos") {
        "wheel"
    } else {
        "root"
    }
}

/// The mode of a file as `0755`, or `None` when it is absent.
fn mode_of(path: &Path) -> Option<String> {
    std::fs::metadata(path)
        .ok()
        .map(|meta| format!("{:04o}", meta.permissions().mode() & 0o7777))
}

fn set_mode(path: &Path, mode: u32) -> Result<(), CodexError> {
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode))
        .map_err(|error| validation_err(format!("chmod {:04o} {}: {error}", mode, path.display())))
}

/// The `codex-elevated` binary to install: `CODEX_ELEVATED_HELPER`, beside this executable, or on
/// `PATH` — else a typed error naming the build.
fn helper_source() -> Result<PathBuf, CodexError> {
    if let Some(value) = std::env::var_os("CODEX_ELEVATED_HELPER").filter(|value| !value.is_empty())
    {
        let path = PathBuf::from(value);
        if path.is_file() {
            return Ok(path);
        }
        return Err(CodexError::Coded(ErrorPayload::new(
            ErrorCode::NotFound,
            format!(
                "CODEX_ELEVATED_HELPER points at {} which is not a file",
                path.display()
            ),
        )));
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let beside = dir.join("codex-elevated");
        if beside.is_file() {
            return Ok(beside);
        }
    }
    if let Some(paths) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&paths) {
            let candidate = dir.join("codex-elevated");
            if candidate.is_file() {
                return Ok(candidate);
            }
        }
    }
    Err(CodexError::Coded(ErrorPayload::new(
        ErrorCode::NotFound,
        "the `codex-elevated` helper binary is not beside `codex` and not on PATH: build it with `cargo build --release -p codex-elevated`".to_string(),
    )))
}

/// Install `src` at `dst` with `mode`; for a real root install this goes through `sudo -n install`
/// (root-owned), for a temp prefix it is a plain copy. Returns the commands it ran (for the JSON).
fn place_file(src: &Path, dst: &Path, mode: u32, root: &Path) -> Result<Vec<String>, CodexError> {
    let mut commands = Vec::new();
    let real_root = root == Path::new("/");
    if real_root {
        let mode_text = format!("{mode:04o}");
        let argv = [
            "-n",
            "install",
            "-o",
            "root",
            "-g",
            root_group(),
            "-m",
            &mode_text,
            &src.to_string_lossy(),
            &dst.to_string_lossy(),
        ];
        let argv: Vec<String> = argv.iter().map(|item| (*item).to_string()).collect();
        commands.push(format!("sudo {}", argv.join(" ")));
        let output = std::process::Command::new("sudo")
            .args(&argv)
            .output()
            .map_err(|error| validation_err(format!("sudo install: {error}")))?;
        if !output.status.success() {
            return Err(CodexError::Coded(ErrorPayload::new(
                ErrorCode::NeedsElevation,
                format!(
                    "elevated install needs root: run `sudo install -o root -g {} -m {:04o} {} {}` (and the same for {}), or pass --yes with a passwordless sudo",
                    root_group(),
                    mode,
                    src.display(),
                    dst.display(),
                    sudoers_dest(root).display()
                ),
            )));
        }
        return Ok(commands);
    }
    if let Some(parent) = dst.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| validation_err(format!("mkdir {}: {error}", parent.display())))?;
    }
    std::fs::copy(src, dst)
        .map_err(|error| validation_err(format!("copy {}: {error}", dst.display())))?;
    set_mode(dst, mode)?;
    Ok(commands)
}

/// `codex elevated install [--yes] [--json]`.
fn run_elevated_install(yes: bool, json_output: bool) -> Result<String, CodexError> {
    let root = elevated_root();
    let helper = helper_dest(&root);
    let rule = sudoers_dest(&root);
    let source = helper_source()?;
    let rule_text = sudoers_content(&helper);
    if !yes {
        return Err(validation_err(format!(
            "elevated install writes the helper to {} and the sudoers rule to {}; pass --yes to consent",
            helper.display(),
            rule.display()
        )));
    }
    let mut changed = Vec::new();
    let source_bytes = std::fs::read(&source)
        .map_err(|error| validation_err(format!("read {}: {error}", source.display())))?;
    let helper_matches = std::fs::read(&helper)
        .map(|bytes| bytes == source_bytes)
        .unwrap_or(false);
    let mut commands = Vec::new();
    if !helper_matches {
        commands.extend(place_file(&source, &helper, 0o755, &root)?);
        changed.push("helper");
    }
    std::fs::create_dir_all(rule.parent().unwrap_or(Path::new("/")))
        .map_err(|error| validation_err(format!("mkdir for the sudoers rule: {error}")))?;
    let rule_matches = std::fs::read_to_string(&rule)
        .map(|text| text == rule_text)
        .unwrap_or(false);
    if !rule_matches {
        let temp = rule.with_extension("tmp");
        std::fs::write(&temp, rule_text.as_bytes())
            .map_err(|error| validation_err(format!("write the sudoers rule: {error}")))?;
        commands.extend(place_file(&temp, &rule, 0o440, &root)?);
        let _ = std::fs::remove_file(&temp);
        changed.push("sudoers");
    }
    let status = elevated_status_value(&root, &source);
    let result = serde_json::json!({
        "installed": true,
        "changed": changed,
        "up_to_date": changed.is_empty(),
        "source": source.to_string_lossy(),
        "commands": commands,
        "helper": status["helper"],
        "sudoers": status["sudoers"],
        "root": root.to_string_lossy(),
    });
    if json_output {
        return Ok(serde_json::to_string_pretty(&result)
            .map_err(|error| validation_err(format!("encode JSON: {error}")))?
            + "\n");
    }
    Ok(format!(
        "elevated helper {}: {}\nsudoers rule {}: {}\n{}\n",
        helper.display(),
        if changed.contains(&"helper") {
            "installed"
        } else {
            "up to date"
        },
        rule.display(),
        if changed.contains(&"sudoers") {
            "installed"
        } else {
            "up to date"
        },
        if changed.is_empty() {
            "nothing changed (idempotent)".to_string()
        } else {
            format!("changed: {}", changed.join(", "))
        }
    ))
}

/// The status object for both `status` and the JSON of `install`.
fn elevated_status_value(root: &Path, source: &Path) -> serde_json::Value {
    let helper = helper_dest(root);
    let rule = sudoers_dest(root);
    let helper_mode = mode_of(&helper);
    let helper_present = helper_mode.is_some();
    let source_bytes = std::fs::read(source).ok();
    let matches_source = match (source_bytes, std::fs::read(&helper).ok()) {
        (Some(left), Some(right)) => Some(left == right),
        _ => None,
    };
    let rule_present = rule.is_file();
    let rule_matches = std::fs::read_to_string(&rule)
        .map(|text| text == sudoers_content(&helper))
        .unwrap_or(false);
    let setuid = std::fs::metadata(&helper)
        .map(|meta| meta.permissions().mode() & 0o4000 != 0)
        .unwrap_or(false);
    serde_json::json!({
        "root": root.to_string_lossy(),
        "installed": helper_present && rule_present,
        "mode": helper_mode.clone(),
        "via": "sudoers",
        "helper": {
            "path": helper.to_string_lossy(),
            "present": helper_present,
            "mode": helper_mode,
            "setuid": setuid,
            "matches_source": matches_source,
        },
        "sudoers": {
            "path": rule.to_string_lossy(),
            "present": rule_present,
            "mode": mode_of(&rule),
            "content_matches": rule_matches,
        },
    })
}

/// `codex elevated status [--json]`: is the helper installed, at which mode — never an error when
/// it is absent (`installed: false`).
fn run_elevated_status(json_output: bool) -> Result<String, CodexError> {
    let root = elevated_root();
    let src = helper_source();
    let value = match &src {
        Ok(source) => elevated_status_value(&root, source),
        Err(error) => {
            let mut value = elevated_status_value(&root, Path::new("/nonexistent"));
            value["helper_source_error"] = serde_json::json!(error.to_string());
            value
        }
    };
    if json_output {
        return Ok(serde_json::to_string_pretty(&value)
            .map_err(|error| validation_err(format!("encode JSON: {error}")))?
            + "\n");
    }
    Ok(format!(
        "elevated helper: {}\n  mode: {}\n  present: {}\nsudoers rule: {}\n  present: {}\n  content matches: {}\ninstalled: {}\n",
        value["helper"]["path"].as_str().unwrap_or(""),
        value["mode"].as_str().unwrap_or("none"),
        value["helper"]["present"],
        value["sudoers"]["path"].as_str().unwrap_or(""),
        value["sudoers"]["present"],
        value["sudoers"]["content_matches"],
        value["installed"],
    ))
}

/// `codex elevated remove [--yes] [--json]`: remove the helper and the rule; absent → `E_NOT_FOUND`.
fn run_elevated_remove(yes: bool, json_output: bool) -> Result<String, CodexError> {
    let root = elevated_root();
    let helper = helper_dest(&root);
    let rule = sudoers_dest(&root);
    let helper_present = helper.exists();
    let rule_present = rule.exists();
    if !helper_present && !rule_present {
        return Err(CodexError::Coded(ErrorPayload::new(
            ErrorCode::NotFound,
            format!(
                "no elevated installation under {} (helper {} absent, rule {} absent)",
                root.display(),
                helper.display(),
                rule.display()
            ),
        )));
    }
    if !yes {
        return Err(validation_err(format!(
            "elevated remove deletes {} and {}; pass --yes to consent",
            helper.display(),
            rule.display()
        )));
    }
    let mut removed = Vec::new();
    for (path, label) in [(&helper, "helper"), (&rule, "sudoers")] {
        if !path.exists() {
            continue;
        }
        if root == Path::new("/") {
            let output = std::process::Command::new("sudo")
                .args(["-n", "rm", "-f", &path.to_string_lossy()])
                .output()
                .map_err(|error| validation_err(format!("sudo rm: {error}")))?;
            if !output.status.success() {
                return Err(CodexError::Coded(ErrorPayload::new(
                    ErrorCode::NeedsElevation,
                    format!("remove needs root: run `sudo rm -f {}`", path.display()),
                )));
            }
        } else {
            std::fs::remove_file(path)
                .map_err(|error| validation_err(format!("remove {}: {error}", path.display())))?;
        }
        removed.push(label);
    }
    let value = serde_json::json!({
        "removed": removed,
        "installed": false,
        "helper": helper.to_string_lossy(),
        "sudoers": rule.to_string_lossy(),
    });
    if json_output {
        return Ok(serde_json::to_string_pretty(&value)
            .map_err(|error| validation_err(format!("encode JSON: {error}")))?
            + "\n");
    }
    Ok(format!("removed: {}\n", removed.join(", ")))
}

async fn run_elevated_list() -> Result<String, CodexError> {
    let config = load_config()?;
    let mut output = String::new();
    if config.allowlist.operations.is_empty() {
        output.push_str("No allowlisted operations.\n");
    } else {
        for entry in &config.allowlist.operations {
            output.push_str(&format!(
                "{} - {} ({})\n",
                op_name(&entry.op),
                entry.description,
                if entry.enabled { "enabled" } else { "disabled" }
            ));
        }
    }
    Ok(output)
}

async fn run_elevated_check(op_json: &str) -> Result<String, CodexError> {
    let op = parse_op(op_json)?;
    let config = load_config()?;
    let output = if config.allowlist.is_allowed(&op) {
        "allowed".to_string()
    } else {
        "denied".to_string()
    };
    Ok(output)
}

async fn run_elevated_exec(op_json: &str) -> Result<String, CodexError> {
    let op = parse_op(op_json)?;
    let config = load_config()?;
    let server = ElevatedServer::new(config);
    let result = server.execute(op).await?;
    let output = serde_json::to_string_pretty(&result).unwrap();
    Ok(output)
}

async fn run_elevated_allow(op_json: &str, description: &str) -> Result<String, CodexError> {
    let op = parse_op(op_json)?;
    let mut config = load_config()?;
    config.allowlist.operations.push(AllowlistEntry {
        op,
        description: description.to_string(),
        enabled: true,
    });
    save_config(&config)?;
    let output = "Added to allowlist".to_string();
    Ok(output)
}

async fn run_elevated_deny(op_json: &str) -> Result<String, CodexError> {
    let op = parse_op(op_json)?;
    let mut config = load_config()?;
    config
        .allowlist
        .operations
        .retain(|entry| std::mem::discriminant(&entry.op) != std::mem::discriminant(&op));
    save_config(&config)?;
    let output = "Removed from allowlist".to_string();
    Ok(output)
}

async fn run_elevated_config() -> Result<String, CodexError> {
    let config = load_config()?;
    let output = toml::to_string_pretty(&config).unwrap();
    Ok(output)
}
