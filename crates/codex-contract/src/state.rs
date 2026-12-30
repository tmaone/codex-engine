//! Contract states (§16.2): `Skeleton` (unbound slots, cannot run), `Resolved` (all slots
//! grounded, `satisfiable` evaluated) and `Anchored` (plan hash + graph epoch bound; the only
//! form `mode: apply` accepts).

use serde::{Deserialize, Serialize};

use crate::envelope::Mode;
use crate::node::Node;

/// The state of a contract.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum ContractState {
    /// Nodes carry unbound slots; the contract cannot run.
    Skeleton,
    /// Every slot is grounded; the `satisfiable` claim is evaluated.
    Resolved,
    /// The plan hash and the graph epoch are bound to the contract.
    Anchored {
        /// blake3 (first 16 hex chars) of the canonical node JSON.
        plan_hash: String,
        /// The graph epoch the plan was anchored at (§9.2).
        graph_epoch: u64,
    },
}

impl ContractState {
    /// Whether `mode` may be sent at this state (§16.2).
    ///
    /// `check` is accepted at any state; `dry-run` requires `Resolved` or `Anchored`; `apply`
    /// requires `Anchored`.
    pub fn accepts(&self, mode: Mode) -> Result<(), String> {
        match (mode, self) {
            (Mode::Check, _) => Ok(()),
            (Mode::DryRun, ContractState::Skeleton) => {
                Err("a Skeleton contract cannot be sent: resolve the slots first".to_string())
            }
            (Mode::DryRun, _) => Ok(()),
            (Mode::Apply, ContractState::Anchored { .. }) => Ok(()),
            (Mode::Apply, _) => Err(
                "`mode: apply` accepts only an Anchored contract (plan hash + graph epoch)"
                    .to_string(),
            ),
        }
    }

    /// The state name as written in JSON.
    pub fn name(&self) -> &'static str {
        match self {
            ContractState::Skeleton => "skeleton",
            ContractState::Resolved => "resolved",
            ContractState::Anchored { .. } => "anchored",
        }
    }

    /// Bind a plan hash and graph epoch: `Resolved` → `Anchored`.
    pub fn anchor(&self, plan_hash: &str, graph_epoch: u64) -> Result<ContractState, String> {
        match self {
            ContractState::Skeleton => {
                Err("a Skeleton contract cannot be anchored before its slots resolve".to_string())
            }
            _ => Ok(ContractState::Anchored {
                plan_hash: plan_hash.to_string(),
                graph_epoch,
            }),
        }
    }
}

/// The plan hash of a node list: blake3 over the canonical JSON, first 16 hex chars.
pub fn plan_hash(nodes: &[Node]) -> String {
    let canonical = serde_json::to_string(nodes).unwrap_or_default();
    let digest = blake3::hash(canonical.as_bytes());
    digest.to_hex()[..16].to_string()
}
