//! Grants and the audit log (§37.4, §19.2, §19.6).
//!
//! Grants live in `net/peers/<node>.toml`:
//!
//! ```toml
//! [[grants]]
//! capability = "config.write"
//! roots = ["/tmp/x"]
//! user = "agent"
//! confirm = "outside_roots"
//! expires = 1900000000
//! ```
//!
//! Evaluation is `(principal node, capability, scope, local user)` with **default deny**. The audit
//! log is a hash-chained JSONL file written on **both** sides; every record carries the roster
//! epoch it was decided under.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Value as JsonValue, json};

use crate::drisl::{self, Value};
use crate::error::{NetError, Result};

/// One grant.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Grant {
    /// The capability (`config.read`, `config.write`, `host.exec`, …; a trailing `.*` matches a
    /// family).
    pub capability: String,
    /// The roots the capability is confined to (empty = any path).
    #[serde(default)]
    pub roots: Vec<String>,
    /// The local user the grant binds to (`agent` for the network's own agent).
    #[serde(default = "default_user")]
    pub user: String,
    /// The confirmation rule when a path is outside `roots` (`outside_roots`).
    #[serde(default)]
    pub confirm: Option<String>,
    /// Unix seconds after which the grant is dead (absent = no expiry).
    #[serde(default)]
    pub expires: Option<u64>,
    /// `models.serve`: the model classes the peer may call (empty = any).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub classes: Vec<String>,
    /// `models.serve`: how many requests may be in flight at once (0 = unlimited).
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub max_concurrent: u32,
    /// `models.serve`: the context bound in bytes of prompt (0 = unlimited).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub ctx_max: u64,
    /// `models.serve`: how many requests may run in the grant's window (0 = unlimited).
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub max_requests: u32,
    /// `models.serve`: the quota window in seconds for `max_requests` (0 = the 3600 s default).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub window_secs: u64,
    /// `models.serve`: whether prompts may carry another node's context (staged content).
    #[serde(default, skip_serializing_if = "is_false")]
    pub allow_remote_context: bool,
}

fn is_zero(value: &u64) -> bool {
    *value == 0
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_zero_u32(value: &u32) -> bool {
    *value == 0
}

fn is_false(value: &bool) -> bool {
    !*value
}

fn default_user() -> String {
    "agent".to_string()
}

/// A peer's grant file.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct PeerGrants {
    /// The grants.
    #[serde(default)]
    pub grants: Vec<Grant>,
}

/// The evaluation result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    /// Allowed.
    Allow,
    /// Allowed only after a confirmation (`E_NEEDS_CONFIRM`).
    NeedsConfirm(String),
    /// Refused (`E_GRANT_DENIED`).
    Deny(String),
}

impl Decision {
    /// The audit label.
    pub fn label(&self) -> &'static str {
        match self {
            Decision::Allow => "allow",
            Decision::NeedsConfirm(_) => "needs_confirm",
            Decision::Deny(_) => "deny",
        }
    }
}

/// Whether a capability pattern covers a capability (`models.serve`, `share.*`, `share.mirror`).
pub fn capability_matches(grant: &str, capability: &str) -> bool {
    if grant == capability {
        return true;
    }
    // `models.serve` covers every model op (`models.infer`, `models.embed`, `models.rerank`)
    if grant == "models.serve" && capability.starts_with("models.") {
        return true;
    }
    // `share.mirror` (D13) is the read-only replica capability: the manifest and the blocks, never
    // a write into the share
    if grant == "share.mirror" && matches!(capability, "share.read" | "blob.read" | "share.mirror")
    {
        return true;
    }
    if let Some(prefix) = grant.strip_suffix(".*") {
        return capability.starts_with(&format!("{prefix}."));
    }
    false
}

fn under_roots(path: &str, roots: &[String]) -> bool {
    roots.iter().any(|root| {
        let root = root.trim_end_matches('/');
        root.is_empty() || path == root || path.starts_with(&format!("{root}/"))
    })
}

/// Evaluate a peer's grants: default deny; a grant matches on capability, user and expiry; a path
/// outside `roots` is a `NeedsConfirm` when the grant says `confirm = "outside_roots"`, otherwise
/// the grant does not cover the path.
pub fn evaluate(
    grants: &PeerGrants,
    capability: &str,
    path: &str,
    user: &str,
    now: u64,
) -> Decision {
    let mut confirm: Option<String> = None;
    for grant in &grants.grants {
        if !capability_matches(&grant.capability, capability) {
            continue;
        }
        if grant.user != user {
            continue;
        }
        if let Some(expires) = grant.expires
            && expires != 0
            && now > expires
        {
            continue;
        }
        if grant.roots.is_empty() || under_roots(path, &grant.roots) {
            return Decision::Allow;
        }
        if grant.confirm.as_deref() == Some("outside_roots") {
            confirm = Some(format!(
                "`{path}` is outside the granted roots for `{capability}`"
            ));
        }
    }
    match confirm {
        Some(message) => Decision::NeedsConfirm(message),
        None => Decision::Deny(format!(
            "no grant for capability `{capability}` on `{path}` for user `{user}`"
        )),
    }
}

/// One audit record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditRecord {
    /// Sequence number (1-based, per log).
    pub seq: u64,
    /// Unix seconds.
    pub at: u64,
    /// `in` (the remote asked us) or `out` (we asked the remote).
    pub direction: String,
    /// The roster epoch the decision was made under.
    pub epoch: u64,
    /// The principal node (the remote peer; for `out`, the peer we dialled).
    pub principal: String,
    /// The capability evaluated.
    pub capability: String,
    /// The op (`GET`, `SET`, `TREE`, `STAT`, `CAPS`).
    pub op: String,
    /// The path or scope.
    pub path: String,
    /// `allow`, `needs_confirm`, `deny`.
    pub decision: String,
    /// The federation peering record CID when the request crossed a peering (empty otherwise).
    #[serde(default)]
    pub peering: String,
    /// The previous record's hash (empty for the first).
    pub prev: String,
    /// blake3 (hex, 32 chars) over prev + DRISL(record without hash).
    pub hash: String,
}

fn record_hash(record: &AuditRecord) -> String {
    let value = Value::map(vec![
        ("seq", Value::Uint(record.seq)),
        ("at", Value::Uint(record.at)),
        ("direction", Value::text(record.direction.clone())),
        ("epoch", Value::Uint(record.epoch)),
        ("principal", Value::text(record.principal.clone())),
        ("capability", Value::text(record.capability.clone())),
        ("op", Value::text(record.op.clone())),
        ("path", Value::text(record.path.clone())),
        ("decision", Value::text(record.decision.clone())),
        ("peering", Value::text(record.peering.clone())),
        ("prev", Value::text(record.prev.clone())),
    ]);
    let mut input = record.prev.as_bytes().to_vec();
    input.extend_from_slice(&drisl::encode(&value));
    blake3::hash(&input).to_hex()[..32].to_string()
}

/// The hash-chained audit log of one node.
#[derive(Debug, Clone)]
pub struct AuditLog {
    path: PathBuf,
    records: Vec<AuditRecord>,
}

impl AuditLog {
    /// Open (or create) the audit log at `path`.
    pub fn open(path: &Path) -> Result<Self> {
        let mut records = Vec::new();
        if path.is_file() {
            let text = std::fs::read_to_string(path)
                .map_err(|error| NetError::State(error.to_string()))?;
            for (index, line) in text.lines().enumerate() {
                if line.trim().is_empty() {
                    continue;
                }
                let record: AuditRecord = serde_json::from_str(line).map_err(|error| {
                    NetError::State(format!("audit line {}: {error}", index + 1))
                })?;
                records.push(record);
            }
        }
        Ok(Self {
            path: path.to_path_buf(),
            records,
        })
    }

    /// Append a record (computing seq, prev and hash).
    #[allow(clippy::too_many_arguments)]
    pub fn append(
        &mut self,
        direction: &str,
        epoch: u64,
        principal: &str,
        capability: &str,
        op: &str,
        path: &str,
        decision: &Decision,
        now: u64,
    ) -> Result<()> {
        self.append_record(
            direction, epoch, principal, capability, op, path, decision, "", now,
        )
    }

    /// Append a record that crossed a federation peering: the peering record id is committed to
    /// the hash chain beside the roster epoch.
    #[allow(clippy::too_many_arguments)]
    pub fn append_peering(
        &mut self,
        direction: &str,
        epoch: u64,
        principal: &str,
        capability: &str,
        op: &str,
        path: &str,
        decision: &Decision,
        peering: &str,
        now: u64,
    ) -> Result<()> {
        self.append_record(
            direction, epoch, principal, capability, op, path, decision, peering, now,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn append_record(
        &mut self,
        direction: &str,
        epoch: u64,
        principal: &str,
        capability: &str,
        op: &str,
        path: &str,
        decision: &Decision,
        peering: &str,
        now: u64,
    ) -> Result<()> {
        let seq = self.records.len() as u64 + 1;
        let prev = self
            .records
            .last()
            .map(|record| record.hash.clone())
            .unwrap_or_default();
        let mut record = AuditRecord {
            seq,
            at: now,
            direction: direction.to_string(),
            epoch,
            principal: principal.to_string(),
            capability: capability.to_string(),
            op: op.to_string(),
            path: path.to_string(),
            decision: decision.label().to_string(),
            peering: peering.to_string(),
            prev,
            hash: String::new(),
        };
        record.hash = record_hash(&record);
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent).map_err(|error| NetError::State(error.to_string()))?;
        }
        let line =
            serde_json::to_string(&record).map_err(|error| NetError::State(error.to_string()))?;
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
            .map_err(|error| NetError::State(error.to_string()))?;
        use std::io::Write;
        writeln!(file, "{line}").map_err(|error| NetError::State(error.to_string()))?;
        self.records.push(record);
        Ok(())
    }

    /// Every record.
    pub fn records(&self) -> &[AuditRecord] {
        &self.records
    }

    /// Verify the hash chain.
    pub fn verify(&self) -> bool {
        let mut prev = String::new();
        for record in &self.records {
            if record.prev != prev || record_hash(record) != record.hash {
                return false;
            }
            prev = record.hash.clone();
        }
        true
    }

    /// The JSON shape (the tail of the log).
    pub fn to_json(&self, tail: usize) -> JsonValue {
        let start = self.records.len().saturating_sub(tail);
        json!({
            "count": self.records.len(),
            "verified": self.verify(),
            "records": self.records[start..],
        })
    }
}

/// The peers directory under a node state directory.
pub fn peers_dir(state_dir: &Path) -> PathBuf {
    state_dir.join("net").join("peers")
}

/// Load a peer's grants (`net/peers/<node>.toml`); absent file = no grants = default deny.
pub fn load_peer_grants(state_dir: &Path, node: &str) -> Result<PeerGrants> {
    let path = peers_dir(state_dir).join(format!("{node}.toml"));
    if !path.is_file() {
        return Ok(PeerGrants::default());
    }
    let text =
        std::fs::read_to_string(&path).map_err(|error| NetError::State(error.to_string()))?;
    toml::from_str(&text).map_err(|error| NetError::State(format!("{}: {error}", path.display())))
}

/// Save a peer's grants.
pub fn save_peer_grants(state_dir: &Path, node: &str, grants: &PeerGrants) -> Result<PathBuf> {
    let dir = peers_dir(state_dir);
    std::fs::create_dir_all(&dir).map_err(|error| NetError::State(error.to_string()))?;
    let path = dir.join(format!("{node}.toml"));
    let text = toml::to_string(grants).map_err(|error| NetError::State(error.to_string()))?;
    std::fs::write(&path, text).map_err(|error| NetError::State(error.to_string()))?;
    Ok(path)
}
