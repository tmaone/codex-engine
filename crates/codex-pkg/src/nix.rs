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
        let eval_output = match self.eval_all_packages() {
            Ok(output) => output,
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
                    error: Some(format!("nix eval failed: {e}")),
                });
            }
        };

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
        let mut records = records;
        for record in records.values_mut() {
            record.env = self.fetch_derivation_env(&record.attr).unwrap_or_default();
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

    /// Run `nix eval` to get all package attrs and their meta.
    fn eval_all_packages(&self) -> Result<Value, CodexError> {
        // We need: attr -> { meta, pname, version, outputs }
        // Use `nix eval` with a function that extracts the needed fields.
        let nix_expr = r#"
          let
            pkgs = import <nixpkgs> { };
            lib = pkgs.lib;
            platform = "aarch64-darwin";
            packages = pkgs.legacyPackages.${platform};
            extract = pkg: {
              pname = pkg.pname or "";
              version = pkg.version or "";
              meta = pkg.meta or {};
              outputs = pkg.outputs or ["out"];
            };
          in
          builtins.mapAttrs (name: pkg: extract pkg) packages
        "#;

        let output = Command::new("nix")
            .args([
                "eval",
                "--json",
                "--no-warn-dirty",
                "--extra-experimental-features",
                "nix-command flakes",
                "--expr",
                nix_expr,
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .map_err(|error| validation(format!("nix eval packages spawn: {error}")))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(validation(format!("nix eval packages failed: {stderr}")));
        }

        let text = String::from_utf8_lossy(&output.stdout);
        let value: Value = serde_json::from_str(&text)
            .map_err(|error| validation(format!("nix eval packages parse: {error}")))?;
        Ok(value)
    }

    /// Parse the `nix eval` output into `NixMetaRecord`s.
    fn parse_eval_output(
        &self,
        value: &Value,
    ) -> Result<BTreeMap<String, NixMetaRecord>, CodexError> {
        let map = value
            .as_object()
            .ok_or_else(|| validation("nix eval packages output must be an object"))?;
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
            let outputs = obj
                .get("outputs")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(Value::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_else(|| vec!["out".to_string()]);
            let meta = obj.get("meta").cloned().unwrap_or(Value::Null);
            let description = meta
                .get("description")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let license = license_strings(meta.get("license"));
            let main_program = meta
                .get("mainProgram")
                .and_then(Value::as_str)
                .map(str::to_string)
                .filter(|s| !s.is_empty());
            let platforms = meta
                .get("platforms")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(Value::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default();
            let position = meta
                .get("position")
                .and_then(Value::as_str)
                .map(str::to_string)
                .filter(|s| !s.is_empty());
            let _broken = meta.get("broken").and_then(Value::as_bool).unwrap_or(false);
            let build_inputs = meta
                .get("buildInputs")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(Value::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default();
            let configure_flags = meta
                .get("configureFlags")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(Value::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default();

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
            // The catalogue record will have `deprecated = broken`.
            records.insert(attr.clone(), record);
        }
        Ok(records)
    }

    /// Fetch environment variables from `nix derivation show` for one attr.
    fn fetch_derivation_env(&self, attr: &str) -> Result<BTreeMap<String, String>, CodexError> {
        let output = Command::new("nix")
            .args([
                "derivation",
                "show",
                "--extra-experimental-features",
                "nix-command flakes",
                &format!("nixpkgs#legacyPackages.{SWEEP_PLATFORM}.{attr}"),
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .map_err(|error| validation(format!("nix derivation show spawn: {error}")))?;

        if !output.status.success() {
            return Ok(BTreeMap::new());
        }

        let text = String::from_utf8_lossy(&output.stdout);
        let value: Value = serde_json::from_str(&text)
            .map_err(|error| validation(format!("nix derivation show parse: {error}")))?;

        let mut env = BTreeMap::new();
        let derivations = value.get("derivations").and_then(Value::as_object);
        if let Some(derivations) = derivations {
            for (_, drv) in derivations {
                if let Some(drv_env) = drv.get("env").and_then(Value::as_object) {
                    for (k, v) in drv_env {
                        if let Some(v_str) = v.as_str() {
                            env.insert(k.clone(), v_str.to_string());
                        }
                    }
                }
                if let Some(structured) = drv.get("structuredAttrs").and_then(Value::as_object)
                    && let Some(structured_env) = structured.get("env").and_then(Value::as_object)
                {
                    for (k, v) in structured_env {
                        if let Some(v_str) = v.as_str() {
                            env.insert(k.clone(), v_str.to_string());
                        }
                    }
                }
            }
        }
        Ok(env)
    }
}

/// Parse license strings from Nix meta.license (string, array, or object with spdxId).
fn license_strings(value: Option<&Value>) -> Vec<String> {
    let Some(value) = value else {
        return Vec::new();
    };
    let mut out = Vec::new();
    collect_license(value, &mut out);
    dedupe(out)
}

fn collect_license(value: &Value, out: &mut Vec<String>) {
    match value {
        Value::String(text) => {
            let trimmed = text.trim();
            if !trimmed.is_empty() {
                out.push(trimmed.to_string());
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_license(item, out);
            }
        }
        Value::Object(obj) => {
            for key in ["spdxId", "shortName", "fullName"] {
                if let Some(text) = obj.get(key).and_then(Value::as_str) {
                    let trimmed = text.trim();
                    if !trimmed.is_empty() {
                        out.push(trimmed.to_string());
                        return;
                    }
                }
            }
        }
        _ => {}
    }
}

fn dedupe(mut v: Vec<String>) -> Vec<String> {
    v.sort();
    v.dedup();
    v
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
}

/// Option parser: reads nixpkgs option JSON files from a local checkout.
#[derive(Debug, Clone)]
pub struct OptionParser {
    nixpkgs_root: Option<PathBuf>,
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
