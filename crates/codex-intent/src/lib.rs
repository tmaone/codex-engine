//! `codex-intent` — the intent compiler (M6.5; ORD-152; spec §15.0–§15.10).
//!
//! A sentence becomes six fields (§15.3: goal, objects, destination, constraints, success,
//! report), the nouns are enumerated (never guessed), every verb resolves to a capability with
//! its licence shown as a column (§15.4, R105), a missing tool becomes an `ensure` step, the
//! plan is a typed DAG with argv arrays and per-step undo (§15.5), the dry-run names every
//! enumerated item set with the engine's own diff, the plan compiles to an M8.5 contract envelope
//! and executes through that one executor (§15.5, §16), the postconditions are verified against
//! the authority (a Photos library's own count, §15.6), and the whole thing is one transaction
//! `txn.<id>` (§15.9).

#![allow(clippy::module_name_repetitions)]

pub mod capability;
pub mod cell;
pub mod engine;
pub mod enumerate;
pub mod lease;
pub mod model;
pub mod plan;
pub mod run;
pub mod verify;

pub use capability::{
    Candidate, Capability, CapabilityState, InstallSpec, Registry, probe_in_path,
};
pub use cell::{FIELDS, IntentResolver, facet_for_field, field_value};
pub use engine::{Engine, IntentStore, Record, Txn, TxnState};
pub use enumerate::{EnumeratedItem, ItemSet, enumerate, now_unix};
pub use lease::{
    LEASE_TTL_SECS, LeaseBlock, LeaseBlock as LeaseConflictBlock, LeaseGrant, LeaseInfo,
    LeaseSource, LeaseTable, acquire_plan_lease, acquire_plan_lease_arbitrated,
    arbiter_socket_path, live_leases, plan_lease_keys, release_lease, release_lease_grant,
    renew_lease_grant,
};
pub use model::{
    Constraints, Fields, Goal, ObjectType, ObjectsQuery, Parsed, Postcondition, Question, parse,
};
pub use plan::{
    DryRun, ManagerInstall, Plan, Risk, Step, StepOp, StepPreview, UndoOp, build, compile_envelope,
    compile_nodes, dry_run, manager_install,
};
pub use run::{
    Outcome, RunOptions, StepOutcome, UndoOutcome, UndoReport, execute, execute_with,
    is_runner_step, undo,
};
pub use verify::{CheckOutcome, Verification, evaluate, photos_library_count, verify_plan};
