//! The toolchain model (§11.1, §11.3, §11.6): named layers, extension families (TOML data), the
//! capability providers aggregated across layers, the lock, the artifact registry, the gc plan and
//! the per-uid state store (the id is an event, never recomputed).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::{Value as JsonValue, json};

use crate::id::{Pkg, ToolchainId};

/// Now, in unix seconds.
pub fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Whether `tool` is an executable on an explicit `PATH`.
pub fn on_path(tool: &str, path_var: &str) -> bool {
    crate::ground::probe_on_path(tool, path_var).is_some()
}

/// The curated baseline (§11.1): the program's own floor.
pub const BASELINE_TOOLS: &[&str] = &[
    "rg",
    "fd",
    "fzf",
    "jq",
    "yq",
    "sd",
    "bat",
    "eza",
    "delta",
    "dust",
    "btm",
    "procs",
    "hyperfine",
    "zoxide",
    "tldr",
    "trash",
    "just",
];

/// The system userland tools the system layer names (BSD / GNU / BusyBox).
pub const SYSTEM_TOOLS: &[&str] = &[
    "mv", "cp", "rm", "mkdir", "sed", "grep", "find", "sort", "date", "stat", "ps", "awk", "cut",
    "tr", "tee", "xargs", "diff", "du", "df", "chmod", "ln", "tar", "curl", "ssh",
];

/// The capability a tool provides (the curated table; `capability.<verb>.<object>`).
pub fn capability_of(tool: &str) -> Option<&'static str> {
    let capability = match tool {
        "mv" | "rsync" => "move.files",
        "cp" => "copy.files",
        "rm" | "trash" => "delete.files",
        "mkdir" => "mkdir",
        "sed" | "sd" => "replace.text",
        "grep" | "rg" => "grep.text",
        "find" | "fd" => "find.files",
        "jq" => "format.json",
        "yq" => "format.yaml",
        "mlr" | "csvkit" | "duckdb" | "xsv" => "query.csv",
        "fzf" => "filter.select",
        "bat" => "view.file",
        "eza" => "list.files",
        "delta" | "diff" => "diff.text",
        "dust" | "du" => "size.disk",
        "btm" | "ps" | "procs" => "list.processes",
        "hyperfine" => "benchmark.command",
        "zoxide" => "navigate.dirs",
        "tldr" => "explain.tool",
        "just" => "run.task",
        "sort" => "sort.lines",
        "date" => "date.format",
        "stat" => "stat.file",
        "awk" | "cut" | "tr" => "filter.text",
        "xargs" | "tee" => "apply.args",
        "df" => "size.fs",
        "chmod" => "perm.set",
        "ln" => "link.create",
        "tar" | "7z" | "zstd" | "xz" => "archive.compress",
        "curl" | "xh" => "net.fetch",
        "ssh" => "net.ssh",
        "git" => "vcs",
        "exiftool" => "media.metadata",
        "ffmpeg" => "media.transcode",
        "gpg" | "age" | "sops" => "crypto.encrypt",
        "pandoc" => "doc.convert",
        "pdftotext" => "doc.text",
        "ollama" | "llm" => "ai.chat",
        "nmap" | "mtr" => "net.probe",
        "python3" => "script.python",
        _ => return None,
    };
    Some(capability)
}

/// The kind of an enablement layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LayerKind {
    /// The OS's own userland.
    System,
    /// The native package manager and the on-demand runners.
    Package,
    /// The curated floor.
    Baseline,
    /// A named extension family.
    Extension,
}

impl LayerKind {
    /// The kind name.
    pub fn name(self) -> &'static str {
        match self {
            LayerKind::System => "system",
            LayerKind::Package => "package",
            LayerKind::Baseline => "baseline",
            LayerKind::Extension => "extension",
        }
    }
}

/// One enablement layer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Layer {
    /// The layer name (`system`, `package`, `baseline`, `ext[data]`).
    pub name: String,
    /// The layer kind.
    pub kind: LayerKind,
    /// The tools the layer names.
    pub tools: Vec<String>,
    /// The on-demand runners (package layer only).
    #[serde(default)]
    pub runners: Vec<String>,
}

/// An extension family (TOML data): the tools it requires and the capabilities it provides.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Family {
    /// The family name (`data`, `media`, …).
    pub name: String,
    /// The kind label.
    pub kind: String,
    /// The tools the family requires.
    pub requires: Vec<String>,
    /// The capabilities the family provides (`capability.<verb>.<object>`).
    pub provides: Vec<String>,
    /// The family's licence (`mixed` when its tools differ; `unknown` when not recorded).
    #[serde(default)]
    pub licence: String,
    /// Per-tool licences; a tool with no entry is `unknown`, stated explicitly.
    #[serde(default)]
    pub licences: BTreeMap<String, String>,
}

impl Family {
    /// The licence of one of the family's tools (`unknown` when not recorded — explicit, never
    /// blank).
    pub fn licence_of(&self, tool: &str) -> &str {
        match self.licences.get(tool) {
            Some(licence) if !licence.is_empty() => licence.as_str(),
            _ => "unknown",
        }
    }

    /// The family licence (`unknown` when not recorded).
    pub fn family_licence(&self) -> &str {
        if self.licence.is_empty() {
            "unknown"
        } else {
            self.licence.as_str()
        }
    }
}

/// The loaded extension families.
#[derive(Debug, Clone, Default)]
pub struct Families {
    families: BTreeMap<String, Family>,
}

impl Families {
    /// The built-in families shipped with the crate (TOML data).
    pub fn builtin() -> Self {
        let mut families = Families::default();
        for text in [
            include_str!("../families/data.toml"),
            include_str!("../families/media.toml"),
            include_str!("../families/archive.toml"),
            include_str!("../families/sec.toml"),
            include_str!("../families/net.toml"),
            include_str!("../families/dev.toml"),
            include_str!("../families/docs.toml"),
            include_str!("../families/ai.toml"),
        ] {
            if let Ok(family) = parse_family(text) {
                families.families.insert(family.name.clone(), family);
            }
        }
        families
    }

    /// Add or replace families from a directory of `*.toml` files.
    pub fn load_dir(&mut self, dir: &Path) -> Result<usize, String> {
        let entries = match std::fs::read_dir(dir) {
            Ok(entries) => entries,
            Err(_) => return Ok(0),
        };
        let mut count = 0;
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("toml") {
                continue;
            }
            let text = std::fs::read_to_string(&path)
                .map_err(|error| format!("{}: {error}", path.display()))?;
            let family =
                parse_family(&text).map_err(|error| format!("{}: {error}", path.display()))?;
            self.families.insert(family.name.clone(), family);
            count += 1;
        }
        Ok(count)
    }

    /// One family by name.
    pub fn get(&self, name: &str) -> Option<&Family> {
        self.families.get(name)
    }

    /// The family names, sorted.
    pub fn names(&self) -> Vec<String> {
        self.families.keys().cloned().collect()
    }

    /// Every family.
    pub fn all(&self) -> Vec<&Family> {
        self.families.values().collect()
    }
}

#[derive(Debug, Deserialize)]
struct FamilyFile {
    family: Family,
    /// The optional `[licences]` table (`tool = "licence"`).
    #[serde(default)]
    licences: Option<BTreeMap<String, String>>,
}

fn parse_family(text: &str) -> Result<Family, String> {
    let file: FamilyFile = toml::from_str(text).map_err(|error| error.to_string())?;
    let mut family = file.family;
    // the optional `[licences]` table rides beside `[family]`; its keys merge into the family's
    // per-tool map (the file's `[family]` licences win on a clash)
    if let Some(extra) = file.licences {
        for (tool, licence) in extra {
            family.licences.entry(tool).or_insert(licence);
        }
    }
    Ok(family)
}

/// One capability provider: the tool that does it, the layer it comes from, whether it is here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Provider {
    /// `capability.<verb>.<object>` without the `capability.` prefix kept as the plain name.
    pub capability: String,
    /// The tool.
    pub tool: String,
    /// The layer name (`system`, `package`, `baseline`, `ext[data]`).
    pub layer: String,
    /// The layer kind.
    pub layer_kind: LayerKind,
    /// The toolchain id this provider was resolved under.
    pub toolchain: String,
    /// Whether the tool is on this host's PATH.
    pub available: bool,
    /// The confidence of the mapping (`documented` from the curated table).
    pub confidence: String,
    /// T185 `@resolved`: the provider's tool resolved on this host's PATH, or null.
    #[serde(default)]
    pub resolved: Option<String>,
    /// Why `resolved` is null (never set when `resolved` is a path).
    #[serde(default)]
    pub reason: Option<String>,
}

/// The toolchain: the ordered layers, resolved against one PATH snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Toolchain {
    /// The parsed id.
    pub id: ToolchainId,
    /// The canonical id text.
    pub id_text: String,
    /// The layers in order: system, package, baseline, extensions.
    pub layers: Vec<Layer>,
    /// The PATH snapshot the availability was probed against.
    pub path: String,
}

impl Toolchain {
    /// Build a toolchain from an id, the families, and a PATH snapshot.
    pub fn of(id: &ToolchainId, families: &Families, path: &str) -> Self {
        let mut layers = Vec::new();
        layers.push(Layer {
            name: "system".to_string(),
            kind: LayerKind::System,
            tools: SYSTEM_TOOLS.iter().map(|t| (*t).to_string()).collect(),
            runners: Vec::new(),
        });
        layers.push(Layer {
            name: "package".to_string(),
            kind: LayerKind::Package,
            tools: id.pkgs.iter().map(|pkg| pkg.name().to_string()).collect(),
            runners: vec![
                "nix run".to_string(),
                "uvx".to_string(),
                "npx".to_string(),
                "pkgx".to_string(),
            ],
        });
        layers.push(Layer {
            name: "baseline".to_string(),
            kind: LayerKind::Baseline,
            tools: BASELINE_TOOLS.iter().map(|t| (*t).to_string()).collect(),
            runners: Vec::new(),
        });
        for name in &id.ext {
            if let Some(family) = families.get(name) {
                layers.push(Layer {
                    name: format!("ext[{name}]"),
                    kind: LayerKind::Extension,
                    tools: family.requires.clone(),
                    runners: Vec::new(),
                });
            } else {
                layers.push(Layer {
                    name: format!("ext[{name}]"),
                    kind: LayerKind::Extension,
                    tools: Vec::new(),
                    runners: Vec::new(),
                });
            }
        }
        Toolchain {
            id: id.clone(),
            id_text: id.canonical(),
            layers,
            path: path.to_string(),
        }
    }

    /// Whether a tool is on this host's PATH.
    pub fn available(&self, tool: &str) -> bool {
        on_path(tool, &self.path)
    }

    /// T185 `@resolved`: the provider's tool resolved on this host's PATH — the path, or null
    /// with the reason (`not on PATH`, or the tool is a package-manager alias, not a binary).
    pub fn resolution(&self, tool: &str) -> (Option<String>, Option<String>) {
        if let Some(path) = crate::probe_on_path(tool, &self.path) {
            return (Some(path.display().to_string()), None);
        }
        let reason = if tool.contains(':') || tool.contains(' ') || tool.contains('=') {
            format!("`{tool}` is a package-manager spelling, not a binary on PATH")
        } else {
            format!("`{tool}` is not on PATH")
        };
        (None, Some(reason))
    }

    /// Every provider across the layers, in layer order.
    pub fn providers(&self) -> Vec<Provider> {
        let mut providers = Vec::new();
        for layer in &self.layers {
            for tool in &layer.tools {
                if layer.kind == LayerKind::Package {
                    // Package managers provide install/simulate, not a file capability.
                    if let Some(pkg) = Pkg::parse(tool)
                        && pkg != Pkg::Sys
                    {
                        let (resolved, reason) = self.resolution(tool);
                        for capability in ["pkg.install", "pkg.simulate"] {
                            providers.push(Provider {
                                capability: capability.to_string(),
                                tool: tool.clone(),
                                layer: layer.name.clone(),
                                layer_kind: layer.kind,
                                toolchain: self.id_text.clone(),
                                available: self.available(tool),
                                confidence: "documented".to_string(),
                                resolved: resolved.clone(),
                                reason: reason.clone(),
                            });
                        }
                    }
                    continue;
                }
                if let Some(capability) = capability_of(tool) {
                    let (resolved, reason) = self.resolution(tool);
                    providers.push(Provider {
                        capability: capability.to_string(),
                        tool: tool.clone(),
                        layer: layer.name.clone(),
                        layer_kind: layer.kind,
                        toolchain: self.id_text.clone(),
                        available: self.available(tool),
                        confidence: "documented".to_string(),
                        resolved,
                        reason,
                    });
                }
            }
        }
        providers
    }

    /// The capability providers grouped by capability name, sorted.
    pub fn capabilities(&self) -> BTreeMap<String, Vec<Provider>> {
        let mut map: BTreeMap<String, Vec<Provider>> = BTreeMap::new();
        for provider in self.providers() {
            map.entry(provider.capability.clone())
                .or_default()
                .push(provider);
        }
        map
    }

    /// The capabilities that have at least one available provider.
    pub fn available_capabilities(&self) -> Vec<String> {
        self.capabilities()
            .into_iter()
            .filter(|(_, providers)| providers.iter().any(|p| p.available))
            .map(|(name, _)| name)
            .collect()
    }

    /// Every tool named by the layers with its availability.
    pub fn tools(&self) -> Vec<JsonValue> {
        let mut seen = std::collections::BTreeSet::new();
        let mut tools = Vec::new();
        for layer in &self.layers {
            for tool in &layer.tools {
                if seen.insert(tool.clone()) {
                    tools.push(json!({
                        "tool": tool,
                        "layer": layer.name,
                        "available": self.available(tool),
                        "capability": capability_of(tool),
                    }));
                }
            }
        }
        tools
    }

    /// The `toolchain.<id>` cell value: the §11.1 facets `@layers`, `@pkg`, `@tools`,
    /// `@capabilities`, `@ext`, `@lock`.
    pub fn facets_json(&self, lock: Option<&Lock>) -> JsonValue {
        json!({
            "id": self.id_text,
            "layers": self.layers.iter().map(|layer| json!({
                "name": layer.name,
                "kind": layer.kind.name(),
                "tools": layer.tools,
                "runners": layer.runners,
            })).collect::<Vec<_>>(),
            "pkg": self.id.pkgs.iter().map(|pkg| json!({
                "name": pkg.name(),
                "available": self.available(pkg.name()),
                "simulate": pkg.simulate(),
                "rootless": pkg.rootless(),
            })).collect::<Vec<_>>(),
            "tools": self.tools(),
            "capabilities": self.capabilities().into_iter().map(|(capability, providers)| {
                json!({
                    "capability": capability,
                    "providers": providers.iter().map(|p| json!({
                        "tool": p.tool,
                        "layer": p.layer,
                        "available": p.available,
                        "confidence": p.confidence,
                        // T185: the resolution recorded on the provider (path or null + reason)
                        "resolved": p.resolved,
                        "reason": p.reason,
                    })).collect::<Vec<_>>(),
                    "available": providers.iter().any(|p| p.available),
                })
            }).collect::<Vec<_>>(),
            "ext": self.id.ext,
            "lock": lock,
        })
    }
}

/// One resolved version in the lock.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LockEntry {
    /// The tool or package name.
    pub name: String,
    /// The resolved version when known.
    #[serde(default)]
    pub version: Option<String>,
    /// The provider (manager / layer).
    pub provider: String,
    /// The store path when one exists.
    #[serde(default)]
    pub store_path: Option<String>,
    /// The layer.
    pub layer: String,
}

/// The lock: the resolved versions for one toolchain id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lock {
    /// The canonical toolchain id.
    pub toolchain: String,
    /// The entries.
    pub entries: Vec<LockEntry>,
    /// When the lock was written (unix seconds).
    pub created: u64,
}

/// An artifact record: what this program brought onto the machine (§11.6).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Artifact {
    /// The tool.
    pub tool: String,
    /// The toolchain id it was installed under.
    pub toolchain: String,
    /// The layer (`ext[data]`, `baseline`, …).
    pub layer: String,
    /// Where it came from (`nix`, `brew`, `apt`, `runner`, `system`).
    pub source: String,
    /// The version when known.
    #[serde(default)]
    pub version: Option<String>,
    /// The installed path.
    pub path: String,
    /// The size in bytes.
    pub size: u64,
    /// When it was installed (unix seconds).
    pub date: u64,
    /// The licence.
    pub licence: String,
    /// Who asked (`intent`, `agent`, `user`).
    pub by: String,
    /// The extension family that pulled it in, when one did.
    #[serde(default)]
    pub ext: Option<String>,
}

/// The artifact store (`<state>/toolchain/artifacts.json`).
#[derive(Debug, Clone)]
pub struct ArtifactStore {
    path: PathBuf,
}

impl ArtifactStore {
    /// A store at `path`.
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    /// The store's file.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Every artifact.
    pub fn list(&self) -> Vec<Artifact> {
        std::fs::read_to_string(&self.path)
            .ok()
            .and_then(|text| serde_json::from_str::<Vec<Artifact>>(&text).ok())
            .unwrap_or_default()
    }

    /// Replace the stored list.
    pub fn save(&self, artifacts: &[Artifact]) -> Result<(), String> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|error| format!("cannot create {}: {error}", parent.display()))?;
        }
        let text = serde_json::to_string_pretty(artifacts).map_err(|error| error.to_string())?;
        std::fs::write(&self.path, text)
            .map_err(|error| format!("cannot write {}: {error}", self.path.display()))
    }

    /// Record one artifact (replacing an entry for the same tool).
    pub fn add(&self, artifact: Artifact) -> Result<(), String> {
        let mut artifacts = self.list();
        artifacts.retain(|a| a.tool != artifact.tool);
        artifacts.push(artifact);
        self.save(&artifacts)
    }

    /// Forget one artifact (after gc removed it).
    pub fn remove(&self, tool: &str) -> Result<(), String> {
        let mut artifacts = self.list();
        artifacts.retain(|a| a.tool != tool);
        self.save(&artifacts)
    }
}

/// The gc plan: what would go and what stays, with the reason.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GcPlan {
    /// Artifacts this program installed that would be removed.
    pub remove: Vec<Artifact>,
    /// Artifacts that stay, with the reason.
    pub keep: Vec<(Artifact, String)>,
}

impl GcPlan {
    /// Pair for JSON.
    pub fn keep_json(&self) -> Vec<JsonValue> {
        self.keep
            .iter()
            .map(|(artifact, reason)| json!({"artifact": artifact, "reason": reason}))
            .collect()
    }
}

/// Plan the gc: an artifact goes when the extension that pulled it in is no longer enabled, or a
/// removal was requested by name. Anything else this program installed stays (manual installs).
pub fn gc_plan(artifacts: &[Artifact], enabled_ext: &[String], requested: &[String]) -> GcPlan {
    let mut remove = Vec::new();
    let mut keep = Vec::new();
    for artifact in artifacts {
        if requested.iter().any(|tool| tool == &artifact.tool) {
            remove.push(artifact.clone());
            continue;
        }
        match &artifact.ext {
            Some(ext) if !enabled_ext.contains(ext) => remove.push(artifact.clone()),
            Some(ext) => keep.push((
                artifact.clone(),
                format!("referenced by enabled ext[{ext}]"),
            )),
            None => keep.push((
                artifact.clone(),
                "installed by request (not owned by an extension)".to_string(),
            )),
        }
    }
    GcPlan { remove, keep }
}

/// Whether a path is a system- or package-owned location that gc must never delete.
pub fn protected_path(path: &str) -> bool {
    const ROOTS: [&str; 9] = [
        "/usr",
        "/bin",
        "/sbin",
        "/etc",
        "/System",
        "/Library",
        "/Applications",
        "/opt/homebrew",
        "/nix/store",
    ];
    ROOTS
        .iter()
        .any(|root| path == *root || path.starts_with(&format!("{root}/")))
}

/// One gc outcome.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GcOutcome {
    /// The tool.
    pub tool: String,
    /// The path.
    pub path: String,
    /// Whether the file was removed.
    pub removed: bool,
    /// What happened.
    pub detail: String,
}

/// Apply a gc plan: delete the artifact paths this program installed, refusing protected roots.
pub fn gc_apply(plan: &GcPlan, store: &ArtifactStore) -> Vec<GcOutcome> {
    let mut outcomes = Vec::new();
    for artifact in &plan.remove {
        if protected_path(&artifact.path) {
            outcomes.push(GcOutcome {
                tool: artifact.tool.clone(),
                path: artifact.path.clone(),
                removed: false,
                detail: "refused: system- or package-owned path".to_string(),
            });
            continue;
        }
        let path = Path::new(&artifact.path);
        match std::fs::remove_file(path) {
            Ok(()) => {
                let _ = store.remove(&artifact.tool);
                outcomes.push(GcOutcome {
                    tool: artifact.tool.clone(),
                    path: artifact.path.clone(),
                    removed: true,
                    detail: "removed".to_string(),
                });
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                let _ = store.remove(&artifact.tool);
                outcomes.push(GcOutcome {
                    tool: artifact.tool.clone(),
                    path: artifact.path.clone(),
                    removed: false,
                    detail: "already absent".to_string(),
                });
            }
            Err(error) => outcomes.push(GcOutcome {
                tool: artifact.tool.clone(),
                path: artifact.path.clone(),
                removed: false,
                detail: format!("cannot remove: {error}"),
            }),
        }
    }
    outcomes
}

/// One recorded toolchain event (the id is stored as an event, never recomputed).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Event {
    /// When (unix seconds).
    pub at: u64,
    /// The id text.
    pub id: String,
    /// The event kind (`use`, `ext-enable`, `ext-disable`).
    pub kind: String,
}

/// The per-uid toolchain state (`$CODEX_STATE_DIR/toolchain`).
#[derive(Debug, Clone)]
pub struct ToolchainStore {
    root: PathBuf,
}

impl ToolchainStore {
    /// A store at `root`.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// The store from the environment: `CODEX_STATE_DIR/toolchain`, else
    /// `$XDG_STATE_HOME/codex/toolchain`, else `~/.local/state/codex/toolchain`.
    pub fn from_env() -> Self {
        let root = if let Ok(dir) = std::env::var("CODEX_STATE_DIR")
            && !dir.is_empty()
        {
            PathBuf::from(dir).join("toolchain")
        } else if let Ok(dir) = std::env::var("XDG_STATE_HOME")
            && !dir.is_empty()
        {
            PathBuf::from(dir).join("codex").join("toolchain")
        } else {
            let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
            PathBuf::from(home).join(".local/state/codex/toolchain")
        };
        Self { root }
    }

    /// The root directory.
    pub fn root(&self) -> &Path {
        &self.root
    }

    fn events_path(&self) -> PathBuf {
        self.root.join("events.json")
    }

    /// Every event in order.
    pub fn events(&self) -> Vec<Event> {
        std::fs::read_to_string(self.events_path())
            .ok()
            .and_then(|text| serde_json::from_str::<Vec<Event>>(&text).ok())
            .unwrap_or_default()
    }

    /// The current id (the last event's id).
    pub fn current(&self) -> Option<String> {
        self.events().last().map(|event| event.id.clone())
    }

    /// Record an event and make the id current.
    pub fn record(&self, id: &str, kind: &str) -> Result<(), String> {
        std::fs::create_dir_all(&self.root)
            .map_err(|error| format!("cannot create {}: {error}", self.root.display()))?;
        let mut events = self.events();
        events.push(Event {
            at: now_unix(),
            id: id.to_string(),
            kind: kind.to_string(),
        });
        let text = serde_json::to_string_pretty(&events).map_err(|error| error.to_string())?;
        std::fs::write(self.events_path(), text)
            .map_err(|error| format!("cannot write events: {error}"))
    }

    /// The artifact store.
    pub fn artifacts(&self) -> ArtifactStore {
        ArtifactStore::new(self.root.join("artifacts.json"))
    }

    /// The card cache directory.
    pub fn cards_dir(&self) -> PathBuf {
        self.root.join("cards")
    }

    /// The user families directory.
    pub fn families_dir(&self) -> PathBuf {
        self.root.join("families")
    }

    /// The lock file.
    pub fn lock_path(&self) -> PathBuf {
        self.root.join("lock.json")
    }

    /// Save a lock.
    pub fn save_lock(&self, lock: &Lock) -> Result<(), String> {
        std::fs::create_dir_all(&self.root)
            .map_err(|error| format!("cannot create {}: {error}", self.root.display()))?;
        let text = serde_json::to_string_pretty(lock).map_err(|error| error.to_string())?;
        std::fs::write(self.lock_path(), text)
            .map_err(|error| format!("cannot write lock: {error}"))
    }

    /// Load the lock, when one was written for `toolchain`.
    pub fn load_lock(&self, toolchain: &str) -> Option<Lock> {
        std::fs::read_to_string(self.lock_path())
            .ok()
            .and_then(|text| serde_json::from_str::<Lock>(&text).ok())
            .filter(|lock| lock.toolchain == toolchain)
    }
}
