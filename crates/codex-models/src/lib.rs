//! `codex-models` — the model runtime (M3; T142; ORD-168; spec §30.1–§30.6, §30.11; M3-DoR D1,
//! D2, D7).
//!
//! One trait ([`ModelRuntime`]), one crate: the embedder contract as data with a stable
//! `contract_hash` ([`EmbedderContract`]), the CPU-only [`OrtEmbedder`] behind it (`ort`
//! 2.0.0-rc.15 pinned exact, bge-small-en-v1.5), lazy load on first embed with an idle unload
//! after five minutes, model-directory resolution with sha256 verification, and the hermetic
//! [`TinyEmbedder`] for tests. A missing or mismatched model file is a recorded degradation
//! (semantic off), never an error at startup. No CLI search, no semantic index yet (T143/T144).
//!
//! ```
//! use codex_models::{EmbedderContract, ModelRuntime, TinyEmbedder};
//! let embedder = TinyEmbedder::new();
//! let vectors = embedder.embed(&["hello"]).expect("embed");
//! assert_eq!(vectors[0].len(), EmbedderContract::bge_small_en_v1_5().dims);
//! ```

#![allow(clippy::module_name_repetitions)]

pub mod answers;
pub mod bench;
pub mod caps;
pub mod contract;
pub mod dir;
pub use codex_model_domain::domain;
pub use codex_model_domain::tune;
pub mod gate;
pub mod ort_embedder;
pub mod relocate;
pub mod root;
pub mod runtime;
pub mod tiny;
pub mod tokenizer;

pub use contract::{
    BGE_SMALL_ONNX_SHA256, DIMS, EmbedderContract, HARD_MAX_LENGTH, MAX_BATCH, MAX_LENGTH,
    PADDING_CLASS,
};
pub use dir::{
    MODEL_FILE, MODEL_SUBDIR, ModelDir, TOKENIZER_FILE, candidate_roots, resolve, resolve_env,
    sha256_file, verify_sha256,
};
pub use ort_embedder::{OrtConfig, OrtEmbedder, degrade_reason};
pub use relocate::{
    CopyReport, FetchReport, FileRow, MANIFEST_NAME, MANIFEST_VERSION, Manifest, PruneReport,
    STATE_ENTRIES, VerifyReport, artefact_files, copy_verified, fetch_into, load_manifest,
    matches_id, prune_root, verify_root, write_manifest,
};
pub use root::{
    ModelsRoot, RootSource, codex_home, config_file, config_models_dir, default_root, resolve_root,
    resolve_root_env, state_root,
};
pub use runtime::{
    Degrade, IDLE_UNLOAD_SECS, ModelError, ModelRuntime, RuntimeState, l2_norm, l2_normalise,
    quantise_int8, unix_secs,
};
pub use tiny::TinyEmbedder;
pub use tokenizer::{BertTokenizer, EncodedRow, SpecialIds};
