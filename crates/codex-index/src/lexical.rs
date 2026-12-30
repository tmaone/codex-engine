//! Minimal lexical search seam (T122): QueryParser over the indexed fields with the §25.2 field
//! boosts, top-k by tantivy score, cards assembled from stored fields. The full query router,
//! fuzzy fusion, grouping and CLI recall surface are T123.
//!
//! Boosts (weighted boolean query): `key` 4.0 > `path_segments` 3.0 > `path` 2.0 > `value_text`
//! 1.0 > `desc` 0.5; `source_comment` and `package_desc` are 0.25 each (empty in M2).

use codex_proto::{CodexError, ErrorCode, ErrorPayload};
use tantivy::collector::TopDocs;
use tantivy::query::QueryParser;
use tantivy::schema::{Field, Value as TantivyValue};
use tantivy::{Index, TantivyDocument};

use crate::card::{Card, MatchKind};
use crate::layout::IndexLayout;
use crate::schema::{SCHEMA_VERSION, SchemaFields, fields_of};

/// Boost for a key-name match (`key` field).
pub const BOOST_KEY: f32 = 4.0;
/// Boost for a path-segment match (`path_segments` field).
pub const BOOST_PATH_SEGMENTS: f32 = 3.0;
/// Boost for a full-path token match (`path` field).
pub const BOOST_PATH: f32 = 2.0;
/// Boost for a value-text match (`value_text` field).
pub const BOOST_VALUE_TEXT: f32 = 1.0;
/// Boost for a description match (`desc` field).
pub const BOOST_DESC: f32 = 0.5;
/// Boost for a source-comment match (empty in M2).
pub const BOOST_SOURCE_COMMENT: f32 = 0.25;
/// Boost for a package-description match (empty in M2).
pub const BOOST_PACKAGE_DESC: f32 = 0.25;

/// A lexical-stage hit with its tantivy BM25 score (used by the T123 recall merge).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct LexicalHit {
    /// The card assembled from the stored fields (T122 projection; rank 1-based).
    pub card: Card,
    /// The tantivy BM25F score.
    pub score: f32,
}

/// Run a minimal lexical query against the index at `layout`.
///
/// * absent index → `E_NOT_FOUND` with the `codex index rebuild` hint;
/// * `meta.json` schema version mismatch (or a schema without the expected fields) →
///   `E_INDEX_VERSION` naming both versions;
/// * an empty/whitespace query or `limit == 0` returns an empty list (after the index checks);
/// * results are top-k by tantivy score, ranked 1.. with `match = lexical`; `hint` is empty and
///   `stale = false` in this T122 seam.
pub fn lexical_search(
    layout: &IndexLayout,
    query: &str,
    limit: usize,
) -> Result<Vec<Card>, CodexError> {
    Ok(lexical_search_scored(layout, query, limit)?
        .into_iter()
        .map(|hit| hit.card)
        .collect())
}

/// The scored form of [`lexical_search`] used by the T123 recall engine.
pub(crate) fn lexical_search_scored(
    layout: &IndexLayout,
    query: &str,
    limit: usize,
) -> Result<Vec<LexicalHit>, CodexError> {
    let _meta = layout.load_meta_checked()?;
    if query.trim().is_empty() || limit == 0 {
        return Ok(Vec::new());
    }
    let tantivy_dir = layout.tantivy_dir();
    let index = Index::open_in_dir(&tantivy_dir).map_err(|error| {
        if !tantivy_dir.exists() {
            layout.not_found()
        } else {
            index_error(format!(
                "cannot open the tantivy index at `{}`: {error}",
                tantivy_dir.display()
            ))
        }
    })?;
    let schema = index.schema();
    let fields = fields_of(&schema).ok_or_else(|| {
        CodexError::Coded(
            ErrorPayload::new(
                ErrorCode::IndexVersion,
                format!(
                    "the index at `{}` does not have the expected lexical schema \
                     (expected schema version {SCHEMA_VERSION}); rebuild the index",
                    layout.index_root().display()
                ),
            )
            .with_path(layout.index_root().display().to_string())
            .with_hint("run `codex index rebuild`"),
        )
    })?;
    let reader = index
        .reader()
        .map_err(|error| index_error(format!("cannot open the index reader: {error}")))?;
    let searcher = reader.searcher();
    let parser = query_parser(&index, &fields);
    let parsed = match parser.parse_query(query) {
        Ok(parsed) => parsed,
        Err(_) => {
            // Minimal seam fallback: an exact/flag-like query the grammar rejects is retried as
            // a quoted phrase so `--cask` style lookups still tokenise instead of erroring.
            let quoted = format!("\"{}\"", query.replace('\\', "\\\\").replace('"', "\\\""));
            parser.parse_query(&quoted).map_err(|error| {
                CodexError::Coded(ErrorPayload::new(
                    ErrorCode::Parse,
                    format!("cannot parse the lexical query `{query}`: {error}"),
                ))
            })?
        }
    };
    let top = searcher
        .search(&parsed, &TopDocs::with_limit(limit).order_by_score())
        .map_err(|error| index_error(format!("lexical search failed: {error}")))?;
    let mut hits = Vec::with_capacity(top.len());
    for (index, (score, address)) in top.into_iter().enumerate() {
        let document: TantivyDocument = searcher
            .doc(address)
            .map_err(|error| index_error(format!("cannot read a stored document: {error}")))?;
        let ops_json = stored_text(&document, fields.ops);
        let ops: Vec<String> = serde_json::from_str(&ops_json).unwrap_or_default();
        let tier = stored_u64(&document, fields.tier).min(u64::from(u8::MAX)) as u8;
        let epoch = stored_u64(&document, fields.epoch);
        hits.push(LexicalHit {
            score,
            card: Card {
                rank: (index + 1) as u32,
                match_kind: MatchKind::Lexical,
                cell_path: stored_text(&document, fields.cell_path),
                tier,
                kind: stored_text(&document, fields.kind),
                value_preview: stored_text(&document, fields.value_preview),
                value_type: stored_text(&document, fields.value_type),
                source: stored_text(&document, fields.source),
                hash: stored_text(&document, fields.hash_short),
                desc: stored_text(&document, fields.desc),
                desc_origin: stored_text(&document, fields.desc_origin),
                ops,
                hint: String::new(),
                stale: false,
                epoch,
                more: None,
            },
        });
    }
    Ok(hits)
}

fn query_parser(index: &Index, fields: &SchemaFields) -> QueryParser {
    let mut parser = QueryParser::for_index(
        index,
        vec![
            fields.key,
            fields.path_segments,
            fields.path,
            fields.value_text,
            fields.desc,
            fields.source_comment,
            fields.package_desc,
        ],
    );
    parser.set_field_boost(fields.key, BOOST_KEY);
    parser.set_field_boost(fields.path_segments, BOOST_PATH_SEGMENTS);
    parser.set_field_boost(fields.path, BOOST_PATH);
    parser.set_field_boost(fields.value_text, BOOST_VALUE_TEXT);
    parser.set_field_boost(fields.desc, BOOST_DESC);
    parser.set_field_boost(fields.source_comment, BOOST_SOURCE_COMMENT);
    parser.set_field_boost(fields.package_desc, BOOST_PACKAGE_DESC);
    parser
}

fn stored_text(document: &TantivyDocument, field: Field) -> String {
    document
        .get_first(field)
        .and_then(|value| value.as_str())
        .unwrap_or("")
        .to_string()
}

fn stored_u64(document: &TantivyDocument, field: Field) -> u64 {
    document
        .get_first(field)
        .and_then(|value| value.as_u64())
        .unwrap_or(0)
}

fn index_error(message: String) -> CodexError {
    CodexError::Coded(ErrorPayload::new(ErrorCode::Unavailable, message))
}
