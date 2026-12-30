//! `codex-index` — M2 discovery foundations (T120).
//!
//! This crate starts with the pieces the rest of M2 stands on and **no tantivy and no semantic
//! stage yet**:
//! - [`Card`] / [`MatchKind`] — the §25.1 hit structure (serde JSON; `hint` is a string for a
//!   human/model, never executed);
//! - [`PathDictionary`] — `paths.dict`, a sorted `Vec<String>` with prefix search and atomic
//!   0600 write / strict sorted read;
//! - [`fuzzy_match`] / [`FuzzyHit`] — nucleo fuzzy matching over the dictionary (§25.2);
//! - [`classify`] / [`QueryShape`] — query-shape detection (§25.3).
//!
//! T121 adds the node source, T122 the tantivy schema/index (lexical), T123 the recall engine and
//! CLI; the semantic tier, vectors, RRF and reranking are M3. Every index chunk will pass through
//! the `codex-redact` `SecretScrubber` before tokenisation (P8; T122/T124).

#![deny(missing_docs)]

mod card;
mod dict;
mod fuzzy;
mod query;

pub use card::{Card, MatchKind};
pub use dict::{PathDictionary, UNSORTED_ERROR_CODE};
pub use fuzzy::{FuzzyHit, fuzzy_match};
pub use query::{QueryShape, classify, is_path_like};
