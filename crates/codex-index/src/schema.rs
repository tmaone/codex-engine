//! The tantivy 0.27 schema for the M2 lexical index (T122, §25.2).
//!
//! Indexed text fields: `path`, `path_segments`, `key`, `value_text`, `desc`, `source_comment`,
//! `package_desc` (the last two are empty in M2). Fast fields: `tier`, `kind`, `domain`, `epoch`,
//! `hash` (full 64-hex, fast only). Stored fields assemble a [`crate::Card`] without the source:
//! `cell_path`, `tier`, `kind`, `value_preview`, `value_type`, `source`, `hash_short` (the card's
//! 16-hex hash), `desc`, `desc_origin`, `ops` (JSON array), `secret`, `epoch`, `domain`, `key`.
//! `value_text` is not stored and a secret node never indexes it.

use tantivy::schema::{
    FAST, Field, IndexRecordOption, NumericOptions, STORED, STRING, Schema, TEXT, TextFieldIndexing,
};
use tantivy::schema::{FieldType, Schema as TantivySchema};

/// Field name: tokenised cell path.
pub const FIELD_PATH: &str = "path";
/// Field name: path segments (split on `.` and `/`).
pub const FIELD_PATH_SEGMENTS: &str = "path_segments";
/// Field name: the last cell-path segment (key name).
pub const FIELD_KEY: &str = "key";
/// Field name: lexical value text (not stored; empty for secret nodes).
pub const FIELD_VALUE_TEXT: &str = "value_text";
/// Field name: description (indexed and stored).
pub const FIELD_DESC: &str = "desc";
/// Field name: source comment (empty in M2).
pub const FIELD_SOURCE_COMMENT: &str = "source_comment";
/// Field name: package description (empty in M2).
pub const FIELD_PACKAGE_DESC: &str = "package_desc";
/// Field name: tier fast field (u64).
pub const FIELD_TIER: &str = "tier";
/// Field name: kind fast field (string, stored too).
pub const FIELD_KIND: &str = "kind";
/// Field name: domain fast field (string, stored too).
pub const FIELD_DOMAIN: &str = "domain";
/// Field name: epoch fast field (u64, stored too).
pub const FIELD_EPOCH: &str = "epoch";
/// Field name: full 64-hex hash fast field.
pub const FIELD_HASH: &str = "hash";
/// Field name: stored card cell path.
pub const FIELD_CELL_PATH: &str = "cell_path";
/// Field name: stored value preview.
pub const FIELD_VALUE_PREVIEW: &str = "value_preview";
/// Field name: stored value type.
pub const FIELD_VALUE_TYPE: &str = "value_type";
/// Field name: stored source anchor.
pub const FIELD_SOURCE: &str = "source";
/// Field name: stored 16-hex card hash.
pub const FIELD_HASH_SHORT: &str = "hash_short";
/// Field name: exact cell-path lookup (raw tokenizer, one token per path; T123).
pub const FIELD_CELL_PATH_EXACT: &str = "cell_path_exact";
/// Field name: stored description origin.
pub const FIELD_DESC_ORIGIN: &str = "desc_origin";
/// Field name: stored ops as a JSON array string.
pub const FIELD_OPS: &str = "ops";
/// Field name: stored secret flag.
pub const FIELD_SECRET: &str = "secret";

/// The schema version written to `meta.json` and checked before every search.
///
/// Version 2 (T123) adds the raw `cell_path_exact` lookup field; an existing version-1 cache is
/// refused with `E_INDEX_VERSION` and must be rebuilt (`codex index rebuild`).
pub const SCHEMA_VERSION: u32 = 2;

/// The M2 chunker version written to `meta.json` (no semantic chunking yet; version 1).
pub const CHUNKER_VERSION: u32 = 1;

/// The names of every schema field, in definition order.
pub const FIELD_NAMES: &[&str] = &[
    FIELD_PATH,
    FIELD_PATH_SEGMENTS,
    FIELD_KEY,
    FIELD_VALUE_TEXT,
    FIELD_DESC,
    FIELD_SOURCE_COMMENT,
    FIELD_PACKAGE_DESC,
    FIELD_TIER,
    FIELD_KIND,
    FIELD_DOMAIN,
    FIELD_EPOCH,
    FIELD_HASH,
    FIELD_CELL_PATH,
    FIELD_CELL_PATH_EXACT,
    FIELD_VALUE_PREVIEW,
    FIELD_VALUE_TYPE,
    FIELD_SOURCE,
    FIELD_HASH_SHORT,
    FIELD_DESC_ORIGIN,
    FIELD_OPS,
    FIELD_SECRET,
];

/// Cached handles to every field of the lexical schema.
#[derive(Debug, Clone, Copy)]
pub struct SchemaFields {
    /// `path` indexed text.
    pub path: Field,
    /// `path_segments` indexed text.
    pub path_segments: Field,
    /// `key` indexed and stored text.
    pub key: Field,
    /// `value_text` indexed text (never stored).
    pub value_text: Field,
    /// `desc` indexed and stored text.
    pub desc: Field,
    /// `source_comment` indexed text.
    pub source_comment: Field,
    /// `package_desc` indexed text.
    pub package_desc: Field,
    /// `tier` fast u64 (also stored).
    pub tier: Field,
    /// `kind` fast string (also stored).
    pub kind: Field,
    /// `domain` fast string (also stored).
    pub domain: Field,
    /// `epoch` fast u64 (also stored).
    pub epoch: Field,
    /// `hash` fast string, full 64-hex.
    pub hash: Field,
    /// `cell_path` stored string.
    pub cell_path: Field,
    /// `cell_path_exact` raw indexed string for exact-path lookup.
    pub cell_path_exact: Field,
    /// `value_preview` stored string.
    pub value_preview: Field,
    /// `value_type` stored string.
    pub value_type: Field,
    /// `source` stored string.
    pub source: Field,
    /// `hash_short` stored string (16-hex card hash).
    pub hash_short: Field,
    /// `desc_origin` stored string.
    pub desc_origin: Field,
    /// `ops` stored JSON array string.
    pub ops: Field,
    /// `secret` stored bool.
    pub secret: Field,
}

/// Build the lexical schema for the M2 index.
pub fn build_schema() -> Schema {
    let mut builder = Schema::builder();
    // Indexed text fields.
    builder.add_text_field(FIELD_PATH, TEXT);
    builder.add_text_field(FIELD_PATH_SEGMENTS, TEXT);
    builder.add_text_field(FIELD_KEY, TEXT | STORED);
    builder.add_text_field(FIELD_VALUE_TEXT, TEXT);
    builder.add_text_field(FIELD_DESC, TEXT | STORED);
    builder.add_text_field(FIELD_SOURCE_COMMENT, TEXT);
    builder.add_text_field(FIELD_PACKAGE_DESC, TEXT);

    // Fast fields (u64, string) + stored projections needed by the card.
    builder.add_u64_field(FIELD_TIER, FAST | STORED);
    builder.add_text_field(FIELD_KIND, STRING | FAST | STORED);
    builder.add_text_field(FIELD_DOMAIN, STRING | FAST | STORED);
    builder.add_u64_field(FIELD_EPOCH, FAST | STORED);
    // Full 64-hex hash is a fast field only; the stored card hash is the 16-hex `hash_short`.
    builder.add_text_field(FIELD_HASH, FAST);

    // Stored fields to assemble a card without reading the source.
    builder.add_text_field(FIELD_CELL_PATH, STORED);
    // Exact path lookup: raw tokenizer keeps the whole cell path as one term.
    builder.add_text_field(FIELD_CELL_PATH_EXACT, STRING);
    builder.add_text_field(FIELD_VALUE_PREVIEW, STORED);
    builder.add_text_field(FIELD_VALUE_TYPE, STORED);
    builder.add_text_field(FIELD_SOURCE, STORED);
    builder.add_text_field(FIELD_HASH_SHORT, STORED);
    builder.add_text_field(FIELD_DESC_ORIGIN, STORED);
    builder.add_text_field(FIELD_OPS, STORED);
    builder.add_bool_field(FIELD_SECRET, STORED);
    builder.build()
}

/// Resolve the cached field handles from an existing schema. `None` means the schema is not the
/// lexical schema this binary expects (which the caller reports as `E_INDEX_VERSION`).
pub fn fields_of(schema: &TantivySchema) -> Option<SchemaFields> {
    let field = |name: &str| schema.get_field(name).ok();
    let fields = SchemaFields {
        path: field(FIELD_PATH)?,
        path_segments: field(FIELD_PATH_SEGMENTS)?,
        key: field(FIELD_KEY)?,
        value_text: field(FIELD_VALUE_TEXT)?,
        desc: field(FIELD_DESC)?,
        source_comment: field(FIELD_SOURCE_COMMENT)?,
        package_desc: field(FIELD_PACKAGE_DESC)?,
        tier: field(FIELD_TIER)?,
        kind: field(FIELD_KIND)?,
        domain: field(FIELD_DOMAIN)?,
        epoch: field(FIELD_EPOCH)?,
        hash: field(FIELD_HASH)?,
        cell_path: field(FIELD_CELL_PATH)?,
        cell_path_exact: field(FIELD_CELL_PATH_EXACT)?,
        value_preview: field(FIELD_VALUE_PREVIEW)?,
        value_type: field(FIELD_VALUE_TYPE)?,
        source: field(FIELD_SOURCE)?,
        hash_short: field(FIELD_HASH_SHORT)?,
        desc_origin: field(FIELD_DESC_ORIGIN)?,
        ops: field(FIELD_OPS)?,
        secret: field(FIELD_SECRET)?,
    };
    // Verify the index flags of the fields the lexical query depends on; a schema with the names
    // but different field types must not be searched silently.
    for (name, field) in [
        (FIELD_PATH, fields.path),
        (FIELD_PATH_SEGMENTS, fields.path_segments),
        (FIELD_KEY, fields.key),
        (FIELD_VALUE_TEXT, fields.value_text),
        (FIELD_DESC, fields.desc),
        (FIELD_SOURCE_COMMENT, fields.source_comment),
        (FIELD_PACKAGE_DESC, fields.package_desc),
        (FIELD_CELL_PATH_EXACT, fields.cell_path_exact),
    ] {
        let entry = schema.get_field_entry(field);
        match entry.field_type() {
            FieldType::Str(options) => {
                if options.get_indexing_options().is_none() {
                    let _ = name;
                    return None;
                }
            }
            _ => {
                let _ = name;
                return None;
            }
        }
    }
    Some(fields)
}

/// Whether the schema's indexed text fields use the expected tokenizer options (a guard used by
/// `check_schema` on an opened tantivy index).
pub fn schema_matches(schema: &TantivySchema) -> bool {
    fields_of(schema).is_some()
}

/// Tokenizer name used for the text fields (tantivy's default: lowercase simple tokenizer).
pub const TEXT_TOKENIZER: &str = "default";

/// Build a default text-indexing option with positions (kept for callers inspecting tokenizers).
pub fn default_text_indexing() -> TextFieldIndexing {
    TextFieldIndexing::default()
        .set_tokenizer(TEXT_TOKENIZER)
        .set_index_option(IndexRecordOption::WithFreqsAndPositions)
}

/// The semantic domain of a cell path: the first dot-separated segment (`config`, `env`, `bin`,
/// `fn`, `fs`, …), or the whole path when there is no dot.
pub fn domain_of(cell_path: &str) -> String {
    let segments = split_cell_segments(cell_path);
    segments
        .first()
        .cloned()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| cell_path.to_string())
}

/// The key name of a cell path: the last dot-separated segment, with quotes/bracket indices
/// stripped and, for a quoted filesystem path, its final path component.
pub fn key_of(cell_path: &str) -> String {
    let segments = split_cell_segments(cell_path);
    let last = segments.last().cloned().unwrap_or_default();
    let last = last.trim_end_matches(']');
    let last = match last.find('[') {
        Some(index) if !last.starts_with('[') => &last[..index],
        _ => last,
    };
    let last = last.trim_matches('"');
    if last.contains('/') {
        last.rsplit('/').next().unwrap_or(last).to_string()
    } else {
        last.to_string()
    }
}

/// The `path_segments` text: the cell path split on `.` and `/` (quotes and brackets are
/// separators too), joined by spaces so tantivy tokenises per segment.
pub fn path_segments_text(cell_path: &str) -> String {
    let mut out = String::new();
    for part in cell_path.split(['.', '/', '[', ']']) {
        let trimmed = part.trim().trim_matches('"');
        if trimmed.is_empty() {
            continue;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(trimmed);
    }
    out
}

/// Split a cell path on dots outside quoted segments (`config."/a.b".x` → 3 segments).
pub fn split_cell_segments(cell_path: &str) -> Vec<String> {
    let mut segments = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    let mut escaped = false;
    for ch in cell_path.chars() {
        if escaped {
            current.push(ch);
            escaped = false;
            continue;
        }
        if in_quotes && ch == '\\' {
            escaped = true;
            current.push(ch);
            continue;
        }
        if ch == '"' {
            in_quotes = !in_quotes;
            current.push(ch);
            continue;
        }
        if ch == '.' && !in_quotes {
            segments.push(std::mem::take(&mut current));
            continue;
        }
        current.push(ch);
    }
    segments.push(current);
    segments
}

/// Whether a numeric option has both fast and stored enabled (used by tests).
pub fn numeric_is_fast_and_stored(options: &NumericOptions) -> bool {
    options.is_fast() && options.is_stored()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schema_has_every_named_field_and_expected_flags() {
        let schema = build_schema();
        assert!(fields_of(&schema).is_some());
        for name in FIELD_NAMES {
            assert!(schema.get_field(name).is_ok(), "missing field {name}");
        }
        let fields = fields_of(&schema).expect("fields");
        // value_text is indexed, not stored.
        let value_entry = schema.get_field_entry(fields.value_text);
        assert!(matches!(
            value_entry.field_type(),
            FieldType::Str(options)
                if options.get_indexing_options().is_some() && !options.is_stored()
        ));
        // hash is fast only and carries the raw 64-hex value.
        let hash_entry = schema.get_field_entry(fields.hash);
        assert!(matches!(
            hash_entry.field_type(),
            FieldType::Str(options) if options.is_fast() && !options.is_stored()
        ));
        // hash_short is stored only.
        let short_entry = schema.get_field_entry(fields.hash_short);
        assert!(matches!(
            short_entry.field_type(),
            FieldType::Str(options)
                if options.is_stored() && options.get_indexing_options().is_none()
        ));
        // tier and epoch are fast u64 and stored.
        let tier_entry = schema.get_field_entry(fields.tier);
        assert!(matches!(
            tier_entry.field_type(),
            FieldType::U64(options) if numeric_is_fast_and_stored(options)
        ));
        let epoch_entry = schema.get_field_entry(fields.epoch);
        assert!(matches!(
            epoch_entry.field_type(),
            FieldType::U64(options) if numeric_is_fast_and_stored(options)
        ));
        let secret_entry = schema.get_field_entry(fields.secret);
        assert!(matches!(
            secret_entry.field_type(),
            FieldType::Bool(options) if options.is_stored()
        ));
    }

    #[test]
    fn path_helpers_split_quotes_and_segments() {
        let path = "config.\"/tmp/a.toml\".daemon.port";
        assert_eq!(domain_of(path), "config");
        assert_eq!(key_of(path), "port");
        assert_eq!(path_segments_text(path), "config tmp a toml daemon port");
        assert_eq!(domain_of("env.PATH"), "env");
        assert_eq!(key_of("env.PATH"), "PATH");
        assert_eq!(
            key_of("config.\"/x/c.toml\".functions.codex-refresh"),
            "codex-refresh"
        );
        assert_eq!(key_of("fs.\"/tmp/dir/a.txt\""), "a.txt");
        assert_eq!(
            split_cell_segments("config.\"a.b\".x"),
            vec!["config".to_string(), "\"a.b\"".to_string(), "x".to_string()]
        );
    }
}
