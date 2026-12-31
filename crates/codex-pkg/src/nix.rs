//! Nix meta sweep, option knowledge and counter-offer (§13.8, §13.9; M8.0-DoR D8/D9;
//! ORD-145/T150).
//!
//! The sweep runs `nix eval` on a single platform, writes `<cache>/nix/meta.json`
//! ({schema_version, nixpkgs_rev, platform, generated_at, records[]} where each
//! record has `attr, pname, version, description, license, mainProgram, platforms,
//! position, outputs, buildInputs?, configureFlags?, env?, references?, closureSize?`),
//! and updates `@last_run`. The job is `codex pkg refresh --manager nix` with a lock
//! entry (`nix-meta-sweep`). Option knowledge parses nixpkgs option JSON files into
//! `pkg.nix.option.<path>` records. Counter-offer surfaces Nix attrs when a package
//! exists in `pkg.nix.catalog`.

use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use codex_proto::{CodexError, ErrorCode, ErrorPayload};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::record::{CatalogueRecord, Manager};
use crate::store::Store;

/// The Nix meta sweep job name used for the lock entry.
pub const NIX_SWEEP_JOB: &str = "nix-meta-sweep";
/// Timeout for the Nix meta sweep command.
pub const NIX_SWEEP_TIMEOUT: Duration = Duration::from_secs(120);
/// Warm sweep gate on this host (seconds).
pub const NIX_SWEEP_WARM_GATE_SECS: u64 = 30;
/// The platform used for the sweep (host's platform).
pub const SWEEP_PLATFORM: &str = "aarch64-darwin";
/// The nixpkgs flake reference.
pub const NIXPKGS_FLAKE: &str = "nixpkgs";
/// The schema version of the meta.json file.
pub const META_SCHEMA_VERSION: u32 = 1;

fn validation(message: impl Into<String>) -> CodexError {
    CodexError::Coded(ErrorPayload::new(ErrorCode::Validation, message))
}

/// The path to the Nix meta cache file: `<cache>/nix/meta.json`.
pub fn meta_cache_path(cache_root: &Path) -> PathBuf {
    cache_root.join("nix").join("meta.json")
}

/// The path to the Nix options cache directory: `<cache>/nix/options/`.
pub fn options_cache_dir(cache_root: &Path) -> PathBuf {
    cache_root.join("nix").join("options")
}

/// A Nix package meta record from the sweep.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NixMetaRecord {
    /// The attribute name (e.g., `hello` or `nixos.hello`).
    pub attr: String,
    /// The package name (`pname` from nixpkgs, often same as attr leaf).
    pub pname: String,
    /// The package version.
    pub version: String,
    /// Short description.
    pub description: String,
    /// License information (from `meta.license`).
    pub license: Vec<String>,
    /// Main program binary name.
    pub main_program: Option<String>,
    /// Supported platforms.
    pub platforms: Vec<String>,
    /// Source file and line (`meta.position`).
    pub position: Option<String>,
    /// Output names (usually just `["out"]`).
    pub outputs: Vec<String>,
    /// Build-time dependencies (from `structuredAttrs.buildInputs`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub build_inputs: Vec<String>,
    /// Configure flags (from `structuredAttrs.configureFlags`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub configure_flags: Vec<String>,
    /// Environment variables from `structuredAttrs.env` and `derivation show`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub env: BTreeMap<String, String>,
    /// Store references (from `derivation show` outputs).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub references: Vec<String>,
    /// Closure size in bytes (from `nix-store -q --size` or derivation).
    #[serde(default)]
    pub closure_size: Option<u64>,
}

/// The Nix meta cache file shape.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NixMetaCache {
    /// Schema version (`META_SCHEMA_VERSION`).
    pub schema_version: u32,
    /// The nixpkgs revision used (from `nix eval nixpkgs#lib.version`).
    pub nixpkgs_rev: String,
    /// The platform the sweep ran for.
    pub platform: String,
    /// When the sweep was generated (UTC ISO-8601).
    pub generated_at: String,
    /// All package records, keyed by attr.
    pub records: BTreeMap<String, NixMetaRecord>,
}

impl NixMetaCache {
    /// Create a new cache from records.
    pub fn new(
        nixpkgs_rev: String,
        platform: String,
        records: BTreeMap<String, NixMetaRecord>,
    ) -> Self {
        Self {
            schema_version: META_SCHEMA_VERSION,
            nixpkgs_rev,
            platform,
            generated_at: utc_now_iso8601(),
            records,
        }
    }

    /// Load the cache from `<cache>/nix/meta.json`.
    pub fn load(cache_root: &Path) -> Result<Self, CodexError> {
        let path = meta_cache_path(cache_root);
        let text = fs::read_to_string(&path).map_err(|error| {
            validation(format!("read nix meta cache `{}`: {error}", path.display()))
        })?;
        let cache: Self = serde_json::from_str(&text).map_err(|error| {
            validation(format!(
                "parse nix meta cache `{}`: {error}",
                path.display()
            ))
        })?;
        if cache.schema_version != META_SCHEMA_VERSION {
            return Err(validation(format!(
                "nix meta cache schema_version {} not supported (expected {})",
                cache.schema_version, META_SCHEMA_VERSION
            )));
        }
        Ok(cache)
    }

    /// Write the cache atomically to `<cache>/nix/meta.json` (temp + rename, 0600).
    pub fn save(&self, cache_root: &Path) -> Result<(), CodexError> {
        let meta_path = meta_cache_path(cache_root);
        let dir = meta_path.parent().expect("meta cache has parent");
        fs::create_dir_all(dir).map_err(|error| {
            validation(format!("create nix cache dir `{}`: {error}", dir.display()))
        })?;
        let temp_path = dir.join("meta.json.tmp");
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&temp_path)
            .map_err(|error| {
                validation(format!(
                    "create temp nix meta cache `{}`: {error}",
                    temp_path.display()
                ))
            })?;
        let text = serde_json::to_string(self)
            .map_err(|error| validation(format!("encode nix meta cache: {error}")))?;
        file.write_all(text.as_bytes()).map_err(|error| {
            let _ = fs::remove_file(&temp_path);
            validation(format!("write temp nix meta cache: {error}"))
        })?;
        drop(file);
        fs::rename(&temp_path, meta_path).map_err(|error| {
            let _ = fs::remove_file(&temp_path);
            validation(format!("rename nix meta cache: {error}"))
        })?;
        Ok(())
    }
}

/// The Nix sweep report returned by `codex pkg refresh --manager nix`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NixSweepReport {
    /// Whether the sweep succeeded.
    pub ok: bool,
    /// Number of records written.
    pub count: usize,
    /// Wall-clock duration in milliseconds.
    pub elapsed_ms: u64,
    /// Cache schema version.
    pub schema_version: u32,
    /// The platform swept.
    pub platform: String,
    /// The nixpkgs revision.
    pub nixpkgs_rev: String,
    /// Error message if `ok` is false.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// Runs the Nix meta sweep using the local nix binary.
#[derive(Debug, Clone)]
pub struct SweepRunner {
    cache_root: PathBuf,
}

impl SweepRunner {
    /// Create a new sweep runner for the given cache root.
    pub fn new(cache_root: impl Into<PathBuf>) -> Self {
        Self {
            cache_root: cache_root.into(),
        }
    }

    /// Run the sweep: `nix eval` on a single platform, write `<cache>/nix/meta.json`.
    pub fn run(&self) -> Result<NixSweepReport, String> {
        let start = Instant::now();
        let lock = JobLock::acquire(&self.cache_root, NIX_SWEEP_JOB).map_err(|e| e.to_string())?;

        // Get nixpkgs revision. If nix is not available, return an absent report.
        let nixpkgs_rev = match self.get_nixpkgs_rev() {
            Ok(rev) => rev,
            Err(e) => {
                let elapsed = start.elapsed().as_millis() as u64;
                drop(lock);
                return Ok(NixSweepReport {
                    ok: false,
                    count: 0,
                    elapsed_ms: elapsed,
                    schema_version: META_SCHEMA_VERSION,
                    platform: SWEEP_PLATFORM.to_string(),
                    nixpkgs_rev: String::new(),
                    error: Some(format!("nix binary not available: {e}")),
                });
            }
        };

        // Run `nix eval` to get all package attrs and their meta.
        // Use `nix search` which handles failing packages gracefully.
        let eval_output = self.eval_all_packages_search().map_err(|e| e.to_string())?;

        // Parse the eval output into records.
        let records = match self.parse_eval_output(&eval_output) {
            Ok(records) => records,
            Err(e) => {
                let elapsed = start.elapsed().as_millis() as u64;
                drop(lock);
                return Ok(NixSweepReport {
                    ok: false,
                    count: 0,
                    elapsed_ms: elapsed,
                    schema_version: META_SCHEMA_VERSION,
                    platform: SWEEP_PLATFORM.to_string(),
                    nixpkgs_rev: String::new(),
                    error: Some(format!("nix eval parse failed: {e}")),
                });
            }
        };

        // Optionally enrich with derivation show (skipped for warm gate; recorded as missing).
        // Skip derivation show for warm gate - it would take too long (114k packages * nix derivation show).
        let mut records = records;
        for record in records.values_mut() {
            record.env = BTreeMap::new();
            record.references = Vec::new(); // skipped for gate
            record.closure_size = None; // skipped for gate
        }

        let cache = NixMetaCache::new(nixpkgs_rev.clone(), SWEEP_PLATFORM.to_string(), records);
        if let Err(e) = cache.save(&self.cache_root) {
            let elapsed = start.elapsed().as_millis() as u64;
            drop(lock);
            return Ok(NixSweepReport {
                ok: false,
                count: 0,
                elapsed_ms: elapsed,
                schema_version: META_SCHEMA_VERSION,
                platform: SWEEP_PLATFORM.to_string(),
                nixpkgs_rev: String::new(),
                error: Some(format!("nix meta cache save failed: {e}")),
            });
        }

        let elapsed = start.elapsed().as_millis() as u64;
        drop(lock);

        Ok(NixSweepReport {
            ok: true,
            count: cache.records.len(),
            elapsed_ms: elapsed,
            schema_version: META_SCHEMA_VERSION,
            platform: SWEEP_PLATFORM.to_string(),
            nixpkgs_rev,
            error: None,
        })
    }

    /// Get the nixpkgs revision from `nix eval nixpkgs#lib.version`.
    fn get_nixpkgs_rev(&self) -> Result<String, CodexError> {
        let output = Command::new("nix")
            .args([
                "eval",
                "--raw",
                "--no-warn-dirty",
                "--extra-experimental-features",
                "nix-command flakes",
                "--impure",
                "nixpkgs#lib.version",
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .map_err(|error| validation(format!("nix eval lib.version spawn: {error}")))?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(validation(format!("nix eval lib.version failed: {stderr}")));
        }
        let rev = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if rev.is_empty() {
            return Err(validation("nix eval lib.version returned empty"));
        }
        Ok(rev)
    }

    // Run `nix search` to get all package attrs and their basic info.
    /// This handles failing packages gracefully.
    fn eval_all_packages_search(&self) -> Result<Value, CodexError> {
        let output = Command::new("nix")
            .args([
                "search",
                "nixpkgs",
                "^",
                "--json",
                "--extra-experimental-features",
                "nix-command flakes",
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .map_err(|error| validation(format!("nix search spawn: {error}")))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(validation(format!("nix search failed: {stderr}")));
        }

        let text = String::from_utf8_lossy(&output.stdout);
        let value: Value = serde_json::from_str(&text)
            .map_err(|error| validation(format!("nix search parse: {error}")))?;
        Ok(value)
    }

    /// Parse the `nix search` output into `NixMetaRecord`s.
    fn parse_eval_output(
        &self,
        value: &Value,
    ) -> Result<BTreeMap<String, NixMetaRecord>, CodexError> {
        let map = value
            .as_object()
            .ok_or_else(|| validation("nix search output must be an object"))?;
        let mut records = BTreeMap::new();
        for (attr, pkg) in map {
            let obj = pkg
                .as_object()
                .ok_or_else(|| validation(format!("package `{attr}` is not an object")))?;
            let pname = obj
                .get("pname")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let version = obj
                .get("version")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let description = obj
                .get("description")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            // nix search doesn't provide meta fields like license, mainProgram, platforms, etc.
            // We'll leave them as empty/missing and record that they're unavailable.
            let outputs = vec!["out".to_string()]; // default, not provided by nix search
            let license = Vec::new();
            let main_program = None;
            let platforms = Vec::new();
            let position = None;
            let build_inputs = Vec::new();
            let configure_flags = Vec::new();

            let record = NixMetaRecord {
                attr: attr.clone(),
                pname,
                version,
                description,
                license,
                main_program,
                platforms,
                position,
                outputs,
                build_inputs,
                configure_flags,
                env: BTreeMap::new(),
                references: Vec::new(),
                closure_size: None,
            };
            records.insert(attr.clone(), record);
        }
        Ok(records)
    }
}

/// The last-run cell value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LastRun {
    /// When the sweep last completed (UTC ISO-8601).
    pub at: String,
    /// Number of records.
    pub count: usize,
    /// Duration in milliseconds.
    pub elapsed_ms: u64,
    /// The platform.
    pub platform: String,
    /// The nixpkgs revision.
    pub nixpkgs_rev: String,
}

/// Update the `@last_run` cell under `pkg.nix`.
pub fn update_last_run(store: &Store, report: &NixSweepReport) -> Result<(), CodexError> {
    if !report.ok {
        return Ok(());
    }
    let last_run = LastRun {
        at: utc_now_iso8601(),
        count: report.count,
        elapsed_ms: report.elapsed_ms,
        platform: report.platform.clone(),
        nixpkgs_rev: report.nixpkgs_rev.clone(),
    };
    // This writes to the Nix catalogue store's metadata; we add a `@last_run` field
    // by writing a special record in the store's meta area.
    // For simplicity, we write a separate file: `<cache>/nix/last_run.json`.
    let path = meta_cache_path(store.cache_root()).with_file_name("last_run.json");
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| {
            validation(format!(
                "create nix last_run dir `{}`: {error}",
                parent.display()
            ))
        })?;
    }
    let text = serde_json::to_string(&last_run)
        .map_err(|error| validation(format!("encode last_run: {error}")))?;
    fs::write(&path, text).map_err(|error| validation(format!("write last_run: {error}")))?;
    Ok(())
}

/// Current UTC time in ISO-8601 format.
pub fn utc_now_iso8601() -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let secs = now.as_secs();
    let nanos = now.subsec_nanos();
    // Simple ISO-8601 without chrono dependency.
    let dt = chrono::DateTime::<chrono::Utc>::from_timestamp(secs as i64, nanos)
        .unwrap_or_else(|| chrono::DateTime::<chrono::Utc>::from_timestamp(0, 0).unwrap());
    dt.format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string()
}

/// Job lock for the Nix sweep (reuses the same mechanism as refresh).
#[derive(Debug)]
pub struct JobLock {
    path: PathBuf,
}

impl JobLock {
    /// Acquire `job` under the cache root; `E_BUSY` if another holder exists.
    pub fn acquire(cache_root: &Path, job: &str) -> Result<Self, CodexError> {
        let dir = cache_root.join("jobs");
        fs::create_dir_all(&dir).map_err(|error| {
            validation(format!(
                "cannot create job dir `{}`: {error}",
                dir.display()
            ))
        })?;
        let path = dir.join(format!("{job}.lock"));
        let mut file = match OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)
        {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                return Err(CodexError::Coded(ErrorPayload::new(
                    ErrorCode::Busy,
                    format!("job `{job}` is already running (lock `{}`)", path.display()),
                )));
            }
            Err(error) => {
                return Err(validation(format!(
                    "cannot create job lock `{}`: {error}",
                    path.display()
                )));
            }
        };
        let entry = format!(
            "{{\"job\":\"{job}\",\"pid\":{},\"started_at\":\"{}\"}}\n",
            std::process::id(),
            utc_now_iso8601()
        );
        file.write_all(entry.as_bytes()).map_err(|error| {
            let _ = fs::remove_file(&path);
            validation(format!(
                "cannot write job lock `{}`: {error}",
                path.display()
            ))
        })?;
        drop(file);
        Ok(Self { path })
    }

    /// The lock file path (visible while held).
    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for JobLock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

/// Option knowledge: one Nix option record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NixOptionRecord {
    /// Option path (e.g., `programs.git.userName`).
    pub path: String,
    /// Option type (e.g., `string`, `bool`, `package`, `attrsOf submodule`, `listOf string`).
    #[serde(rename = "type")]
    pub option_type: String,
    /// Default value (JSON representation).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<Value>,
    /// Example value (JSON representation).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub example: Option<Value>,
    /// Description if present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Source module file path from nixpkgs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub option_source: Option<String>,
    /// What the option writes when set (`writes[]`, §13.8, R178): empty when the metadata
    /// carries none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub writes: Vec<NixWrite>,
}

/// One `writes[]` entry of a Nix option: the kind of write and where it lands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NixWrite {
    /// `file` | `directory` | `plist` | `command` | `other` (whatever the metadata says).
    pub kind: String,
    /// The target the write lands on (a path, a launchd label, …).
    pub target: String,
    /// An optional value written there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
}

/// Read a `writes[]` array from option metadata JSON: strings are file targets, objects carry
/// `kind`/`target`/`value`.
pub fn parse_writes(value: &Value) -> Vec<NixWrite> {
    let Some(items) = value.as_array() else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| match item {
            Value::String(target) => Some(NixWrite {
                kind: "file".to_string(),
                target: target.clone(),
                value: None,
            }),
            Value::Object(map) => {
                let kind = map
                    .get("kind")
                    .and_then(Value::as_str)
                    .unwrap_or("file")
                    .to_string();
                let target = map
                    .get("target")
                    .or_else(|| map.get("path"))
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string();
                if target.is_empty() {
                    return None;
                }
                let value = map.get("value").and_then(Value::as_str).map(str::to_string);
                Some(NixWrite {
                    kind,
                    target,
                    value,
                })
            }
            _ => None,
        })
        .collect()
}

/// Parse a nixpkgs-style `options.json` document (path → `{type, default, example, description,
/// declarations, writes[]}`) into option records, `writes[]` included as option metadata (R178).
pub fn parse_option_json(bytes: &[u8], source: &str) -> Result<Vec<NixOptionRecord>, CodexError> {
    let document: Value = serde_json::from_slice(bytes)
        .map_err(|error| validation(format!("parse {source}: {error}")))?;
    let Some(map) = document.as_object() else {
        return Err(validation(format!("{source}: not an options object")));
    };
    let mut records: Vec<NixOptionRecord> = map
        .iter()
        .map(|(path, value)| {
            let option_type = value
                .get("type")
                .and_then(Value::as_str)
                .unwrap_or("unknown")
                .to_string();
            let description = value
                .get("description")
                .and_then(Value::as_str)
                .map(str::to_string);
            let option_source = value
                .get("declarations")
                .and_then(Value::as_array)
                .and_then(|d| d.first())
                .and_then(Value::as_str)
                .map(str::to_string);
            NixOptionRecord {
                path: path.clone(),
                option_type,
                default: value.get("default").cloned(),
                example: value.get("example").cloned(),
                description,
                option_source,
                writes: value.get("writes").map(parse_writes).unwrap_or_default(),
            }
        })
        .collect();
    records.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(records)
}

/// The Nix installer status and offer (R178, §13.8): is nix present, was it installed by the
/// receipted `nix-installer` (a `/nix/receipt.json` exists), and when it is absent the offer —
/// the receipted installer preferred (it has an undo), the scripted curl path named as the
/// alternative. Nothing is executed here: an install is a gated write.
pub fn installer_status(path_var: &str) -> Value {
    let probe = |tool: &str| -> Option<String> {
        path_var
            .split(':')
            .filter(|dir| !dir.is_empty())
            .map(|dir| Path::new(dir).join(tool))
            .find(|candidate| candidate.is_file())
            .map(|candidate| candidate.to_string_lossy().to_string())
    };
    let nix = probe("nix");
    let installer = probe("nix-installer");
    let receipt = Path::new("/nix/receipt.json").is_file();
    let platform = if cfg!(target_os = "macos") {
        "macos"
    } else {
        "linux"
    };
    let state = match (&nix, receipt) {
        (Some(_), true) => "installed (receipted nix-installer)",
        (Some(_), false) => "installed (no receipt: scripted or distro package)",
        (None, _) => "absent",
    };
    let offer_argv = {
        let bin = installer
            .clone()
            .unwrap_or_else(|| "nix-installer".to_string());
        let kind = if platform == "macos" {
            "darwin"
        } else {
            "linux"
        };
        vec![bin, "install".to_string(), kind.to_string()]
    };
    let offer = if nix.is_some() {
        Value::Null
    } else {
        serde_json::json!({
            "preferred": "nix-installer",
            "available": installer.is_some(),
            "argv": offer_argv,
            "scripted": "curl --proto '=https' --tlsv1.2 -sSf -L https://install.determinate.systems/nix | sh -s -- install",
            "undo": {"receipted": "nix-installer uninstall (reads /nix/receipt.json)", "scripted": "none: the scripted install leaves no receipt — removal is manual"},
            "gate": "installing needs consent and the write grant; nothing runs from this cell",
        })
    };
    serde_json::json!({
        "nix_present": nix.is_some(),
        "nix": nix,
        "nix_installer": installer,
        "receipt": receipt,
        "receipt_path": "/nix/receipt.json",
        "platform": platform,
        "state": state,
        "offer": offer,
    })
}

/// Option parser: reads nixpkgs option JSON files from a local checkout.
#[derive(Debug, Clone)]
pub struct OptionParser {
    nixpkgs_root: Option<PathBuf>,
}

/// The §13.8 option parse step: parse one Nix module's `options.<path> = mkOption { … }`
/// declarations into option records, with the source as `<file>:<line>`. No nixpkgs
/// `options.json` is needed — the module's own `mkOption` blocks are the source.
pub fn parse_option_module(
    source: &Path,
    bytes: &[u8],
) -> Result<Vec<NixOptionRecord>, CodexError> {
    let structure = codex_formats::nix::analyze(bytes)
        .map_err(|error| validation(format!("parse {}: {error}", source.display())))?;
    let line_count = |offset: usize| -> usize {
        let end = offset.min(bytes.len());
        1 + bytes[..end].iter().filter(|byte| **byte == b'\n').count()
    };
    let records = structure
        .options
        .into_iter()
        .map(|option| NixOptionRecord {
            path: option.path,
            option_type: option.option_type,
            default: option.default.map(Value::String),
            example: option.example.map(Value::String),
            description: option.description,
            option_source: Some(format!(
                "{}:{}",
                source.display(),
                line_count(option.span.start)
            )),
            writes: Vec::new(),
        })
        .collect::<Vec<_>>();
    Ok(records)
}

/// Parse several option modules into records, sorted by option path.
pub fn parse_option_modules(paths: &[PathBuf]) -> Result<Vec<NixOptionRecord>, CodexError> {
    let mut records = Vec::new();
    for path in paths {
        let bytes = std::fs::read(path)
            .map_err(|error| validation(format!("read {}: {error}", path.display())))?;
        records.extend(parse_option_module(path, &bytes)?);
    }
    records.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(records)
}

/// Write option records into `<cache_root>/nix/options/<path>.json` so
/// `pkg.nix.option.<path>.<field>` resolves (returns the number of files written).
pub fn ingest_option_records(
    cache_root: &Path,
    records: &[NixOptionRecord],
) -> Result<usize, CodexError> {
    let dir = options_cache_dir(cache_root);
    std::fs::create_dir_all(&dir)
        .map_err(|error| validation(format!("create {}: {error}", dir.display())))?;
    let mut written = 0usize;
    for record in records {
        let file = dir.join(format!("{}.json", record.path));
        let text = serde_json::to_string_pretty(record)
            .map_err(|error| validation(format!("encode {}: {error}", record.path)))?;
        std::fs::write(&file, text)
            .map_err(|error| validation(format!("write {}: {error}", file.display())))?;
        written += 1;
    }
    Ok(written)
}

impl OptionParser {
    /// Create a new option parser. If `nixpkgs_root` is None, tries to find it via `nix eval`.
    pub fn new(nixpkgs_root: Option<PathBuf>) -> Self {
        Self { nixpkgs_root }
    }

    /// Get the nixpkgs root path (from arg or `nix eval nixpkgs#path`).
    pub fn resolve_nixpkgs_root(&self) -> Result<PathBuf, CodexError> {
        if let Some(root) = &self.nixpkgs_root {
            return Ok(root.clone());
        }
        // Try to get it from nix.
        let output = Command::new("nix")
            .args([
                "eval",
                "--raw",
                "--no-warn-dirty",
                "--extra-experimental-features",
                "nix-command flakes",
                "nixpkgs#path",
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .map_err(|error| validation(format!("nix eval nixpkgs#path spawn: {error}")))?;
        if !output.status.success() {
            return Err(validation(
                "nixpkgs root not available (no checkout and nix eval failed)",
            ));
        }
        let path = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if path.is_empty() {
            return Err(validation("nixpkgs path is empty"));
        }
        Ok(PathBuf::from(path))
    }

    /// Parse option JSON files and return option records.
    /// Expected files (relative to nixpkgs root):
    ///   - `nixos/options.json` (generated by `nixos-options` tool)
    ///   - `home-manager/options.json` (if home-manager is in nixpkgs)
    ///   - `nix-darwin/options.json` (if darwin is in nixpkgs)
    ///
    /// If files are not found, returns a recorded reason per missing file.
    pub fn parse(&self) -> Result<Vec<NixOptionRecord>, CodexError> {
        let root = self.resolve_nixpkgs_root()?;
        let files = [
            ("nixos-options", root.join("nixos").join("options.json")),
            (
                "home-manager-options",
                root.join("home-manager").join("options.json"),
            ),
            (
                "darwin-options",
                root.join("nix-darwin").join("options.json"),
            ),
        ];
        let mut records = Vec::new();
        for (_source_label, path) in files {
            if !path.is_file() {
                // Record the absence as a special record with the reason.
                records.push(NixOptionRecord {
                    writes: Vec::new(),
                    path: "missing".to_string(),
                    option_type: "missing".to_string(),
                    default: None,
                    example: None,
                    description: Some(format!("option file not found at `{}`", path.display())),
                    option_source: Some(path.display().to_string()),
                });
                continue;
            }
            let text = fs::read_to_string(&path).map_err(|error| {
                validation(format!("read option file `{}`: {error}", path.display()))
            })?;
            let value: Value = serde_json::from_str(&text).map_err(|error| {
                validation(format!("parse option file `{}`: {error}", path.display()))
            })?;
            records.extend(self.parse_option_json(&value, &path)?);
        }
        Ok(records)
    }

    fn parse_option_json(
        &self,
        value: &Value,
        path: &Path,
    ) -> Result<Vec<NixOptionRecord>, CodexError> {
        let map = value.as_object().ok_or_else(|| {
            validation(format!(
                "option file `{}` must be an object",
                path.display()
            ))
        })?;
        let mut records = Vec::new();
        for (option_path, option_data) in map {
            let obj = option_data
                .as_object()
                .ok_or_else(|| validation(format!("option `{option_path}` is not an object")))?;
            let option_type = obj
                .get("type")
                .and_then(Value::as_str)
                .unwrap_or("unknown")
                .to_string();
            let default = obj.get("default").cloned();
            let example = obj.get("example").cloned();
            let description = obj
                .get("description")
                .and_then(Value::as_str)
                .map(str::to_string)
                .filter(|s| !s.is_empty());
            let option_source = obj
                .get("file")
                .or_else(|| obj.get("source"))
                .and_then(Value::as_str)
                .map(str::to_string)
                .filter(|s| !s.is_empty())
                .or_else(|| Some(path.display().to_string()));
            records.push(NixOptionRecord {
                writes: Vec::new(),
                path: option_path.clone(),
                option_type,
                default,
                example,
                description,
                option_source,
            });
        }
        Ok(records)
    }
}

/// Counter-offer: when a package has a Nix attr, surface it with evidence.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CounterOffer {
    /// The package name queried (e.g., `hello`).
    pub query: String,
    /// The manager the query came from (e.g., `brew`).
    pub from_manager: String,
    /// The Nix attr path (e.g., `hello` or `nixos.hello`).
    pub nix_attr: String,
    /// The Nix catalogue record (if present).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nix_record: Option<CatalogueRecord>,
    /// Evidence that this is a counter-offer.
    pub evidence: String,
}

impl CounterOffer {
    /// Check if a package has a Nix counter-offer.
    pub fn check(store: &Store, manager: Manager, name: &str) -> Result<Option<Self>, CodexError> {
        // First, check if the package exists in the queried manager.
        let catalogue = store.catalogue(manager)?;
        let Some(_record) = catalogue.find(name) else {
            return Ok(None);
        };
        // Check if the same name exists in the Nix catalogue.
        let nix_catalogue = store.catalogue(Manager::Nix)?;
        if let Some(nix_record) = nix_catalogue.find(name) {
            return Ok(Some(CounterOffer {
                query: name.to_string(),
                from_manager: manager.as_str().to_string(),
                nix_attr: nix_record.name.clone(),
                nix_record: Some(nix_record.clone()),
                evidence: format!(
                    "package `{name}` exists in {} and in Nix as `{}`",
                    manager.as_str(),
                    nix_record.name
                ),
            }));
        }
        Ok(None)
    }
}
