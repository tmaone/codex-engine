//! Intent leases (T170, convergence A; T180, ORD-176): the plan's write set compiled into an
//! arbiter-style lease with a TTL and a monotonic fencing token, so two concurrent intents
//! writing the same paths serialize — the second one is blocked until the first releases or its
//! lease expires.
//!
//! The lease keys are the destination paths the plan writes (`write:<path>`). The table lives in
//! the daemon when the daemon answers on `CODEX_SOCKET` (the cross-process arbiter: acquire,
//! renew, release, list — T180); when the daemon is unreachable the process-local table
//! (`LEASE_TABLE`) is the fallback and the grant is recorded `lease: "local"`.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::plan::{Plan, StepOp};

/// The default lease TTL in seconds (§28.2: a lease carries a TTL).
pub const LEASE_TTL_SECS: u64 = 120;

/// A held lease: the keys, the holder (a contract/intent id) and the fencing token.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeaseInfo {
    /// The monotonic fencing token (never reused; a stale holder cannot act past it).
    pub token: u64,
    /// The holder id (the contract / intent id that acquired the lease).
    pub holder: String,
    /// The leased keys (`write:<path>`), sorted.
    pub keys: Vec<String>,
    /// The TTL in seconds.
    pub ttl_secs: u64,
    /// When the lease was acquired (unix seconds).
    pub acquired_at: u64,
    /// When the lease expires (unix seconds; `acquired_at + ttl_secs`).
    pub expires_at: u64,
    /// The pid of the holder when the lease was granted by the daemon arbiter (T180).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pid: Option<u32>,
    /// The host the holder runs on (daemon arbiter leases only; T180).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
}

impl LeaseInfo {
    /// Whether the lease is still held at `now` (unix seconds).
    pub fn is_live(&self, now: u64) -> bool {
        now < self.expires_at
    }
}

/// A refused acquisition: another holder holds one of the keys.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeaseBlock {
    /// The holder that holds the conflicting lease.
    pub holder: String,
    /// The fencing token of the conflicting lease.
    pub token: u64,
    /// The keys that collide.
    pub keys: Vec<String>,
    /// When the conflicting lease expires (unix seconds).
    pub expires_at: u64,
    /// The holder's pid when the lease came from the daemon arbiter (T180).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pid: Option<u32>,
    /// The holder's host when the lease came from the daemon arbiter (T180).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
    /// The whole conflicting lease (boxed: the Err variant stays small).
    pub lease: Box<LeaseInfo>,
}

/// Where a lease was granted: the daemon arbiter or the process-local fallback table (T180).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LeaseSource {
    /// The daemon arbiter on the socket — cross-process.
    Daemon,
    /// The process-local table — the daemon was unreachable (or no daemon configured).
    Local,
}

impl LeaseSource {
    /// The name as recorded (`daemon` / `local`).
    pub fn name(self) -> &'static str {
        match self {
            LeaseSource::Daemon => "daemon",
            LeaseSource::Local => "local",
        }
    }
}

/// A granted lease and the arbiter that granted it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeaseGrant {
    /// The lease.
    pub lease: LeaseInfo,
    /// Where it lives (daemon arbiter or process-local).
    pub source: LeaseSource,
}

/// A lease table: the live leases and the next fencing token. The daemon owns one per state root
/// (persisted so a restart never reuses a token); the process-local fallback is one per process.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LeaseTable {
    /// Held leases (expired ones are pruned on every operation).
    #[serde(default)]
    pub leases: Vec<LeaseInfo>,
    /// The next fencing token (monotonic; persisted by the daemon).
    #[serde(default = "first_token")]
    pub next_token: u64,
}

fn first_token() -> u64 {
    1
}

impl Default for LeaseTable {
    fn default() -> Self {
        LeaseTable {
            leases: Vec::new(),
            next_token: 1,
        }
    }
}

impl LeaseTable {
    /// Acquire a lease: `Ok(lease)` with the next fencing token, or `Err(block)` naming the
    /// holder that owns a colliding key. Expired leases are pruned first.
    pub fn acquire(
        &mut self,
        keys: &[String],
        holder: &str,
        ttl_secs: u64,
        pid: Option<u32>,
        host: Option<String>,
        now: u64,
    ) -> Result<LeaseInfo, LeaseBlock> {
        self.leases.retain(|lease| lease.is_live(now));
        for lease in &self.leases {
            let collide: Vec<String> = keys
                .iter()
                .filter(|key| lease.keys.contains(key))
                .cloned()
                .collect();
            if !collide.is_empty() {
                return Err(LeaseBlock {
                    holder: lease.holder.clone(),
                    token: lease.token,
                    keys: collide,
                    expires_at: lease.expires_at,
                    pid: lease.pid,
                    host: lease.host.clone(),
                    lease: Box::new(lease.clone()),
                });
            }
        }
        let token = self.next_token.max(1);
        self.next_token = token + 1;
        let lease = LeaseInfo {
            token,
            holder: holder.to_string(),
            keys: keys.to_vec(),
            ttl_secs,
            acquired_at: now,
            expires_at: now + ttl_secs,
            pid,
            host,
        };
        self.leases.push(lease.clone());
        Ok(lease)
    }

    /// Extend a held lease: `false` when the token is not held (expired or released).
    pub fn renew(&mut self, token: u64, ttl_secs: Option<u64>, now: u64) -> bool {
        self.leases.retain(|lease| lease.is_live(now));
        let Some(lease) = self.leases.iter_mut().find(|lease| lease.token == token) else {
            return false;
        };
        if let Some(ttl) = ttl_secs {
            lease.ttl_secs = ttl;
        }
        lease.acquired_at = now;
        lease.expires_at = now + lease.ttl_secs;
        true
    }

    /// Release a lease by token; `None` when it was not held (idempotent).
    pub fn release(&mut self, token: u64) -> Option<LeaseInfo> {
        let index = self.leases.iter().position(|lease| lease.token == token)?;
        Some(self.leases.remove(index))
    }

    /// The live leases at `now` (prunes the expired ones).
    pub fn live(&mut self, now: u64) -> Vec<LeaseInfo> {
        self.leases.retain(|lease| lease.is_live(now));
        self.leases.clone()
    }
}

fn table() -> &'static Mutex<LeaseTable> {
    static TABLE: OnceLock<Mutex<LeaseTable>> = OnceLock::new();
    TABLE.get_or_init(|| Mutex::new(LeaseTable::default()))
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// The lease keys of a plan: every destination path the plan writes — the plan destination and
/// any `dst` / `out` / `dir` argument of a move, copy, transform or mkdir step. A plan with no
/// writes has no keys (and takes no lease).
pub fn plan_lease_keys(plan: &Plan) -> Vec<String> {
    let mut keys: BTreeSet<String> = BTreeSet::new();
    if let Some(destination) = &plan.destination {
        keys.insert(format!("write:{destination}"));
    }
    for step in &plan.steps {
        if !matches!(
            step.op,
            StepOp::Move | StepOp::Copy | StepOp::Transform | StepOp::Mkdir
        ) {
            continue;
        }
        for field in ["dst", "out", "dir", "dest"] {
            if let Some(value) = step.args.get(field).and_then(|value| value.as_str()) {
                keys.insert(format!("write:{value}"));
            }
        }
    }
    keys.into_iter().collect()
}

/// Acquire a lease for `plan`'s write set from the process-local table: `Ok(lease)` with a fresh
/// fencing token, or `Err(block)` naming the holder that currently owns a colliding key. Expired
/// leases are pruned first, so a crashed holder blocks for at most its TTL.
pub fn acquire_plan_lease(
    plan: &Plan,
    holder: &str,
    ttl_secs: u64,
) -> Result<LeaseInfo, LeaseBlock> {
    let keys = plan_lease_keys(plan);
    let now = now_secs();
    let mut guard = table().lock().unwrap_or_else(|error| error.into_inner());
    guard.acquire(&keys, holder, ttl_secs, None, None, now)
}

/// Release a process-local lease by its fencing token; a token that is not held is ignored
/// (idempotent).
pub fn release_lease(token: u64) {
    let mut guard = table().lock().unwrap_or_else(|error| error.into_inner());
    let _ = guard.release(token);
}

/// The number of live leases in the process-local table (for tests and `intent.lease`
/// inspection).
pub fn live_leases() -> usize {
    let now = now_secs();
    let mut guard = table().lock().unwrap_or_else(|error| error.into_inner());
    guard.leases.retain(|lease| lease.is_live(now));
    guard.leases.len()
}

// ---- the daemon arbiter client seam (T180, §28.2) --------------------------------------------

fn env_nonempty(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|value| !value.is_empty())
}

/// The socket the daemon arbiter listens on: `CODEX_SOCKET`, else the §18.3 default path.
pub fn arbiter_socket_path() -> Option<PathBuf> {
    if let Some(path) = env_nonempty("CODEX_SOCKET") {
        return Some(PathBuf::from(path));
    }
    let home = env_nonempty("HOME").map(PathBuf::from)?;
    #[cfg(target_os = "macos")]
    {
        Some(home.join("Library/Runtime/codex/daemon.sock"))
    }
    #[cfg(not(target_os = "macos"))]
    {
        if let Some(runtime) = env_nonempty("XDG_RUNTIME_DIR") {
            return Some(PathBuf::from(runtime).join("codex/daemon.sock"));
        }
        let state = env_nonempty("CODEX_STATE_DIR")
            .map(PathBuf::from)
            .or_else(|| {
                env_nonempty("XDG_STATE_HOME").map(|state| PathBuf::from(state).join("codex"))
            })
            .unwrap_or_else(|| home.join(".local/state/codex"));
        Some(state.join("run/daemon.sock"))
    }
}

/// One request/response line on the daemon socket. `None` when the daemon is unreachable or the
/// reply is not JSON — the caller falls back to the process-local table.
fn arbiter_call(request: &Value) -> Option<Value> {
    #[cfg(unix)]
    {
        use std::io::{BufRead, BufReader, Write};
        let path = arbiter_socket_path()?;
        let mut stream = std::os::unix::net::UnixStream::connect(path).ok()?;
        let _ = stream.set_read_timeout(Some(Duration::from_millis(2000)));
        let _ = stream.set_write_timeout(Some(Duration::from_millis(2000)));
        let line = format!("{}\n", request);
        stream.write_all(line.as_bytes()).ok()?;
        stream.flush().ok()?;
        let mut reply = String::new();
        BufReader::new(stream).read_line(&mut reply).ok()?;
        serde_json::from_str::<Value>(&reply).ok()
    }
    #[cfg(not(unix))]
    {
        let _ = request;
        None
    }
}

/// Acquire the plan's lease from the daemon arbiter when it answers; otherwise from the
/// process-local table, recorded as [`LeaseSource::Local`]. A collision is a [`LeaseBlock`] from
/// whichever table held the conflicting lease.
pub fn acquire_plan_lease_arbitrated(
    plan: &Plan,
    holder: &str,
    ttl_secs: u64,
) -> Result<LeaseGrant, LeaseBlock> {
    let keys = plan_lease_keys(plan);
    if keys.is_empty() {
        let lease = acquire_plan_lease(plan, holder, ttl_secs)?;
        return Ok(LeaseGrant {
            lease,
            source: LeaseSource::Local,
        });
    }
    if let Some(reply) = arbiter_call(&json!({
        "op": "lease.acquire",
        "keys": keys,
        "holder": holder,
        "ttl_secs": ttl_secs,
        "pid": std::process::id(),
    })) {
        if reply.get("ok").and_then(Value::as_bool) == Some(true) {
            if let Some(lease) = reply
                .get("lease")
                .and_then(|value| serde_json::from_value::<LeaseInfo>(value.clone()).ok())
            {
                return Ok(LeaseGrant {
                    lease,
                    source: LeaseSource::Daemon,
                });
            }
        } else if let Some(blocked) = reply.get("blocked")
            && let Ok(block) = serde_json::from_value::<LeaseBlock>(blocked.clone())
        {
            return Err(block);
        }
    }
    let lease = acquire_plan_lease(plan, holder, ttl_secs)?;
    Ok(LeaseGrant {
        lease,
        source: LeaseSource::Local,
    })
}

/// Release a granted lease through the arbiter that granted it (daemon socket or local table).
pub fn release_lease_grant(grant: &LeaseGrant) {
    match grant.source {
        LeaseSource::Daemon => {
            let _ = arbiter_call(&json!({"op": "lease.release", "token": grant.lease.token}));
        }
        LeaseSource::Local => release_lease(grant.lease.token),
    }
}

/// Renew a granted lease's TTL through the arbiter that granted it; `false` when it is gone.
pub fn renew_lease_grant(grant: &LeaseGrant, ttl_secs: u64) -> bool {
    match grant.source {
        LeaseSource::Daemon => arbiter_call(&json!({
            "op": "lease.renew",
            "token": grant.lease.token,
            "ttl_secs": ttl_secs,
        }))
        .and_then(|reply| reply.get("ok").and_then(Value::as_bool))
        .unwrap_or(false),
        LeaseSource::Local => {
            let now = now_secs();
            let mut guard = table().lock().unwrap_or_else(|error| error.into_inner());
            guard.renew(grant.lease.token, Some(ttl_secs), now)
        }
    }
}
