//! Arbitration (§16.6, §28.2): priority classes with fairness across sessions, FIFO within
//! class, idempotency dedupe, and the queue presentation fields for a blocked contract.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::envelope::Priority;
use crate::lease::{Lease, LeaseKey, LeaseTable};

/// One submission to the arbiter.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Submission {
    /// Contract id.
    pub contract_id: String,
    /// A human label.
    #[serde(default)]
    pub label: String,
    /// Sender.
    #[serde(default)]
    pub from: String,
    /// Session id.
    #[serde(default)]
    pub session: Option<String>,
    /// Priority class.
    #[serde(default)]
    pub priority: Priority,
    /// Idempotency key.
    #[serde(default)]
    pub idem_key: Option<String>,
    /// Lease keys the write set lowers to.
    #[serde(default)]
    pub keys: Vec<LeaseKey>,
    /// Lease TTL in seconds.
    #[serde(default = "default_ttl")]
    pub ttl_secs: u64,
    /// Submit time (unix seconds).
    #[serde(default)]
    pub submitted_at: u64,
    /// Graph epoch the contract was resolved at (for staleness).
    #[serde(default)]
    pub graph_epoch: Option<u64>,
}

fn default_ttl() -> u64 {
    300
}

impl Default for Submission {
    fn default() -> Self {
        Self {
            contract_id: String::new(),
            label: String::new(),
            from: String::new(),
            session: None,
            priority: Priority::default(),
            idem_key: None,
            keys: Vec::new(),
            ttl_secs: default_ttl(),
            submitted_at: 0,
            graph_epoch: None,
        }
    }
}

/// A queued contract.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QueuedContract {
    /// Contract id.
    pub contract_id: String,
    /// A human label.
    pub label: String,
    /// Sender.
    pub from: String,
    /// Session id.
    pub session: Option<String>,
    /// Priority class.
    pub priority: Priority,
    /// Idempotency key.
    pub idem_key: Option<String>,
    /// Lease keys.
    pub keys: Vec<LeaseKey>,
    /// TTL in seconds.
    pub ttl_secs: u64,
    /// Submit time.
    pub submitted_at: u64,
    /// Graph epoch at submit.
    pub graph_epoch: Option<u64>,
    /// Set when the graph epoch moved after the contract was queued (§15.5).
    pub stale: bool,
}

/// The presentation view of a blocked contract (§16.6).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QueueView {
    /// The blocked contract id.
    pub contract_id: String,
    /// The blocked contract label.
    pub label: String,
    /// Priority class.
    pub priority: Priority,
    /// The contract id of the holder.
    pub blocked_by: String,
    /// The key that is held.
    pub blocking_key: LeaseKey,
    /// The holder contract id.
    pub holder: String,
    /// The holder label.
    pub holder_label: String,
    /// Seconds remaining on the holder's lease.
    pub lease_remaining: u64,
    /// 1-based position in the queue.
    pub queue_position: usize,
}

/// The arbiter's verdict on a submission.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "admission", rename_all = "kebab-case")]
pub enum Admission {
    /// Admitted: a lease was granted.
    Running {
        /// The granted lease.
        lease: Lease,
    },
    /// Blocked: queued behind the holder.
    Queued(QueueView),
    /// A duplicate `idem_key` from the same sender within the window.
    Duplicate {
        /// The existing contract id.
        existing: String,
    },
    /// Rejected before queueing (a validation failure).
    Rejected {
        /// Why.
        reason: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct DedupeEntry {
    idem_key: String,
    from: String,
    contract_id: String,
    at: u64,
}

/// The contract arbiter: lease table + queue + idempotency window.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Arbiter {
    leases: LeaseTable,
    queue: Vec<QueuedContract>,
    dedupe: Vec<DedupeEntry>,
    dedupe_window_secs: u64,
}

impl Default for Arbiter {
    fn default() -> Self {
        Self::new()
    }
}

impl Arbiter {
    /// A fresh arbiter with a 300-second idempotency window.
    pub fn new() -> Self {
        Self {
            leases: LeaseTable::new(),
            queue: Vec::new(),
            dedupe: Vec::new(),
            dedupe_window_secs: 300,
        }
    }

    /// Override the idempotency window (seconds).
    pub fn with_dedupe_window(mut self, seconds: u64) -> Self {
        self.dedupe_window_secs = seconds;
        self
    }

    /// The lease table (read-only).
    pub fn leases(&self) -> &LeaseTable {
        &self.leases
    }

    /// The queue (read-only).
    pub fn queue(&self) -> &[QueuedContract] {
        &self.queue
    }

    /// Submit a contract: dedupe, then try to acquire its keys, else queue it.
    pub fn submit(&mut self, submission: Submission, now: u64) -> Admission {
        if let Some(key) = &submission.idem_key {
            self.dedupe
                .retain(|entry| now.saturating_sub(entry.at) < self.dedupe_window_secs);
            if let Some(existing) = self
                .dedupe
                .iter()
                .find(|entry| entry.idem_key == *key && entry.from == submission.from)
            {
                return Admission::Duplicate {
                    existing: existing.contract_id.clone(),
                };
            }
        }

        let label = if submission.label.is_empty() {
            submission.contract_id.clone()
        } else {
            submission.label.clone()
        };
        match self.leases.acquire(
            &submission.contract_id,
            &label,
            &submission.keys,
            submission.ttl_secs,
            now,
        ) {
            Ok(lease) => {
                self.record_dedupe(&submission, now);
                Admission::Running { lease }
            }
            Err(conflict) => {
                let queued = QueuedContract {
                    contract_id: submission.contract_id.clone(),
                    label,
                    from: submission.from.clone(),
                    session: submission.session.clone(),
                    priority: submission.priority,
                    idem_key: submission.idem_key.clone(),
                    keys: submission.keys.clone(),
                    ttl_secs: submission.ttl_secs,
                    submitted_at: submission.submitted_at.max(now),
                    graph_epoch: submission.graph_epoch,
                    stale: false,
                };
                if !self
                    .queue
                    .iter()
                    .any(|q| q.contract_id == queued.contract_id)
                {
                    self.queue.push(queued);
                }
                let position = self
                    .queue_order()
                    .iter()
                    .position(|id| id == &submission.contract_id)
                    .map(|index| index + 1)
                    .unwrap_or(1);
                let view = QueueView {
                    contract_id: submission.contract_id.clone(),
                    label: if submission.label.is_empty() {
                        submission.contract_id.clone()
                    } else {
                        submission.label.clone()
                    },
                    priority: submission.priority,
                    blocked_by: conflict.holder.clone(),
                    blocking_key: conflict.key,
                    holder: conflict.holder,
                    holder_label: conflict.holder_label,
                    lease_remaining: conflict.lease_remaining,
                    queue_position: position,
                };
                self.record_dedupe(&submission, now);
                Admission::Queued(view)
            }
        }
    }

    fn record_dedupe(&mut self, submission: &Submission, now: u64) {
        if let Some(key) = &submission.idem_key {
            self.dedupe.push(DedupeEntry {
                idem_key: key.clone(),
                from: submission.from.clone(),
                contract_id: submission.contract_id.clone(),
                at: now,
            });
        }
    }

    /// Queue ids in service order: highest priority first, FIFO within a class, then by
    /// submission time.
    pub fn queue_order(&self) -> Vec<String> {
        let mut ordered: Vec<&QueuedContract> = self.queue.iter().collect();
        ordered.sort_by(|a, b| {
            b.priority
                .rank()
                .cmp(&a.priority.rank())
                .then_with(|| a.submitted_at.cmp(&b.submitted_at))
                .then_with(|| a.contract_id.cmp(&b.contract_id))
        });
        ordered.into_iter().map(|q| q.contract_id.clone()).collect()
    }

    /// The current presentation view of the queue (blocked contracts with holder + lease).
    pub fn status(&self, now: u64) -> Vec<QueueView> {
        let order = self.queue_order();
        let mut views = Vec::new();
        for (index, contract_id) in order.iter().enumerate() {
            let Some(entry) = self.queue.iter().find(|q| &q.contract_id == contract_id) else {
                continue;
            };
            let key = entry
                .keys
                .iter()
                .find(|key| self.leases.conflict(key, &entry.contract_id, now).is_some())
                .cloned();
            let Some(key) = key else {
                continue;
            };
            let Some(conflict) = self.leases.conflict(&key, &entry.contract_id, now) else {
                continue;
            };
            views.push(QueueView {
                contract_id: entry.contract_id.clone(),
                label: entry.label.clone(),
                priority: entry.priority,
                blocked_by: conflict.holder.clone(),
                blocking_key: conflict.key,
                holder: conflict.holder,
                holder_label: conflict.holder_label,
                lease_remaining: conflict.lease_remaining,
                queue_position: index + 1,
            });
        }
        views
    }

    /// Live leases at `now`.
    pub fn live_leases(&self, now: u64) -> Vec<Lease> {
        self.leases.leases(now)
    }

    /// Release every lease held by `contract_id` (the contract finished or was cancelled).
    pub fn finish(&mut self, contract_id: &str) -> Vec<Lease> {
        let tokens: Vec<u64> = self
            .leases
            .all_leases()
            .into_iter()
            .filter(|lease| lease.contract_id == contract_id)
            .map(|lease| lease.token)
            .collect();
        let mut released = Vec::new();
        for token in tokens {
            if let Some(lease) = self.leases.release(token) {
                released.push(lease);
            }
        }
        released
    }

    /// Cancel a contract: removes a queued entry at once; a running contract's lease is
    /// released by the caller (`finish`). Returns whether anything was removed.
    pub fn cancel(&mut self, contract_id: &str) -> bool {
        let before = self.queue.len();
        self.queue.retain(|entry| entry.contract_id != contract_id);
        if self.queue.len() != before {
            return true;
        }
        !self.finish(contract_id).is_empty()
    }

    /// Mark queued contracts whose graph epoch is behind `current_epoch` as stale.
    pub fn mark_stale(&mut self, current_epoch: u64) -> Vec<String> {
        let mut stale = Vec::new();
        for entry in &mut self.queue {
            if let Some(epoch) = entry.graph_epoch
                && epoch < current_epoch
                && !entry.stale
            {
                entry.stale = true;
                stale.push(entry.contract_id.clone());
            }
        }
        stale
    }

    /// The queued entry for a contract id.
    pub fn queued(&self, contract_id: &str) -> Option<&QueuedContract> {
        self.queue
            .iter()
            .find(|entry| entry.contract_id == contract_id)
    }

    /// Try to promote queued contracts in service order, acquiring leases for those whose
    /// keys are now free. Returns the admissions granted (in queue order).
    pub fn promote(&mut self, now: u64) -> Vec<Admission> {
        let order = self.queue_order();
        let mut granted = Vec::new();
        for contract_id in order {
            let Some(entry) = self.queue.iter().find(|q| q.contract_id == contract_id) else {
                continue;
            };
            if entry.stale {
                continue;
            }
            match self.leases.acquire(
                &entry.contract_id,
                &entry.label,
                &entry.keys,
                entry.ttl_secs,
                now,
            ) {
                Ok(lease) => {
                    self.queue.retain(|q| q.contract_id != contract_id);
                    granted.push(Admission::Running { lease });
                }
                Err(_) => continue,
            }
        }
        granted
    }

    /// The oldest queued entry per priority class (for fairness introspection).
    pub fn head_by_priority(&self) -> BTreeMap<String, String> {
        let mut heads = BTreeMap::new();
        for contract_id in self.queue_order() {
            if let Some(entry) = self.queue.iter().find(|q| q.contract_id == contract_id) {
                let class = format!("{:?}", entry.priority).to_lowercase();
                heads.entry(class).or_insert(contract_id);
            }
        }
        heads
    }
}
