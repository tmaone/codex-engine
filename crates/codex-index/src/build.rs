//! The blue-green lexical index build (T122, M2-DoR D7, §25.4).
//!
//! `build_index` writes a complete sibling tree `<cache>/index.build-<pid>` (`tantivy/`,
//! `paths.dict`, `meta.json`), then swaps it into `<cache>/index` with two renames:
//! `index → index.old-<pid>` (when an old index exists; stale `index.old-<pid>` removed first)
//! and `index.build-<pid> → index`, then removes the old tree best-effort. Any failure before the
//! swap leaves the previous index untouched and removes the partial build directory. The build is
//! not streaming at the input level (it takes a node slice); it writes one document at a time with
//! a 50 MB tantivy writer arena, which is enough for a few thousand nodes.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use codex_proto::{CodexError, ErrorCode, ErrorPayload};
use codex_redact::SecretScrubber;
use tantivy::{Index, TantivyDocument};

use crate::dict::PathDictionary;
use crate::layout::{
    DICT_FILE_NAME, IndexCounts, IndexLayout, IndexMeta, META_FILE_NAME, TANTIVY_DIR_NAME,
    built_at_now, ensure_private_dir, io_error, tantivy_version, write_private_file,
};
use crate::node::{IndexNode, card_hash_prefix};
use crate::schema::{
    CHUNKER_VERSION, SCHEMA_VERSION, SchemaFields, build_schema, domain_of, fields_of, key_of,
    path_segments_text,
};

/// The stats returned by a build; the same shape as `meta.counts`.
pub type IndexStats = IndexCounts;

/// Tantivy writer memory arena (50 MB; the default is 15 MB minimum).
pub const WRITER_MEMORY_BUDGET: usize = 50_000_000;

/// The M2 node epoch stored in every document (`0`: no epoch orchestration yet).
pub const M2_NODE_EPOCH: u64 = 0;

/// Build the lexical index over `nodes` into `layout`, swapping it in atomically.
///
/// A failure before the blue-green swap removes the partial build directory and leaves an
/// existing index intact. A failure during the swap rolls back the rename of the old index where
/// possible. On success the previous index is removed (best effort) and the new index is at
/// `<index>/`.
pub fn build_index<N: AsRef<[IndexNode]>>(
    layout: &IndexLayout,
    nodes: N,
) -> Result<IndexStats, CodexError> {
    let nodes = nodes.as_ref();
    let scrubber = SecretScrubber::default();
    let pid = std::process::id();
    ensure_private_dir(layout.cache_root()).map_err(|error| {
        io_error(
            "cannot create the codex cache root",
            layout.cache_root(),
            &error,
        )
    })?;
    let build_dir = layout.build_dir(pid);
    remove_path_if_exists(&build_dir).map_err(|error| {
        io_error(
            "cannot remove the stale build directory",
            &build_dir,
            &error,
        )
    })?;
    ensure_private_dir(&build_dir)
        .map_err(|error| io_error("cannot create the build directory", &build_dir, &error))?;

    let result = build_stage(layout, &build_dir, nodes, &scrubber, pid);
    if result.is_err() && build_dir.exists() {
        let _ = fs::remove_dir_all(&build_dir);
    }
    result
}

fn build_stage(
    layout: &IndexLayout,
    build_dir: &Path,
    nodes: &[IndexNode],
    scrubber: &SecretScrubber,
    pid: u32,
) -> Result<IndexStats, CodexError> {
    let tantivy_dir = build_dir.join(TANTIVY_DIR_NAME);
    ensure_private_dir(&tantivy_dir)
        .map_err(|error| io_error("cannot create the tantivy directory", &tantivy_dir, &error))?;
    let schema = build_schema();
    let fields = fields_of(&schema).ok_or_else(|| {
        tantivy_error("the lexical schema failed to resolve its own fields", None)
    })?;
    let index = Index::create_in_dir(&tantivy_dir, schema.clone()).map_err(|error| {
        CodexError::Coded(ErrorPayload::new(
            ErrorCode::Unavailable,
            format!(
                "cannot create the tantivy index `{}`: {error}",
                tantivy_dir.display()
            ),
        ))
    })?;
    let mut writer = index.writer(WRITER_MEMORY_BUDGET).map_err(|error| {
        CodexError::Coded(ErrorPayload::new(
            ErrorCode::Unavailable,
            format!("cannot open the tantivy index writer: {error}"),
        ))
    })?;
    for node in nodes {
        let document = document_for(&fields, node, scrubber);
        writer.add_document(document).map_err(|error| {
            CodexError::Coded(ErrorPayload::new(
                ErrorCode::Unavailable,
                format!("cannot add a document to the index: {error}"),
            ))
        })?;
    }
    writer.commit().map_err(|error| {
        CodexError::Coded(ErrorPayload::new(
            ErrorCode::Unavailable,
            format!("cannot commit the tantivy index: {error}"),
        ))
    })?;
    writer.wait_merging_threads().map_err(|error| {
        CodexError::Coded(ErrorPayload::new(
            ErrorCode::Unavailable,
            format!("cannot finish the tantivy merge threads: {error}"),
        ))
    })?;
    drop(index);

    let dictionary: PathDictionary =
        PathDictionary::from_paths(nodes.iter().map(|node| node.cell_path.clone()));
    let dict_path = build_dir.join(DICT_FILE_NAME);
    dictionary.write(&dict_path)?;

    let secret_nodes = nodes.iter().filter(|node| node.secret).count();
    let domains: BTreeSet<String> = nodes
        .iter()
        .map(|node| domain_of(&scrubber.scrub(&node.cell_path).text))
        .filter(|domain| !domain.is_empty())
        .collect();
    let counts = IndexCounts {
        nodes: nodes.len(),
        secret_nodes,
        domains: domains.len(),
        dict_len: dictionary.len(),
    };
    let meta = IndexMeta {
        schema_version: SCHEMA_VERSION,
        chunker_version: CHUNKER_VERSION,
        embed_model: None,
        built_at: built_at_now(),
        counts,
        tantivy_version: tantivy_version(),
    };
    let mut meta_bytes = serde_json::to_vec_pretty(&meta).map_err(|error| {
        CodexError::Coded(ErrorPayload::new(
            ErrorCode::Validation,
            format!("cannot serialise the index metadata: {error}"),
        ))
    })?;
    meta_bytes.push(b'\n');
    let meta_path = build_dir.join(META_FILE_NAME);
    write_private_file(&meta_path, &meta_bytes)
        .map_err(|error| io_error("cannot write the index metadata", &meta_path, &error))?;

    swap_into_place(layout, build_dir, pid)?;
    Ok(counts)
}

/// Assemble a tantivy document for one node. Every text field is scrubbed again here (the node
/// source already scrubbed it, but the index is the P8 boundary); a secret node contributes no
/// `value_text` field at all. `hash` is a hex fast field, never scrubbed as text (T119 treats a
/// 64-hex run in text as a secret shape).
pub(crate) fn document_for(
    fields: &SchemaFields,
    node: &IndexNode,
    scrubber: &SecretScrubber,
) -> TantivyDocument {
    let cell_path = scrubber.scrub(&node.cell_path).text;
    let path_segments = scrubber.scrub(&path_segments_text(&cell_path)).text;
    let key = scrubber.scrub(&key_of(&cell_path)).text;
    let domain = scrubber.scrub(&domain_of(&cell_path)).text;
    let kind = scrubber.scrub(&node.kind).text;
    let desc = scrubber.scrub(&node.desc).text;
    let value_preview = scrubber.scrub(&node.value_preview).text;
    let value_type = scrubber.scrub(&node.value_type).text;
    let source = scrubber.scrub(&node.source).text;
    let desc_origin = scrubber.scrub(&node.desc_origin).text;
    let ops: Vec<String> = node.ops.iter().map(|op| scrubber.scrub(op).text).collect();
    let ops_json = serde_json::to_string(&ops).unwrap_or_else(|_| "[]".to_string());
    let hash = node.hash.clone();
    let hash_short = card_hash_prefix(&hash);

    let mut document = TantivyDocument::new();
    document.add_text(fields.path, &cell_path);
    document.add_text(fields.path_segments, &path_segments);
    document.add_text(fields.key, &key);
    if !node.secret {
        let value_text = scrubber.scrub(&node.value_text).text;
        document.add_text(fields.value_text, &value_text);
    }
    document.add_text(fields.desc, &desc);
    // source_comment and package_desc are empty in M2.
    document.add_text(fields.source_comment, "");
    document.add_text(fields.package_desc, "");

    document.add_u64(fields.tier, u64::from(node.tier));
    document.add_text(fields.kind, &kind);
    document.add_text(fields.domain, &domain);
    document.add_u64(fields.epoch, M2_NODE_EPOCH);
    document.add_text(fields.hash, &hash);

    document.add_text(fields.cell_path, &cell_path);
    document.add_text(fields.cell_path_exact, &cell_path);
    document.add_text(fields.value_preview, &value_preview);
    document.add_text(fields.value_type, &value_type);
    document.add_text(fields.source, &source);
    document.add_text(fields.hash_short, &hash_short);
    document.add_text(fields.desc_origin, &desc_origin);
    document.add_text(fields.ops, &ops_json);
    document.add_bool(fields.secret, node.secret);
    document
}

fn remove_path_if_exists(path: &Path) -> std::io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => {
            if metadata.is_dir() {
                fs::remove_dir_all(path)
            } else {
                fs::remove_file(path)
            }
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

fn swap_into_place(layout: &IndexLayout, build_dir: &Path, pid: u32) -> Result<(), CodexError> {
    let index_root = layout.index_root();
    let old_dir = layout.old_dir(pid);
    remove_path_if_exists(&old_dir)
        .map_err(|error| io_error("cannot remove the stale old index", &old_dir, &error))?;
    let had_old = index_root.exists();
    if had_old {
        fs::rename(index_root, &old_dir)
            .map_err(|error| io_error("cannot move the current index aside", index_root, &error))?;
    }
    match fs::rename(build_dir, index_root) {
        Ok(()) => {
            if had_old {
                let _ = fs::remove_dir_all(&old_dir);
            }
            Ok(())
        }
        Err(error) => {
            if had_old {
                let _ = fs::rename(&old_dir, index_root);
            }
            Err(io_error(
                "cannot swap the new index into place",
                build_dir,
                &error,
            ))
        }
    }
}

fn tantivy_error(message: &str, error: Option<tantivy::TantivyError>) -> CodexError {
    let detail = match error {
        Some(error) => format!("{message}: {error}"),
        None => message.to_string(),
    };
    CodexError::Coded(ErrorPayload::new(ErrorCode::Unavailable, detail))
}
