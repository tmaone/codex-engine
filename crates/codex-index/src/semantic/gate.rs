//! The semantic version gate and the dense query (M3-DoR D2, D3; §25.4).
//!
//! A query (or a build-time check) whose contract hash or index schema version does not match the
//! sidecar on disk is refused with `E_INDEX_VERSION`, naming both ids and the rebuild command.
//! A degraded (absent / unverified) embedder is not an error: the answer is `Degraded(reason)`
//! with no hits, and the lexical path is untouched.

use codex_models::ModelRuntime;
use codex_proto::{CodexError, ErrorCode, ErrorPayload};
use serde::{Deserialize, Serialize};

use crate::layout::IndexLayout;
use crate::schema::SCHEMA_VERSION;
use crate::semantic::format::{
    SEMANTIC_FORMAT_VERSION, VECTORS_FILE_NAME, VectorFile, VectorMeta, read_meta,
};
use crate::semantic::namespace::{Namespace, active_name, open_active, open_namespace};
use crate::semantic::scan::{SemanticHit, scan};

/// The rebuild command named by every gate refusal.
pub const REBUILD_COMMAND: &str = "codex graph index semantic-build";

/// The gate's verdict for an active namespace.
fn version_error(message: String) -> CodexError {
    CodexError::Coded(ErrorPayload::new(ErrorCode::IndexVersion, message))
}

/// Check one namespace's metadata against a query contract hash and the current index schema.
///
/// Refuses with `E_INDEX_VERSION` when the contract hash differs (naming both hashes), when the
/// index schema version or the semantic format version differs (naming both versions), or when
/// the descriptor is internally inconsistent. Both messages end with the rebuild command.
pub fn check_namespace(namespace: &Namespace, contract_hash: &str) -> Result<(), CodexError> {
    let meta = &namespace.meta;
    if meta.contract_hash != contract_hash {
        return Err(version_error(format!(
            "semantic namespace `{}` was built for contract {} and the query uses contract {} — rebuild with `{REBUILD_COMMAND}`",
            namespace.name, meta.contract_hash, contract_hash
        )));
    }
    if meta.contract.contract_hash() != meta.contract_hash {
        return Err(version_error(format!(
            "semantic namespace `{}` metadata is inconsistent: contract hashes to {} but records contract_hash {} — rebuild with `{REBUILD_COMMAND}`",
            namespace.name,
            meta.contract.contract_hash(),
            meta.contract_hash
        )));
    }
    if meta.schema_version != SCHEMA_VERSION || meta.format_version != SEMANTIC_FORMAT_VERSION {
        return Err(version_error(format!(
            "semantic namespace `{}` was built for index schema_version {} (semantic format {}), the index is schema_version {} (semantic format {}) — rebuild with `{REBUILD_COMMAND}`",
            namespace.name,
            meta.schema_version,
            meta.format_version,
            SCHEMA_VERSION,
            SEMANTIC_FORMAT_VERSION
        )));
    }
    if !meta.is_consistent() {
        return Err(version_error(format!(
            "semantic namespace `{}` descriptor is inconsistent (count {}, ids {}, digests {}) — rebuild with `{REBUILD_COMMAND}`",
            namespace.name,
            meta.count,
            meta.ids.len(),
            meta.text_digests.len()
        )));
    }
    let vectors = namespace.dir.join(VECTORS_FILE_NAME);
    if !vectors.is_file() {
        return Err(version_error(format!(
            "semantic namespace `{}` has no vectors at `{}` — rebuild with `{REBUILD_COMMAND}`",
            namespace.name,
            vectors.display()
        )));
    }
    Ok(())
}

/// The result status of a dense query.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum SemanticQueryStatus {
    /// The sidecar answered.
    Ready,
    /// The embedder is absent or degraded: no hits, the reason recorded (never an error).
    Degraded {
        /// Why the semantic tier is off.
        reason: String,
    },
}

/// The answer of a dense query.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SemanticQueryResult {
    /// Whether the sidecar answered or the embedder was degraded.
    pub status: SemanticQueryStatus,
    /// The dense hits (empty when degraded).
    pub hits: Vec<SemanticHit>,
    /// The namespace that answered, if one is active.
    pub namespace: Option<String>,
    /// The contract hash the query used.
    pub contract_hash: String,
    /// How many candidates were scored in stage two (`N = min(8 * k, 1024, count)`).
    pub candidates: usize,
    /// The number of units in the namespace.
    pub count: usize,
}

/// A dense query over the active sidecar: embed `query` under the runtime's contract, gate on
/// contract hash and schema version, scan with `k` requested results.
///
/// A degraded runtime answers `Degraded` (no error); a contract or schema mismatch is
/// `E_INDEX_VERSION`; no active namespace is `E_NOT_FOUND` naming the rebuild command.
pub fn semantic_query(
    layout: &IndexLayout,
    runtime: &dyn ModelRuntime,
    query: &str,
    k: usize,
) -> Result<SemanticQueryResult, CodexError> {
    let contract_hash = runtime.contract_hash();
    if let Some(degrade) = runtime.degradation() {
        return Ok(SemanticQueryResult {
            status: SemanticQueryStatus::Degraded {
                reason: degrade.reason,
            },
            hits: Vec::new(),
            namespace: active_name(layout),
            contract_hash,
            candidates: 0,
            count: 0,
        });
    }
    let active = open_active(layout)?.ok_or_else(|| {
        CodexError::Coded(ErrorPayload::new(
            ErrorCode::NotFound,
            format!("no active semantic namespace — build one with `{REBUILD_COMMAND}`"),
        ))
    })?;
    check_namespace(&active, &contract_hash)?;
    let file = VectorFile::open(&active.dir.join(VECTORS_FILE_NAME))?;
    if file.count != active.meta.count || file.dims != active.meta.dims {
        return Err(version_error(format!(
            "semantic namespace `{}` vectors file ({} units × {} dims) does not match its metadata ({} × {}) — rebuild with `{REBUILD_COMMAND}`",
            active.name, file.count, file.dims, active.meta.count, active.meta.dims
        )));
    }
    let text = format!("{}{}", active.meta.contract.query_prefix, query);
    let vectors = runtime.embed(&[text.as_str()]).map_err(|error| {
        CodexError::Coded(ErrorPayload::new(
            ErrorCode::Unavailable,
            format!("cannot embed the query: {error}"),
        ))
    })?;
    let Some(query_vector) = vectors.first() else {
        return Err(CodexError::Coded(ErrorPayload::new(
            ErrorCode::Validation,
            "the embedder returned no vector for the query",
        )));
    };
    if query_vector.len() != file.dims {
        return Err(version_error(format!(
            "the query vector is {} dims, the namespace is {} dims — rebuild with `{REBUILD_COMMAND}`",
            query_vector.len(),
            file.dims
        )));
    }
    let (hits, candidates) = scan(&file, &active.meta.ids, query_vector, k);
    Ok(SemanticQueryResult {
        status: SemanticQueryStatus::Ready,
        hits,
        namespace: Some(active.name),
        contract_hash,
        candidates,
        count: file.count,
    })
}

/// Read the active namespace's metadata without gating (a status view).
pub fn active_meta(layout: &IndexLayout) -> Result<Option<Namespace>, CodexError> {
    open_active(layout)
}

/// Read a specific namespace's metadata (a status view).
pub fn namespace_meta(layout: &IndexLayout, name: &str) -> Result<VectorMeta, CodexError> {
    open_namespace(layout, name).map(|namespace| namespace.meta)
}

/// Read a specific namespace's metadata directly from its directory (used by tests and tools).
pub fn read_namespace_meta(dir: &std::path::Path) -> Result<VectorMeta, CodexError> {
    read_meta(dir)
}
