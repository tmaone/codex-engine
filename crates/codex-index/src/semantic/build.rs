//! The streaming semantic build and the shadow evaluation (M3-DoR D3, D5).
//!
//! `build_semantic` encodes the units in batches of the contract's batch size, writes
//! `vectors.bin` and `vectors.meta.json` into `.shadow-<contract_hash>`, evaluates the shadow on a
//! small slice (the units' own int8 vectors must retrieve themselves at rank 1) and only then
//! flips the namespace into place. The live namespace is never written to. Unit order is sorted by
//! id inside the build, so the same units always encode to the same bytes.

use std::fs;
use std::io::Write;
use std::path::Path;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use codex_models::ModelRuntime;
use codex_proto::{CodexError, ErrorCode, ErrorPayload};
use serde::{Deserialize, Serialize};

use crate::layout::{IndexLayout, built_at_now, ensure_private_dir, io_error, write_private_file};
use crate::schema::SCHEMA_VERSION;
use crate::semantic::format::{
    SEMANTIC_FORMAT_VERSION, VECTORS_FILE_NAME, VECTORS_META_FILE_NAME, VectorFile, VectorMeta,
    codes_for, encode_header, sign_bytes, write_meta,
};
use crate::semantic::namespace::{discard_shadow, flip_shadow, semantic_root, shadow_dir};
use crate::semantic::scan::scan;
use crate::semantic::units::SemanticUnit;

/// How many units the shadow evaluation slice checks (at most).
pub const EVAL_SLICE: usize = 8;

/// The result of a semantic build (also what `codex graph index semantic-build --json` prints).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SemanticBuildStats {
    /// Whether a namespace was built and flipped (false when the embedder is degraded).
    pub built: bool,
    /// The number of units encoded.
    pub units: usize,
    /// The unit kind: `cards`, `programs` or `all`.
    pub unit_kind: String,
    /// Milliseconds per unit over the whole build.
    pub ms_per_unit: f64,
    /// Total build milliseconds.
    pub total_ms: u64,
    /// The namespace now active (the contract hash), empty when nothing was built.
    pub namespace: String,
    /// The contract hash the build used.
    pub contract_hash: String,
    /// The shadow self-check: `matched/checked` units retrieved themselves at rank 1.
    pub eval_self_recall_at_1: String,
    /// The number of units in the namespace.
    pub count: usize,
    /// The `vectors.bin` size in bytes.
    pub bytes: u64,
    /// The previous active namespace (rollback target).
    pub previous: Option<String>,
    /// The recorded degradation reason when the embedder is off (`built` is then false).
    pub degraded: Option<String>,
    /// The source digest of the encoded units.
    pub source_digest: String,
    /// The build timestamp (RFC 3339, UTC).
    pub built_at: String,
}

fn refused(message: String) -> CodexError {
    CodexError::Coded(ErrorPayload::new(ErrorCode::Validation, message))
}

fn unix_secs_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

/// A canonical unit order: sorted by id, first occurrence wins.
#[must_use]
pub fn canonical_order(units: &[SemanticUnit]) -> Vec<SemanticUnit> {
    let mut sorted: Vec<SemanticUnit> = units.to_vec();
    sorted.sort_by(|left, right| left.id.cmp(&right.id));
    sorted.dedup_by(|left, right| left.id == right.id);
    sorted
}

/// Encode `units` under `runtime`'s contract and write the shadow namespace. Returns the shadow
/// directory and the metadata; the caller flips it.
fn write_shadow(
    layout: &IndexLayout,
    units: &[SemanticUnit],
    unit_kind: &str,
    runtime: &dyn ModelRuntime,
) -> Result<(std::path::PathBuf, VectorMeta, u64), CodexError> {
    let contract = runtime.contract().clone();
    contract
        .validate()
        .map_err(|message| refused(format!("embedder contract is invalid: {message}")))?;
    let contract_hash = contract.contract_hash();
    let dims = contract.dims;
    let root = semantic_root(layout);
    ensure_private_dir(&root)
        .map_err(|error| io_error("cannot create the semantic root", &root, &error))?;
    discard_shadow(layout, &contract_hash)?;
    let shadow = shadow_dir(layout, &contract_hash);
    ensure_private_dir(&shadow)
        .map_err(|error| io_error("cannot create the shadow namespace", &shadow, &error))?;

    let started = Instant::now();
    let build_result = (|| -> Result<(VectorMeta, u64), CodexError> {
        let vectors_path = shadow.join(VECTORS_FILE_NAME);
        let file = fs::File::create(&vectors_path)
            .map_err(|error| io_error("cannot create the vectors file", &vectors_path, &error))?;
        let mut writer = std::io::BufWriter::new(file);
        let header = encode_header(dims, units.len(), SEMANTIC_FORMAT_VERSION);
        writer
            .write_all(&header)
            .map_err(|error| io_error("cannot write the vectors header", &vectors_path, &error))?;
        let batch = contract.batch.max(1);
        let mut ids: Vec<String> = Vec::with_capacity(units.len());
        let mut digests: Vec<String> = Vec::with_capacity(units.len());
        for chunk in units.chunks(batch) {
            let texts: Vec<&str> = chunk.iter().map(|unit| unit.text.as_str()).collect();
            let vectors = runtime.embed(&texts).map_err(|error| {
                CodexError::Coded(ErrorPayload::new(
                    ErrorCode::Unavailable,
                    format!("cannot embed a batch of {} units: {error}", chunk.len()),
                ))
            })?;
            if vectors.len() != chunk.len() {
                return Err(refused(format!(
                    "the embedder returned {} vectors for a batch of {}",
                    vectors.len(),
                    chunk.len()
                )));
            }
            for (unit, vector) in chunk.iter().zip(&vectors) {
                if vector.len() != dims {
                    return Err(refused(format!(
                        "embedder returned {} dims for `{}`, the contract says {dims}",
                        vector.len(),
                        unit.id
                    )));
                }
                let (sign, codes) = codes_for(vector);
                writer.write_all(&sign).map_err(|error| {
                    io_error("cannot write to the vectors file", &vectors_path, &error)
                })?;
                let mut raw = Vec::with_capacity(codes.len());
                for code in &codes {
                    raw.push(*code as u8);
                }
                writer.write_all(&raw).map_err(|error| {
                    io_error("cannot write to the vectors file", &vectors_path, &error)
                })?;
                ids.push(unit.id.clone());
                digests.push(blake3::hash(unit.text.as_bytes()).to_hex().to_string());
            }
        }
        writer
            .flush()
            .map_err(|error| io_error("cannot flush the vectors file", &vectors_path, &error))?;
        let file = writer
            .into_inner()
            .map_err(|error| refused(format!("cannot finish the vectors file: {error}")))?;
        file.sync_all()
            .map_err(|error| io_error("cannot sync the vectors file", &vectors_path, &error))?;
        drop(file);

        let total_ms = started.elapsed().as_millis() as u64;
        let count = units.len();
        let source_digest = VectorMeta::compute_source_digest(&ids, &digests);
        let meta = VectorMeta {
            format_version: SEMANTIC_FORMAT_VERSION,
            schema_version: SCHEMA_VERSION,
            contract,
            contract_hash: contract_hash.clone(),
            dims,
            sign_bytes: sign_bytes(dims),
            int8_bytes: dims,
            count,
            unit_kind: unit_kind.to_string(),
            epoch: unix_secs_now(),
            ids,
            text_digests: digests,
            source_digest,
            built_at: built_at_now(),
            build_ms: total_ms,
            ms_per_unit: if count == 0 {
                0.0
            } else {
                total_ms as f64 / count as f64
            },
            eval_self_recall_at_1: String::new(),
        };
        Ok((meta, total_ms))
    })();
    let (mut meta, total_ms) = match build_result {
        Ok(value) => value,
        Err(error) => {
            let _ = discard_shadow(layout, &contract_hash);
            return Err(error);
        }
    };
    let bytes = fs::metadata(shadow.join(VECTORS_FILE_NAME))
        .map(|value| value.len())
        .unwrap_or(0);
    let eval = match evaluate_shadow(&shadow, &meta) {
        Ok(eval) => eval,
        Err(error) => {
            let _ = discard_shadow(layout, &contract_hash);
            return Err(error);
        }
    };
    meta.eval_self_recall_at_1 = eval;
    // the evaluation changes no vectors; keep the measured ms as the build's cost
    meta.build_ms = total_ms;
    write_meta(&shadow, &meta)?;
    Ok((shadow, meta, bytes))
}

/// Evaluate a shadow namespace on a small slice: each sampled unit's own int8 vector is used as
/// the query (decoded to f32 and re-quantised) and must come back at rank 1. Returns
/// `matched/checked`.
fn evaluate_shadow(shadow: &Path, meta: &VectorMeta) -> Result<String, CodexError> {
    let file = VectorFile::open(&shadow.join(VECTORS_FILE_NAME))?;
    if file.count != meta.count || file.dims != meta.dims {
        return Err(refused(format!(
            "shadow self-check: vectors file ({} × {}) does not match metadata ({} × {})",
            file.count, file.dims, meta.count, meta.dims
        )));
    }
    let checked = file.count.min(EVAL_SLICE);
    if checked == 0 {
        return Ok("0/0".to_string());
    }
    let mut matched = 0usize;
    for step in 0..checked {
        let index = step * file.count / checked;
        let Some(record) = file.int8(index) else {
            continue;
        };
        let query: Vec<f32> = record
            .iter()
            .map(|byte| f32::from(*byte as i8) / 127.0)
            .collect();
        let (hits, _) = scan(&file, &meta.ids, &query, 1);
        if hits.first().map(|hit| hit.index) == Some(index) {
            matched += 1;
        }
    }
    let eval = format!("{matched}/{checked}");
    if matched != checked {
        return Err(refused(format!(
            "shadow self-check failed: self-recall@1 {eval} (the new namespace was not flipped; the active one is unchanged)"
        )));
    }
    Ok(eval)
}

/// Build the dense sidecar for `units` under `runtime`'s contract: stream the shadow namespace,
/// evaluate it on a slice, flip `refs/semantic`, keep the old namespace as N-1.
///
/// A degraded runtime is not an error: the stats say `built: false` with the recorded reason and
/// nothing is written (the lexical index and the active namespace are untouched).
pub fn build_semantic(
    layout: &IndexLayout,
    units: &[SemanticUnit],
    unit_kind: &str,
    runtime: &dyn ModelRuntime,
) -> Result<SemanticBuildStats, CodexError> {
    let contract_hash = runtime.contract_hash();
    if let Some(degrade) = runtime.degradation() {
        return Ok(SemanticBuildStats {
            built: false,
            units: units.len(),
            unit_kind: unit_kind.to_string(),
            ms_per_unit: 0.0,
            total_ms: 0,
            namespace: String::new(),
            contract_hash,
            eval_self_recall_at_1: String::new(),
            count: 0,
            bytes: 0,
            previous: None,
            degraded: Some(degrade.reason),
            source_digest: String::new(),
            built_at: String::new(),
        });
    }
    let ordered = canonical_order(units);
    let (_shadow, meta, bytes) = write_shadow(layout, &ordered, unit_kind, runtime)?;
    let outcome = flip_shadow(layout, &meta.contract_hash, meta.epoch)?;
    Ok(SemanticBuildStats {
        built: true,
        units: ordered.len(),
        unit_kind: meta.unit_kind.clone(),
        ms_per_unit: meta.ms_per_unit,
        total_ms: meta.build_ms,
        namespace: outcome.namespace,
        contract_hash: meta.contract_hash.clone(),
        eval_self_recall_at_1: meta.eval_self_recall_at_1.clone(),
        count: meta.count,
        bytes,
        previous: outcome.previous,
        degraded: None,
        source_digest: meta.source_digest.clone(),
        built_at: meta.built_at.clone(),
    })
}

/// Write a `vectors.meta.json` sidecar by hand (the test and tool seam for a synthetic
/// namespace directory); returns the path written.
pub fn write_meta_file(dir: &Path, meta: &VectorMeta) -> Result<(), CodexError> {
    ensure_private_dir(dir)
        .map_err(|error| io_error("cannot create the namespace dir", dir, &error))?;
    write_private_file(
        &dir.join(VECTORS_META_FILE_NAME),
        serde_json::to_string_pretty(meta)
            .unwrap_or_default()
            .as_bytes(),
    )
    .map_err(|error| io_error("cannot write the vectors metadata", dir, &error))
}
