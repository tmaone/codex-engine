//! Intent leases (T170, convergence A): the plan's write set compiled into an arbiter-style
//! lease with a TTL and a monotonic fencing token, so two concurrent intents writing the same
//! paths serialize — the second one is blocked until the first releases or its lease expires.
//!
//! The lease keys are the destination paths the plan writes (`write:<path>`); the lease table is
//! process-wide (`LEASE_TABLE`) so every intent run shares it.

use std::collections::BTreeSet;
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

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
    /// The whole conflicting lease (boxed: the Err variant stays small).
    pub lease: Box<LeaseInfo>,
}

struct Table {
    leases: Vec<LeaseInfo>,
    next_token: u64,
}

fn table() -> &'static Mutex<Table> {
    static TABLE: OnceLock<Mutex<Table>> = OnceLock::new();
    TABLE.get_or_init(|| {
        Mutex::new(Table {
            leases: Vec::new(),
            next_token: 1,
        })
    })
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

/// Acquire a lease for `plan`'s write set: `Ok(lease)` with a fresh fencing token, or
/// `Err(block)` naming the holder that currently owns a colliding key. Expired leases are pruned
/// first, so a crashed holder blocks for at most its TTL.
pub fn acquire_plan_lease(
    plan: &Plan,
    holder: &str,
    ttl_secs: u64,
) -> Result<LeaseInfo, LeaseBlock> {
    let keys = plan_lease_keys(plan);
    let now = now_secs();
    let mut guard = table().lock().unwrap_or_else(|error| error.into_inner());
    guard.leases.retain(|lease| lease.is_live(now));
    for lease in &guard.leases {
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
                lease: Box::new(lease.clone()),
            });
        }
    }
    let token = guard.next_token;
    guard.next_token += 1;
    let lease = LeaseInfo {
        token,
        holder: holder.to_string(),
        keys,
        ttl_secs,
        acquired_at: now,
        expires_at: now + ttl_secs,
    };
    guard.leases.push(lease.clone());
    Ok(lease)
}

/// Release a held lease by its fencing token; a token that is not held is ignored (idempotent).
pub fn release_lease(token: u64) {
    let mut guard = table().lock().unwrap_or_else(|error| error.into_inner());
    guard.leases.retain(|lease| lease.token != token);
}

/// The number of live leases in the table (for tests and `intent.lease` inspection).
pub fn live_leases() -> usize {
    let now = now_secs();
    let mut guard = table().lock().unwrap_or_else(|error| error.into_inner());
    guard.leases.retain(|lease| lease.is_live(now));
    guard.leases.len()
}
