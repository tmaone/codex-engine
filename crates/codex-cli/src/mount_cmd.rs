//! `codex mount` / `codex unmount` — serve a remote node's `node.<alias>.*` namespace as a
//! filesystem (ORD-159, T163; N10).
//!
//! Drivers: macOS **FSKit** primary (`codex-mount-fskit` helper), **FUSE-T** fallback (no kext);
//! Linux **fuse3**. When no driver is installed the command fails with a clear error and the
//! address layer (`node.<alias>.*` reads through the gate) still works — the mount is an
//! optimisation, never the only path. The **mount plan** (argv + options per platform) is a pure
//! function and unit-tested for every platform; a live mount only runs when the driver is present.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use codex_netnode::state::{default_state_dir, load_aliases};
use codex_proto::{CodexError, ErrorCode, ErrorPayload};
use serde_json::{Value as JsonValue, json};

fn validation(message: impl Into<String>) -> CodexError {
    CodexError::Coded(ErrorPayload::new(ErrorCode::Validation, message.into()))
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

/// The host platform string used in plans (`macos`, `linux`, …).
pub(crate) fn platform() -> &'static str {
    if cfg!(target_os = "macos") {
        "macos"
    } else if cfg!(target_os = "linux") {
        "linux"
    } else {
        "other"
    }
}

/// The drivers in preference order for a platform.
pub(crate) fn candidates(platform: &str) -> &'static [&'static str] {
    match platform {
        "macos" => &["fskit", "fuse-t"],
        "linux" => &["fuse3"],
        _ => &[],
    }
}

/// Whether a driver is installed on this host (`probe` is injected so plans are testable).
pub(crate) fn driver_for(platform: &str, probe: &dyn Fn(&str) -> bool) -> Option<&'static str> {
    candidates(platform)
        .iter()
        .copied()
        .find(|driver| probe(driver))
}

/// Probe the real host for a mount driver.
fn probe_host(driver: &str) -> bool {
    match driver {
        "fskit" => which("codex-mount-fskit").is_some(),
        "fuse-t" => {
            [
                "/usr/local/lib/libfuse-t.dylib",
                "/opt/homebrew/lib/libfuse-t.dylib",
            ]
            .iter()
            .any(|path| Path::new(path).exists())
                || std::env::var_os("HOME")
                    .map(|home| PathBuf::from(home).join(".local/share/fuse-t/libfuse-t.dylib"))
                    .is_some_and(|path| path.exists())
        }
        "fuse3" => which("fusermount3").is_some() || which("fusermount").is_some(),
        _ => false,
    }
}

/// The driver installed on **this** host, in preference order (`fskit` → `fuse-t` on macOS,
/// `fuse3` on Linux), or `None` — the recorded capability gap.
pub(crate) fn host_driver() -> Option<&'static str> {
    driver_for(platform(), &probe_host)
}

/// The default mountpoint of a named view under `~/codex-mounts/<name>`.
pub(crate) fn default_mountpoint(name: &str) -> String {
    mount_root().join(name).to_string_lossy().to_string()
}

fn which(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|dir| dir.join(name))
        .find(|candidate| candidate.is_file())
}

/// A mount plan: what would run, for which driver, with which options.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MountPlan {
    pub alias: String,
    pub node: String,
    pub addr: String,
    pub prefix: String,
    pub mountpoint: String,
    pub platform: String,
    pub driver: String,
    pub argv: Vec<String>,
    pub options: Vec<String>,
}

impl MountPlan {
    pub(crate) fn to_json(&self) -> JsonValue {
        json!({
            "alias": self.alias,
            "node": self.node,
            "addr": self.addr,
            "prefix": self.prefix,
            "mountpoint": self.mountpoint,
            "platform": self.platform,
            "driver": self.driver,
            "candidates": candidates(&self.platform),
            "argv": self.argv,
            "options": self.options,
            "address_layer": format!("node.{}.{}", self.alias, if self.prefix.is_empty() { "*" } else { &self.prefix }),
            "write": "grant-gated (writes obey the remote gate and audit)",
        })
    }
}

/// The pure mount plan (argv + options) for a platform and driver.
pub(crate) fn plan_for(
    platform: &str,
    driver: &str,
    alias: &str,
    node: &str,
    addr: &str,
    prefix: &str,
    mountpoint: &str,
) -> MountPlan {
    let server_args: Vec<String> = vec![
        "--alias".to_string(),
        alias.to_string(),
        "--node".to_string(),
        node.to_string(),
        "--addr".to_string(),
        addr.to_string(),
        "--prefix".to_string(),
        prefix.to_string(),
        "--mountpoint".to_string(),
        mountpoint.to_string(),
    ];
    let mut argv = Vec::new();
    match driver {
        "fskit" => {
            argv.push("codex-mount-fskit".to_string());
            argv.extend(server_args.iter().cloned());
        }
        "fuse-t" | "fuse3" => {
            argv.push("codex-mount-fuse".to_string());
            argv.push("--driver".to_string());
            argv.push(driver.to_string());
            argv.extend(server_args.iter().cloned());
        }
        _ => {
            argv.push(format!("codex-mount-{driver}"));
            argv.extend(server_args.iter().cloned());
        }
    }
    let options = vec![
        format!("fsname=codex:{alias}"),
        format!("volname=codex {alias}"),
        format!("subtype=codex-{driver}"),
        "default_permissions".to_string(),
        "rw=grant-gated".to_string(),
        format!(
            "address=node.{alias}.{}",
            if prefix.is_empty() { "*" } else { prefix }
        ),
    ];
    MountPlan {
        alias: alias.to_string(),
        node: node.to_string(),
        addr: addr.to_string(),
        prefix: prefix.to_string(),
        mountpoint: mountpoint.to_string(),
        platform: platform.to_string(),
        driver: driver.to_string(),
        argv,
        options,
    }
}

fn mount_root() -> PathBuf {
    std::env::var_os("HOME")
        .filter(|value| !value.is_empty())
        .map(|home| PathBuf::from(home).join("codex-mounts"))
        .unwrap_or_else(|| PathBuf::from("codex-mounts"))
}

fn registry_path(state_dir: &Path) -> PathBuf {
    state_dir.join("mounts").join("index.json")
}

fn load_registry(state_dir: &Path) -> Vec<JsonValue> {
    std::fs::read_to_string(registry_path(state_dir))
        .ok()
        .and_then(|text| serde_json::from_str::<JsonValue>(&text).ok())
        .and_then(|value| value["mounts"].as_array().cloned())
        .unwrap_or_default()
}

fn save_registry(state_dir: &Path, mounts: &[JsonValue]) -> Result<(), CodexError> {
    let path = registry_path(state_dir);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| validation(error.to_string()))?;
    }
    std::fs::write(
        &path,
        serde_json::to_string_pretty(&json!({"mounts": mounts})).unwrap_or_default(),
    )
    .map_err(|error| validation(error.to_string()))
}

fn split_target(target: &str) -> (String, String) {
    match target.split_once(':') {
        Some((alias, prefix)) => (alias.to_string(), prefix.trim_matches('/').to_string()),
        None => (target.to_string(), String::new()),
    }
}

/// `codex mount <alias>[:<prefix>] [<mountpoint>]` / `--list` / `--plan`.
pub(crate) fn run_mount(
    target: Option<String>,
    mountpoint: Option<String>,
    list: bool,
    plan_only: bool,
    json_output: bool,
) -> Result<String, CodexError> {
    let state_dir = default_state_dir();
    if list {
        let mounts = load_registry(&state_dir);
        if json_output {
            return Ok(format!(
                "{}\n",
                serde_json::to_string_pretty(&json!({"mounts": mounts})).unwrap_or_default()
            ));
        }
        if mounts.is_empty() {
            return Ok("no mounts\n".to_string());
        }
        let mut out = String::new();
        for mount in mounts {
            out.push_str(&format!(
                "{}  {}  alias={} node={} prefix={} driver={} mounted={}\n",
                mount["mountpoint"].as_str().unwrap_or(""),
                mount["platform"].as_str().unwrap_or(""),
                mount["alias"].as_str().unwrap_or(""),
                mount["node"].as_str().unwrap_or(""),
                mount["prefix"].as_str().unwrap_or(""),
                mount["driver"].as_str().unwrap_or(""),
                mount["mounted"].as_bool().unwrap_or(false),
            ));
        }
        return Ok(out);
    }
    let target =
        target.ok_or_else(|| validation("`codex mount` needs <alias>[:<prefix>] or --list"))?;
    let (alias, prefix) = split_target(&target);
    let aliases = load_aliases(&state_dir).map_err(|error| validation(error.to_string()))?;
    let entry = aliases
        .iter()
        .find(|candidate| candidate.alias == alias || candidate.node == alias)
        .ok_or_else(|| {
            validation(format!(
                "no remote alias `{alias}` (bind one with `codex net peer`)"
            ))
        })?
        .clone();
    let platform = platform();
    let driver = driver_for(platform, &probe_host);
    let mountpoint = mountpoint.unwrap_or_else(|| {
        mount_root()
            .join(&entry.alias)
            .to_string_lossy()
            .to_string()
    });
    let address_layer = format!(
        "node.{}.{}",
        entry.alias,
        if prefix.is_empty() { "*" } else { &prefix }
    );
    let Some(driver) = driver else {
        if plan_only {
            let value = json!({
                "alias": entry.alias,
                "node": entry.node,
                "addr": entry.addr,
                "prefix": prefix,
                "mountpoint": mountpoint,
                "platform": platform,
                "driver": JsonValue::Null,
                "available": false,
                "candidates": candidates(platform),
                "address_layer": address_layer,
            });
            return Ok(format!(
                "{}\n",
                serde_json::to_string_pretty(&value).unwrap_or_default()
            ));
        }
        return Err(validation(format!(
            "no mount driver is installed on this host ({} candidates {} are absent): the mount is an optimisation — the address layer still works (`{address_layer}` reads through the gate); install FUSE-T or the FSKit helper to mount",
            platform,
            candidates(platform).join(", ")
        )));
    };
    let mounted_plan = plan_for(
        platform,
        driver,
        &entry.alias,
        &entry.node,
        &entry.addr,
        &prefix,
        &mountpoint,
    );
    if plan_only {
        return Ok(format!(
            "{}\n",
            serde_json::to_string_pretty(&mounted_plan.to_json()).unwrap_or_default()
        ));
    }
    // Live mount: run the helper and record the result.
    let helper = &mounted_plan.argv[0];
    let mut command = std::process::Command::new(helper);
    command.args(&mounted_plan.argv[1..]);
    let status = command.status().map_err(|error| {
        validation(format!(
            "the {driver} helper `{helper}` could not be started ({error}): the address layer still works (`{address_layer}`)"
        ))
    })?;
    if !status.success() {
        return Err(validation(format!(
            "the {driver} helper `{helper}` exited {:?}",
            status.code()
        )));
    }
    let mut mounts = load_registry(&state_dir);
    mounts.retain(|mount| mount["mountpoint"].as_str() != Some(mountpoint.as_str()));
    let mut record = mounted_plan.to_json();
    record["mounted"] = json!(true);
    record["at"] = json!(now());
    mounts.push(record.clone());
    save_registry(&state_dir, &mounts)?;
    if json_output {
        Ok(format!(
            "{}\n",
            serde_json::to_string_pretty(&record).unwrap_or_default()
        ))
    } else {
        Ok(format!(
            "mounted {} at {mountpoint} ({driver})\n",
            entry.alias
        ))
    }
}

/// `codex unmount <mountpoint|alias>`.
pub(crate) fn run_unmount(target: &str, json_output: bool) -> Result<String, CodexError> {
    let state_dir = default_state_dir();
    let mut mounts = load_registry(&state_dir);
    let Some(index) = mounts.iter().position(|mount| {
        mount["mountpoint"].as_str() == Some(target) || mount["alias"].as_str() == Some(target)
    }) else {
        return Err(validation(format!("no codex mount matches `{target}`")));
    };
    let record = mounts.remove(index);
    let mountpoint = record["mountpoint"].as_str().unwrap_or("").to_string();
    let was_mounted = record["mounted"].as_bool().unwrap_or(false);
    if was_mounted {
        let platform = record["platform"].as_str().unwrap_or(platform());
        let argv: Vec<&str> = match platform {
            "linux" => vec!["fusermount3", "-u", mountpoint.as_str()],
            _ => vec!["umount", mountpoint.as_str()],
        };
        let _ = std::process::Command::new(argv[0])
            .args(&argv[1..])
            .status();
    }
    save_registry(&state_dir, &mounts)?;
    if json_output {
        Ok(format!(
            "{}\n",
            json!({"unmounted": mountpoint, "was_mounted": was_mounted, "alias": record["alias"]})
        ))
    } else {
        Ok(format!("unmounted {mountpoint}\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plans_name_the_platform_driver_argv_and_options() {
        let fskit = plan_for(
            "macos",
            "fskit",
            "titan",
            "node-abc",
            "127.0.0.1:7000",
            "etc",
            "/Users/x/codex-mounts/titan",
        );
        assert_eq!(fskit.argv[0], "codex-mount-fskit");
        assert!(fskit.argv.contains(&"--prefix".to_string()));
        assert!(fskit.argv.contains(&"etc".to_string()));
        assert_eq!(fskit.options[0], "fsname=codex:titan");
        assert!(fskit.options.contains(&"rw=grant-gated".to_string()));
        assert!(
            fskit
                .options
                .contains(&"address=node.titan.etc".to_string())
        );

        let fuset = plan_for("macos", "fuse-t", "titan", "n", "a:1", "", "/mnt");
        assert_eq!(fuset.argv[0], "codex-mount-fuse");
        assert_eq!(&fuset.argv[1..3], ["--driver", "fuse-t"]);
        assert!(fuset.options.contains(&"subtype=codex-fuse-t".to_string()));
        assert!(fuset.options.contains(&"address=node.titan.*".to_string()));

        let fuse3 = plan_for("linux", "fuse3", "titan", "n", "a:1", "var", "/mnt");
        assert_eq!(fuse3.argv[0], "codex-mount-fuse");
        assert_eq!(&fuse3.argv[1..3], ["--driver", "fuse3"]);
        assert!(fuse3.options.contains(&"subtype=codex-fuse3".to_string()));
    }

    #[test]
    fn driver_preference_is_fskit_then_fuse_t_on_macos_and_fuse3_on_linux() {
        assert_eq!(
            driver_for("macos", &|d| d == "fskit" || d == "fuse-t"),
            Some("fskit")
        );
        assert_eq!(driver_for("macos", &|d| d == "fuse-t"), Some("fuse-t"));
        assert_eq!(driver_for("macos", &|_| false), None);
        assert_eq!(driver_for("linux", &|d| d == "fuse3"), Some("fuse3"));
        assert_eq!(driver_for("linux", &|_| false), None);
        assert_eq!(driver_for("windows", &|_| true), None);
        assert_eq!(candidates("macos"), &["fskit", "fuse-t"]);
        assert_eq!(candidates("linux"), &["fuse3"]);
    }

    #[test]
    fn targets_split_into_alias_and_prefix() {
        assert_eq!(split_target("titan"), ("titan".to_string(), String::new()));
        assert_eq!(
            split_target("titan:/etc"),
            ("titan".to_string(), "etc".to_string())
        );
    }
}
