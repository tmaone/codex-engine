//! T209 (ORD-205) — the job digest, the action cache and placement (2-R102 §3.4).
//!
//! **The digest** `D = H(canonical work)`: the code bundle id, the input blobs, the args, the
//! toolchain pins and the `deterministic` flag — no node identity, no capability. Two nodes
//! holding the same work compute the same `D` (`d1:` + BLAKE3 of the canonical JSON).
//!
//! **The action cache** maps `(D, capability_class)` to `{ result, provenance }` where the
//! provenance records the node, the capability class, the toolchain pins and the time. A
//! re-dispatch of `D` returns the cached result when the caller's [`Reuse`] policy allows:
//! `exact` (same class), `class` (the cached run's needs cover the requested ones — the
//! default) or `any` (any entry for `D`).
//!
//! **Placement** takes the request's needs (`model:<id>`, `cap:<x>`, `arch:<x>`), the roster's
//! nodes with their capabilities ([`NodeCaps`]) and picks a node that satisfies every need —
//! the local node first, then the peers by alias. A GPU need (`gpu:<x>`, `cap:host.gpu`) is
//! recorded but never scheduled (owner: GPU out for v1) and a need no node satisfies is the
//! typed `E_PLACEMENT` error.
//!
//! The ledger ([`Ledger`]) keeps the submitted jobs: the job id is the digest
//! (`j-<12 hex>`), so a re-dispatch of the same work is the same job.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use codex_proto::{CodexError, ErrorCode, ErrorPayload};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// The work a job does — the canonical inputs of the digest: the code bundle id, the args, the
/// input blob ids, the toolchain pins and the `deterministic` flag. No node identity, no
/// capability.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkSpec {
    /// The code bundle id (`b1:` + BLAKE3 of the bundle text; [`bundle_id`]).
    pub bundle: String,
    /// The arguments the work runs with.
    pub args: Vec<String>,
    /// The input blob ids (content-addressed).
    pub inputs: Vec<String>,
    /// The toolchain pins (`rustc` → `1.101.0`, …).
    pub toolchain: BTreeMap<String, String>,
    /// Whether the work is deterministic (a deterministic result is cacheable across nodes).
    pub deterministic: bool,
}

impl WorkSpec {
    /// Build a work spec (args and inputs are sorted by [`WorkSpec::canonical`]).
    pub fn new(
        bundle: impl Into<String>,
        args: Vec<String>,
        inputs: Vec<String>,
        toolchain: BTreeMap<String, String>,
        deterministic: bool,
    ) -> Self {
        Self {
            bundle: bundle.into(),
            args,
            inputs,
            toolchain,
            deterministic,
        }
    }

    /// The canonical form: sorted keys, sorted args and inputs, no whitespace — the text the
    /// digest hashes.
    pub fn canonical(&self) -> String {
        let mut args = self.args.clone();
        args.sort();
        let mut inputs = self.inputs.clone();
        inputs.sort();
        let object = json!({
            "args": args,
            "bundle": self.bundle,
            "deterministic": self.deterministic,
            "inputs": inputs,
            "toolchain": self.toolchain,
        });
        serde_json::to_string(&object).unwrap_or_default()
    }

    /// `D = H(canonical work)`: `d1:` + the BLAKE3 hex digest of the canonical text.
    pub fn digest(&self) -> String {
        digest_text(&self.canonical())
    }
}

/// `d1:` + the BLAKE3 hex of a text (the digest form).
pub fn digest_text(text: &str) -> String {
    format!("d1:{}", blake3::hash(text.as_bytes()).to_hex())
}

/// The code bundle id of a bundle text: `b1:` + the first 16 hex of its BLAKE3.
pub fn bundle_id(source: &str) -> String {
    let hex = blake3::hash(source.as_bytes()).to_hex().to_string();
    format!("b1:{}", &hex[..16])
}

/// The job id of a digest: `j-` + the 12 hex characters after the `d1:` prefix. The same work
/// is the same job.
pub fn job_id(digest: &str) -> String {
    let hex = digest.strip_prefix("d1:").unwrap_or(digest);
    format!("j-{}", &hex[..hex.len().min(12)])
}

/// Who produced a cached result: the node, the capability class, the toolchain pins and the time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Provenance {
    /// The node that ran the work (`local`, or the node id of the chosen node).
    pub node: String,
    /// The capability class the work was placed under (`capability_class(needs)`).
    pub capability: String,
    /// The toolchain pins of the run.
    pub toolchain: BTreeMap<String, String>,
    /// The time of the run (RFC 3339 UTC).
    pub time: String,
}

/// One action-cache entry: the key `(digest, capability_class)` and the value
/// `{ result, provenance }` plus the needs the run was placed with.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CacheEntry {
    /// The digest `D`.
    pub digest: String,
    /// The capability class of the run.
    pub capability_class: String,
    /// The needs the run was placed with.
    pub needs: Vec<String>,
    /// The result the work produced.
    pub result: Value,
    /// Who produced it.
    pub provenance: Provenance,
}

/// The caller's reuse policy for a cached result.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Reuse {
    /// Only an entry of the same capability class.
    Exact,
    /// An entry whose needs cover the requested ones (the default).
    #[default]
    Class,
    /// Any entry for the digest.
    Any,
}

impl Reuse {
    /// Parse `exact | class | any`.
    pub fn parse(text: &str) -> Result<Self, CodexError> {
        match text {
            "exact" => Ok(Self::Exact),
            "class" => Ok(Self::Class),
            "any" => Ok(Self::Any),
            other => Err(coded(format!(
                "E_VALIDATION: `--reuse {other}` is not exact | class | any"
            ))),
        }
    }

    /// The policy name.
    pub fn name(self) -> &'static str {
        match self {
            Self::Exact => "exact",
            Self::Class => "class",
            Self::Any => "any",
        }
    }
}

/// Whether the cached run's needs cover the requested ones (every requested need was met).
pub fn covers(cached: &[String], requested: &[String]) -> bool {
    requested.iter().all(|need| cached.contains(need))
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct CacheFile {
    entries: Vec<CacheEntry>,
}

/// The action cache: `<action_root>/action-cache.json`.
#[derive(Debug, Clone)]
pub struct ActionCache {
    path: PathBuf,
}

impl ActionCache {
    /// Open the cache under an action root (the file is created on the first write).
    pub fn new(root: &Path) -> Self {
        Self {
            path: root.join("action-cache.json"),
        }
    }

    /// The cache file path.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Every entry, in insertion order.
    pub fn list(&self) -> Result<Vec<CacheEntry>, CodexError> {
        let text = match std::fs::read_to_string(&self.path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(io_err(&self.path, error)),
        };
        let file: CacheFile = serde_json::from_str(&text)
            .map_err(|error| coded(format!("E_VALIDATION: action cache: {error}")))?;
        Ok(file.entries)
    }

    fn save(&self, entries: &[CacheEntry]) -> Result<(), CodexError> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent).map_err(|error| io_err(parent, error))?;
        }
        let file = CacheFile {
            entries: entries.to_vec(),
        };
        let text = serde_json::to_string_pretty(&file)
            .map_err(|error| coded(format!("E_VALIDATION: action cache: {error}")))?;
        std::fs::write(&self.path, text).map_err(|error| io_err(&self.path, error))
    }

    /// Look up a cached result for `digest` under the reuse policy.
    pub fn get(
        &self,
        digest: &str,
        capability_class: &str,
        needs: &[String],
        reuse: Reuse,
    ) -> Result<Option<CacheEntry>, CodexError> {
        let entries = self.list()?;
        let candidates: Vec<&CacheEntry> = entries
            .iter()
            .filter(|entry| entry.digest == digest)
            .collect();
        let hit = match reuse {
            Reuse::Any => candidates.first().copied(),
            Reuse::Exact => candidates
                .iter()
                .find(|entry| entry.capability_class == capability_class)
                .copied(),
            Reuse::Class => candidates
                .iter()
                .find(|entry| {
                    entry.capability_class == capability_class || covers(&entry.needs, needs)
                })
                .copied(),
        };
        Ok(hit.cloned())
    }

    /// Store an entry, replacing the same `(digest, capability_class)` key.
    pub fn put(&self, entry: CacheEntry) -> Result<(), CodexError> {
        let mut entries = self.list()?;
        entries.retain(|existing| {
            !(existing.digest == entry.digest
                && existing.capability_class == entry.capability_class)
        });
        entries.push(entry);
        self.save(&entries)
    }

    /// Drop every entry; returns how many were removed.
    pub fn clear(&self) -> Result<usize, CodexError> {
        let entries = self.list()?;
        let count = entries.len();
        if self.path.exists() {
            self.save(&[])?;
        }
        Ok(count)
    }
}

/// One submitted action job (the ledger record; `jobs.<id>` in the graph).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JobRecord {
    /// The job id (`j-<12 hex>` of the digest).
    pub id: String,
    /// The digest `D`.
    pub digest: String,
    /// The code bundle id.
    pub bundle: String,
    /// The args the work ran with.
    pub args: Vec<String>,
    /// Whether the work is deterministic.
    pub deterministic: bool,
    /// The needs the placement was asked for.
    pub needs: Vec<String>,
    /// The capability class the placement ran under.
    pub capability_class: String,
    /// `done | failed | cancelled | running`.
    pub state: String,
    /// Whether the result came from the action cache.
    pub cached: bool,
    /// The result of the work.
    pub result: Value,
    /// The node that ran the work (with the capability, toolchain and time).
    pub provenance: Option<Provenance>,
    /// The failure message, when the work failed.
    pub error: Option<String>,
    /// When the job was first submitted (RFC 3339 UTC).
    pub created: String,
    /// When the record last changed (RFC 3339 UTC).
    pub updated: String,
}

impl JobRecord {
    /// The record as a JSON value (the `jobs.<id>` cell value).
    pub fn to_json(&self) -> Value {
        serde_json::to_value(self).unwrap_or(Value::Null)
    }

    /// One field of the record (`jobs.<id>.<field>`).
    pub fn field(&self, field: &str) -> Option<Value> {
        let all = self.to_json();
        all.get(field).cloned()
    }
}

/// The ledger fields of a record, in listing order.
pub const RECORD_FIELDS: [&str; 14] = [
    "args",
    "bundle",
    "cached",
    "capability_class",
    "created",
    "deterministic",
    "digest",
    "error",
    "id",
    "needs",
    "provenance",
    "result",
    "state",
    "updated",
];

/// The ledger: `<action_root>/ledger.json`.
#[derive(Debug, Clone)]
pub struct Ledger {
    path: PathBuf,
}

impl Ledger {
    /// Open the ledger under an action root.
    pub fn new(root: &Path) -> Self {
        Self {
            path: root.join("ledger.json"),
        }
    }

    /// The ledger file path.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Every record by id.
    pub fn load(&self) -> Result<BTreeMap<String, JobRecord>, CodexError> {
        let text = match std::fs::read_to_string(&self.path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(BTreeMap::new());
            }
            Err(error) => return Err(io_err(&self.path, error)),
        };
        serde_json::from_str(&text)
            .map_err(|error| coded(format!("E_VALIDATION: job ledger: {error}")))
    }

    fn save(&self, records: &BTreeMap<String, JobRecord>) -> Result<(), CodexError> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent).map_err(|error| io_err(parent, error))?;
        }
        let text = serde_json::to_string_pretty(records)
            .map_err(|error| coded(format!("E_VALIDATION: job ledger: {error}")))?;
        std::fs::write(&self.path, text).map_err(|error| io_err(&self.path, error))
    }

    /// One record by id.
    pub fn get(&self, id: &str) -> Result<Option<JobRecord>, CodexError> {
        Ok(self.load()?.remove(id))
    }

    /// Insert or replace one record.
    pub fn put(&self, record: JobRecord) -> Result<(), CodexError> {
        let mut records = self.load()?;
        records.insert(record.id.clone(), record);
        self.save(&records)
    }
}

/// One declared need of a placement request (`model:<id>`, `cap:<x>`, `arch:<x>`).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Need {
    /// The node serves the model (its `MODEL_CAPS` lists it).
    Model(String),
    /// The node declares the capability (its catalog descriptor id).
    Cap(String),
    /// The node's architecture.
    Arch(String),
}

/// Canonical architecture names: `arm64` → `aarch64`, `amd64`/`x86-64` → `x86_64` (so an
/// `arch:` need written either way matches).
pub fn canonical_arch(arch: &str) -> String {
    match arch {
        "arm64" | "arm64e" => "aarch64".to_string(),
        "amd64" | "x86-64" | "x86" => "x86_64".to_string(),
        other => other.to_string(),
    }
}

impl Need {
    /// Parse `model:<id> | cap:<x> | arch:<x>`; `gpu:<x>` parses as a GPU need (never scheduled).
    pub fn parse(raw: &str) -> Result<Self, PlacementError> {
        let (kind, value) = raw
            .split_once(':')
            .ok_or_else(|| PlacementError::Malformed {
                raw: raw.to_string(),
            })?;
        if value.is_empty() {
            return Err(PlacementError::Malformed {
                raw: raw.to_string(),
            });
        }
        match kind {
            "model" => Ok(Self::Model(value.to_string())),
            "cap" => Ok(Self::Cap(value.to_string())),
            "arch" => Ok(Self::Arch(canonical_arch(value))),
            "gpu" => Err(PlacementError::Gpu {
                need: raw.to_string(),
            }),
            _ => Err(PlacementError::Malformed {
                raw: raw.to_string(),
            }),
        }
    }

    /// The need as written (`model:qwen`, `cap:codex.jobs`, `arch:aarch64`).
    pub fn render(&self) -> String {
        match self {
            Self::Model(value) => format!("model:{value}"),
            Self::Cap(value) => format!("cap:{value}"),
            Self::Arch(value) => format!("arch:{value}"),
        }
    }

    /// Whether this need asks for a GPU capability (recorded, never scheduled in v1).
    pub fn is_gpu(&self) -> bool {
        matches!(self, Self::Cap(value) if value == "host.gpu" || value == "gpu")
    }
}

/// What a candidate node can do (the local node, or a peer from the roster).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NodeCaps {
    /// The alias (`local` for this node).
    pub alias: String,
    /// The node id.
    pub node: String,
    /// The architecture (`aarch64`, `x86_64`).
    pub arch: Option<String>,
    /// The catalog descriptor ids the node declares.
    pub capabilities: Vec<String>,
    /// The models the node's `MODEL_CAPS` lists.
    pub models: Vec<String>,
}

impl NodeCaps {
    /// Whether the node satisfies one need.
    pub fn satisfies(&self, need: &Need) -> bool {
        match need {
            Need::Model(model) => self.models.iter().any(|entry| entry == model),
            Need::Cap(capability) => self.capabilities.iter().any(|entry| entry == capability),
            Need::Arch(arch) => self
                .arch
                .as_deref()
                .is_some_and(|own| canonical_arch(own) == *arch),
        }
    }
}

/// Why a placement refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlacementError {
    /// A GPU need: recorded but not scheduled (owner: GPU out for v1).
    Gpu {
        /// The need as written.
        need: String,
    },
    /// No candidate satisfies a need.
    Unsatisfied {
        /// The need no node satisfies.
        need: String,
        /// The candidate aliases that were consulted.
        candidates: Vec<String>,
    },
    /// A need that is not `model:<id> | cap:<x> | arch:<x>`.
    Malformed {
        /// The need as written.
        raw: String,
    },
}

impl PlacementError {
    /// The message (the `E_PLACEMENT:` code prefix included).
    pub fn message(&self) -> String {
        match self {
            Self::Gpu { need } => format!(
                "E_PLACEMENT: `{need}` is a GPU capability: recorded, not scheduled (v1: GPU out)"
            ),
            Self::Unsatisfied { need, candidates } => format!(
                "E_PLACEMENT: no node satisfies `{need}` (candidates: {})",
                if candidates.is_empty() {
                    "none".to_string()
                } else {
                    candidates.join(", ")
                }
            ),
            Self::Malformed { raw } => {
                format!("E_PLACEMENT: `{raw}` is not a need (model:<id> | cap:<x> | arch:<x>)")
            }
        }
    }
}

impl From<PlacementError> for CodexError {
    fn from(error: PlacementError) -> Self {
        coded(error.message())
    }
}

/// The current time as an RFC 3339 UTC string (`2027-01-01T00:00:00Z`).
pub fn now_rfc3339() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

fn coded(message: String) -> CodexError {
    CodexError::Coded(ErrorPayload::new(ErrorCode::Validation, message))
}

fn io_err(path: &Path, error: std::io::Error) -> CodexError {
    coded(format!("E_VALIDATION: {}: {error}", path.display()))
}

/// Parse the `--need` values.
pub fn parse_needs(raw: &[String]) -> Result<Vec<Need>, PlacementError> {
    let mut needs: Vec<Need> = Vec::new();
    for text in raw {
        let need = Need::parse(text)?;
        if need.is_gpu() {
            return Err(PlacementError::Gpu { need: text.clone() });
        }
        if !needs.contains(&need) {
            needs.push(need);
        }
    }
    needs.sort();
    Ok(needs)
}

/// The canonical capability class of a need set: the sorted needs joined by `,`, or `default`
/// when nothing is asked.
pub fn capability_class(needs: &[Need]) -> String {
    if needs.is_empty() {
        return "default".to_string();
    }
    let mut rendered: Vec<String> = needs.iter().map(Need::render).collect();
    rendered.sort();
    rendered.join(",")
}

/// Pick the node that satisfies every need: the local node first, then the peers by alias.
pub fn place<'a>(needs: &[Need], nodes: &'a [NodeCaps]) -> Result<&'a NodeCaps, PlacementError> {
    for need in needs {
        if need.is_gpu() {
            return Err(PlacementError::Gpu {
                need: need.render(),
            });
        }
    }
    let mut ordered: Vec<&NodeCaps> = nodes.iter().collect();
    ordered.sort_by(|left, right| {
        let left_local = left.alias != "local";
        let right_local = right.alias != "local";
        left_local
            .cmp(&right_local)
            .then_with(|| left.alias.cmp(&right.alias))
    });
    if let Some(node) = ordered
        .iter()
        .find(|node| needs.iter().all(|need| node.satisfies(need)))
    {
        return Ok(node);
    }
    let unsatisfied = needs
        .iter()
        .find(|need| !ordered.iter().any(|node| node.satisfies(need)))
        .map(Need::render)
        .unwrap_or_else(|| needs.first().map(Need::render).unwrap_or_default());
    Err(PlacementError::Unsatisfied {
        need: unsatisfied,
        candidates: ordered.iter().map(|node| node.alias.clone()).collect(),
    })
}

/// The needs a set of capability names already covers, as a canonical string set (helpers for
/// tests and callers building [`NodeCaps`]).
pub fn cap_set(capabilities: &[String]) -> BTreeSet<String> {
    capabilities.iter().cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec() -> WorkSpec {
        let mut toolchain = BTreeMap::new();
        toolchain.insert("rustc".to_string(), "1.101.0".to_string());
        WorkSpec::new(
            "b1:0123456789abcdef",
            vec!["--second".to_string(), "--first".to_string()],
            vec!["blob:b".to_string(), "blob:a".to_string()],
            toolchain,
            true,
        )
    }

    #[test]
    fn the_digest_is_the_canonical_work_and_ignores_order_and_node() {
        let first = spec();
        let mut second = spec();
        second.args.reverse();
        second.inputs.reverse();
        assert_eq!(first.digest(), second.digest());
        assert!(first.digest().starts_with("d1:"));
        let canonical = first.canonical();
        assert!(
            canonical.contains("\"args\":[\"--first\",\"--second\"]"),
            "{canonical}"
        );
        assert!(
            canonical.contains("\"inputs\":[\"blob:a\",\"blob:b\"]"),
            "{canonical}"
        );
        // no node identity or capability in the digest inputs
        assert!(!canonical.contains("node"));
        assert!(!canonical.contains("capab"));
        // a different deterministic flag or a toolchain pin changes the digest
        let mut other = first.clone();
        other.deterministic = false;
        assert_ne!(first.digest(), other.digest());
        let mut pinned = first.clone();
        pinned
            .toolchain
            .insert("rustc".to_string(), "1.102.0".to_string());
        assert_ne!(first.digest(), pinned.digest());
        assert_eq!(job_id(&first.digest()).len(), 14);
        assert!(job_id(&first.digest()).starts_with("j-"));
        assert!(bundle_id("fn main() {}").starts_with("b1:"));
    }

    #[test]
    fn the_cache_hits_under_the_three_reuse_policies() {
        let dir = tempfile::tempdir().expect("tempdir");
        let cache = ActionCache::new(dir.path());
        let digest = spec().digest();
        let provenance = Provenance {
            node: "local".to_string(),
            capability: "arch:aarch64".to_string(),
            toolchain: spec().toolchain,
            time: "2027-01-01T00:00:00Z".to_string(),
        };
        cache
            .put(CacheEntry {
                digest: digest.clone(),
                capability_class: "arch:aarch64".to_string(),
                needs: vec!["arch:aarch64".to_string(), "cap:codex.jobs".to_string()],
                result: json!({"ok": true}),
                provenance,
            })
            .expect("put");
        assert!(
            cache
                .get(
                    &digest,
                    "arch:aarch64",
                    &["arch:aarch64".to_string()],
                    Reuse::Exact
                )
                .expect("get")
                .is_some()
        );
        assert!(
            cache
                .get(
                    &digest,
                    "arch:x86_64",
                    &["arch:x86_64".to_string()],
                    Reuse::Exact
                )
                .expect("get")
                .is_none()
        );
        // class: the cached needs cover the requested ones
        assert!(
            cache
                .get(
                    &digest,
                    "arch:aarch64",
                    &["arch:aarch64".to_string()],
                    Reuse::Class
                )
                .expect("get")
                .is_some()
        );
        assert!(
            cache
                .get(
                    &digest,
                    "model:other",
                    &["model:other".to_string()],
                    Reuse::Class
                )
                .expect("get")
                .is_none()
        );
        // any: the digest alone
        assert!(
            cache
                .get(
                    &digest,
                    "model:other",
                    &["model:other".to_string()],
                    Reuse::Any
                )
                .expect("get")
                .is_some()
        );
        assert_eq!(cache.list().expect("list").len(), 1);
        assert_eq!(cache.clear().expect("clear"), 1);
        assert!(cache.list().expect("list").is_empty());
    }

    #[test]
    fn placement_picks_the_local_node_then_peers_and_refuses_gpu_and_mismatches() {
        let local = NodeCaps {
            alias: "local".to_string(),
            node: "n-local".to_string(),
            arch: Some("aarch64".to_string()),
            capabilities: vec!["codex.jobs".to_string(), "codex.model.infer".to_string()],
            models: vec!["coding".to_string()],
        };
        let peer = NodeCaps {
            alias: "a".to_string(),
            node: "n-a".to_string(),
            arch: Some("x86_64".to_string()),
            capabilities: vec!["codex.jobs".to_string()],
            models: vec!["embed".to_string()],
        };
        let nodes = vec![local.clone(), peer.clone()];

        let needs = parse_needs(&["arch:aarch64".to_string()]).expect("needs");
        assert_eq!(capability_class(&needs), "arch:aarch64");
        assert_eq!(place(&needs, &nodes).expect("place").alias, "local");

        let needs = parse_needs(&["arch:x86_64".to_string()]).expect("needs");
        assert_eq!(place(&needs, &nodes).expect("place").alias, "a");

        let needs = parse_needs(&["model:embed".to_string()]).expect("needs");
        assert_eq!(place(&needs, &nodes).expect("place").alias, "a");

        let needs = parse_needs(&["cap:codex.jobs".to_string()]).expect("needs");
        assert_eq!(place(&needs, &nodes).expect("place").alias, "local");

        // a mismatch is the typed E_PLACEMENT
        let needs = parse_needs(&["model:nope".to_string()]).expect("needs");
        let error = place(&needs, &nodes).expect_err("mismatch");
        assert!(
            error.message().starts_with("E_PLACEMENT:"),
            "{}",
            error.message()
        );
        assert!(
            error.message().contains("model:nope"),
            "{}",
            error.message()
        );
        let codex: CodexError = error.into();
        assert!(codex.to_string().contains("E_PLACEMENT"));

        // a GPU need is refused before any node is considered
        let gpu = parse_needs(&["gpu:metal".to_string()]).expect_err("gpu");
        assert!(
            gpu.message().contains("GPU capability"),
            "{}",
            gpu.message()
        );
        let gpu = parse_needs(&["cap:host.gpu".to_string()]).expect_err("gpu");
        assert!(
            gpu.message().contains("GPU capability"),
            "{}",
            gpu.message()
        );

        let malformed = parse_needs(&["nonsense".to_string()]).expect_err("malformed");
        assert!(
            malformed.message().contains("E_PLACEMENT"),
            "{}",
            malformed.message()
        );
    }

    #[test]
    fn the_ledger_round_trips_a_record() {
        let dir = tempfile::tempdir().expect("tempdir");
        let ledger = Ledger::new(dir.path());
        assert!(ledger.load().expect("load").is_empty());
        let digest = spec().digest();
        let record = JobRecord {
            id: job_id(&digest),
            digest: digest.clone(),
            bundle: "b1:0123456789abcdef".to_string(),
            args: vec![],
            deterministic: true,
            needs: vec!["arch:aarch64".to_string()],
            capability_class: "arch:aarch64".to_string(),
            state: "done".to_string(),
            cached: false,
            result: json!({"value": 1}),
            provenance: None,
            error: None,
            created: "2027-01-01T00:00:00Z".to_string(),
            updated: "2027-01-01T00:00:00Z".to_string(),
        };
        ledger.put(record.clone()).expect("put");
        let got = ledger.get(&record.id).expect("get").expect("record");
        assert_eq!(got.digest, digest);
        assert_eq!(got.field("result"), Some(json!({"value": 1})));
        assert!(got.field("nope").is_none());
        assert_eq!(RECORD_FIELDS.len(), 14);
    }
}
