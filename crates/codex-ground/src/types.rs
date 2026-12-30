//! The merged type record model and lookups (§13.2, §13.4; M8.0-DoR D3; ORD-142).
//!
//! `TypeRecord` is one row per MIME type with the union of the source facts and provenance
//! per source; `ExtensionCandidate` is one extension claimant (`type."x.ts"` returns two);
//! `Seed` is the parsed compiled seed; `TypeResolver` and `SeedResolver` expose the `type` and
//! `seed` domains through the existing graph/get path.

use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

use codex_graph::Resolver;
use codex_proto::{
    Cell, CellKind, CellPath, CodexError, DataValue, ErrorCode, ErrorPayload, Facet, FacetMap,
    SegmentKind,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::recognition::{HostProbe, recognize};
use crate::seed::Seed;

/// Per-source provenance recorded on a merged type record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceRef {
    /// Source name (`iana`, `mime-db`, `linguist`, `shared-mime-info`, `mime.types`,
    /// `macos-uti`, `libmagic`, `gap`).
    pub source: String,
    /// Snapshot date from `seed/provenance.json` (never query-time wall clock).
    pub date: String,
}

/// One merged type record (`type.mime.<mime>`), §13.2 / M8.0-DoR D3.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TypeRecord {
    /// The MIME type.
    pub mime: String,
    /// Extension claims (no leading dot), e.g. `ts`, `mts`.
    #[serde(default)]
    pub extensions: Vec<Arc<str>>,
    /// Glob patterns from shared-mime-info (e.g. `*.ts`).
    #[serde(default)]
    pub globs: Vec<String>,
    /// Aliases from shared-mime-info.
    #[serde(default)]
    pub aliases: Vec<String>,
    /// Which sources know this type, with their snapshot dates.
    #[serde(default)]
    pub sources: Vec<SourceRef>,
    /// Magic rule ids associated with this type.
    #[serde(default)]
    pub magic_rules: Vec<String>,
    /// `sub-class-of` parent from shared-mime-info.
    #[serde(default)]
    pub parent: Option<String>,
    /// Language id from linguist (when one language owns the type).
    #[serde(default)]
    pub language: Option<String>,
    /// `dev.files.<type>` view id (empty until M7.5).
    #[serde(default)]
    pub view: Option<String>,
    /// Capability families served (empty until M7.5).
    #[serde(default)]
    pub capabilities: Vec<String>,
}

/// One extension claimant in the extension index.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExtensionCandidate {
    /// Claimed MIME type.
    pub mime: String,
    /// Language when the claim came from linguist.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    /// Confidence (linguist 0.95 > mime-db 0.85 > mime.types 0.75).
    pub confidence: f64,
    /// Claimant sources, in source-priority order.
    pub sources: Vec<String>,
}

/// Filename-only rule (the Dockerfile gap and linguist filenames).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FilenameRule {
    /// Exact basename (`Dockerfile`).
    pub filename: String,
    /// MIME chosen for the filename.
    pub mime: String,
    /// Language id when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    /// Recognition confidence.
    pub confidence: f64,
    /// Source (`gap` or `linguist`).
    pub source: String,
}

/// One magic rule from the libmagic digest or the gap rules.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MagicRule {
    /// Rule id.
    pub id: String,
    /// Human label (`PNG`, `Parquet`).
    pub label: String,
    /// Signature bytes in `encoding` (`hex` or `ascii`).
    pub magic: String,
    /// `hex` or `ascii`.
    pub encoding: String,
    /// Byte offset.
    #[serde(default)]
    pub offset: usize,
    /// MIME type this rule recognizes.
    pub mime: String,
    /// Source (`libmagic` or `gap`).
    pub source: String,
}

/// Seed parse failure (the compiled seed is checked in tests; runtime uses a valid seed).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeedError {
    /// What failed.
    pub message: String,
}

impl SeedError {
    /// Build a seed error.
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl fmt::Display for SeedError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for SeedError {}

/// The JSON document behind `seed/types.json` (internal).
#[derive(Debug, Clone, Deserialize)]
pub(crate) struct SeedDocument {
    pub(crate) built: String,
    #[serde(default)]
    pub(crate) refreshed: Option<String>,
    #[serde(default)]
    pub(crate) types: BTreeMap<String, TypeRecord>,
    #[serde(default)]
    pub(crate) extensions: BTreeMap<String, Vec<ExtensionCandidate>>,
    #[serde(default)]
    pub(crate) filename_rules: Vec<FilenameRule>,
    #[serde(default)]
    pub(crate) magic_rules: Vec<MagicRule>,
    #[serde(default)]
    pub(crate) uti_mimes: BTreeMap<String, String>,
}

/// Normalize an extension argument (`x.ts`, `.ts`, `ts` → `ts`).
pub fn normalize_extension(input: &str) -> String {
    let trimmed = input.trim().trim_start_matches('.');
    if let Some((_, suffix)) = trimmed.rsplit_once('.') {
        return suffix.to_ascii_lowercase();
    }
    trimmed.to_ascii_lowercase()
}

fn validation(message: impl Into<String>) -> CodexError {
    CodexError::Coded(ErrorPayload::new(ErrorCode::Validation, message))
}

fn cell_from_json(
    path: &CellPath,
    kind: CellKind,
    value: Value,
    desc: impl Into<String>,
) -> Result<Cell, CodexError> {
    let data = DataValue::from_json(value).map_err(validation)?;
    let mut cell = Cell::with_basic_facets(path.clone(), kind, data);
    cell.set_facet(Facet::Desc, DataValue::Str(desc.into()));
    cell.set_facet(Facet::DescOrigin, DataValue::Str("generated".to_string()));
    Ok(cell)
}

fn key_segments(path: &CellPath) -> Result<Vec<String>, CodexError> {
    let mut keys = Vec::new();
    for segment in &path.segments {
        match &segment.kind {
            SegmentKind::Key(name) => keys.push(name.clone()),
            _ => return Err(validation("type and seed paths use key segments only")),
        }
    }
    Ok(keys)
}

fn looks_like_mime(text: &str) -> bool {
    let Some((left, right)) = text.split_once('/') else {
        return false;
    };
    !left.is_empty()
        && !right.is_empty()
        && !left.contains(char::is_whitespace)
        && !right.contains(char::is_whitespace)
        && left
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '.' || ch == '+' || ch == '-')
        && right
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '.' || ch == '+' || ch == '-')
}

fn looks_like_path(text: &str) -> bool {
    text.starts_with('/')
        || text.starts_with("./")
        || text.starts_with("../")
        || text.starts_with("~/")
        || text == "~"
        || (text.contains('/') && !looks_like_mime(text))
}

fn expand_tilde(text: &str) -> std::path::PathBuf {
    if text == "~" || text.starts_with("~/") {
        let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
        if let Some(home) = home {
            if text == "~" {
                return home;
            }
            return home.join(&text[2..]);
        }
    }
    std::path::PathBuf::from(text)
}

fn record_json(seed: &Seed, mime: &str) -> Result<Value, CodexError> {
    let Some(record) = seed.record(mime) else {
        return Err(CodexError::NotFound {
            path: format!("type.mime.{mime}"),
            candidates: seed
                .records()
                .filter(|record| record.mime.contains(mime))
                .take(5)
                .map(|record| record.mime.clone())
                .collect(),
        });
    };
    serde_json::to_value(record).map_err(|error| validation(error.to_string()))
}

fn candidates_json(seed: &Seed, raw: &str) -> Value {
    let ext = normalize_extension(raw);
    match serde_json::to_value(seed.candidates(&ext)) {
        Ok(value) => value,
        Err(_) => json!([]),
    }
}

/// The `type` domain resolver: `type."x.ts"` candidates, `type.mime.<mime>` merged record,
/// `type."<path>"` recognition.
#[derive(Debug)]
pub struct TypeResolver {
    seed: &'static Seed,
}

impl Default for TypeResolver {
    fn default() -> Self {
        Self::new()
    }
}

impl TypeResolver {
    /// Resolver over the compiled embedded seed.
    pub fn new() -> Self {
        Self {
            seed: Seed::embedded(),
        }
    }

    /// Resolver over a supplied seed (tests/fixtures).
    pub fn with_seed(seed: &'static Seed) -> Self {
        Self { seed }
    }

    fn root_cell(&self, path: &CellPath) -> Result<Cell, CodexError> {
        let value = json!({
            "types": self.seed.records().count(),
            "extensions": self.seed.extension_count(),
            "built": self.seed.built(),
            "version": self.seed.version(),
        });
        cell_from_json(path, CellKind::Directory, value, "type universe seed")
    }
}

impl Resolver for TypeResolver {
    fn domain(&self) -> &'static str {
        "type"
    }

    fn resolve(&self, path: &CellPath) -> Result<Cell, CodexError> {
        let keys = key_segments(path)?;
        if keys.is_empty() {
            return self.root_cell(path);
        }
        if keys[0] == "mime" {
            if keys.len() < 2 {
                return Err(CodexError::NotFound {
                    path: path.to_string(),
                    candidates: Vec::new(),
                });
            }
            let mime = if keys.len() == 2 {
                keys[1].clone()
            } else {
                keys[1..].join(".")
            };
            let value = record_json(self.seed, &mime)?;
            return cell_from_json(
                path,
                CellKind::File,
                value,
                format!("merged type record for {mime}"),
            );
        }
        if keys.len() > 1 {
            return Err(CodexError::NotFound {
                path: path.to_string(),
                candidates: vec!["mime".to_string()],
            });
        }
        let target = &keys[0];
        if looks_like_mime(target) {
            let value = record_json(self.seed, target)?;
            return cell_from_json(
                path,
                CellKind::File,
                value,
                format!("merged type record for {target}"),
            );
        }
        if looks_like_path(target)
            || self.seed.filename_rule(target).is_some()
            || (target.contains('.') && std::path::Path::new(target).exists())
        {
            let probe = HostProbe;
            let recognized = recognize(self.seed, &expand_tilde(target), &probe);
            let value =
                serde_json::to_value(recognized).map_err(|error| validation(error.to_string()))?;
            return cell_from_json(
                path,
                CellKind::File,
                value,
                format!("recognition for {target}"),
            );
        }
        let value = candidates_json(self.seed, target);
        cell_from_json(
            path,
            CellKind::File,
            value,
            format!("extension candidates for {}", normalize_extension(target)),
        )
    }

    fn children(&self, path: &CellPath) -> Result<Vec<Cell>, CodexError> {
        if !path.is_root() {
            self.resolve(path)?;
        }
        Ok(Vec::new())
    }

    fn facets(&self, path: &CellPath, _wanted: &[Facet]) -> Result<FacetMap, CodexError> {
        Ok(self.resolve(path)?.facets)
    }
}

/// The `seed` domain resolver: `seed.version`, `seed.built`, `seed.refreshed`.
#[derive(Debug)]
pub struct SeedResolver {
    seed: &'static Seed,
}

impl Default for SeedResolver {
    fn default() -> Self {
        Self::new()
    }
}

impl SeedResolver {
    /// Resolver over the compiled embedded seed.
    pub fn new() -> Self {
        Self {
            seed: Seed::embedded(),
        }
    }

    /// Resolver over a supplied seed (tests/fixtures).
    pub fn with_seed(seed: &'static Seed) -> Self {
        Self { seed }
    }

    fn value_for(&self, key: &str) -> Option<Value> {
        match key {
            "version" => Some(Value::String(self.seed.version().to_string())),
            "built" => Some(Value::String(self.seed.built().to_string())),
            "refreshed" => self
                .seed
                .refreshed()
                .map(|value| Value::String(value.to_string()))
                .or(Some(Value::Null)),
            _ => None,
        }
    }
}

impl Resolver for SeedResolver {
    fn domain(&self) -> &'static str {
        "seed"
    }

    fn resolve(&self, path: &CellPath) -> Result<Cell, CodexError> {
        let keys = key_segments(path)?;
        if keys.is_empty() {
            let mut map = serde_json::Map::new();
            map.insert(
                "version".to_string(),
                Value::String(self.seed.version().to_string()),
            );
            map.insert(
                "built".to_string(),
                Value::String(self.seed.built().to_string()),
            );
            map.insert(
                "refreshed".to_string(),
                self.seed
                    .refreshed()
                    .map(|value| Value::String(value.to_string()))
                    .unwrap_or(Value::Null),
            );
            return cell_from_json(
                path,
                CellKind::Directory,
                Value::Object(map),
                "compiled seed cells (version, built, refreshed)",
            );
        }
        if keys.len() > 1 {
            return Err(CodexError::NotFound {
                path: path.to_string(),
                candidates: Vec::new(),
            });
        }
        let Some(value) = self.value_for(&keys[0]) else {
            return Err(CodexError::NotFound {
                path: path.to_string(),
                candidates: vec![
                    "version".to_string(),
                    "built".to_string(),
                    "refreshed".to_string(),
                ],
            });
        };
        let kind = CellKind::Configuration;
        cell_from_json(path, kind, value, format!("seed@{}", keys[0]))
    }

    fn children(&self, path: &CellPath) -> Result<Vec<Cell>, CodexError> {
        if !path.is_root() {
            self.resolve(path)?;
            return Ok(Vec::new());
        }
        let mut cells = Vec::new();
        for key in ["version", "built", "refreshed"] {
            let child = child_path(path, key);
            cells.push(self.resolve(&child)?);
        }
        cells.sort_by_key(|cell| cell.path.to_string());
        Ok(cells)
    }

    fn facets(&self, path: &CellPath, _wanted: &[Facet]) -> Result<FacetMap, CodexError> {
        Ok(self.resolve(path)?.facets)
    }
}

fn child_path(parent: &CellPath, name: &str) -> CellPath {
    let mut segments = parent.segments.clone();
    segments.push(codex_proto::Segment {
        kind: SegmentKind::Key(name.to_string()),
        optional: false,
        call: None,
        span: codex_proto::Span::zero(),
    });
    CellPath {
        root: parent.root.clone(),
        segments,
    }
}

/// Convert a path to a string used in `NotFound` messages (kept public for the CLI).
pub fn display_path(path: &std::path::Path) -> String {
    path.to_string_lossy().into_owned()
}
