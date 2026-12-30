//! Leases (§16.6, §28.2): per-write-set tokens with TTL, renewal, release on expiry and a
//! monotonic fencing token; multi-key acquisition is atomic in strict `Ord` order.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

/// A canonical lease key (the write set lowered to comparable form, §28.2).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum LeaseKey {
    /// An existing file identified by `(st_dev, st_ino)`.
    File {
        /// Device id.
        dev: u64,
        /// Inode number.
        ino: u64,
    },
    /// A not-yet-existing file identified by its canonical parent directory + name.
    Pending {
        /// Canonical parent directory.
        parent: String,
        /// File name.
        name: String,
    },
    /// A canonical path prefix (a directory or subtree).
    Prefix(String),
    /// A package-manager operation key (e.g. `brew:jq`).
    Package(String),
    /// A container key.
    Container(String),
    /// A defaults domain.
    Defaults(String),
    /// A cell path.
    Cell(String),
}

impl LeaseKey {
    /// Lower a filesystem path to its canonical key: an existing object is `File` by
    /// `(dev, ino)` (`std::os::unix::fs::MetadataExt`); a missing file is `Pending` on its
    /// canonical parent.
    pub fn for_path(path: &Path) -> Result<LeaseKey, String> {
        match std::fs::metadata(path) {
            Ok(meta) => {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::MetadataExt;
                    Ok(LeaseKey::File {
                        dev: meta.dev(),
                        ino: meta.ino(),
                    })
                }
                #[cfg(not(unix))]
                {
                    let _ = meta;
                    Ok(LeaseKey::Prefix(path.to_string_lossy().to_string()))
                }
            }
            Err(_) => {
                let parent = path
                    .parent()
                    .map(|p| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf()))
                    .unwrap_or_default();
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default();
                Ok(LeaseKey::Pending {
                    parent: parent.to_string_lossy().to_string(),
                    name,
                })
            }
        }
    }

    /// A short printable label for presentation.
    pub fn label(&self) -> String {
        match self {
            LeaseKey::File { dev, ino } => format!("file:{dev}:{ino}"),
            LeaseKey::Pending { parent, name } => format!("path:{parent}/{name}"),
            LeaseKey::Prefix(prefix) => format!("prefix:{prefix}"),
            LeaseKey::Package(pkg) => format!("package:{pkg}"),
            LeaseKey::Container(c) => format!("container:{c}"),
            LeaseKey::Defaults(domain) => format!("defaults:{domain}"),
            LeaseKey::Cell(cell) => format!("cell:{cell}"),
        }
    }
}

/// A granted lease: token, holder, keys, TTL.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lease {
    /// The fencing token (monotonic, 1-based).
    pub token: u64,
    /// The contract holding the lease.
    pub contract_id: String,
    /// A human label for the holder.
    pub label: String,
    /// The keys the lease covers, sorted.
    pub keys: Vec<LeaseKey>,
    /// TTL in seconds.
    pub ttl_secs: u64,
    /// Expiry (unix seconds).
    pub expires_at: u64,
}

impl Lease {
    /// Seconds remaining at `now` (0 when expired).
    pub fn remaining(&self, now: u64) -> u64 {
        self.expires_at.saturating_sub(now)
    }

    /// Whether the lease is expired at `now`.
    pub fn is_expired(&self, now: u64) -> bool {
        now >= self.expires_at
    }
}

/// A conflict: the key that is held, by whom, for how long, and the holder's fencing token.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeaseConflict {
    /// The conflicting key.
    pub key: LeaseKey,
    /// The holder contract id.
    pub holder: String,
    /// The holder label.
    pub holder_label: String,
    /// Seconds remaining on the holder's lease.
    pub lease_remaining: u64,
    /// The holder's fencing token.
    pub fencing_token: u64,
}

/// The lease table: tokens, TTL expiry, multi-key atomic acquisition.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LeaseTable {
    leases: BTreeMap<u64, Lease>,
    next_token: u64,
}

impl LeaseTable {
    /// An empty lease table.
    pub fn new() -> Self {
        Self::default()
    }

    /// Acquire all `keys` atomically (sorted, deduplicated) for `contract_id`.
    ///
    /// A key held by another contract is a conflict and nothing is acquired. Keys held by the
    /// same contract are re-used (its own lease does not block it).
    pub fn acquire(
        &mut self,
        contract_id: &str,
        label: &str,
        keys: &[LeaseKey],
        ttl_secs: u64,
        now: u64,
    ) -> Result<Lease, LeaseConflict> {
        let mut sorted: Vec<LeaseKey> = keys.to_vec();
        sorted.sort();
        sorted.dedup();
        self.expire(now);
        for key in &sorted {
            if let Some(conflict) = self.conflict(key, contract_id, now) {
                return Err(conflict);
            }
        }
        self.next_token = self.next_token.saturating_add(1);
        let token = self.next_token;
        let lease = Lease {
            token,
            contract_id: contract_id.to_string(),
            label: label.to_string(),
            keys: sorted,
            ttl_secs,
            expires_at: now.saturating_add(ttl_secs),
        };
        self.leases.insert(token, lease.clone());
        Ok(lease)
    }

    /// Find a live lease on `key` held by a contract other than `contract_id`.
    pub fn conflict(&self, key: &LeaseKey, contract_id: &str, now: u64) -> Option<LeaseConflict> {
        for lease in self.leases.values() {
            if lease.is_expired(now) || lease.contract_id == contract_id {
                continue;
            }
            if lease.keys.iter().any(|held| held == key) {
                return Some(LeaseConflict {
                    key: key.clone(),
                    holder: lease.contract_id.clone(),
                    holder_label: lease.label.clone(),
                    lease_remaining: lease.remaining(now),
                    fencing_token: lease.token,
                });
            }
        }
        None
    }

    /// Renew a lease: extends the expiry to `now + ttl_secs` (defaults to its own TTL).
    pub fn renew(&mut self, token: u64, ttl_secs: Option<u64>, now: u64) -> bool {
        let Some(lease) = self.leases.get_mut(&token) else {
            return false;
        };
        if let Some(ttl) = ttl_secs {
            lease.ttl_secs = ttl;
        }
        lease.expires_at = now.saturating_add(lease.ttl_secs);
        true
    }

    /// Release a lease by token.
    pub fn release(&mut self, token: u64) -> Option<Lease> {
        self.leases.remove(&token)
    }

    /// Drop every lease expired at `now`; returns the dropped leases.
    pub fn expire(&mut self, now: u64) -> Vec<Lease> {
        let expired: Vec<u64> = self
            .leases
            .values()
            .filter(|lease| lease.is_expired(now))
            .map(|lease| lease.token)
            .collect();
        expired
            .iter()
            .filter_map(|token| self.leases.remove(token))
            .collect()
    }

    /// The live leases (optionally only those at `now`, after expiry).
    pub fn leases(&self, now: u64) -> Vec<Lease> {
        self.leases
            .values()
            .filter(|lease| !lease.is_expired(now))
            .cloned()
            .collect()
    }

    /// All leases regardless of expiry.
    pub fn all_leases(&self) -> Vec<Lease> {
        self.leases.values().cloned().collect()
    }

    /// The next fencing token that would be issued.
    pub fn next_token(&self) -> u64 {
        self.next_token
    }
}
