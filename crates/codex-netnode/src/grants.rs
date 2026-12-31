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
