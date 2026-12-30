//! `codex-ground` — compiled seeds and the type universe (§13.1–§13.4; M8.0-DoR D1–D4;
//! ORD-142/T147).
//!
//! The crate embeds the merged type seed from repo-root `seed/types.json` (built by
//! `harvest/seed/build_types.py` from the committed source snapshots), exposes the
//! [`types::TypeRecord`] / [`types::ExtensionCandidate`] lookup model, content-before-name
//! [`recognition::recognize`] with a [`recognition::Probe`] seam, and the `seed@version`,
//! `seed@built`, `seed@refreshed` cells. No network happens here at build, test or run.
//!
//! The `type` and `seed` resolvers ([`types::TypeResolver`], [`types::SeedResolver`]) mount
//! into `codex_graph::Graph` so `codex get 'type."x.ts"'` and `codex get seed.version` use the
//! existing get path.

#![deny(missing_docs)]

pub mod recognition;
pub mod seed;
pub mod types;

pub use recognition::{Disagreement, FixtureProbe, HostProbe, Probe, Recognition, recognize};
pub use seed::{EMBEDDED_SEED_JSON, Seed, seed_version};
pub use types::{
    ExtensionCandidate, FilenameRule, MagicRule, SeedError, SeedResolver, SourceRef, TypeRecord,
    TypeResolver,
};
