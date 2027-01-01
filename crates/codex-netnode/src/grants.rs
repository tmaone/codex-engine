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
    /// Delegation provenance (ORD-208 / T212): the delegation id that created this grant (absent
    /// = a direct grant written by the node's operator).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub via: Option<String>,
    /// Delegation provenance (ORD-208 / T212): the chain of node ids from the root grant holder
    /// down to this grant's delegator (empty for a direct grant).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub chain: Vec<String>,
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

/// Evaluate a peer's grants and report the delegation chain of the grant that decided: default
/// deny; a grant matches on capability, user and expiry; a path outside `roots` is a
/// `NeedsConfirm` when the grant says `confirm = "outside_roots"`, otherwise the grant does not
/// cover the path. The chain is empty for a direct grant and `[A, …]` for a delegated one
/// (ORD-208 / T212: a delegated grant carries the chain of its delegators).
pub fn evaluate_with_chain(
    grants: &PeerGrants,
    capability: &str,
    path: &str,
    user: &str,
    now: u64,
) -> (Decision, Vec<String>) {
    let mut confirm: Option<(String, Vec<String>)> = None;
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
            return (Decision::Allow, grant.chain.clone());
        }
        if grant.confirm.as_deref() == Some("outside_roots") {
            confirm = Some((
                format!("`{path}` is outside the granted roots for `{capability}`"),
                grant.chain.clone(),
            ));
        }
    }
    match confirm {
        Some((message, chain)) => (Decision::NeedsConfirm(message), chain),
        None => (
            Decision::Deny(format!(
                "no grant for capability `{capability}` on `{path}` for user `{user}`"
            )),
            Vec::new(),
        ),
    }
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
    evaluate_with_chain(grants, capability, path, user, now).0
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
    /// The delegation chain of the grant that decided (comma-joined node ids, empty for a direct
    /// grant; ORD-208 / T212: every hop of a handed-off capability is audited).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub chain: String,
    /// The previous record's hash (empty for the first).
    pub prev: String,
    /// blake3 (hex, 32 chars) over prev + DRISL(record without hash).
    pub hash: String,
}

fn record_hash(record: &AuditRecord) -> String {
    let mut entries = vec![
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
    ];
    // the chain rides the hash only when present, so a log written before the chain existed
    // (T212) still verifies byte for byte
    if !record.chain.is_empty() {
        entries.push(("chain", Value::text(record.chain.clone())));
    }
    entries.push(("prev", Value::text(record.prev.clone())));
    let value = Value::map(entries);
    let mut input = record.prev.as_bytes().to_vec();
    input.extend_from_slice(&drisl::encode(&value));
    blake3::hash(&input).to_hex()[..32].to_string()
}

/// The hash-chained audit log of one node.
///
/// Two write modes: immediate (each `append` opens, writes and closes — `AuditLog::open`) and
/// buffered (`AuditLog::open_buffered`: `append` queues the line and `flush` writes the whole
/// queue in one write with one `sync_data`, for a request that audits several times). The server
/// runs buffered and flushes once at the end of every request; `append_detached` is the
/// single-record fast path for a caller that only appends (the CLI's outbound audit) and must not
/// re-read and re-parse the whole log to find the chain head (T191).
#[derive(Debug, Clone)]
pub struct AuditLog {
    path: PathBuf,
    records: Vec<AuditRecord>,
    /// Lines appended but not yet written (buffered mode only).
    pending: Vec<String>,
    /// Queue appends and write them on `flush`.
    buffered: bool,
    /// Written since the last fsync (group commit).
    dirty: bool,
    /// When the last group-commit fsync happened.
    last_sync: Option<std::time::Instant>,
}

/// The group-commit window: at most one audit fsync per this interval (T191).
const GROUP_COMMIT: std::time::Duration = std::time::Duration::from_millis(50);

impl AuditLog {
    /// Open (or create) the audit log at `path`, writing every append immediately.
    pub fn open(path: &Path) -> Result<Self> {
        Self::open_with(path, false)
    }

    /// Open the log in buffered mode: `append` queues, `flush` writes the queue in one write and
    /// one fsync. Used by the node server (one flush per request).
    pub fn open_buffered(path: &Path) -> Result<Self> {
        Self::open_with(path, true)
    }

    fn open_with(path: &Path, buffered: bool) -> Result<Self> {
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
            pending: Vec::new(),
            buffered,
            dirty: false,
            last_sync: None,
        })
    }

    /// Lines queued but not yet written (buffered mode).
    pub fn pending(&self) -> usize {
        self.pending.len()
    }

    /// Write the queued lines in one append and one `sync_data`. No-op when nothing is queued.
    pub fn flush(&mut self) -> Result<()> {
        if self.pending.is_empty() {
            return Ok(());
        }
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent).map_err(|error| NetError::State(error.to_string()))?;
        }
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
            .map_err(|error| NetError::State(error.to_string()))?;
        use std::io::Write;
        let mut block = String::new();
        for line in &self.pending {
            block.push_str(line);
            block.push('\n');
        }
        file.write_all(block.as_bytes())
            .map_err(|error| NetError::State(error.to_string()))?;
        self.pending.clear();
        self.dirty = true;
        Ok(())
    }

    /// Group commit (T191): write the queue in one `write` and fsync at most once per
    /// [`GROUP_COMMIT`] — the first request after the interval pays the fsync, the ones inside
    /// the window do not, so a burst of remote ops is durable within 50 ms at one fsync instead of
    /// one fsync per op. Every record reaches the OS before the reply is sent.
    pub fn group_commit(&mut self) -> Result<()> {
        self.flush()?;
        if !self.dirty {
            return Ok(());
        }
        let due = self.last_sync.is_none_or(|at| at.elapsed() >= GROUP_COMMIT);
        if due {
            let file = std::fs::OpenOptions::new()
                .append(true)
                .open(&self.path)
                .map_err(|error| NetError::State(error.to_string()))?;
            let _ = file.sync_data();
            self.last_sync = Some(std::time::Instant::now());
            self.dirty = false;
        }
        Ok(())
    }

    /// Force the fsync now (shutdown, tests).
    pub fn sync(&mut self) -> Result<()> {
        self.flush()?;
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent).map_err(|error| NetError::State(error.to_string()))?;
        }
        let file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
            .map_err(|error| NetError::State(error.to_string()))?;
        let _ = file.sync_data();
        self.last_sync = Some(std::time::Instant::now());
        self.dirty = false;
        Ok(())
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
            direction, epoch, principal, capability, op, path, decision, "", "", now,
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
            direction, epoch, principal, capability, op, path, decision, peering, "", now,
        )
    }

    /// Append a record decided by a delegated grant: the chain of delegators is committed to the
    /// hash chain (ORD-208 / T212).
    #[allow(clippy::too_many_arguments)]
    pub fn append_chain(
        &mut self,
        direction: &str,
        epoch: u64,
        principal: &str,
        capability: &str,
        op: &str,
        path: &str,
        decision: &Decision,
        chain: &[String],
        now: u64,
    ) -> Result<()> {
        let joined = chain.join(",");
        self.append_record(
            direction, epoch, principal, capability, op, path, decision, "", &joined, now,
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
        chain: &str,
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
            chain: chain.to_string(),
            prev,
            hash: String::new(),
        };
        record.hash = record_hash(&record);
        let line =
            serde_json::to_string(&record).map_err(|error| NetError::State(error.to_string()))?;
        if self.buffered {
            self.pending.push(line);
        } else {
            write_line(&self.path, &line)?;
        }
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

/// Append one line to `path` (create + append), no fsync — the immediate-write path of
/// `AuditLog::append` and the detached single-record append.
fn write_line(path: &Path, line: &str) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| NetError::State(error.to_string()))?;
    }
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|error| NetError::State(error.to_string()))?;
    use std::io::Write;
    writeln!(file, "{line}").map_err(|error| NetError::State(error.to_string()))?;
    Ok(())
}

/// The last record of the log at `path`, read from the tail only (the last 16 KiB), `None` when
/// the file is absent or empty. A line longer than the tail window falls back to a full read.
fn last_record(path: &Path) -> Result<Option<AuditRecord>> {
    use std::io::{Read, Seek, SeekFrom};
    if !path.is_file() {
        return Ok(None);
    }
    let mut file = std::fs::File::open(path).map_err(|error| NetError::State(error.to_string()))?;
    let length = file
        .metadata()
        .map_err(|error| NetError::State(error.to_string()))?
        .len();
    let want = length.min(16 * 1024) as usize;
    if (want as u64) < length {
        file.seek(SeekFrom::End(-(want as i64)))
            .map_err(|error| NetError::State(error.to_string()))?;
    }
    let mut buffer = vec![0_u8; want];
    file.read_exact(&mut buffer)
        .map_err(|error| NetError::State(error.to_string()))?;
    let text = String::from_utf8_lossy(&buffer);
    let line = text
        .lines()
        .rev()
        .find(|line| !line.trim().is_empty())
        .unwrap_or("")
        .to_string();
    if line.is_empty() {
        return Ok(None);
    }
    // a line cut by the tail window: fall back to reading the whole file
    if (want as u64) < length && serde_json::from_str::<AuditRecord>(&line).is_err() {
        let full = AuditLog::open(path)?;
        return Ok(full.records.last().cloned());
    }
    let record: AuditRecord =
        serde_json::from_str(&line).map_err(|error| NetError::State(error.to_string()))?;
    Ok(Some(record))
}

/// Append one record to the audit log at `path` without opening the whole log: the chain head
/// (seq, prev hash) comes from the last line alone (T191 — the CLI's outbound audit appends per
/// remote op and used to re-read and re-parse the entire log each time).
#[allow(clippy::too_many_arguments)]
pub fn append_detached(
    path: &Path,
    direction: &str,
    epoch: u64,
    principal: &str,
    capability: &str,
    op: &str,
    key_path: &str,
    decision: &Decision,
    now: u64,
) -> Result<()> {
    let last = last_record(path)?;
    let seq = last.as_ref().map(|record| record.seq + 1).unwrap_or(1);
    let prev = last.map(|record| record.hash).unwrap_or_default();
    let mut record = AuditRecord {
        seq,
        at: now,
        direction: direction.to_string(),
        epoch,
        principal: principal.to_string(),
        capability: capability.to_string(),
        op: op.to_string(),
        path: key_path.to_string(),
        decision: decision.label().to_string(),
        peering: String::new(),
        chain: String::new(),
        prev,
        hash: String::new(),
    };
    record.hash = record_hash(&record);
    let line =
        serde_json::to_string(&record).map_err(|error| NetError::State(error.to_string()))?;
    write_line(path, &line)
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

// ---------------------------------------------------------------------------------------------
// Delegation — capability handoff (ORD-208 / T212, 2-R102 §3.3)
// ---------------------------------------------------------------------------------------------

/// A delegation: a peer holding a grant hands a scoped, revocable, lease-bound copy of it to a
/// third peer. The granted copy is materialized as a [`Grant`] in the delegate's grant file (with
/// `via` and `chain`), so the evaluation path is the ordinary one; the delegation record keeps
/// the lease, the chain and the revocation state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Delegation {
    /// The delegation id (`d-<8 hex>`); the handle `codex srv revoke <id>` takes.
    pub id: String,
    /// The srv entry the handle is for (`cpu`, `models`, …).
    pub srv: String,
    /// The capability handed over (the reduced scope).
    pub capability: String,
    /// The roots the handle is confined to (empty = the parent grant's roots; never wider).
    pub roots: Vec<String>,
    /// The delegator node id.
    pub from: String,
    /// The delegate node id.
    pub to: String,
    /// The chain of delegators from the root grant holder down to `from` (the audit shows it).
    pub chain: Vec<String>,
    /// The delegation the delegator itself used, when it delegated from a delegated grant.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    /// When the delegation was made (unix seconds).
    pub created: u64,
    /// The lease expiry (unix seconds).
    pub expires: u64,
    /// When it was revoked (absent = not revoked).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revoked: Option<u64>,
    /// Who revoked it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revoked_by: Option<String>,
}

/// The delegation store (`net/delegations.json`).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Delegations {
    /// The delegations.
    #[serde(default)]
    pub delegations: Vec<Delegation>,
}

/// The refusal of a delegation or revocation: a typed handoff error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HandoffError {
    /// The delegator does not hold the scope, or may not revoke (`E_GRANT_DENIED`).
    Denied(String),
    /// A malformed request, or a scope that would widen the delegator's grant (`E_INVALID`).
    Invalid(String),
    /// No such delegation (`E_NOT_FOUND`).
    NotFound(String),
}

impl HandoffError {
    /// The protocol error code.
    pub fn code(&self) -> &'static str {
        match self {
            HandoffError::Denied(_) => crate::protocol::E_GRANT_DENIED,
            HandoffError::Invalid(_) => crate::protocol::E_INVALID,
            HandoffError::NotFound(_) => crate::protocol::E_NOT_FOUND,
        }
    }

    /// The message.
    pub fn message(&self) -> &str {
        match self {
            HandoffError::Denied(message)
            | HandoffError::Invalid(message)
            | HandoffError::NotFound(message) => message,
        }
    }
}

/// The delegation store path under a node state directory.
pub fn delegations_path(state_dir: &Path) -> PathBuf {
    state_dir.join("net").join("delegations.json")
}

/// Load the delegation store (absent file = empty).
pub fn load_delegations(state_dir: &Path) -> Result<Delegations> {
    let path = delegations_path(state_dir);
    if !path.is_file() {
        return Ok(Delegations::default());
    }
    let text =
        std::fs::read_to_string(&path).map_err(|error| NetError::State(error.to_string()))?;
    serde_json::from_str(&text).map_err(|error| NetError::State(error.to_string()))
}

/// Save the delegation store.
pub fn save_delegations(state_dir: &Path, delegations: &Delegations) -> Result<PathBuf> {
    let path = delegations_path(state_dir);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| NetError::State(error.to_string()))?;
    }
    let text = serde_json::to_string_pretty(delegations)
        .map_err(|error| NetError::State(error.to_string()))?;
    std::fs::write(&path, text).map_err(|error| NetError::State(error.to_string()))?;
    Ok(path)
}

/// Whether a requested root lies under one of the parent roots.
fn root_under(root: &str, parent_roots: &[String]) -> bool {
    let path = root.trim_end_matches('/');
    parent_roots.iter().any(|parent| {
        let parent = parent.trim_end_matches('/');
        !parent.is_empty() && (path == parent || path.starts_with(&format!("{parent}/")))
    })
}

/// Whether the requested roots widen the parent grant's roots: a request that names no root
/// inherits the parent's roots (never `any`), so only a named root outside the parent's roots is
/// a widening.
pub fn roots_widen(requested: &[String], parent_roots: &[String]) -> bool {
    if parent_roots.is_empty() || requested.is_empty() {
        return false;
    }
    requested.iter().any(|root| !root_under(root, parent_roots))
}

/// The longest lease a delegation may carry (seconds).
pub const MAX_DELEGATION_TTL: u64 = 7 * 86_400;

/// Hand a scoped handle of `srv` from `from` to `to`: the capability must be covered by one of
/// `from`'s grants and the roots must not widen that grant; the grant is materialized for `to`
/// with a lease and the chain, and the delegation is recorded.
#[allow(clippy::too_many_arguments)]
pub fn delegate(
    state_dir: &Path,
    srv: &str,
    from: &str,
    to: &str,
    capability: &str,
    roots: &[String],
    ttl: u64,
    now: u64,
) -> std::result::Result<Delegation, HandoffError> {
    if srv.is_empty() || capability.is_empty() {
        return Err(HandoffError::Invalid(
            "a delegation names the srv entry and the capability".to_string(),
        ));
    }
    if to.is_empty() {
        return Err(HandoffError::Invalid(
            "a delegation needs the peer it goes to".to_string(),
        ));
    }
    if to == from {
        return Err(HandoffError::Invalid(
            "a delegation must go to another peer".to_string(),
        ));
    }
    if ttl == 0 {
        return Err(HandoffError::Invalid(
            "the lease must be at least 1 second".to_string(),
        ));
    }
    if crate::srv::find(srv).is_none() {
        return Err(HandoffError::NotFound(format!("no srv entry `{srv}`")));
    }
    let ttl = ttl.min(MAX_DELEGATION_TTL);
    let grants = load_peer_grants(state_dir, from)
        .map_err(|error| HandoffError::Invalid(error.to_string()))?;
    let mut parent: Option<&Grant> = None;
    for grant in &grants.grants {
        if !capability_matches(&grant.capability, capability) {
            continue;
        }
        if let Some(expires) = grant.expires
            && expires != 0
            && now > expires
        {
            continue;
        }
        if roots_widen(roots, &grant.roots) {
            continue;
        }
        parent = Some(grant);
        break;
    }
    let Some(parent) = parent else {
        // a widening request is named as such; the rest is a plain denial
        if grants
            .grants
            .iter()
            .any(|grant| capability_matches(&grant.capability, capability))
        {
            return Err(HandoffError::Denied(format!(
                "the delegation would widen `{from}`'s grant for `{capability}`: the roots must stay inside the granted roots"
            )));
        }
        return Err(HandoffError::Denied(format!(
            "`{from}` holds no grant for capability `{capability}`"
        )));
    };
    let effective_roots = if roots.is_empty() {
        parent.roots.clone()
    } else {
        roots.to_vec()
    };
    let chain: Vec<String> = parent
        .chain
        .iter()
        .cloned()
        .chain(std::iter::once(from.to_string()))
        .collect();
    let mut delegations =
        load_delegations(state_dir).map_err(|error| HandoffError::Invalid(error.to_string()))?;
    let seq = delegations.delegations.len() + 1;
    let digest = blake3::hash(format!("{srv}|{from}|{to}|{capability}|{now}|{seq}").as_bytes())
        .to_hex()
        .to_string();
    let id = format!("d-{}", &digest[..8]);
    let delegation = Delegation {
        id: id.clone(),
        srv: srv.to_string(),
        capability: capability.to_string(),
        roots: effective_roots.clone(),
        from: from.to_string(),
        to: to.to_string(),
        chain: chain.clone(),
        parent: parent.via.clone(),
        created: now,
        expires: now.saturating_add(ttl),
        revoked: None,
        revoked_by: None,
    };
    let mut child = load_peer_grants(state_dir, to)
        .map_err(|error| HandoffError::Invalid(error.to_string()))?;
    child.grants.push(Grant {
        capability: capability.to_string(),
        roots: effective_roots,
        user: default_user(),
        confirm: None,
        expires: Some(delegation.expires),
        classes: Vec::new(),
        max_concurrent: 0,
        ctx_max: 0,
        max_requests: 0,
        window_secs: 0,
        allow_remote_context: false,
        via: Some(id.clone()),
        chain,
    });
    save_peer_grants(state_dir, to, &child)
        .map_err(|error| HandoffError::Invalid(error.to_string()))?;
    delegations.delegations.push(delegation.clone());
    save_delegations(state_dir, &delegations)
        .map_err(|error| HandoffError::Invalid(error.to_string()))?;
    Ok(delegation)
}

/// Revoke a delegation (and every delegation derived from it) at once: the records are marked
/// revoked and the materialized grants are taken away from the delegates.
pub fn revoke(
    state_dir: &Path,
    id: &str,
    by: &str,
    now: u64,
) -> std::result::Result<Vec<Delegation>, HandoffError> {
    let mut delegations =
        load_delegations(state_dir).map_err(|error| HandoffError::Invalid(error.to_string()))?;
    let Some(target) = delegations
        .delegations
        .iter()
        .find(|delegation| delegation.id == id)
        .cloned()
    else {
        return Err(HandoffError::NotFound(format!("no delegation `{id}`")));
    };
    if by != target.from && by != target.to {
        return Err(HandoffError::Denied(format!(
            "only the delegator or the delegate may revoke `{id}`"
        )));
    }
    let mut ids = vec![id.to_string()];
    loop {
        let mut grew = false;
        for delegation in &delegations.delegations {
            if ids.contains(&delegation.id) {
                continue;
            }
            if delegation
                .parent
                .as_deref()
                .is_some_and(|parent| ids.iter().any(|ancestor| ancestor == parent))
            {
                ids.push(delegation.id.clone());
                grew = true;
            }
        }
        if !grew {
            break;
        }
    }
    let mut revoked: Vec<Delegation> = Vec::new();
    for delegation in &mut delegations.delegations {
        if ids.contains(&delegation.id) && delegation.revoked.is_none() {
            delegation.revoked = Some(now);
            delegation.revoked_by = Some(by.to_string());
            revoked.push(delegation.clone());
        }
    }
    save_delegations(state_dir, &delegations)
        .map_err(|error| HandoffError::Invalid(error.to_string()))?;
    for delegation in &revoked {
        let mut child = load_peer_grants(state_dir, &delegation.to)
            .map_err(|error| HandoffError::Invalid(error.to_string()))?;
        child
            .grants
            .retain(|grant| grant.via.as_deref() != Some(delegation.id.as_str()));
        save_peer_grants(state_dir, &delegation.to, &child)
            .map_err(|error| HandoffError::Invalid(error.to_string()))?;
    }
    Ok(revoked)
}

/// The JSON shape of a delegation: its `state` is `active`, `revoked` or `expired`.
pub fn delegation_json(delegation: &Delegation, now: u64) -> JsonValue {
    let state = if delegation.revoked.is_some() {
        "revoked"
    } else if now > delegation.expires {
        "expired"
    } else {
        "active"
    };
    json!({
        "id": delegation.id,
        "srv": delegation.srv,
        "capability": delegation.capability,
        "roots": delegation.roots,
        "from": delegation.from,
        "to": delegation.to,
        "chain": delegation.chain,
        "parent": delegation.parent,
        "created": delegation.created,
        "expires": delegation.expires,
        "revoked": delegation.revoked,
        "revoked_by": delegation.revoked_by,
        "state": state,
    })
}

#[cfg(test)]
mod handoff_tests {
    use super::*;

    fn grant(capability: &str, roots: &[&str]) -> Grant {
        Grant {
            capability: capability.to_string(),
            roots: roots.iter().map(|root| (*root).to_string()).collect(),
            user: "agent".to_string(),
            ..Grant::default()
        }
    }

    fn state_with_bob_grant() -> tempfile::TempDir {
        let dir = tempfile::tempdir().expect("tempdir");
        let grants = PeerGrants {
            grants: vec![grant("cpu.run", &["/w"]), grant("srv.read", &[])],
        };
        save_peer_grants(dir.path(), "bob", &grants).expect("save");
        dir
    }

    #[test]
    fn a_delegation_narrows_the_scope_and_revocation_takes_it_away_at_once() {
        let dir = state_with_bob_grant();
        let delegation = delegate(
            dir.path(),
            "cpu",
            "bob",
            "carol",
            "cpu.run",
            &["/w".to_string()],
            60,
            100,
        )
        .expect("delegate");
        assert!(delegation.id.starts_with("d-"), "{}", delegation.id);
        assert_eq!(delegation.chain, vec!["bob".to_string()]);
        assert_eq!(delegation.expires, 160);
        assert_eq!(delegation.srv, "cpu");

        // carol's grant file now carries the materialized grant with its provenance
        let carol = load_peer_grants(dir.path(), "carol").expect("carol");
        assert_eq!(carol.grants.len(), 1);
        assert_eq!(carol.grants[0].via.as_deref(), Some(delegation.id.as_str()));
        assert_eq!(carol.grants[0].chain, vec!["bob".to_string()]);
        assert_eq!(carol.grants[0].expires, Some(160));

        // the delegate may call while the lease holds; the chain comes back for the audit
        let (decision, chain) = evaluate_with_chain(&carol, "cpu.run", "/w/x", "agent", 120);
        assert_eq!(decision, Decision::Allow);
        assert_eq!(chain, vec!["bob".to_string()]);
        // outside the handed root it is refused
        let (outside, _) = evaluate_with_chain(&carol, "cpu.run", "/elsewhere", "agent", 120);
        assert!(matches!(outside, Decision::Deny(_)), "{outside:?}");
        // a capability bob did not hold (and so could not hand on) is not there
        let (other, _) = evaluate_with_chain(&carol, "cpu.read", "/w", "agent", 120);
        assert!(matches!(other, Decision::Deny(_)));

        // the lease expiry revokes the chain: the grant no longer decides
        let (expired, _) = evaluate_with_chain(&carol, "cpu.run", "/w", "agent", 161);
        assert!(matches!(expired, Decision::Deny(_)), "{expired:?}");

        // revocation takes the grant away at once
        let revoked = revoke(dir.path(), &delegation.id, "bob", 121).expect("revoke");
        assert_eq!(revoked.len(), 1);
        assert_eq!(revoked[0].revoked, Some(121));
        let carol = load_peer_grants(dir.path(), "carol").expect("carol");
        assert!(carol.grants.is_empty(), "the grant is gone: {carol:?}");
        let (after, _) = evaluate_with_chain(&carol, "cpu.run", "/w", "agent", 121);
        assert!(matches!(after, Decision::Deny(_)));
        let store = load_delegations(dir.path()).expect("delegations");
        assert_eq!(store.delegations[0].revoked_by.as_deref(), Some("bob"));
    }

    #[test]
    fn a_delegation_cannot_widen_the_scope_and_errors_are_typed() {
        let dir = state_with_bob_grant();
        // wider roots (any path) when bob is confined: naming a root outside his is a widening
        let widened = delegate(
            dir.path(),
            "cpu",
            "bob",
            "carol",
            "cpu.run",
            &["/".to_string()],
            60,
            100,
        )
        .expect_err("widening");
        assert!(matches!(widened, HandoffError::Denied(_)), "{widened:?}");
        assert!(widened.message().contains("widen"), "{}", widened.message());
        assert_eq!(widened.code(), crate::protocol::E_GRANT_DENIED);
        // naming no root inherits the delegator's roots — never "any"
        let inherits =
            delegate(dir.path(), "cpu", "bob", "erin", "cpu.run", &[], 60, 100).expect("inherit");
        assert_eq!(inherits.roots, vec!["/w".to_string()]);
        // a root outside bob's
        let outside = delegate(
            dir.path(),
            "cpu",
            "bob",
            "carol",
            "cpu.run",
            &["/".to_string()],
            60,
            100,
        )
        .expect_err("outside");
        assert!(matches!(outside, HandoffError::Denied(_)), "{outside:?}");
        // a capability bob does not hold
        let not_held = delegate(
            dir.path(),
            "cpu",
            "bob",
            "carol",
            "share.write",
            &[],
            60,
            100,
        )
        .expect_err("not held");
        assert!(matches!(not_held, HandoffError::Denied(_)), "{not_held:?}");
        assert!(
            not_held.message().contains("holds no grant"),
            "{}",
            not_held.message()
        );
        // a narrower root inside bob's is fine
        let narrow = delegate(
            dir.path(),
            "cpu",
            "bob",
            "carol",
            "cpu.run",
            &["/w/sub".to_string()],
            60,
            100,
        )
        .expect("narrow");
        assert_eq!(narrow.roots, vec!["/w/sub".to_string()]);
        // no roots named: the delegator's roots ride along, never "any"
        let inherited =
            delegate(dir.path(), "cpu", "bob", "dave", "cpu.run", &[], 60, 100).expect("inherited");
        assert_eq!(inherited.roots, vec!["/w".to_string()]);
        // malformed requests
        assert!(matches!(
            delegate(
                dir.path(),
                "cpu",
                "bob",
                "bob",
                "cpu.run",
                &["/w".to_string()],
                60,
                100
            ),
            Err(HandoffError::Invalid(_))
        ));
        assert!(matches!(
            delegate(
                dir.path(),
                "cpu",
                "bob",
                "carol",
                "cpu.run",
                &["/w".to_string()],
                0,
                100
            ),
            Err(HandoffError::Invalid(_))
        ));
        let unknown = delegate(
            dir.path(),
            "nope",
            "bob",
            "carol",
            "cpu.run",
            &["/w".to_string()],
            60,
            100,
        )
        .expect_err("unknown srv");
        assert!(matches!(unknown, HandoffError::NotFound(_)), "{unknown:?}");
        // revoking an unknown id
        assert!(matches!(
            revoke(dir.path(), "d-00000000", "bob", 100),
            Err(HandoffError::NotFound(_))
        ));
        // a stranger may not revoke
        let stranger = revoke(dir.path(), &narrow.id, "mallory", 100).expect_err("stranger");
        assert!(matches!(stranger, HandoffError::Denied(_)), "{stranger:?}");
    }

    #[test]
    fn a_chain_grows_hop_by_hop_and_revocation_cascades() {
        let dir = state_with_bob_grant();
        let first = delegate(
            dir.path(),
            "cpu",
            "bob",
            "carol",
            "cpu.run",
            &["/w".to_string()],
            600,
            100,
        )
        .expect("first hop");
        // carol delegates from her delegated grant (a sub-root of what she holds)
        let second = delegate(
            dir.path(),
            "cpu",
            "carol",
            "dave",
            "cpu.run",
            &["/w/sub".to_string()],
            300,
            110,
        )
        .expect("second hop");
        assert_eq!(
            second.chain,
            vec!["bob".to_string(), "carol".to_string()],
            "the chain grows"
        );
        assert_eq!(second.parent.as_deref(), Some(first.id.as_str()));
        // dave's grant carries the whole chain: the audit shows it
        let dave = load_peer_grants(dir.path(), "dave").expect("dave");
        let (decision, chain) = evaluate_with_chain(&dave, "cpu.run", "/w/sub/x", "agent", 120);
        assert_eq!(decision, Decision::Allow);
        assert_eq!(chain, vec!["bob".to_string(), "carol".to_string()]);
        // carol may not hand a root she does not hold
        let widened = delegate(
            dir.path(),
            "cpu",
            "carol",
            "erin",
            "cpu.run",
            &["/etc".to_string()],
            60,
            115,
        )
        .expect_err("widen");
        assert!(matches!(widened, HandoffError::Denied(_)), "{widened:?}");
        // revoking the first hop takes the second hop away too
        let revoked = revoke(dir.path(), &first.id, "bob", 130).expect("revoke");
        assert_eq!(revoked.len(), 2, "the cascade: {revoked:?}");
        assert!(
            load_peer_grants(dir.path(), "carol")
                .expect("carol")
                .grants
                .is_empty()
        );
        assert!(
            load_peer_grants(dir.path(), "dave")
                .expect("dave")
                .grants
                .is_empty()
        );
        let dave_after = load_peer_grants(dir.path(), "dave").expect("dave");
        let (after, _) = evaluate_with_chain(&dave_after, "cpu.run", "/w/sub/x", "agent", 130);
        assert!(matches!(after, Decision::Deny(_)), "{after:?}");
        // the chain is kept in the store for the record
        let store = load_delegations(dir.path()).expect("delegations");
        assert!(store.delegations.iter().all(|d| d.revoked == Some(130)));
    }

    #[test]
    fn the_audit_chain_verifies_with_and_without_a_delegation_chain() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("audit.jsonl");
        let mut log = AuditLog::open_buffered(&path).expect("open");
        let now = 100;
        log.append(
            "in",
            1,
            "bob",
            "cpu.run",
            "SESSION_OPEN",
            "/w",
            &Decision::Allow,
            now,
        )
        .expect("plain");
        log.append_chain(
            "in",
            1,
            "carol",
            "cpu.run",
            "SESSION_OPEN",
            "/w",
            &Decision::Allow,
            &["bob".to_string()],
            now,
        )
        .expect("chain");
        log.flush().expect("flush");
        assert!(log.verify(), "the log verifies");
        let json = log.to_json(10);
        let records = json["records"].as_array().expect("records");
        assert!(
            records[0].get("chain").is_none(),
            "a direct grant has no chain: {}",
            records[0]
        );
        assert_eq!(records[1]["chain"], "bob");
        // the chain is committed: tampering with it breaks verification
        let loaded = AuditLog::open(&path).expect("reload");
        assert!(loaded.verify(), "reloaded log verifies");
        assert_eq!(loaded.records()[1].chain, "bob");
        assert_eq!(loaded.records()[0].chain, "");
        let text = std::fs::read_to_string(&path).expect("read");
        std::fs::write(
            &path,
            text.replace("\"chain\":\"bob\"", "\"chain\":\"eve\""),
        )
        .expect("tamper");
        let tampered = AuditLog::open(&path).expect("reopen");
        assert!(!tampered.verify(), "a changed chain must not verify");
    }
}
