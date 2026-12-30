//! `codex-contract` — the execution contract between frontends and the daemon (§16; M8.5;
//! ORD-151): the envelope (§16.2), the node kinds (§16.3), the contract states (Skeleton,
//! Resolved, Anchored), the executor and its result chain (§16.8), and lease arbitration
//! (§16.6, §28.2).

#![allow(clippy::module_name_repetitions)]

pub mod arbiter;
pub mod envelope;
pub mod executor;
pub mod lease;
pub mod node;
pub mod result;
pub mod state;

pub use arbiter::{Admission, Arbiter, QueueView, QueuedContract, Submission};
pub use envelope::{
    Envelope, Mode, Priority, Report, Rollback, RollbackPolicy, RollbackStrategy, Verbosity, Wait,
};
pub use executor::{Executor, node_error_from_codex};
pub use lease::{Lease, LeaseConflict, LeaseKey, LeaseTable};
pub use node::{Join, Node, NodeKind, OnFail, validate_nodes};
pub use result::{
    Anchor, Event, Evidence, NodeError, NodeResult, NodeState, PostconditionResult, ResultChain,
    Summary,
};
pub use state::{ContractState, plan_hash};
