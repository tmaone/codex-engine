//! `codex-index` — M2 discovery foundations and the T121 node sources.
//!
//! This crate holds the pieces the rest of M2 stands on and **no tantivy and no semantic stage
//! yet**:
//! - [`Card`] / [`MatchKind`] — the §25.1 hit structure (serde JSON; `hint` is a string for a
//!   human/model, never executed);
//! - [`PathDictionary`] — `paths.dict`, a sorted `Vec<String>` with prefix search and atomic
//!   0600 write / strict sorted read;
//! - [`fuzzy_match`] / [`FuzzyHit`] — nucleo fuzzy matching over the dictionary (§25.2);
//! - [`classify`] / [`QueryShape`] — query-shape detection (§25.3);
//! - [`IndexNode`] / [`NodeSource`] — the T121 enumerator record and sources:
//!   [`ConfigFileSource`] (fish/TOML/JSON through `codex-formats`, scrubbed), [`FnSource`]
//!   (`fn.user.*` from `codex-lang`'s registry), and the simple [`EnvSource`], [`BinSource`] and
//!   shallow [`FsRootSource`].
//!
//! T122 adds the tantivy schema/index (lexical), T123 the recall engine and CLI; the semantic
//! tier, vectors, RRF and reranking are M3. Every index chunk passes through the `codex-redact`
//! `SecretScrubber` before tokenisation (P8; T122/T124).

#![deny(missing_docs)]

pub mod card;
pub mod config_source;
pub mod dict;
pub mod fn_source;
pub mod fuzzy;
pub mod node;
pub mod query;
pub mod simple;
mod value_util;

pub use card::{Card, MatchKind};
pub use config_source::{
    ConfigFileSource, ROOT_WALK_MAX_DEPTH, ROOT_WALK_MAX_FILES, SourceDiagnostic,
};
pub use dict::{PathDictionary, UNSORTED_ERROR_CODE};
pub use fn_source::{FnSource, fn_signature};
pub use fuzzy::{FuzzyHit, fuzzy_match};
pub use node::{
    IndexNode, NodeSource, SECRET_PREVIEW, SOURCE_BIN, SOURCE_ENV, SOURCE_FS,
    VALUE_PREVIEW_MAX_CHARS, VALUE_TEXT_BIG_THRESHOLD, VALUE_TEXT_MAX_BYTES, cap_preview,
    cap_value_text, card_hash_prefix, hash_bytes,
};
pub use query::{QueryShape, classify, is_path_like};
pub use simple::{BinSource, EnvSource, FS_ROOT_MAX_ENTRIES, FsRootSource};
