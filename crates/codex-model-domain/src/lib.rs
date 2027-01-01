//! `codex-model-domain` — the `models` root domain's data and logic (§30.13–§30.16; T186,
//! SR-16 D258–D263, D265), split out of `codex-models` (T204 / ORD-200):
//!
//! the adopted roster (read-only seed, `data/roster.json`), enlisted models (this host, state
//! root), the five binding cells and their resolution, coverage, the host facts and the derived
//! tuning profile with its explanation. No model is loaded and nothing is measured here — the
//! ORT runtime, the tokenizer and the embedding paths stay in `codex-models`.
//!
//! `codex-models` re-exports this module as `codex_models::domain`; `codex-graph::ModelsResolver`
//! depends on this crate directly so the local read path does not link the embedder.

#![allow(clippy::module_name_repetitions)]

pub mod domain;
pub mod tune;
