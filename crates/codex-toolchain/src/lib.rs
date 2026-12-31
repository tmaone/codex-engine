//! `codex-toolchain` — toolchains and grounding (M6.7; ORD-153; spec §11.1–§11.6).
//!
//! A toolchain is a named, ordered set of enablement layers (`system`, `package`, `baseline`,
//! extension families) with a canonical id (§11.2) and `toolchain.<id>` cells (§11.1); capability
//! providers are aggregated across the layers (§11.3); the grounding layer turns a tool into a
//! `tool.<bin>` card whose every field carries provenance, confidence and the source span the
//! value was sliced from, deterministically first (§11.4); cards accumulate and are invalidated by
//! mtime (§11.5); every acquire is an artifact record and `gc` removes exactly what this program
//! installed (§11.6).

#![allow(clippy::module_name_repetitions)]

pub mod ground;
pub mod id;
pub mod model;
pub mod resolver;

pub use ground::{
    CardStore, Confidence, Field, OptionField, Probe, Proposal, SYSTEM_PROBE_TOOLS, SourceRef,
    SystemProbe, ToolCard, available_on, content_hash, extract, ground, ground_cached,
    host_baseline, probe_from_dir, probe_live, probe_on_path, probe_system, sections,
    slice_proposal,
};
pub use id::{Arch, Distro, Pkg, Platform, ToolchainId};
pub use model::{
    Artifact, ArtifactStore, BASELINE_TOOLS, Event, Families, Family, GcOutcome, GcPlan, Layer,
    LayerKind, Lock, LockEntry, Provider, SYSTEM_TOOLS, Toolchain, ToolchainStore, capability_of,
    gc_apply, gc_plan, now_unix, on_path, protected_path,
};
pub use resolver::{ToolResolver, ToolchainResolver};
