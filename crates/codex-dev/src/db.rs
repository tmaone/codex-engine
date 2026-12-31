//! `dev.db` (§12.6, R160): the default set (sqlite3, postgres client, duckdb) — the first SQL
//! query installs the whole default set through the ensure chain; mysql, redis-cli are optionals
//! (never auto-installed). The state records that the first query ran the ensure.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};
use serde_json::{Value as JsonValue, json};

use codex_toolchain::{Pkg, ToolchainId, ToolchainStore, now_unix};

use crate::model::DevModel;

/// One tool of the default set as the ensure saw it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DbToolState {
    /// The tool.
    pub tool: String,
    /// Whether it was on PATH before the ensure.
    pub present_before: bool,
    /// The manager used (None when it was already present or no manager is available).
    #[serde(default)]
    pub manager: Option<String>,
    /// The ensure argv.
    #[serde(default)]
    pub argv: Vec<String>,
    /// Whether the tool is present after the ensure.
    pub present_after: bool,
}

/// The persisted state of `dev.db` (written by the first query).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DbState {
    /// Whether the default set was ensured.
    pub installed: bool,
    /// When (unix seconds).
    pub at: u64,
    /// The tools the ensure touched.
    pub tools: Vec<DbToolState>,
}

/// What a `dev.db query` returns.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DbOutcome {
    /// Whether this was the first query (the ensure ran).
    pub first_query: bool,
    /// Whether the default set is installed now.
    pub installed: bool,
    /// The default set.
    pub default: Vec<String>,
    /// The optional set.
    pub optional: Vec<String>,
    /// The ensure detail.
    pub tools: Vec<DbToolState>,
    /// The SQL that ran.
    pub sql: String,
    /// The result text (when sqlite3 ran).
    #[serde(default)]
    pub result: Option<String>,
    /// The error when the query could not run.
    #[serde(default)]
    pub error: Option<String>,
}

/// The dev state directory (`$CODEX_STATE_DIR/dev` or `…/codex/dev`).
pub fn dev_state_dir() -> PathBuf {
    let root = ToolchainStore::from_env().root().to_path_buf();
    match root.parent() {
        Some(parent) => parent.join("dev"),
        None => PathBuf::from(".codex-dev"),
    }
}

/// The state file.
pub fn state_path() -> PathBuf {
    dev_state_dir().join("db.json")
}

/// Load the state, if any.
pub fn load_state() -> Option<DbState> {
    std::fs::read_to_string(state_path())
        .ok()
        .and_then(|text| serde_json::from_str::<DbState>(&text).ok())
}

/// Save the state.
pub fn save_state(state: &DbState) -> Result<(), String> {
    let path = state_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("cannot create {}: {error}", parent.display()))?;
    }
    let text = serde_json::to_string_pretty(state).map_err(|error| error.to_string())?;
    std::fs::write(&path, text).map_err(|error| format!("cannot write {}: {error}", path.display()))
}

/// Whether a tool is on `path`.
pub fn on_path(tool: &str, path: &str) -> bool {
    codex_toolchain::on_path(tool, path)
}

/// The ensure argv for one tool through the first usable manager of the id.
pub fn ensure_argv(id: &ToolchainId, tool: &str, path: &str) -> Option<(String, Vec<String>)> {
    for pkg in &id.pkgs {
        match pkg {
            Pkg::Nix if on_path("nix", path) => {
                return Some((
                    "nix".to_string(),
                    vec![
                        "profile".to_string(),
                        "install".to_string(),
                        format!("nixpkgs#{tool}"),
                    ],
                ));
            }
            Pkg::Brew if on_path("brew", path) => {
                return Some((
                    "brew".to_string(),
                    vec!["install".to_string(), tool.to_string()],
                ));
            }
            _ => {}
        }
    }
    None
}

/// One tool's ensure row of a subdomain ensure plan (T171).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnsureRow {
    /// The tool name.
    pub tool: String,
    /// Whether it is already on PATH.
    pub present: bool,
    /// The manager that would install it (`brew`/`nix`), when one is usable and the tool is
    /// missing.
    pub manager: Option<String>,
    /// The install argv (no manager prefix).
    pub argv: Vec<String>,
    /// Always true when `simulate`: the plan is a dry-run and nothing is executed.
    pub dry_run: bool,
}

/// The ensure plan of one dev subdomain: the default toolset probed on PATH and, for each absent
/// tool, the ensure argv through the first usable manager of `id`. `None` when the subdomain is
/// unknown. Dry-run only — nothing is installed here.
pub fn ensure_plan(
    model: &DevModel,
    subdomain: &str,
    id: &ToolchainId,
    path: &str,
    simulate: bool,
) -> Option<serde_json::Value> {
    let toolset = model.subdomain(subdomain)?;
    let tools: Vec<String> = if toolset.default.is_empty() {
        toolset.optional.clone()
    } else {
        toolset.default.clone()
    };
    let mut rows = Vec::new();
    let mut missing = Vec::new();
    let mut manager: Option<String> = None;
    for tool in tools {
        let present = on_path(&tool, path);
        let resolved = if present {
            None
        } else {
            ensure_argv(id, &tool, path)
        };
        if !present {
            missing.push(tool.clone());
        }
        if manager.is_none()
            && let Some((name, _)) = &resolved
        {
            manager = Some(name.clone());
        }
        let (tool_name, argv) = match resolved {
            Some((name, argv)) => (Some(name), argv),
            None => (None, Vec::new()),
        };
        rows.push(EnsureRow {
            tool,
            present,
            manager: tool_name,
            argv,
            dry_run: simulate,
        });
    }
    Some(serde_json::json!({
        "subdomain": subdomain,
        "manager": manager,
        "tools": rows,
        "missing": missing,
        "simulate": simulate,
        "note": if missing.is_empty() {
            "every default tool is on PATH; nothing to ensure".to_string()
        } else if manager.is_none() {
            "no usable manager for the missing tools on this PATH (need nix or brew)".to_string()
        } else {
            format!("dry-run: {} tool(s) missing; the ensure argv is recorded, nothing runs", missing.len())
        },
    }))
}

/// The OS development baseline token for this host: `macos`, or on Linux the distro family
/// from `/etc/os-release` (`debian`, `fedora`, `arch`, `alpine`, `suse`); `linux` when unknown.
pub fn baseline_platform() -> &'static str {
    if cfg!(target_os = "macos") {
        return "macos";
    }
    if cfg!(target_os = "linux") {
        let text = std::fs::read_to_string("/etc/os-release").unwrap_or_default();
        let mut id = String::new();
        let mut like = String::new();
        for line in text.lines() {
            if let Some(value) = line.strip_prefix("ID=") {
                id = value.trim_matches('"').to_lowercase();
            } else if let Some(value) = line.strip_prefix("ID_LIKE=") {
                like = value.trim_matches('"').to_lowercase();
            }
        }
        let hay = format!("{id} {like}");
        for (family, token) in [
            ("debian", "debian"),
            ("ubuntu", "debian"),
            ("fedora", "fedora"),
            ("rhel", "fedora"),
            ("centos", "fedora"),
            ("arch", "arch"),
            ("manjaro", "arch"),
            ("alpine", "alpine"),
            ("suse", "suse"),
            ("sles", "suse"),
        ] {
            if hay.split_whitespace().any(|word| word.contains(family)) {
                return token;
            }
        }
        return "linux";
    }
    "other"
}

/// The OS development baseline execution **plan** (report only, never executed): the argv for the
/// platform's baseline set and whether the baseline is present, with elevation stated but not
/// attempted.
pub fn baseline_plan(platform: &str, path: &str, id: &ToolchainId) -> serde_json::Value {
    let baseline = match platform {
        "macos" => vec!["xcode-select --install"],
        "debian" => vec!["apt-get install -y build-essential pkg-config ca-certificates curl git"],
        "fedora" => vec!["dnf group install -y 'Development Tools'"],
        "arch" => vec!["pacman -S --needed base-devel git curl"],
        "alpine" => vec!["apk add --no-cache build-base git curl"],
        "suse" => vec!["zypper install -y -t pattern devel_basis"],
        _ => Vec::new(),
    };
    let needs_elevation = !matches!(platform, "macos");
    serde_json::json!({
        "platform": platform,
        "baseline": baseline,
        "elevation": if needs_elevation { "sudo is required on this platform; reported only, never executed" } else { "no elevation (Xcode command line tools prompt)" },
        "present": {
            "cc": on_path("cc", path) || on_path("clang", path) || on_path("gcc", path),
            "make": on_path("make", path),
            "git": on_path("git", path),
            "curl": on_path("curl", path),
        },
        "dry_run": true,
        "toolchain": format!("{:?}:{:?}", id.platform, id.arch),
    })
}

/// Ensure the whole default set of `dev.db` (simulated when `simulate` is true: the argv is
/// recorded, nothing runs).
pub fn ensure_default_set(
    model: &DevModel,
    id: &ToolchainId,
    path: &str,
    simulate: bool,
) -> Vec<DbToolState> {
    let default = model
        .subdomain("db")
        .map(|toolset| toolset.default.clone())
        .unwrap_or_default();
    let mut states = Vec::new();
    for tool in default {
        let present_before = on_path(&tool, path);
        let mut manager = None;
        let mut argv = Vec::new();
        if !present_before && let Some((name, args)) = ensure_argv(id, &tool, path) {
            manager = Some(name.clone());
            argv = args.clone();
            if !simulate {
                let _ = Command::new(&name).args(&args).output();
            }
        }
        states.push(DbToolState {
            tool: tool.clone(),
            present_before,
            manager,
            argv,
            present_after: present_before || (!simulate && on_path(&tool, path)),
        });
    }
    states
}

/// Run one SQL query through sqlite3 (the first query installs the default set).
pub fn query(
    model: &DevModel,
    id: &ToolchainId,
    path: &str,
    sql: &str,
    simulate: bool,
) -> DbOutcome {
    let default = model
        .subdomain("db")
        .map(|toolset| toolset.default.clone())
        .unwrap_or_default();
    let optional = model
        .subdomain("db")
        .map(|toolset| toolset.optional.clone())
        .unwrap_or_default();
    let existing = load_state();
    let first_query = !existing.as_ref().is_some_and(|state| state.installed);
    let tools = if first_query {
        let tools = ensure_default_set(model, id, path, simulate);
        let state = DbState {
            installed: true,
            at: now_unix(),
            tools: tools.clone(),
        };
        let _ = save_state(&state);
        tools
    } else {
        existing.map(|state| state.tools).unwrap_or_default()
    };
    let (result, error) = if simulate {
        (None, None)
    } else {
        match Command::new("sqlite3").args([":memory:", sql]).output() {
            Ok(output) if output.status.success() => (
                Some(String::from_utf8_lossy(&output.stdout).trim().to_string()),
                None,
            ),
            Ok(output) => (
                None,
                Some(String::from_utf8_lossy(&output.stderr).trim().to_string()),
            ),
            Err(error) => (None, Some(format!("sqlite3 did not run: {error}"))),
        }
    };
    DbOutcome {
        first_query,
        installed: true,
        default,
        optional,
        tools,
        sql: sql.to_string(),
        result,
        error,
    }
}

/// The `dev.db` view as JSON.
pub fn db_view(model: &DevModel) -> JsonValue {
    let state = load_state();
    json!({
        "default": model.subdomain("db").map(|t| t.default.clone()).unwrap_or_default(),
        "optional": model.subdomain("db").map(|t| t.optional.clone()).unwrap_or_default(),
        "installed": state.as_ref().is_some_and(|s| s.installed),
        "state": state,
        "rule": "the first SQL query installs the whole default set; optionals are never auto-installed",
    })
}

/// Whether a path is a directory containing a `*.db` sqlite file (helper for tests).
pub fn looks_like_sqlite(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()) == Some("db")
}
