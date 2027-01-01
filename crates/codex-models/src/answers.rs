//! T210 (ORD-206) — the answer store: same question → same answer, pinned (2-R102; ORD-205
//! digest; 2-R101 §10).
//!
//! **Key** = `(kind, digest(normalised request), revision pins)` — the kind is one of
//! `model.infer`, `model.embed`, `model.rerank`, `judgment.capability`, `eval.result`,
//! `job.result`; the request is normalised (sorted JSON keys, collapsed whitespace) and hashed
//! with BLAKE3; the pins are the revisions the answer was computed against (model, runtime,
//! contract). The key text is `<kind>:<16 hex of the digest>[@<8 hex of the pins>]` and the file
//! name is the key text with `:` and `@` written `-`.
//!
//! **Entry** = `{ answer, provenance {node, capability_class, runtime, model_hash, clock},
//! determinism, confidence, state }` plus the bookkeeping (`hits`, `created`, `updated`). The
//! state is `computed` (the prunable cache tier), `pinned` (the ledger) or `stale` (an answer
//! whose pins moved, or one returned under a policy that admits a different revision).
//!
//! **Tiers**: an in-process LRU (this struct), the prunable cache `<answers>/cache/`, and the
//! pinned ledger `<answers>/pinned/` with its snapshot file `ledger.json`. A cache entry that is
//! used [`PROMOTE_HITS`] times is promoted (LFU) to the pinned ledger; a pinned entry is never
//! evicted until it is unpinned. [`AnswerStore::share_snapshot`] exports the pinned set for a
//! peer to import ([`AnswerStore::share_import`]).
//!
//! **Determinism**: `deterministic` (temperature 0), `seeded` (temperature > 0 with a seed) and
//! `stochastic` (temperature > 0, no seed). A stochastic call reuses an answer only when the
//! answer is pinned; a seeded call is keyed like any other (the seed is in the request).

use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// The in-process LRU capacity (tier 1).
pub const DEFAULT_CAPACITY: usize = 64;
/// How many uses promote a cache entry to the pinned ledger (LFU).
pub const PROMOTE_HITS: u64 = 3;

/// The answer kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    /// A model completion (`model.infer`).
    ModelInfer,
    /// A model embedding (`model.embed`).
    ModelEmbed,
    /// A model rerank (`model.rerank`).
    ModelRerank,
    /// A capability judgment: does binary B satisfy config C (`judgment.capability`).
    JudgmentCapability,
    /// An eval result (`eval.result`).
    EvalResult,
    /// A job result (`job.result`).
    JobResult,
}

impl Kind {
    /// Every kind, in listing order.
    pub const ALL: [Kind; 6] = [
        Kind::ModelInfer,
        Kind::ModelEmbed,
        Kind::ModelRerank,
        Kind::JudgmentCapability,
        Kind::EvalResult,
        Kind::JobResult,
    ];

    /// The kind's text (`model.infer`, `judgment.capability`, …).
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::ModelInfer => "model.infer",
            Kind::ModelEmbed => "model.embed",
            Kind::ModelRerank => "model.rerank",
            Kind::JudgmentCapability => "judgment.capability",
            Kind::EvalResult => "eval.result",
            Kind::JobResult => "job.result",
        }
    }

    /// Parse a kind text.
    pub fn parse(text: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|kind| kind.as_str() == text)
    }
}

/// The caller's reuse policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Reuse {
    /// The full key: the kind, the request digest and the revision pins all match.
    Exact,
    /// The kind and the request digest match; the revision pins may differ (the answer is
    /// returned `stale` when they do).
    #[default]
    Class,
    /// The kind matches; the request digest and the pins may differ (the answer is returned
    /// `stale`).
    Any,
}

impl Reuse {
    /// Parse `exact | class | any`.
    pub fn parse(text: &str) -> Result<Self, AnswerError> {
        match text {
            "exact" => Ok(Self::Exact),
            "class" => Ok(Self::Class),
            "any" => Ok(Self::Any),
            other => Err(AnswerError::Invalid(format!(
                "`{other}` is not a reuse policy (exact | class | any)"
            ))),
        }
    }

    /// The policy name.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Exact => "exact",
            Self::Class => "class",
            Self::Any => "any",
        }
    }
}

/// How deterministic the call that produced an answer was.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Determinism {
    /// Temperature 0: the same request gives the same answer.
    #[default]
    Deterministic,
    /// Temperature > 0 with a seed: keyed normally (the seed is in the request).
    Seeded,
    /// Temperature > 0, no seed: reuses an answer only when the answer is pinned.
    Stochastic,
}

impl Determinism {
    /// Classify a call from its temperature and seed.
    pub fn of(temperature: Option<f64>, seed: Option<u64>) -> Self {
        match temperature {
            Some(temp) if temp > 0.0 => {
                if seed.is_some() {
                    Self::Seeded
                } else {
                    Self::Stochastic
                }
            }
            _ => Self::Deterministic,
        }
    }

    /// The name (`deterministic | seeded | stochastic`).
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Deterministic => "deterministic",
            Self::Seeded => "seeded",
            Self::Stochastic => "stochastic",
        }
    }

    /// Parse a determinism name.
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "deterministic" => Some(Self::Deterministic),
            "seeded" => Some(Self::Seeded),
            "stochastic" => Some(Self::Stochastic),
            _ => None,
        }
    }
}

/// The answer store's errors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnswerError {
    /// No entry for the key.
    NotFound(String),
    /// A malformed key, policy or snapshot.
    Invalid(String),
    /// A filesystem failure.
    Io(String),
}

impl fmt::Display for AnswerError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AnswerError::NotFound(message) => write!(formatter, "no answer: {message}"),
            AnswerError::Invalid(message) => write!(formatter, "invalid: {message}"),
            AnswerError::Io(message) => write!(formatter, "io: {message}"),
        }
    }
}

impl std::error::Error for AnswerError {}

/// Who produced an answer: the node, the capability class, the runtime, the model hash and the
/// clock (RFC 3339 UTC).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Provenance {
    /// The node that computed the answer (`local`, or the node id).
    pub node: String,
    /// The capability class the call ran under (`model.infer`, `judgment.capability`, …).
    pub capability_class: String,
    /// The runtime that computed it (`codex-netnode 0.1.0-rc.1`, a binary version, …).
    pub runtime: String,
    /// The model's hash (`m1:<16 hex>` of the model id; `-` when no model is involved).
    pub model_hash: String,
    /// The time of the computation (RFC 3339 UTC).
    pub clock: String,
}

/// One stored answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnswerEntry {
    /// The key text (`model.infer:6f1c2b3a4d5e6f70@9a8b7c6d`).
    pub key: String,
    /// The kind (`model.infer`, …).
    pub kind: String,
    /// The full request digest (64 hex).
    pub digest: String,
    /// The revision pins the answer was computed against.
    pub pins: Vec<String>,
    /// The answer itself.
    pub answer: Value,
    /// Who produced it.
    pub provenance: Provenance,
    /// `deterministic | seeded | stochastic`.
    pub determinism: String,
    /// The confidence in the answer (1.0 for a computed answer).
    pub confidence: f64,
    /// `computed | pinned | stale`.
    pub state: String,
    /// How many times the answer was used (the LFU counter).
    pub hits: u64,
    /// When the answer was first stored (RFC 3339 UTC).
    pub created: String,
    /// When the entry last changed (RFC 3339 UTC).
    pub updated: String,
}

impl AnswerEntry {
    /// Whether the entry is in the pinned ledger.
    pub fn pinned(&self) -> bool {
        self.state == "pinned"
    }
}

/// The key of an answer: the kind, the digest of the normalised request and the revision pins.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnswerKey {
    /// The kind text.
    pub kind: String,
    /// The full request digest (64 hex).
    pub digest: String,
    /// The sorted, deduplicated revision pins.
    pub pins: Vec<String>,
}

impl AnswerKey {
    /// Build a key from a kind, a request value and the pins (sorted and deduplicated here).
    pub fn new(kind: Kind, request: &Value, pins: Vec<String>) -> Self {
        let mut pins = pins;
        pins.sort();
        pins.dedup();
        Self {
            kind: kind.as_str().to_string(),
            digest: request_digest(request),
            pins,
        }
    }

    /// The key text: `<kind>:<16 hex of the digest>` plus `@<8 hex of the pins>` when pinned
    /// revisions are named.
    pub fn text(&self) -> String {
        let short = &self.digest[..self.digest.len().min(16)];
        if self.pins.is_empty() {
            format!("{}:{short}", self.kind)
        } else {
            format!("{}:{short}@{}", self.kind, pins_short(&self.pins))
        }
    }

    /// The file name of the key: the key text with `:` and `@` written `-`.
    pub fn file_name(&self) -> String {
        file_name_of(&self.text())
    }
}

/// The file name of a key text.
pub fn file_name_of(key_text: &str) -> String {
    key_text.replace([':', '@'], "-")
}

/// The short pins digest: the first 8 hex of the BLAKE3 of the sorted pins.
pub fn pins_short(pins: &[String]) -> String {
    let mut sorted: Vec<&str> = pins.iter().map(String::as_str).collect();
    sorted.sort();
    let text = sorted.join("\n");
    let hex = blake3::hash(text.as_bytes()).to_hex().to_string();
    hex[..8].to_string()
}

/// Collapse the whitespace of a text (trim, runs of whitespace → one space).
pub fn normalise_text(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn canonical(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            let mut out = serde_json::Map::new();
            for key in keys {
                out.insert(key.clone(), canonical(&map[key]));
            }
            Value::Object(out)
        }
        Value::Array(items) => Value::Array(items.iter().map(canonical).collect()),
        Value::String(text) => Value::String(normalise_text(text)),
        other => other.clone(),
    }
}

/// The normalised request text: sorted keys, collapsed whitespace, compact.
pub fn normalised_request(request: &Value) -> String {
    serde_json::to_string(&canonical(request)).unwrap_or_default()
}

/// The request digest: the BLAKE3 hex of the normalised request.
pub fn request_digest(request: &Value) -> String {
    blake3::hash(normalised_request(request).as_bytes())
        .to_hex()
        .to_string()
}

/// The current time (RFC 3339 UTC, seconds).
pub fn now_rfc3339() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

/// The default answers root: `$CODEX_ANSWERS_DIR`, else `<codex home>/answers` (`~/.codex/answers`).
pub fn answers_root() -> PathBuf {
    if let Ok(dir) = std::env::var("CODEX_ANSWERS_DIR")
        && !dir.trim().is_empty()
    {
        return PathBuf::from(dir);
    }
    crate::codex_home(&|key| std::env::var(key).ok())
        .map(|home| home.join("answers"))
        .unwrap_or_else(|| PathBuf::from(".").join(".codex").join("answers"))
}

/// The answer store: the in-process LRU over the cache tier and the pinned ledger.
#[derive(Debug)]
pub struct AnswerStore {
    root: PathBuf,
    capacity: usize,
    lru: Mutex<Vec<AnswerEntry>>,
}

impl AnswerStore {
    /// Open the store at an answers root (directories are created on the first write).
    pub fn open(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            capacity: DEFAULT_CAPACITY,
            lru: Mutex::new(Vec::new()),
        }
    }

    /// Open the default store (`answers_root()`).
    pub fn default_store() -> Self {
        Self::open(answers_root())
    }

    /// The answers root.
    pub fn root(&self) -> &Path {
        &self.root
    }

    fn cache_dir(&self) -> PathBuf {
        self.root.join("cache")
    }

    fn pinned_dir(&self) -> PathBuf {
        self.root.join("pinned")
    }

    fn ledger_path(&self) -> PathBuf {
        self.pinned_dir().join("ledger.json")
    }

    fn share_path(&self) -> PathBuf {
        self.root.join("share").join("answers.json")
    }

    /// The share snapshot file written by [`AnswerStore::share_publish`].
    pub fn share_file(&self) -> PathBuf {
        self.share_path()
    }

    fn read_tier(&self, dir: &Path) -> Vec<AnswerEntry> {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            if path.file_name().and_then(|name| name.to_str()) == Some("ledger.json") {
                continue;
            }
            if path.extension().and_then(|ext| ext.to_str()) != Some("json") {
                continue;
            }
            if let Ok(text) = std::fs::read_to_string(&path)
                && let Ok(parsed) = serde_json::from_str::<AnswerEntry>(&text)
            {
                out.push(parsed);
            }
        }
        out
    }

    /// Every entry (the cache tier and the pinned ledger), sorted by key.
    pub fn list(&self) -> Vec<AnswerEntry> {
        let mut entries = self.read_tier(&self.cache_dir());
        entries.extend(self.read_tier(&self.pinned_dir()));
        entries.sort_by(|left, right| left.key.cmp(&right.key).then(left.state.cmp(&right.state)));
        entries
    }

    /// The pinned entries only, sorted by key.
    pub fn pinned_entries(&self) -> Vec<AnswerEntry> {
        let mut entries = self.read_tier(&self.pinned_dir());
        entries.sort_by(|left, right| left.key.cmp(&right.key));
        entries
    }

    /// Find one entry by its key text (exact), or by its file name.
    pub fn find(&self, text: &str) -> Option<AnswerEntry> {
        self.list()
            .into_iter()
            .find(|entry| entry.key == text || file_name_of(&entry.key) == text)
    }

    /// Find the best entry for a key text under the reuse policy: `exact` matches the full key
    /// text; `class` the kind and the digest prefix; `any` the kind alone. A pinned entry wins
    /// ties, then the most-used, then the most recent.
    pub fn lookup_text(&self, text: &str, reuse: Reuse) -> Option<AnswerEntry> {
        let (kind, rest) = text.split_once(':').unwrap_or((text, ""));
        let digest = rest.split_once('@').map_or(rest, |(digest, _)| digest);
        let mut candidates: Vec<AnswerEntry> = self
            .list()
            .into_iter()
            .filter(|entry| {
                if entry.kind != kind {
                    return false;
                }
                match reuse {
                    Reuse::Exact => entry.key == text,
                    Reuse::Class => entry.digest.starts_with(digest),
                    Reuse::Any => true,
                }
            })
            .collect();
        if candidates.is_empty() {
            return None;
        }
        candidates.sort_by(|left, right| {
            let pinned = |entry: &AnswerEntry| u8::from(!entry.pinned() && entry.state != "stale");
            pinned(left)
                .cmp(&pinned(right))
                .then_with(|| right.hits.cmp(&left.hits))
                .then_with(|| right.updated.cmp(&left.updated))
        });
        candidates.into_iter().next()
    }

    fn entry_path(&self, dir: &Path, key_text: &str) -> PathBuf {
        dir.join(format!("{}.json", file_name_of(key_text)))
    }

    /// Count a use of the best entry for a key text (the CLI `answers get`): bumps the hits and
    /// promotes a frequent cache entry to the pinned ledger.
    pub fn use_text(&self, text: &str, reuse: Reuse) -> Option<AnswerEntry> {
        let entry = self.lookup_text(text, reuse)?;
        Some(self.note_use(entry, None))
    }

    fn write_entry(&self, dir: &Path, entry: &AnswerEntry) -> Result<(), AnswerError> {
        std::fs::create_dir_all(dir).map_err(|error| AnswerError::Io(error.to_string()))?;
        let path = self.entry_path(dir, &entry.key);
        let text = serde_json::to_string_pretty(entry)
            .map_err(|error| AnswerError::Invalid(error.to_string()))?;
        std::fs::write(&path, text).map_err(|error| AnswerError::Io(error.to_string()))
    }

    fn remove_entry(&self, dir: &Path, key_text: &str) -> Result<(), AnswerError> {
        let path = self.entry_path(dir, key_text);
        if path.exists() {
            std::fs::remove_file(&path).map_err(|error| AnswerError::Io(error.to_string()))?;
        }
        Ok(())
    }

    fn lru_push(&self, entry: &AnswerEntry) {
        let Ok(mut lru) = self.lru.lock() else {
            return;
        };
        lru.retain(|existing| existing.key != entry.key);
        lru.insert(0, entry.clone());
        lru.truncate(self.capacity);
    }

    fn lru_touch(&self, key: &str) {
        let Ok(mut lru) = self.lru.lock() else {
            return;
        };
        if let Some(position) = lru.iter().position(|entry| entry.key == key) {
            let entry = lru.remove(position);
            lru.insert(0, entry);
        }
    }

    fn lru_get(&self, key: &str) -> Option<AnswerEntry> {
        let lru = self.lru.lock().ok()?;
        lru.iter().find(|entry| entry.key == key).cloned()
    }

    /// Look up the best entry for a full key under the reuse policy and the determinism rule.
    /// A stochastic call sees pinned entries only. Tier 1 (the in-process LRU) answers first
    /// when it holds the exact key; the use is counted on disk.
    pub fn lookup(
        &self,
        key: &AnswerKey,
        reuse: Reuse,
        determinism: Determinism,
    ) -> Option<AnswerEntry> {
        if reuse == Reuse::Exact
            && let Some(cached) = self.lru_get(&key.text())
            && let Some(entry) = self
                .list()
                .into_iter()
                .find(|entry| entry.key == cached.key)
        {
            let stochastic_ok = determinism != Determinism::Stochastic
                || entry.state == "pinned"
                || entry.state == "stale";
            if stochastic_ok {
                return Some(self.note_use(entry, Some(key)));
            }
        }
        let mut candidates: Vec<AnswerEntry> = self
            .list()
            .into_iter()
            .filter(|entry| {
                if entry.kind != key.kind {
                    return false;
                }
                let matched = match reuse {
                    Reuse::Exact => entry.digest == key.digest && entry.pins == key.pins,
                    Reuse::Class => entry.digest == key.digest,
                    Reuse::Any => true,
                };
                if !matched {
                    return false;
                }
                if determinism == Determinism::Stochastic {
                    entry.state == "pinned" || entry.state == "stale"
                } else {
                    true
                }
            })
            .collect();
        if candidates.is_empty() {
            return None;
        }
        candidates.sort_by(|left, right| {
            let exact = |entry: &AnswerEntry| -> u8 {
                if entry.digest == key.digest && entry.pins == key.pins {
                    0
                } else {
                    1
                }
            };
            let pinned = |entry: &AnswerEntry| -> u8 {
                if entry.state == "pinned" || entry.state == "stale" {
                    0
                } else {
                    1
                }
            };
            exact(left)
                .cmp(&exact(right))
                .then_with(|| pinned(left).cmp(&pinned(right)))
                .then_with(|| right.hits.cmp(&left.hits))
                .then_with(|| right.updated.cmp(&left.updated))
        });
        let entry = candidates.into_iter().next()?;
        Some(self.note_use(entry, Some(key)))
    }

    /// Count a use: bump the hits, promote a frequent cache entry to the pinned ledger, and
    /// return the entry (a copy marked `stale` when the requested revision differs).
    fn note_use(&self, mut entry: AnswerEntry, key: Option<&AnswerKey>) -> AnswerEntry {
        entry.hits += 1;
        entry.updated = now_rfc3339();
        if entry.state == "computed" && entry.hits >= PROMOTE_HITS {
            entry.state = "pinned".to_string();
            let _ = self.write_entry(&self.pinned_dir(), &entry);
            let _ = self.remove_entry(&self.cache_dir(), &entry.key);
            let _ = self.write_ledger();
        } else if entry.state == "computed" {
            let _ = self.write_entry(&self.cache_dir(), &entry);
        } else if entry.state == "pinned" {
            let _ = self.write_entry(&self.pinned_dir(), &entry);
        }
        self.lru_touch(&entry.key);
        let mut returned = entry;
        if let Some(key) = key
            && (returned.digest != key.digest || returned.pins != key.pins)
        {
            returned.state = "stale".to_string();
        }
        returned
    }

    /// Consult-before-compute: return the stored answer for `key` when the policy and the
    /// determinism rule allow it, else compute it with `compute`, store it in the cache tier and
    /// return it. The bool is `true` when the answer was reused.
    #[allow(clippy::too_many_arguments)]
    pub fn consult<F: FnOnce() -> Value>(
        &self,
        key: &AnswerKey,
        reuse: Reuse,
        determinism: Determinism,
        provenance: Provenance,
        confidence: f64,
        compute: F,
    ) -> Result<(AnswerEntry, bool), AnswerError> {
        if let Some(entry) = self.lookup(key, reuse, determinism) {
            return Ok((entry, true));
        }
        let answer = compute();
        let now = now_rfc3339();
        let entry = AnswerEntry {
            key: key.text(),
            kind: key.kind.clone(),
            digest: key.digest.clone(),
            pins: key.pins.clone(),
            answer,
            provenance,
            determinism: determinism.as_str().to_string(),
            confidence,
            state: "computed".to_string(),
            hits: 1,
            created: now.clone(),
            updated: now,
        };
        self.store(&entry)?;
        self.lru_push(&entry);
        Ok((entry, false))
    }

    /// Store a computed entry in the cache tier: the same key replaces, and an entry of the same
    /// kind and request with different pins is marked `stale`.
    pub fn store(&self, entry: &AnswerEntry) -> Result<(), AnswerError> {
        for existing in self
            .read_tier(&self.cache_dir())
            .into_iter()
            .chain(self.read_tier(&self.pinned_dir()))
        {
            if existing.key != entry.key
                && existing.kind == entry.kind
                && existing.digest == entry.digest
                && existing.pins != entry.pins
                && existing.state != "stale"
            {
                let mut stale = existing.clone();
                stale.state = "stale".to_string();
                stale.updated = now_rfc3339();
                let dir = if existing.pinned() || existing.state == "stale" {
                    self.pinned_dir()
                } else {
                    self.cache_dir()
                };
                self.write_entry(&dir, &stale)?;
                if dir == self.pinned_dir() {
                    let _ = self.write_ledger();
                }
            }
        }
        self.write_entry(&self.cache_dir(), entry)
    }

    /// Pin an entry: move it from the cache tier to the pinned ledger (never evicted until
    /// unpinned).
    pub fn pin(&self, text: &str) -> Result<AnswerEntry, AnswerError> {
        let Some(mut entry) = self.find(text) else {
            return Err(AnswerError::NotFound(format!("`{text}`")));
        };
        if entry.state == "pinned" {
            return Ok(entry);
        }
        entry.state = "pinned".to_string();
        entry.updated = now_rfc3339();
        self.write_entry(&self.pinned_dir(), &entry)?;
        self.remove_entry(&self.cache_dir(), &entry.key)?;
        self.write_ledger()?;
        self.lru_push(&entry);
        Ok(entry)
    }

    /// Unpin an entry: move it back to the cache tier (prunable again).
    pub fn unpin(&self, text: &str) -> Result<AnswerEntry, AnswerError> {
        let Some(mut entry) = self.find(text) else {
            return Err(AnswerError::NotFound(format!("`{text}`")));
        };
        if entry.state != "pinned" && entry.state != "stale" {
            return Err(AnswerError::Invalid(format!(
                "`{}` is not pinned (state: {})",
                entry.key, entry.state
            )));
        }
        let was_pinned = entry.pinned();
        entry.state = "computed".to_string();
        entry.updated = now_rfc3339();
        self.write_entry(&self.cache_dir(), &entry)?;
        if was_pinned || self.entry_path(&self.pinned_dir(), &entry.key).exists() {
            self.remove_entry(&self.pinned_dir(), &entry.key)?;
        }
        self.write_ledger()?;
        Ok(entry)
    }

    /// Prune the cache tier (the pinned ledger is never pruned). Returns how many entries were
    /// dropped.
    pub fn prune(&self) -> Result<usize, AnswerError> {
        let entries = self.read_tier(&self.cache_dir());
        let count = entries.len();
        for entry in &entries {
            self.remove_entry(&self.cache_dir(), &entry.key)?;
        }
        if let Ok(mut lru) = self.lru.lock() {
            lru.clear();
        }
        Ok(count)
    }

    /// The pinned ledger's snapshot file (`pinned/ledger.json`): the pinned keys with their
    /// hits, states and times.
    pub fn write_ledger(&self) -> Result<(), AnswerError> {
        let entries = self.pinned_entries();
        let rows: Vec<Value> = entries
            .iter()
            .map(|entry| {
                json!({
                    "key": entry.key,
                    "kind": entry.kind,
                    "digest": entry.digest,
                    "pins": entry.pins,
                    "hits": entry.hits,
                    "state": entry.state,
                    "determinism": entry.determinism,
                    "created": entry.created,
                    "updated": entry.updated,
                })
            })
            .collect();
        let snapshot = json!({
            "updated": now_rfc3339(),
            "count": rows.len(),
            "entries": rows,
        });
        std::fs::create_dir_all(self.pinned_dir())
            .map_err(|error| AnswerError::Io(error.to_string()))?;
        let text = serde_json::to_string_pretty(&snapshot)
            .map_err(|error| AnswerError::Invalid(error.to_string()))?;
        std::fs::write(self.ledger_path(), text).map_err(|error| AnswerError::Io(error.to_string()))
    }

    /// The pinned ledger's snapshot (rebuilt from the pinned entries).
    pub fn ledger(&self) -> Result<Value, AnswerError> {
        if let Ok(text) = std::fs::read_to_string(self.ledger_path())
            && let Ok(value) = serde_json::from_str::<Value>(&text)
        {
            return Ok(value);
        }
        self.write_ledger()?;
        let text = std::fs::read_to_string(self.ledger_path())
            .map_err(|error| AnswerError::Io(error.to_string()))?;
        serde_json::from_str(&text).map_err(|error| AnswerError::Invalid(error.to_string()))
    }

    /// The share snapshot of the pinned set: `{name: "answers", kind: "answers", count, digest,
    /// entries}`.
    pub fn share_snapshot(&self) -> Result<Value, AnswerError> {
        let entries = self.pinned_entries();
        let body = serde_json::to_string(&entries)
            .map_err(|error| AnswerError::Invalid(error.to_string()))?;
        let digest = format!("s1:{}", blake3::hash(body.as_bytes()).to_hex());
        Ok(json!({
            "name": "answers",
            "kind": "answers",
            "created": now_rfc3339(),
            "count": entries.len(),
            "digest": digest,
            "entries": entries,
        }))
    }

    /// Publish the pinned set: write the share snapshot to `<answers>/share/answers.json`.
    pub fn share_publish(&self) -> Result<Value, AnswerError> {
        let snapshot = self.share_snapshot()?;
        let path = self.share_path();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|error| AnswerError::Io(error.to_string()))?;
        }
        let text = serde_json::to_string_pretty(&snapshot)
            .map_err(|error| AnswerError::Invalid(error.to_string()))?;
        std::fs::write(&path, text).map_err(|error| AnswerError::Io(error.to_string()))?;
        Ok(snapshot)
    }

    /// Import a share snapshot into the pinned ledger. Returns how many entries were imported.
    pub fn share_import(&self, snapshot: &Value) -> Result<usize, AnswerError> {
        let rows = snapshot["entries"].as_array().ok_or_else(|| {
            AnswerError::Invalid("the snapshot has no `entries` array".to_string())
        })?;
        let mut count = 0;
        for row in rows {
            let mut entry: AnswerEntry = serde_json::from_value(row.clone())
                .map_err(|error| AnswerError::Invalid(format!("snapshot entry: {error}")))?;
            entry.state = "pinned".to_string();
            self.write_entry(&self.pinned_dir(), &entry)?;
            self.remove_entry(&self.cache_dir(), &entry.key)?;
            count += 1;
        }
        self.write_ledger()?;
        Ok(count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn provenance() -> Provenance {
        Provenance {
            node: "local".to_string(),
            capability_class: "model.infer".to_string(),
            runtime: "codex-netnode test".to_string(),
            model_hash: "m1:0000000000000000".to_string(),
            clock: "2027-01-01T00:00:00Z".to_string(),
        }
    }

    fn key(request: &Value, pins: &[&str]) -> AnswerKey {
        AnswerKey::new(
            Kind::ModelInfer,
            request,
            pins.iter().map(|pin| (*pin).to_string()).collect(),
        )
    }

    #[test]
    fn the_key_normalises_the_request_and_the_pins() {
        let first = key(
            &json!({"prompt": "hello   world", "max_tokens": 8}),
            &["model:coding", "runtime:stub"],
        );
        let second = key(
            &json!({"max_tokens": 8, "prompt": "hello world"}),
            &["runtime:stub", "model:coding"],
        );
        assert_eq!(
            first, second,
            "whitespace, key order and pin order do not matter"
        );
        assert!(first.text().starts_with("model.infer:"));
        assert!(first.text().contains('@'));
        assert_eq!(first.file_name(), first.text().replace([':', '@'], "-"));
        let other = key(
            &json!({"prompt": "hello world", "max_tokens": 9}),
            &["model:coding", "runtime:stub"],
        );
        assert_ne!(first.digest, other.digest);
        assert_eq!(Determinism::of(None, None), Determinism::Deterministic);
        assert_eq!(
            Determinism::of(Some(0.0), Some(7)),
            Determinism::Deterministic
        );
        assert_eq!(Determinism::of(Some(0.7), Some(7)), Determinism::Seeded);
        assert_eq!(Determinism::of(Some(0.7), None), Determinism::Stochastic);
        for kind in Kind::ALL {
            assert_eq!(Kind::parse(kind.as_str()), Some(kind));
        }
    }

    #[test]
    fn a_repeated_consult_does_not_recompute() {
        let dir = tempfile::tempdir().expect("tempdir");
        let store = AnswerStore::open(dir.path());
        let request =
            json!({"kind": "model.infer", "model": "coding", "prompt": "say hi", "max_tokens": 8});
        let key = key(&request, &["model:coding"]);
        let mut calls = 0;
        let (first, reused) = store
            .consult(
                &key,
                Reuse::Class,
                Determinism::Deterministic,
                provenance(),
                1.0,
                || {
                    calls += 1;
                    json!({"text": "hi"})
                },
            )
            .expect("consult");
        assert!(!reused);
        assert_eq!(first.hits, 1);
        let (second, reused) = store
            .consult(
                &key,
                Reuse::Class,
                Determinism::Deterministic,
                provenance(),
                1.0,
                || {
                    calls += 1;
                    json!({"text": "hi"})
                },
            )
            .expect("consult");
        assert!(reused, "the second consult reuses the stored answer");
        assert_eq!(calls, 1, "the compute ran once");
        assert_eq!(second.hits, 2);
        assert_eq!(second.answer, json!({"text": "hi"}));
        assert_eq!(second.state, "computed");
    }

    #[test]
    fn the_lfu_promotion_and_the_pinned_ledger_survive_a_restart() {
        let dir = tempfile::tempdir().expect("tempdir");
        let request = json!({"kind": "model.infer", "model": "coding", "prompt": "promote me"});
        let key = key(&request, &["model:coding"]);
        {
            let store = AnswerStore::open(dir.path());
            for _ in 0..PROMOTE_HITS {
                store
                    .consult(
                        &key,
                        Reuse::Class,
                        Determinism::Deterministic,
                        provenance(),
                        1.0,
                        || json!({"n": 1}),
                    )
                    .expect("consult");
            }
            let entry = store.find(&key.text()).expect("entry");
            assert_eq!(entry.state, "pinned", "PROMOTE_HITS uses promote the entry");
            assert_eq!(entry.hits, PROMOTE_HITS);
            let ledger = store.ledger().expect("ledger");
            assert_eq!(ledger["count"], 1);
            assert_eq!(ledger["entries"][0]["key"], key.text().as_str());
        }
        // a fresh store over the same root sees the pinned entry (the ledger survives a restart)
        let reopened = AnswerStore::open(dir.path());
        let entry = reopened.find(&key.text()).expect("entry after restart");
        assert_eq!(entry.state, "pinned");
        let pruned = reopened.prune().expect("prune");
        assert_eq!(pruned, 0, "a pinned entry is never pruned");
        let again = reopened.find(&key.text()).expect("still pinned");
        assert_eq!(again.state, "pinned");
    }

    #[test]
    fn pin_and_unpin_move_the_entry_between_the_tiers() {
        let dir = tempfile::tempdir().expect("tempdir");
        let store = AnswerStore::open(dir.path());
        let key = key(
            &json!({"kind": "model.infer", "prompt": "pin me"}),
            &["model:coding"],
        );
        store
            .consult(
                &key,
                Reuse::Class,
                Determinism::Deterministic,
                provenance(),
                1.0,
                || json!({"a": 1}),
            )
            .expect("consult");
        let pinned = store.pin(&key.text()).expect("pin");
        assert_eq!(pinned.state, "pinned");
        assert!(store.find(&key.text()).expect("entry").pinned());
        let ledger = store.ledger().expect("ledger");
        assert_eq!(ledger["count"], 1);
        // pinned survives prune
        assert_eq!(store.prune().expect("prune"), 0);
        let unpinned = store.unpin(&key.text()).expect("unpin");
        assert_eq!(unpinned.state, "computed");
        let ledger = store.ledger().expect("ledger");
        assert_eq!(ledger["count"], 0);
        assert_eq!(
            store.prune().expect("prune"),
            1,
            "an unpinned entry is pruned"
        );
        assert!(store.find(&key.text()).is_none());
        assert!(matches!(
            store.pin("model.infer:0000000000000000"),
            Err(AnswerError::NotFound(_))
        ));
        assert!(matches!(
            store.unpin(&key.text()),
            Err(AnswerError::NotFound(_))
        ));
    }

    #[test]
    fn the_reuse_policy_and_the_stochastic_rule() {
        let dir = tempfile::tempdir().expect("tempdir");
        let store = AnswerStore::open(dir.path());
        let request = json!({"kind": "model.infer", "prompt": "reuse", "max_tokens": 4});
        let pinned_key = key(&request, &["model:coding", "runtime:v1"]);
        store
            .consult(
                &pinned_key,
                Reuse::Exact,
                Determinism::Deterministic,
                provenance(),
                1.0,
                || json!({"r": "v1"}),
            )
            .expect("consult");
        store.pin(&pinned_key.text()).expect("pin");
        // a new revision of the pins: exact misses, class hits (stale), any hits
        let newer = key(&request, &["model:coding", "runtime:v2"]);
        assert!(
            store
                .lookup(&newer, Reuse::Exact, Determinism::Deterministic)
                .is_none()
        );
        let stale = store
            .lookup(&newer, Reuse::Class, Determinism::Deterministic)
            .expect("class hit");
        assert_eq!(stale.state, "stale");
        assert_eq!(stale.answer, json!({"r": "v1"}));
        // a different request: only `any` hits
        let other = key(
            &json!({"kind": "model.infer", "prompt": "something else"}),
            &["model:coding"],
        );
        assert!(
            store
                .lookup(&other, Reuse::Class, Determinism::Deterministic)
                .is_none()
        );
        assert!(
            store
                .lookup(&other, Reuse::Any, Determinism::Deterministic)
                .is_some()
        );
        // a stochastic call reuses a pinned answer only
        let stochastic = Determinism::of(Some(0.8), None);
        assert!(
            store.lookup(&newer, Reuse::Any, stochastic).is_some(),
            "the pinned answer is reused"
        );
        let unpinned = key(
            &json!({"kind": "model.infer", "prompt": "stochastic only"}),
            &["model:coding"],
        );
        store
            .consult(
                &unpinned,
                Reuse::Exact,
                stochastic,
                provenance(),
                0.5,
                || json!({"s": 1}),
            )
            .expect("consult");
        assert!(
            store.lookup(&unpinned, Reuse::Exact, stochastic).is_none(),
            "an unpinned stochastic answer is not reused"
        );
        assert!(
            store
                .lookup(&unpinned, Reuse::Exact, Determinism::Deterministic)
                .is_some()
        );
    }

    #[test]
    fn the_share_snapshot_round_trips_into_another_store() {
        let alice = tempfile::tempdir().expect("tempdir");
        let bob = tempfile::tempdir().expect("tempdir");
        let source = AnswerStore::open(alice.path());
        let key = key(
            &json!({"kind": "model.infer", "prompt": "share me"}),
            &["model:coding"],
        );
        source
            .consult(
                &key,
                Reuse::Class,
                Determinism::Deterministic,
                provenance(),
                1.0,
                || json!({"shared": true}),
            )
            .expect("consult");
        source.pin(&key.text()).expect("pin");
        let snapshot = source.share_publish().expect("publish");
        assert_eq!(snapshot["name"], "answers");
        assert_eq!(snapshot["count"], 1);
        assert!(
            snapshot["digest"]
                .as_str()
                .expect("digest")
                .starts_with("s1:")
        );
        assert!(source.share_file().exists());

        let target = AnswerStore::open(bob.path());
        let imported = target.share_import(&snapshot).expect("import");
        assert_eq!(imported, 1);
        let entry = target.find(&key.text()).expect("imported entry");
        assert_eq!(entry.state, "pinned");
        assert_eq!(entry.answer, json!({"shared": true}));
        // the peer's consult hits the imported pinned answer (no recompute)
        let (hit, reused) = target
            .consult(
                &key,
                Reuse::Class,
                Determinism::Deterministic,
                provenance(),
                1.0,
                || json!({"computed": true}),
            )
            .expect("consult");
        assert!(reused);
        assert_eq!(hit.answer, json!({"shared": true}));
    }
}
