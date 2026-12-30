//! `codex-slots` — top-down grounding (§14.2–§14.6, §27.3; M8.5; ORD-151): the slot kinds,
//! the constraints (specificity, deny sets, inheritance, uniqueness) and the candidate index.

pub mod deny;
pub mod kind;
pub mod plan;
pub mod rank;

pub use deny::{DenySet, Effect, Excluded};
pub use kind::{Provenance, Slot, SlotKind, SlotType, SlotValue};
pub use plan::{Plan, Step, fill, plan, satisfiable};
pub use rank::{Candidate, CandidateIndex, MAX_SHOWN, Resolution, match_score};
