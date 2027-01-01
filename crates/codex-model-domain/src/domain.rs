//! The `models` root domain's data and logic (T186; §30.13–§30.16; SR-16 D258–D263, D265):
//! the adopted roster (read-only seed), enlisted models (this host, state root), the five binding
//! cells and their resolution, coverage, the host facts and the derived tuning profile with its
//! explanation. No model is loaded and nothing is measured here (`--measure` is M3.5 part 2).

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};
use serde_json::{Value as JsonValue, json};

pub const ROSTER_JSON: &str = include_str!("../data/roster.json");

/// The v1 classes (closed, D259).
pub const CLASSES: [&str; 4] = ["language", "coding", "embedding", "rerank"];

/// The class functions (engine role, §30.2) in a stable order.
pub const FUNCTIONS: [(&str, &str); 8] = [
    ("language", "parse"),
    ("language", "companion"),
    ("language", "classify"),
    ("coding", "code"),
    ("coding", "terminal"),
    ("embedding", "embed.code"),
    ("embedding", "embed.text"),
    ("rerank", "shortlist"),
];

/// The enlist profiles (D261): name → the (class, function) pairs it brings.
pub const PROFILES: [(&str, &[(&str, &str)]); 3] = [
    ("minimal", &[("language", "parse")]),
    (
        "standard",
        &[
            ("language", "parse"),
            ("language", "companion"),
            ("embedding", "embed.code"),
            ("embedding", "embed.text"),
        ],
    ),
    (
        "full",
        &[
            ("language", "parse"),
            ("language", "companion"),
            ("language", "classify"),
            ("coding", "code"),
            ("coding", "terminal"),
            ("embedding", "embed.code"),
            ("embedding", "embed.text"),
            ("rerank", "shortlist"),
        ],
    ),
];

/// The binding cells that are not class-scoped: `models.<name>`.
pub const GLOBAL_BINDING_CELLS: [&str; 4] =
    ["default", "local.default", "network.default", "network"];

/// A typed model-domain error (`E_MODEL_NOT_ENLISTED`, `E_MODEL_UNAVAILABLE`, `E_VALIDATION`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelError {
    /// The wire-style code (`E_MODEL_NOT_ENLISTED`, `E_MODEL_UNAVAILABLE`, `E_VALIDATION`).
    pub code: &'static str,
    /// The message, including the hint when one applies.
    pub message: String,
}

impl ModelError {
    pub fn not_enlisted(id: &str) -> Self {
        Self {
            code: "E_MODEL_NOT_ENLISTED",
            message: format!(
                "`{id}` is not enlisted on this host (hint: codex models enlist {id})"
            ),
        }
    }
    pub fn unavailable(message: impl Into<String>) -> Self {
        Self {
            code: "E_MODEL_UNAVAILABLE",
            message: message.into(),
        }
    }
    pub fn validation(message: impl Into<String>) -> Self {
        Self {
            code: "E_VALIDATION",
            message: message.into(),
        }
    }
    /// A hash / manifest verification failure (§30.4: `E_MODEL_VERIFY`).
    pub fn verify(message: impl Into<String>) -> Self {
        Self {
            code: "E_MODEL_VERIFY",
            message: message.into(),
        }
    }
}

impl std::fmt::Display for ModelError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for ModelError {}

// ---------------------------------------------------------------- roster

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RosterFile {
    pub roster_version: String,
    #[serde(default)]
    pub source: String,
    pub models: Vec<ModelEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelEntry {
    pub id: String,
    pub state: String,
    #[serde(default)]
    pub family: String,
    #[serde(default)]
    pub params_total: String,
    #[serde(default)]
    pub params_active: Option<String>,
    #[serde(default)]
    pub context: u64,
    #[serde(default)]
    pub licence: String,
    #[serde(default)]
    pub classes: Vec<String>,
    #[serde(default)]
    pub functions: Vec<String>,
    #[serde(default)]
    pub roles: Vec<String>,
    #[serde(default)]
    pub runtime: String,
    #[serde(default)]
    pub default_variant: String,
    #[serde(default)]
    pub variants: BTreeMap<String, Variant>,
    #[serde(default)]
    pub gates: BTreeMap<String, Gate>,
    #[serde(default)]
    pub evidence: String,
    #[serde(default)]
    pub record: String,
    #[serde(default)]
    pub fit: JsonValue,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Variant {
    #[serde(default)]
    pub scheme: String,
    #[serde(default)]
    pub format: String,
    #[serde(default)]
    pub file_bytes: u64,
    #[serde(default)]
    pub loads_bytes: u64,
    #[serde(default)]
    pub min_ram_mb: u64,
    #[serde(default)]
    pub min_vram_mb: u64,
    #[serde(default)]
    pub offload: Offload,
    #[serde(default)]
    pub engram_bytes: Option<u64>,
    #[serde(default)]
    pub experts_total: Option<u64>,
    #[serde(default)]
    pub experts_active: Option<u64>,
    #[serde(default)]
    pub moe_cpu_experts: Option<u64>,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub sha256: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Offload {
    #[serde(default)]
    pub engram: String,
    #[serde(default)]
    pub experts: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Gate {
    #[serde(default)]
    pub gate: String,
    #[serde(default)]
    pub result: String,
    #[serde(default)]
    pub dossier: String,
}

/// The parsed seed roster (once).
pub fn roster() -> &'static RosterFile {
    static ROSTER: OnceLock<RosterFile> = OnceLock::new();
    ROSTER.get_or_init(|| {
        serde_json::from_str(ROSTER_JSON).unwrap_or(RosterFile {
            roster_version: "unreadable".to_string(),
            source: String::new(),
            models: Vec::new(),
        })
    })
}

/// One adopted entry by id.
pub fn model(id: &str) -> Option<&'static ModelEntry> {
    roster().models.iter().find(|entry| entry.id == id)
}

// ---------------------------------------------------------------- state

/// The state directory: the codex home's `state/` subtree (`~/.codex/state`, or
/// `$CODEX_HOME/state`; §6.3, T203; legacy `CODEX_STATE_DIR` → `$XDG_STATE_HOME/codex` →
/// `~/.local/state/codex` in the deprecation window).
pub fn state_dir() -> PathBuf {
    codex_proto::home::state_root(&codex_proto::home::env_lookup)
        .map(|resolved| resolved.dir)
        .unwrap_or_else(|| PathBuf::from(".codex").join("state"))
}

pub(crate) fn models_dir() -> PathBuf {
    state_dir().join("models")
}

/// The bench directory (`state/models/bench`) — the characterisation records (M3.5 task G).
pub fn bench_dir() -> PathBuf {
    models_dir().join("bench")
}

/// One enlistment (this host): the variant and the profile that brought it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Enlisted {
    pub variant: String,
    #[serde(default)]
    pub profile: String,
    #[serde(default)]
    pub since: u64,
}

fn read_json<T: for<'de> Deserialize<'de> + Default>(path: &PathBuf) -> T {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str::<T>(&text).ok())
        .unwrap_or_default()
}

fn write_json<T: Serialize>(path: &PathBuf, value: &T) -> Result<(), ModelError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| ModelError::validation(format!("cannot create state dir: {error}")))?;
    }
    let text = serde_json::to_string_pretty(value)
        .map_err(|error| ModelError::validation(format!("cannot serialize state: {error}")))?;
    std::fs::write(path, text)
        .map_err(|error| ModelError::validation(format!("cannot write state: {error}")))
}

pub fn audit(action: &str, detail: JsonValue) {
    let dir = models_dir();
    let _ = std::fs::create_dir_all(&dir);
    let line = json!({"at": now_secs(), "action": action, "detail": detail}).to_string();
    use std::io::Write;
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("audit.jsonl"))
    {
        let _ = writeln!(file, "{line}");
    }
}

pub fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// The enlisted map for this host.
pub fn enlisted() -> BTreeMap<String, Enlisted> {
    read_json(&models_dir().join("enlisted.json"))
}

/// The binding cells: cell name → target string.
pub fn bindings() -> BTreeMap<String, String> {
    read_json(&models_dir().join("bindings.json"))
}

// ---------------------------------------------------------------- host facts

/// The facts the tuner reads (`models.host.*`, aliased from `sys.*`, §30.16).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostFacts {
    pub ram_total_mb: u64,
    pub cores: u64,
    pub gpu: bool,
    pub unified: bool,
    pub gpu_mem_mb: u64,
    pub disk_free_mb: u64,
    /// The CPU model string (`sysctl -n machdep.cpu.brand_string` here); `CODEX_MODELS_HOST_CPU_MODEL`.
    #[serde(default)]
    pub cpu_model: String,
    /// The OS (`std::env::consts::OS`-`ARCH`); `CODEX_MODELS_HOST_OS`.
    #[serde(default)]
    pub os: String,
    #[serde(default)]
    pub source: String,
}

fn env_u64(name: &str) -> Option<u64> {
    std::env::var(name)
        .ok()
        .and_then(|value| value.trim().parse::<u64>().ok())
}

fn env_bool(name: &str) -> Option<bool> {
    std::env::var(name)
        .ok()
        .map(|value| matches!(value.trim(), "1" | "true" | "yes" | "on"))
}

fn run_capture(program: &str, args: &[&str]) -> Option<String> {
    let output = std::process::Command::new(program)
        .args(args)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&output.stdout).to_string())
}

/// Collect the host facts: the `CODEX_MODELS_HOST_*` overrides win (they make the tuner
/// deterministic in tests), else a real probe (RAM, cores, GPU, disk free).
pub fn host_facts() -> HostFacts {
    let mut overridden = false;
    let ram_total_mb = match env_u64("CODEX_MODELS_HOST_RAM_MB") {
        Some(value) => {
            overridden = true;
            value
        }
        None => real_ram_mb().unwrap_or(8192),
    };
    let cores = match env_u64("CODEX_MODELS_HOST_CORES") {
        Some(value) => {
            overridden = true;
            value
        }
        None => std::thread::available_parallelism()
            .map(|n| n.get() as u64)
            .unwrap_or(4),
    };
    let gpu = match env_bool("CODEX_MODELS_HOST_GPU") {
        Some(value) => {
            overridden = true;
            value
        }
        None => cfg!(target_os = "macos"),
    };
    let unified = env_bool("CODEX_MODELS_HOST_UNIFIED").unwrap_or(gpu && cfg!(target_os = "macos"));
    let gpu_mem_mb = match env_u64("CODEX_MODELS_HOST_GPU_MEM_MB") {
        Some(value) => {
            overridden = true;
            value
        }
        None => {
            if unified {
                ram_total_mb
            } else {
                0
            }
        }
    };
    let disk_free_mb = match env_u64("CODEX_MODELS_HOST_DISK_FREE_MB") {
        Some(value) => {
            overridden = true;
            value
        }
        None => real_disk_free_mb().unwrap_or(0),
    };
    let cpu_model = std::env::var("CODEX_MODELS_HOST_CPU_MODEL")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| {
            if cfg!(target_os = "macos") {
                run_capture("sysctl", &["-n", "machdep.cpu.brand_string"])
                    .map(|text| text.trim().to_string())
                    .unwrap_or_default()
            } else if let Ok(text) = std::fs::read_to_string("/proc/cpuinfo") {
                text.lines()
                    .find(|line| line.starts_with("model name"))
                    .and_then(|line| line.split(':').nth(1))
                    .map(|value| value.trim().to_string())
                    .unwrap_or_default()
            } else {
                String::new()
            }
        });
    let os = std::env::var("CODEX_MODELS_HOST_OS")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH));
    HostFacts {
        cpu_model,
        os,
        ram_total_mb,
        cores,
        gpu,
        unified,
        gpu_mem_mb,
        disk_free_mb,
        source: if overridden {
            "override (CODEX_MODELS_HOST_*)".to_string()
        } else {
            "probe".to_string()
        },
    }
}

fn real_ram_mb() -> Option<u64> {
    if let Some(text) = run_capture("sysctl", &["-n", "hw.memsize"])
        && let Ok(bytes) = text.trim().parse::<u64>()
    {
        return Some(bytes / (1024 * 1024));
    }
    let text = std::fs::read_to_string("/proc/meminfo").ok()?;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("MemTotal:") {
            let kb = rest.split_whitespace().next()?.parse::<u64>().ok()?;
            return Some(kb / 1024);
        }
    }
    None
}

fn real_disk_free_mb() -> Option<u64> {
    let out = run_capture("df", &["-k", &state_dir().display().to_string()])?;
    let line = out.lines().nth(1)?;
    let avail_kb = line.split_whitespace().nth(3)?.parse::<u64>().ok()?;
    Some(avail_kb / 1024)
}

// ---------------------------------------------------------------- targets

/// A parsed binding target (§30.15).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Target {
    /// `none`.
    None,
    /// `<id>@<variant>`.
    Local { id: String, variant: String },
    /// `node.<alias>.models…` — served by a node (M9.0/M3.5 part 2).
    Node { path: String },
}

/// Parse a target string: `none`, `node.<alias>.models…`, or `<id>@<variant>`.
pub fn parse_target(text: &str) -> Result<Target, ModelError> {
    let text = text.trim();
    if text.is_empty() || text == "none" {
        return Ok(Target::None);
    }
    if text.starts_with("node.") {
        if text.split('.').filter(|part| !part.is_empty()).count() < 3 {
            return Err(ModelError::validation(format!(
                "node target `{text}` must name node.<alias>.models… (§30.15)"
            )));
        }
        return Ok(Target::Node {
            path: text.to_string(),
        });
    }
    let Some((id, variant)) = text.split_once('@') else {
        return Err(ModelError::validation(format!(
            "target `{text}` must be `<id>@<variant>`, `node.<alias>.models…` or `none`"
        )));
    };
    if id.is_empty() || variant.is_empty() {
        return Err(ModelError::validation(format!(
            "target `{text}` is incomplete: `<id>@<variant>`"
        )));
    }
    Ok(Target::Local {
        id: id.to_string(),
        variant: variant.to_string(),
    })
}

/// A resolved binding: what the target names and whether it serves locally.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Resolved {
    /// `local` | `node` | `none` | `error`.
    pub kind: String,
    /// The target text as bound.
    pub target: String,
    /// The model id for a local target or a node path.
    #[serde(default)]
    pub model: Option<String>,
    /// The variant for a local target.
    #[serde(default)]
    pub variant: Option<String>,
    /// Whether the function is served by this host right now.
    pub served_locally: bool,
    /// The note (e.g. "served by node — not locally; serving lands with M9.0").
    #[serde(default)]
    pub note: String,
    /// The typed error code when the target does not resolve.
    #[serde(default)]
    pub error: Option<String>,
}

/// Validate and resolve one target against the roster, the enlistments and the host facts.
pub fn resolve_target(
    text: &str,
    enlisted_map: &BTreeMap<String, Enlisted>,
    facts: &HostFacts,
) -> Result<Resolved, ModelError> {
    match parse_target(text)? {
        Target::None => Ok(Resolved {
            kind: "none".to_string(),
            target: "none".to_string(),
            model: None,
            variant: None,
            served_locally: false,
            note: "unbound: the function is off".to_string(),
            error: None,
        }),
        Target::Node { path } => Ok(Resolved {
            kind: "node".to_string(),
            target: path.clone(),
            model: Some(path.clone()),
            variant: None,
            served_locally: false,
            note: format!("served by node path {path} — not served locally (M9.0)"),
            error: None,
        }),
        Target::Local { id, variant } => {
            let Some(entry) = model(&id) else {
                return Err(ModelError::unavailable(format!(
                    "no adopted model `{id}` in the roster"
                )));
            };
            if !enlisted_map.contains_key(&id) {
                return Err(ModelError::not_enlisted(&id));
            }
            let Some(spec) = entry.variants.get(&variant) else {
                return Err(ModelError::unavailable(format!(
                    "no variant `{variant}` for `{id}` (variants: {})",
                    entry
                        .variants
                        .keys()
                        .cloned()
                        .collect::<Vec<_>>()
                        .join(", ")
                )));
            };
            if spec.min_ram_mb > facts.ram_total_mb {
                return Err(ModelError::unavailable(format!(
                    "variant `{id}@{variant}` needs {} MB RAM; this host has {} MB",
                    spec.min_ram_mb, facts.ram_total_mb
                )));
            }
            Ok(Resolved {
                kind: "local".to_string(),
                target: format!("{id}@{variant}"),
                model: Some(id),
                variant: Some(variant),
                served_locally: true,
                note: String::new(),
                error: None,
            })
        }
    }
}

// ---------------------------------------------------------------- enlist

/// Validate an enlist request without writing: the model id and a variant usable on this host.
pub fn check_enlist(
    id: &str,
    variant: Option<&str>,
) -> Result<(String, &'static ModelEntry), ModelError> {
    let Some(entry) = model(id) else {
        return Err(ModelError::unavailable(format!(
            "no adopted model `{id}` in the roster"
        )));
    };
    if entry.state != "adopted" {
        return Err(ModelError::unavailable(format!(
            "`{id}` is `{}`, not adopted: its gates are {} — it cannot be enlisted",
            entry.state,
            entry
                .gates
                .values()
                .map(|gate| format!("{}: {}", gate.gate, gate.result))
                .collect::<Vec<_>>()
                .join("; ")
        )));
    }
    let variant = variant.unwrap_or(&entry.default_variant).to_string();
    let Some(spec) = entry.variants.get(&variant) else {
        return Err(ModelError::unavailable(format!(
            "no variant `{variant}` for `{id}` (variants: {})",
            entry
                .variants
                .keys()
                .cloned()
                .collect::<Vec<_>>()
                .join(", ")
        )));
    };
    let facts = host_facts();
    if spec.min_ram_mb > facts.ram_total_mb {
        return Err(ModelError::unavailable(format!(
            "variant `{id}@{variant}` needs {} MB RAM; this host has {} MB",
            spec.min_ram_mb, facts.ram_total_mb
        )));
    }
    Ok((variant, entry))
}

/// Enlist `id` under `profile`: record the enlistment and bind the profile's unbound functions
/// the model covers. Returns the enlistment record.
pub fn enlist(
    id: &str,
    variant: Option<&str>,
    profile: &str,
) -> Result<(Enlisted, Vec<String>), ModelError> {
    let Some((_, pairs)) = PROFILES.iter().find(|(name, _)| *name == profile) else {
        return Err(ModelError::validation(format!(
            "unknown profile `{profile}` (profiles: minimal, standard, full)"
        )));
    };
    let (variant, entry) = check_enlist(id, variant)?;
    let mut map = enlisted();
    let record = Enlisted {
        variant: variant.clone(),
        profile: profile.to_string(),
        since: now_secs(),
    };
    map.insert(id.to_string(), record.clone());
    write_json(&models_dir().join("enlisted.json"), &map)?;
    // the profile binds the functions this model covers, only where the cell is unset
    let mut cells = bindings();
    let mut bound = Vec::new();
    for (class, function) in pairs.iter() {
        if !entry.classes.iter().any(|c| c == class)
            || !entry.functions.iter().any(|f| f == function)
        {
            continue;
        }
        let cell = format!("{class}.{function}.default");
        if cells.contains_key(&cell) {
            continue;
        }
        cells.insert(cell.clone(), format!("{id}@{variant}"));
        bound.push(cell);
    }
    if !bound.is_empty() {
        write_json(&models_dir().join("bindings.json"), &cells)?;
    }
    audit(
        "enlist",
        json!({"id": id, "variant": variant, "profile": profile, "bound": bound}),
    );
    Ok((record, bound))
}

/// Unlist `id`: drop the enlistment and every binding that targets it.
pub fn unlist(id: &str) -> Result<Vec<String>, ModelError> {
    let mut map = enlisted();
    let removed = map.remove(id);
    write_json(&models_dir().join("enlisted.json"), &map)?;
    let mut cells = bindings();
    let prefix = format!("{id}@");
    let dropped: Vec<String> = cells
        .iter()
        .filter(|(_, target)| target.starts_with(&prefix))
        .map(|(cell, _)| cell.clone())
        .collect();
    for cell in &dropped {
        cells.remove(cell);
    }
    if !dropped.is_empty() {
        write_json(&models_dir().join("bindings.json"), &cells)?;
    }
    audit(
        "unlist",
        json!({"id": id, "was_enlisted": removed.is_some(), "dropped_bindings": dropped}),
    );
    Ok(dropped)
}

// ---------------------------------------------------------------- bindings

/// Normalise and validate a binding cell name: `default`, `local.default`, `network.default`,
/// `<class>.default` or `<class>.<function>.default`.
pub fn check_cell(cell: &str) -> Result<String, ModelError> {
    let cell = cell.trim().trim_start_matches("models.");
    if GLOBAL_BINDING_CELLS.contains(&cell) {
        return Ok(cell.to_string());
    }
    if let Some(body) = cell.strip_suffix(".default") {
        if CLASSES.contains(&body) {
            return Ok(cell.to_string());
        }
        // the function names may themselves carry dots (`embed.code`, `embed.text`)
        if let Some((class, function)) = body.split_once('.')
            && FUNCTIONS.contains(&(class, function))
        {
            return Ok(cell.to_string());
        }
    }
    Err(ModelError::validation(format!(
        "unknown binding cell `{cell}`: one of default, local.default, network.default, <class>.default, <class>.<function>.default (§30.15)"
    )))
}

/// Bind `cell` to `target`, validated against the roster/enlistment/host. A node target resolves
/// to a node path and is reported as not served locally (never an error).
pub fn bind(cell: &str, target: &str) -> Result<(String, Resolved), ModelError> {
    let cell = check_cell(cell)?;
    let enlisted_map = enlisted();
    let facts = host_facts();
    let resolved = resolve_target(target, &enlisted_map, &facts)?;
    let mut cells = bindings();
    cells.insert(cell.clone(), target.trim().to_string());
    write_json(&models_dir().join("bindings.json"), &cells)?;
    audit("bind", json!({"cell": cell, "target": target}));
    Ok((cell, resolved))
}

/// Unbind `cell` (removes the cell; resolution falls through to the next level).
pub fn unbind(cell: &str) -> Result<String, ModelError> {
    let cell = check_cell(cell)?;
    let mut cells = bindings();
    let existed = cells.remove(&cell).is_some();
    write_json(&models_dir().join("bindings.json"), &cells)?;
    audit("unbind", json!({"cell": cell, "existed": existed}));
    Ok(cell)
}

/// The winner for (class, function): the first set cell in resolution order
/// `models.<class>.<function>.default` → `models.<class>.default` → `models.local.default` →
/// `models.default`.
pub fn winner(
    cells: &BTreeMap<String, String>,
    class: &str,
    function: &str,
) -> Option<(String, String)> {
    let order = [
        format!("{class}.{function}.default"),
        format!("{class}.default"),
        "local.default".to_string(),
        "default".to_string(),
    ];
    for cell in order {
        if let Some(target) = cells.get(&cell) {
            return Some((cell, target.clone()));
        }
    }
    None
}

/// `models.effective.<class>.<function>`: the resolution winner, its source cell and its state.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Effective {
    pub class: String,
    pub function: String,
    /// The winning cell, when any is bound.
    pub source_cell: Option<String>,
    pub target: String,
    /// `local` | `node` | `none` | `error`.
    pub kind: String,
    pub model: Option<String>,
    pub variant: Option<String>,
    pub served_locally: bool,
    pub note: String,
    pub error: Option<String>,
    /// The coverage state: `ok` | `degraded` | `off`.
    pub coverage: String,
}

impl Effective {
    pub fn to_json(&self) -> JsonValue {
        json!({
            "class": self.class,
            "function": self.function,
            "source_cell": self.source_cell,
            "target": self.target,
            "kind": self.kind,
            "model": self.model,
            "variant": self.variant,
            "served_locally": self.served_locally,
            "note": self.note,
            "error": self.error,
            "coverage": self.coverage,
        })
    }
}

/// Compute `models.effective.<class>.<function>`.
pub fn effective(class: &str, function: &str) -> Effective {
    let cells = bindings();
    let enlisted_map = enlisted();
    let facts = host_facts();
    let (source_cell, target) = match winner(&cells, class, function) {
        Some((cell, target)) => (Some(cell), target),
        None => (None, "none".to_string()),
    };
    match resolve_target(&target, &enlisted_map, &facts) {
        Ok(resolved) => {
            let coverage = match resolved.kind.as_str() {
                "local" => "ok",
                "node" => "degraded",
                _ => "off",
            };
            Effective {
                class: class.to_string(),
                function: function.to_string(),
                source_cell,
                target: resolved.target,
                kind: resolved.kind,
                model: resolved.model,
                variant: resolved.variant,
                served_locally: resolved.served_locally,
                note: resolved.note,
                error: None,
                coverage: coverage.to_string(),
            }
        }
        Err(error) => Effective {
            class: class.to_string(),
            function: function.to_string(),
            source_cell,
            target: target.clone(),
            kind: "error".to_string(),
            model: None,
            variant: None,
            served_locally: false,
            note: error.message.clone(),
            error: Some(error.code.to_string()),
            coverage: "off".to_string(),
        },
    }
}

/// One coverage row (`models.coverage.<function>`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoverageRow {
    pub class: String,
    pub function: String,
    pub state: String,
    pub target: String,
    pub source_cell: Option<String>,
    pub note: String,
    pub error: Option<String>,
}

/// The coverage of every class function, with what a `none` (or broken) binding degrades.
pub fn coverage() -> Vec<CoverageRow> {
    FUNCTIONS
        .iter()
        .map(|(class, function)| {
            let eff = effective(class, function);
            let note = if eff.coverage == "off" && eff.kind == "none" {
                degrade_note(class, function)
            } else {
                eff.note.clone()
            };
            CoverageRow {
                class: class.to_string(),
                function: function.to_string(),
                state: eff.coverage.clone(),
                target: eff.target.clone(),
                source_cell: eff.source_cell.clone(),
                note,
                error: eff.error.clone(),
            }
        })
        .collect()
}

fn degrade_note(class: &str, function: &str) -> String {
    match (class, function) {
        ("embedding", _) => "the semantic tier is off; recall stays lexical + fuzzy; gates, the REPL and the write path are unaffected".to_string(),
        ("language", "parse") => "intent parsing and slot filling are off; the CLI verbs, gates and the write path are unaffected".to_string(),
        ("language", _) => "natural-language explanations and summaries are off; lexical and grammar paths continue".to_string(),
        ("coding", _) => "code and terminal synthesis are off; scripts and the REPL continue".to_string(),
        ("rerank", _) => "shortlist fusion stays unranked (fused lexical order)".to_string(),
        _ => "unbound: the function is off".to_string(),
    }
}

// ---------------------------------------------------------------- tuner

fn knob_rule(name: &str) -> (&'static str, &'static str) {
    match name {
        "variant" => (
            "§30.16: the largest variant that fits the host tier (85 % of RAM)",
            "the tuner computes the arithmetic and picks; no variant above the budget is chosen",
        ),
        "ctx" => (
            "§30.7 measured: n_ctx 8192 extraction / 4096 runtime",
            "8192 is the measured extraction context; latency is flat between 4096 and 8192",
        ),
        "n_threads" => (
            "§30.7 measured: n_threads 4",
            "4 threads: Metal is GPU-bound (2/6/8 identical); CPU-only 4 = 6 (157.7 tok/s), 8 loses 4.5 %",
        ),
        "n_batch" => (
            "§30.7 measured: n_batch 4096",
            "totals flat 5.35–5.55 s for batch 128–1024; 4096 is the pinned profile",
        ),
        "n_ubatch" => (
            "§30.7 measured: n_ubatch default 512",
            "ubatch 4096 is +5.6 % and +162 MiB",
        ),
        "flash_attn" => (
            "§30.7 measured: flash attention auto (== on)",
            "off is identical on 20/20 docs and +2.4 % slower",
        ),
        "kv_type" => (
            "§30.7 measured: KV f16",
            "q8_0 changes 3/20 docs and invents a name; q4_0 invents 31.0 % vs 13.5 % — f16 only",
        ),
        "mmap" => (
            "§30.7 measured: mmap on",
            "mmap off: load 696 vs 345 ms, RSS +815 MiB",
        ),
        "mlock" => (
            "§30.7 measured: mlock off",
            "mlock: load +23 %, no RSS gain",
        ),
        "n_gpu_layers" => (
            "§30.16 / 2-R27: 99 with a GPU, 0 on a CPU-only host",
            "offload every layer when a GPU is present",
        ),
        "n_cpu_moe" => (
            "§30.16: MoE expert placement",
            "experts on CPU with a GPU cache when the variant's offload record says experts=cpu",
        ),
        "moe_cache_mib" => (
            "§30.16: the GPU expert cache inside the tier budget",
            "1 GiB GPU cache when experts run on CPU and the budget leaves room",
        ),
        "moe_cache_host_mib" => (
            "§30.16: the host expert cache",
            "2 GiB host-side cache for the CPU expert set",
        ),
        "moe_cache_cpu_share" => (
            "§30.16: the CPU expert share of the cache",
            "half the CPU cache holds the active experts",
        ),
        "engram" => (
            "§30.14: engram ssd|ram by the variant's offload record and the host RAM",
            "the engram table is held in RAM only when the remaining RAM covers it",
        ),
        "estimated_rss_mb" => (
            "§30.6 tier budget arithmetic",
            "loads_bytes + KV(ctx) + runtime arena (+ the engram when held in RAM)",
        ),
        "tier_budget_mb" => (
            "§30.6 soft tier target",
            "85 % of host RAM is the largest working set the tuner will plan for",
        ),
        "within_budget" => (
            "§30.6 / D263",
            "the tuner respects the tier and the budget; it never moves a table back into RAM to fit",
        ),
        _ => ("§30.16", "user override"),
    }
}

/// One derived knob with its rule and reason (`codex models why`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WhyRow {
    pub knob: String,
    pub value: JsonValue,
    pub rule: String,
    pub reason: String,
    pub source: String,
}

/// A derived tuning profile (`models.tuning.<id>`, §30.16).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Tuning {
    pub model: String,
    pub variant: String,
    pub class: String,
    pub ctx: u64,
    pub n_threads: u64,
    pub n_batch: u64,
    pub n_ubatch: u64,
    pub n_gpu_layers: u64,
    #[serde(default)]
    pub n_cpu_moe: Option<u64>,
    #[serde(default)]
    pub moe_cache_mib: Option<u64>,
    #[serde(default)]
    pub moe_cache_host_mib: Option<u64>,
    #[serde(default)]
    pub moe_cache_cpu_share: Option<f64>,
    pub engram: String,
    pub mmap: bool,
    pub mlock: bool,
    pub kv_type: String,
    pub flash_attn: String,
    pub estimated_rss_mb: u64,
    pub tier_budget_mb: u64,
    pub within_budget: bool,
    pub source: String,
    pub tuning_version: String,
    #[serde(default)]
    pub overrides: BTreeMap<String, JsonValue>,
    #[serde(default)]
    pub host: JsonValue,
    #[serde(default)]
    pub rules: Vec<WhyRow>,
}

fn variant_fits(spec: &Variant, budget_mb: u64) -> bool {
    spec.min_ram_mb <= budget_mb
}

/// Pick the largest variant of `entry` that fits the host (min_ram_mb ≤ 85 % of RAM).
fn pick_variant(entry: &ModelEntry, host_ram_mb: u64) -> Option<(String, &Variant)> {
    let budget = host_ram_mb.saturating_mul(85) / 100;
    let mut candidates: Vec<(&String, &Variant)> = entry
        .variants
        .iter()
        .filter(|(_, spec)| variant_fits(spec, budget))
        .collect();
    candidates.sort_by_key(|(_, spec)| spec.min_ram_mb);
    candidates
        .last()
        .map(|(name, spec)| ((*name).clone(), *spec))
}

fn parse_config_override(id: &str, knob: &str) -> Option<String> {
    let mut files = Vec::new();
    if let Some(root) = codex_proto::home::config_root(&codex_proto::home::env_lookup) {
        files.push(root.dir.join("config.toml"));
    }
    let section = format!("models.tuning.{id}");
    for file in files {
        let Ok(text) = std::fs::read_to_string(&file) else {
            continue;
        };
        let mut in_section = false;
        for line in text.lines() {
            let line = line.trim();
            if let Some(name) = line.strip_prefix('[') {
                in_section = name.trim_end_matches(']').trim() == section;
                continue;
            }
            if in_section
                && let Some((key, value)) = line.split_once('=')
                && key.trim() == knob
            {
                return Some(value.trim().trim_matches('"').to_string());
            }
        }
    }
    None
}

/// Derive the tuning profile of `id` on this host (D263): the largest fitting variant, the §30.7
/// measured knobs, MoE placement and the engram; `[models.tuning.<id>]` overrides win and mark the
/// source `user`. `variant` overrides the pick when given.
pub fn derive(id: &str, variant: Option<&str>) -> Result<Tuning, ModelError> {
    let Some(entry) = model(id) else {
        return Err(ModelError::unavailable(format!(
            "no adopted model `{id}` in the roster"
        )));
    };
    let facts = host_facts();
    let (variant_name, spec) = match variant {
        Some(name) => {
            let Some(spec) = entry.variants.get(name) else {
                return Err(ModelError::unavailable(format!(
                    "no variant `{name}` for `{id}`"
                )));
            };
            (name.to_string(), spec)
        }
        None => pick_variant(entry, facts.ram_total_mb).ok_or_else(|| {
            ModelError::unavailable(format!(
                "no variant of `{id}` fits this host ({} MB RAM; smallest needs {} MB)",
                facts.ram_total_mb,
                entry
                    .variants
                    .values()
                    .map(|v| v.min_ram_mb)
                    .min()
                    .unwrap_or(0)
            ))
        })?,
    };
    let tier_budget_mb = facts.ram_total_mb.saturating_mul(85) / 100;
    let llm = entry.runtime == "llama.cpp";
    let mut ctx = if llm { 8192 } else { 512 };
    let mut n_threads = facts.cores.clamp(1, 4);
    let mut n_batch = 4096u64;
    let mut n_ubatch = 512u64;
    let mut n_gpu_layers = if facts.gpu { 99 } else { 0 };
    let mut flash_attn = "auto".to_string();
    let mut kv_type = "f16".to_string();
    let mut mmap = true;
    let mut mlock = false;
    let moe = spec.moe_cpu_experts.unwrap_or(0);
    let mut n_cpu_moe = if moe > 0 { Some(moe) } else { None };
    let mut moe_cache_mib = if moe > 0 && facts.gpu {
        Some(1024)
    } else if moe > 0 {
        Some(0)
    } else {
        None
    };
    let mut moe_cache_host_mib = if moe > 0 { Some(2048) } else { None };
    let moe_cache_cpu_share = if moe > 0 { Some(0.5) } else { None };
    let mut engram = spec.offload.engram.clone();
    if engram.is_empty() {
        engram = "ram".to_string();
    }
    // an `engram = ram` variant whose table exceeds the remaining RAM moves to ssd by arithmetic
    let base_rss = spec.loads_bytes / (1024 * 1024) + kv_mb(ctx) + 384;
    if let Some(bytes) = spec.engram_bytes {
        let engram_mb = bytes / (1024 * 1024);
        if engram == "ram" && base_rss + engram_mb > tier_budget_mb {
            engram = "ssd".to_string();
        } else if engram == "ram" {
            engram = "ram".to_string();
        }
    }
    // overrides: `[models.tuning.<id>]` wins
    let mut overrides: BTreeMap<String, JsonValue> = BTreeMap::new();
    for knob in [
        "ctx",
        "n_threads",
        "n_batch",
        "n_ubatch",
        "n_gpu_layers",
        "n_cpu_moe",
        "moe_cache_mib",
        "moe_cache_host_mib",
        "engram",
        "mmap",
        "mlock",
    ] {
        let Some(raw) = parse_config_override(id, knob) else {
            continue;
        };
        let parsed = match raw.as_str() {
            "true" => JsonValue::Bool(true),
            "false" => JsonValue::Bool(false),
            _ => raw
                .parse::<u64>()
                .map(JsonValue::from)
                .unwrap_or_else(|_| JsonValue::String(raw.clone())),
        };
        match knob {
            "ctx" => {
                if let Some(v) = parsed.as_u64() {
                    ctx = v;
                    overrides.insert(knob.to_string(), parsed);
                }
            }
            "n_threads" => {
                if let Some(v) = parsed.as_u64() {
                    n_threads = v;
                    overrides.insert(knob.to_string(), parsed);
                }
            }
            "n_batch" => {
                if let Some(v) = parsed.as_u64() {
                    n_batch = v;
                    overrides.insert(knob.to_string(), parsed);
                }
            }
            "n_ubatch" => {
                if let Some(v) = parsed.as_u64() {
                    n_ubatch = v;
                    overrides.insert(knob.to_string(), parsed);
                }
            }
            "n_gpu_layers" => {
                if let Some(v) = parsed.as_u64() {
                    n_gpu_layers = v;
                    overrides.insert(knob.to_string(), parsed);
                }
            }
            "n_cpu_moe" => {
                if let Some(v) = parsed.as_u64() {
                    n_cpu_moe = Some(v);
                    overrides.insert(knob.to_string(), parsed);
                }
            }
            "moe_cache_mib" => {
                if let Some(v) = parsed.as_u64() {
                    moe_cache_mib = Some(v);
                    overrides.insert(knob.to_string(), parsed);
                }
            }
            "moe_cache_host_mib" => {
                if let Some(v) = parsed.as_u64() {
                    moe_cache_host_mib = Some(v);
                    overrides.insert(knob.to_string(), parsed);
                }
            }
            "engram" => {
                if let Some(v) = parsed.as_str() {
                    engram = v.to_string();
                    overrides.insert(knob.to_string(), parsed);
                }
            }
            "mmap" => {
                if let Some(v) = parsed.as_bool() {
                    mmap = v;
                    overrides.insert(knob.to_string(), parsed);
                }
            }
            "mlock" => {
                if let Some(v) = parsed.as_bool() {
                    mlock = v;
                    overrides.insert(knob.to_string(), parsed);
                }
            }
            _ => {}
        }
    }
    if entry.runtime != "llama.cpp" {
        n_gpu_layers = 0;
        kv_type = "n/a".to_string();
        flash_attn = "n/a".to_string();
        n_batch = 0;
        n_ubatch = 0;
        n_threads = n_threads.min(2);
    }
    let engram_mb = if engram == "ram" {
        spec.engram_bytes.unwrap_or(0) / (1024 * 1024)
    } else {
        0
    };
    let estimated_rss_mb = spec.loads_bytes / (1024 * 1024) + kv_mb(ctx) + 384 + engram_mb;
    let within_budget = estimated_rss_mb <= tier_budget_mb;
    let source = if overrides.is_empty() {
        "derived"
    } else {
        "user"
    };
    let mut tuning = Tuning {
        model: id.to_string(),
        variant: variant_name.clone(),
        class: entry.classes.join(","),
        ctx,
        n_threads,
        n_batch,
        n_ubatch,
        n_gpu_layers,
        n_cpu_moe,
        moe_cache_mib,
        moe_cache_host_mib,
        moe_cache_cpu_share,
        engram: engram.clone(),
        mmap,
        mlock,
        kv_type,
        flash_attn,
        estimated_rss_mb,
        tier_budget_mb,
        within_budget,
        source: source.to_string(),
        tuning_version: String::new(),
        overrides: overrides.clone(),
        host: json!(facts),
        rules: Vec::new(),
    };
    let body = json!({
        "model": tuning.model, "variant": tuning.variant, "ctx": tuning.ctx,
        "n_threads": tuning.n_threads, "n_batch": tuning.n_batch, "n_ubatch": tuning.n_ubatch,
        "n_gpu_layers": tuning.n_gpu_layers, "n_cpu_moe": tuning.n_cpu_moe,
        "moe_cache_mib": tuning.moe_cache_mib, "moe_cache_host_mib": tuning.moe_cache_host_mib,
        "moe_cache_cpu_share": tuning.moe_cache_cpu_share, "engram": tuning.engram,
        "mmap": tuning.mmap, "mlock": tuning.mlock, "kv_type": tuning.kv_type,
        "flash_attn": tuning.flash_attn, "estimated_rss_mb": tuning.estimated_rss_mb,
        "tier_budget_mb": tuning.tier_budget_mb, "roster": roster().roster_version,
        "ram_class": facts.ram_total_mb,
    });
    tuning.tuning_version = blake3::hash(body.to_string().as_bytes())
        .to_hex()
        .to_string()[..12]
        .to_string();
    tuning.rules = why_rows(&tuning, spec);
    Ok(tuning)
}

fn kv_mb(ctx: u64) -> u64 {
    // §30.7 measured: 4096 context costs 47 MiB of KV
    ctx.saturating_mul(47) / 4096
}

fn why_rows(tuning: &Tuning, spec: &Variant) -> Vec<WhyRow> {
    let mut rows = Vec::new();
    let mut push = |knob: &str, value: JsonValue, source: &str| {
        let (rule, reason) = knob_rule(knob);
        let reason = if source == "user" {
            format!("{reason}; [models.tuning.<id>] override wins and is recorded (§30.16)")
        } else {
            reason.to_string()
        };
        rows.push(WhyRow {
            knob: knob.to_string(),
            value,
            rule: rule.to_string(),
            reason,
            source: source.to_string(),
        });
    };
    let user = |knob: &str| {
        if tuning.overrides.contains_key(knob) {
            "user"
        } else {
            "derived"
        }
    };
    push("variant", json!(tuning.variant), "derived");
    push("ctx", json!(tuning.ctx), user("ctx"));
    push("n_threads", json!(tuning.n_threads), user("n_threads"));
    push("n_batch", json!(tuning.n_batch), user("n_batch"));
    push("n_ubatch", json!(tuning.n_ubatch), user("n_ubatch"));
    push(
        "n_gpu_layers",
        json!(tuning.n_gpu_layers),
        user("n_gpu_layers"),
    );
    if let Some(value) = tuning.n_cpu_moe {
        push("n_cpu_moe", json!(value), user("n_cpu_moe"));
    }
    if let Some(value) = tuning.moe_cache_mib {
        push("moe_cache_mib", json!(value), user("moe_cache_mib"));
    }
    if let Some(value) = tuning.moe_cache_host_mib {
        push(
            "moe_cache_host_mib",
            json!(value),
            user("moe_cache_host_mib"),
        );
    }
    if let Some(value) = tuning.moe_cache_cpu_share {
        push("moe_cache_cpu_share", json!(value), "derived");
    }
    push("engram", json!(tuning.engram), user("engram"));
    push("mmap", json!(tuning.mmap), user("mmap"));
    push("mlock", json!(tuning.mlock), user("mlock"));
    push("kv_type", json!(tuning.kv_type), "derived");
    push("flash_attn", json!(tuning.flash_attn), "derived");
    push(
        "estimated_rss_mb",
        json!(tuning.estimated_rss_mb),
        "derived",
    );
    push("tier_budget_mb", json!(tuning.tier_budget_mb), "derived");
    push("within_budget", json!(tuning.within_budget), "derived");
    let _ = spec;
    rows
}

/// `codex models why <id>`: the derived profile with every knob's rule and reason.
pub fn why(id: &str) -> Result<Tuning, ModelError> {
    derive(id, None)
}

/// Persist the derived profile (the `codex models tune` write): `state/models/tuning.json` with
/// the version and an audit line when the profile changed. Returns (profile, changed, previous_version).
pub fn tune(id: &str) -> Result<(Tuning, bool, Option<String>), ModelError> {
    let tuning = derive(id, None)?;
    let path = models_dir().join("tuning.json");
    let mut store: JsonValue = read_json(&path);
    if !store.is_object() {
        store = json!({"profiles": {}});
    }
    let previous = store["profiles"][id]["tuning_version"]
        .as_str()
        .map(str::to_string);
    let changed = previous.as_deref() != Some(tuning.tuning_version.as_str());
    store["profiles"][id] = serde_json::to_value(&tuning)
        .map_err(|error| ModelError::validation(format!("cannot serialize tuning: {error}")))?;
    store["updated_at"] = json!(now_secs());
    write_json(&path, &store)?;
    if changed {
        audit(
            "tune",
            json!({
                "id": id,
                "variant": tuning.variant,
                "tuning_version": tuning.tuning_version,
                "previous": previous,
                "source": tuning.source,
                "estimated_rss_mb": tuning.estimated_rss_mb,
                "within_budget": tuning.within_budget,
            }),
        );
    }
    Ok((tuning, changed, previous))
}

/// The tuned profile stored for `id`, if any.
pub fn stored_tuning(id: &str) -> Option<JsonValue> {
    let store: JsonValue = read_json(&models_dir().join("tuning.json"));
    let value = store["profiles"][id].clone();
    if value.is_null() { None } else { Some(value) }
}

// ---------------------------------------------------------------- list view

/// One row of `codex models list`: the roster entry plus `enlisted`, `bound`, `fit`.
pub fn list_rows() -> Vec<JsonValue> {
    let enlisted_map = enlisted();
    let cells = bindings();
    roster()
        .models
        .iter()
        .map(|entry| {
            let bound: Vec<String> = cells
                .iter()
                .filter(|(_, target)| target.starts_with(&format!("{}@", entry.id)))
                .map(|(cell, _)| cell.clone())
                .collect();
            let enlistment = enlisted_map.get(&entry.id);
            let gates: Vec<JsonValue> = entry
                .gates
                .iter()
                .map(|(class, gate)| {
                    json!({"class": class, "gate": gate.gate, "result": gate.result, "dossier": gate.dossier})
                })
                .collect();
            json!({
                "id": entry.id,
                "state": entry.state,
                "family": entry.family,
                "params_total": entry.params_total,
                "params_active": entry.params_active,
                "context": entry.context,
                "licence": entry.licence,
                "classes": entry.classes,
                "functions": entry.functions,
                "roles": entry.roles,
                "runtime": entry.runtime,
                "default_variant": entry.default_variant,
                "variants": entry.variants.keys().cloned().collect::<Vec<_>>(),
                "gates": gates,
                "fit": entry.fit,
                "evidence": entry.evidence,
                "record": entry.record,
                "enlisted": enlistment.is_some(),
                "variant": enlistment.map(|e| e.variant.clone()),
                "profile": enlistment.map(|e| e.profile.clone()),
                "bound": bound,
            })
        })
        .collect()
}
