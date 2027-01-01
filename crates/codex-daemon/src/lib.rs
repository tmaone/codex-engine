//! `codex-daemon` — the codex engine (ORD-195 / T199). The library holds the engine runtime
//! (`engine`); the `codexd` binary is its front: `codexd run` (the foreground engine a unit
//! supervises) and `codexd status` (one status query over the control socket).

#![allow(clippy::module_name_repetitions)]

pub mod engine;
pub mod verbs;
