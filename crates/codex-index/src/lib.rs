//! `codex-index` — M2 discovery: foundations, node sources, and the lexical index.
//!
//! This crate holds the pieces the rest of M2 stands on:
//! - [`Card`] / [`MatchKind`] — the §25.1 hit structure (serde JSON; `hint` is a string for a
//!   human/model, never executed);
//! - [`PathDictionary`] — `paths.dict`, a sorted `Vec<String>` with prefix search and atomic
//!   0600 write / strict sorted read;
//! - [`fuzzy_match`] / [`FuzzyHit`] — nucleo fuzzy matching over the dictionary (§25.2);
//! - [`classify`] / [`QueryShape`] — query-shape detection (§25.3);
//! - [`IndexNode`] / [`NodeSource`] — the T121 enumerator record and sources:
//!   [`ConfigFileSource`] (fish/TOML/JSON through `codex-formats`, scrubbed), [`FnSource`]
//!   (`fn.user.*` from `codex-lang`'s registry), and the simple [`EnvSource`], [`BinSource`] and
//!   shallow [`FsRootSource`];
//! - [`IndexLayout`] / [`IndexMeta`] / [`IndexCounts`] — the cache layout and `meta.json`
//!   (§25.4, M2-DoR D7);
//! - [`build_index`] — the blue-green lexical index build (tantivy 0.27 schema in [`schema`]);
//! - [`lexical_search`] — the minimal T122 lexical seam (query parser boosts + top-k cards);
//! - [`recall`] / [`RecallOptions`] / [`RecallResult`] / [`card_for_path`] — the T123 recall
//!   router (literal path, fuzzy, lexical; merge; file collapse; hints) and `codex recall`.
//!
//! The semantic tier's dense sidecar lives in [`semantic`] (T143: vectors.bin 1-bit sign sidecar +
//! int8 codes, namespaced by contract hash, the `E_INDEX_VERSION` gate, blue-green flip/rollback);
//! RRF fusion and the reranker are T144/T145; the evaluation set is T124. Every index
//! chunk passes through the `codex-redact` `SecretScrubber` before tokenisation (P8;
//! T122/T124).

#![deny(missing_docs)]

pub mod build;
pub mod card;
pub mod cards;
pub mod config_source;
pub mod dict;
pub mod fn_source;
pub mod fuzzy;
pub mod hybrid;
pub mod layout;
pub mod lexical;
pub mod node;
pub mod query;
pub mod recall;
pub mod schema;
pub mod semantic;
pub mod simple;
mod value_util;

pub use build::{IndexStats, build_index};
pub use card::{Card, MatchKind};
pub use config_source::{
    ConfigFileSource, ROOT_WALK_MAX_DEPTH, ROOT_WALK_MAX_FILES, SourceDiagnostic,
};
pub use dict::{PathDictionary, UNSORTED_ERROR_CODE};
pub use fn_source::{FnSource, fn_signature};
pub use fuzzy::{FuzzyHit, fuzzy_match};
pub use hybrid::{
    ChosenMode, FETCH_MAX, FETCH_MIN, FETCH_PER_LIMIT, FusedId, HybridCard, HybridResult,
    Provenance, RRF_K, RecallMode, WEIGHT_DENSE, WEIGHT_FUZZY, WEIGHT_LEXICAL, decide, fetch_depth,
    hybrid_recall, path_dictionary, route, rrf_fuse, shape_name,
};
pub use layout::{EmbedModel, IndexCounts, IndexLayout, IndexMeta, built_at_now, tantivy_version};
pub use lexical::{
    BOOST_DESC, BOOST_KEY, BOOST_PACKAGE_DESC, BOOST_PATH, BOOST_PATH_SEGMENTS,
    BOOST_SOURCE_COMMENT, BOOST_VALUE_TEXT, lexical_search,
};
pub use node::{
    IndexNode, NodeSource, SECRET_PREVIEW, SOURCE_BIN, SOURCE_ENV, SOURCE_FS,
    VALUE_PREVIEW_MAX_CHARS, VALUE_TEXT_BIG_THRESHOLD, VALUE_TEXT_MAX_BYTES, cap_preview,
    cap_value_text, card_hash_prefix, hash_bytes,
};
pub use query::{QueryShape, classify, is_path_like};
pub use recall::{
    COLLAPSE_THRESHOLD, DEFAULT_LIMIT, DEFAULT_RECALL_LIMIT, RECALL_PREVIEW_MAX_CHARS,
    RecallOptions, RecallResult, RecallRoute, RouteTaken, card_for_path, hint_for, recall,
    recall_filtered,
};
pub use schema::{
    CHUNKER_VERSION, SCHEMA_VERSION, SchemaFields, build_schema, fields_of, schema_matches,
};
pub use simple::{BinSource, EnvSource, FS_ROOT_MAX_ENTRIES, FsRootSource};
