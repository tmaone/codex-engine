//! The semantic tier's dense sidecar (M3-DoR D2, D3, D5; §25.4, §25.5; T143).
//!
//! - [`format`] — the `vectors.bin` layout (20-byte header, then per unit 48 sign bytes + 384
//!   int8 bytes for the shipped 384-dim contract) and `vectors.meta.json` ([`VectorMeta`]);
//! - [`scan`] — Hamming top-N (`N = min(8 * k, 1024, count)`) on the sign sidecar, rescored by
//!   int8 dot product, plus the uncapped `brute_force` reference;
//! - [`namespace`] — namespaces under `<index>/semantic/`, `refs/semantic` + `refs/semantic.prev`,
//!   the blue-green `flip_shadow` and `rollback` (N-1 kept, a rebuild never mutates the live one);
//! - [`gate`] — the `E_INDEX_VERSION` gate (contract hash, index schema version, format version)
//!   and [`semantic_query`], which answers `Degraded` rather than erroring when the embedder is off;
//! - [`build`] — the streaming build ([`build_semantic`]): batched encode, chunked append, a
//!   shadow self-check on a slice, then the flip;
//! - [`units`] — the unit corpora (`cards`: C0 `name — first sentence of synopsis`; `programs`).

pub mod build;
pub mod format;
pub mod gate;
pub mod namespace;
pub mod scan;
pub mod units;

pub use build::{EVAL_SLICE, SemanticBuildStats, build_semantic, canonical_order};
pub use format::{
    SEMANTIC_DIR_NAME, SEMANTIC_FORMAT_VERSION, VECTOR_HEADER_BYTES, VECTOR_MAGIC,
    VECTORS_FILE_NAME, VECTORS_META_FILE_NAME, VectorFile, VectorMeta, codes_for, encode_header,
    int8_code, read_meta, record_bytes, sign_bytes, sign_code, write_meta,
};
pub use gate::{
    REBUILD_COMMAND, SemanticQueryResult, SemanticQueryStatus, active_meta, check_namespace,
    namespace_meta, semantic_query,
};
pub use namespace::{
    FlipOutcome, Namespace, PREV_REF_FILE_NAME, REF_FILE_NAME, REFS_DIR_NAME, RollbackOutcome,
    SHADOW_PREFIX, active_name, discard_shadow, flip_shadow, namespace_dir, open_active,
    open_namespace, prev_ref_path, previous_name, ref_path, refs_dir, rollback, semantic_root,
    shadow_dir,
};
pub use scan::{
    CANDIDATES_PER_K, MAX_CANDIDATES, SemanticHit, brute_force, candidate_count, hamming,
    hamming_candidates, int8_dot, scan,
};
pub use units::{
    C0_SENTENCE_MAX, DEFAULT_UNITS_DIR, SemanticUnit, UNITS_DIR_ENV, UnitKind, c0_text,
    first_sentence, load_cards, load_programs, load_units, units_root,
};
