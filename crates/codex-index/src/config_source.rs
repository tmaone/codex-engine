//! Config-file node source (T121): parses fish, TOML or JSON files through the `codex-formats`
//! adapters and walks each parsed document to leaf cells.
//!
//! A cell path is `config."<file path>".<dotted key>` (fish function blocks live under
//! `.functions.<name>`, abbreviations under `.abbreviations.<name>`). The path is the file path as
//! supplied by the caller (no canonicalisation or tilde rewriting). `source` is
//! `<file>:<line>:<col>` anchored at the member/statement start. Every value passes through the
//! shared `SecretScrubber`: a secret key, a denylisted file or a whole-value secret shape makes
//! the node `secret` (masked preview, empty text); a secret embedded inside a larger value is
//! scrubbed in place and the node stays indexable.

use std::fs;
use std::path::{Path, PathBuf};

use codex_formats::{
    Adapter, Confidence, Document, FishAdapter, JsonAdapter, NixAdapter, Node, NodeKind,
    TomlAdapter,
};
use codex_proto::DataValue;
use codex_redact::{REDACTED, SecretScrubber};

use crate::node::{IndexNode, NodeSource, SECRET_PREVIEW, cap_preview, hash_bytes};
use crate::value_util::{
    canonical_value_bytes, config_tier, infer_value_type, is_big_value, is_binary_value,
    render_value, text_for,
};

/// Maximum directory depth of the optional `from_roots` walk.
pub const ROOT_WALK_MAX_DEPTH: usize = 8;

/// Maximum number of files the optional `from_roots` walk collects.
pub const ROOT_WALK_MAX_FILES: usize = 4096;

/// A skipped file and why (parse or read failure). Unknown extensions are skipped without a
/// diagnostic (they are simply not config files).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceDiagnostic {
    /// The file that was skipped.
    pub file: PathBuf,
    /// The error text.
    pub message: String,
}

/// A node source over explicit config files (fish, TOML, JSON).
#[derive(Debug, Clone, Default)]
pub struct ConfigFileSource {
    files: Vec<PathBuf>,
    nodes: Vec<IndexNode>,
    diagnostics: Vec<SourceDiagnostic>,
}

impl ConfigFileSource {
    /// Build the source over `files`. Files are parsed eagerly; a parse/read error is collected
    /// in [`ConfigFileSource::diagnostics`] and the file is skipped. An unknown extension is
    /// skipped silently.
    pub fn new(files: Vec<PathBuf>) -> Self {
        let scrubber = SecretScrubber::default();
        let mut nodes = Vec::new();
        let mut diagnostics = Vec::new();
        for file in &files {
            let bytes = match fs::read(file) {
                Ok(bytes) => bytes,
                Err(error) => {
                    diagnostics.push(SourceDiagnostic {
                        file: file.clone(),
                        message: format!("cannot read the file: {error}"),
                    });
                    continue;
                }
            };
            let Some(format) = choose_adapter(file, &bytes) else {
                continue;
            };
            let parsed = match parse_with(format, &bytes) {
                Ok(doc) => doc,
                Err(error) => {
                    diagnostics.push(SourceDiagnostic {
                        file: file.clone(),
                        message: error.to_string(),
                    });
                    continue;
                }
            };
            extract_document(file, format, &parsed, &scrubber, &mut nodes);
        }
        nodes.sort_by(|a, b| {
            a.cell_path
                .cmp(&b.cell_path)
                .then_with(|| a.hash.cmp(&b.hash))
        });
        Self {
            files,
            nodes,
            diagnostics,
        }
    }

    /// Convenience: collect fish/TOML/JSON files under `roots` with a bounded walk (depth
    /// [`ROOT_WALK_MAX_DEPTH`], at most [`ROOT_WALK_MAX_FILES`] files, sorted) and build the
    /// source from them.
    pub fn from_roots<I, P>(roots: I) -> Self
    where
        I: IntoIterator<Item = P>,
        P: AsRef<Path>,
    {
        let mut files = Vec::new();
        for root in roots {
            collect_config_files(root.as_ref(), 0, &mut files);
        }
        files.sort();
        files.dedup();
        Self::new(files)
    }

    /// The files this source was built from.
    pub fn files(&self) -> &[PathBuf] {
        &self.files
    }

    /// The skipped-file diagnostics in input order.
    pub fn diagnostics(&self) -> &[SourceDiagnostic] {
        &self.diagnostics
    }

    /// Borrow the built nodes in deterministic `cell_path` order.
    pub fn nodes_ref(&self) -> &[IndexNode] {
        &self.nodes
    }
}

impl NodeSource for ConfigFileSource {
    fn nodes(&self) -> Vec<IndexNode> {
        self.nodes.clone()
    }
}

/// The three config formats the node source reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Format {
    /// fish (`config.fish`).
    Fish,
    /// TOML (`*.toml`).
    Toml,
    /// JSON (`*.json`).
    Json,
    /// Nix (`*.nix`) — the read-only structural reader (SR-13).
    Nix,
}

impl Format {
    /// The adapter id (`fish`, `toml`, `json`).
    pub(crate) fn id(self) -> &'static str {
        match self {
            Format::Fish => "fish",
            Format::Toml => "toml",
            Format::Json => "json",
            Format::Nix => "nix",
        }
    }
}

fn collect_config_files(path: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if depth > ROOT_WALK_MAX_DEPTH || out.len() >= ROOT_WALK_MAX_FILES {
        return;
    }
    let metadata = match fs::metadata(path) {
        Ok(metadata) => metadata,
        Err(_) => return,
    };
    if metadata.is_file() {
        if is_config_extension(path) {
            out.push(path.to_path_buf());
        }
        return;
    }
    if !metadata.is_dir() {
        return;
    }
    let entries = match fs::read_dir(path) {
        Ok(entries) => entries,
        Err(_) => return,
    };
    let mut children: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .collect();
    children.sort();
    for child in children {
        if out.len() >= ROOT_WALK_MAX_FILES {
            break;
        }
        collect_config_files(&child, depth + 1, out);
    }
}

fn extension_of(path: &Path) -> Option<String> {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.to_ascii_lowercase())
}

fn is_config_extension(path: &Path) -> bool {
    matches!(
        extension_of(path).as_deref(),
        Some("fish" | "toml" | "json" | "nix")
    )
}

fn preferred_adapter(path: &Path) -> Option<Format> {
    match extension_of(path).as_deref() {
        Some("fish") => Some(Format::Fish),
        Some("toml") => Some(Format::Toml),
        Some("json") => Some(Format::Json),
        Some("nix") => Some(Format::Nix),
        _ => None,
    }
}

/// Choose among the three adapters with `codex-formats::Adapter::sniff` and the extension hint;
/// an unknown extension is skipped.
fn choose_adapter(path: &Path, bytes: &[u8]) -> Option<Format> {
    let preferred = preferred_adapter(path)?;
    let hint = format!(
        ".{}",
        path.extension().and_then(|e| e.to_str()).unwrap_or("")
    );
    let fish = FishAdapter::new();
    let toml = TomlAdapter::new();
    let json = JsonAdapter::new();
    let nix = NixAdapter::new();
    let candidates: [(Format, Confidence); 4] = [
        (Format::Fish, fish.sniff(bytes, Some(&hint))),
        (Format::Toml, toml.sniff(bytes, Some(&hint))),
        (Format::Json, json.sniff(bytes, Some(&hint))),
        (Format::Nix, nix.sniff(bytes, Some(&hint))),
    ];
    let mut chosen = preferred;
    let mut best = Confidence::No;
    for (format, confidence) in candidates {
        let better = confidence > best
            || (confidence == best && confidence != Confidence::No && format == preferred);
        if better {
            best = confidence;
            chosen = format;
        }
    }
    Some(chosen)
}

fn parse_with(format: Format, bytes: &[u8]) -> codex_formats::Result<Document> {
    match format {
        Format::Fish => FishAdapter::new().parse(bytes),
        Format::Toml => TomlAdapter::new().parse(bytes),
        Format::Json => JsonAdapter::new().parse(bytes),
        Format::Nix => NixAdapter::new().parse(bytes),
    }
}

fn extract_document(
    file: &Path,
    format: Format,
    doc: &Document,
    scrubber: &SecretScrubber,
    out: &mut Vec<IndexNode>,
) {
    let adapter_id = format.id();
    let file_text = file.to_string_lossy().to_string();
    let prefix = format!("config.\"{}\"", escape_cell_text(&file_text));
    let tier = config_tier(file);
    let file_secret = scrubber.is_secret_path(file).is_some();
    let root = doc.value();
    let cst = &doc.cst().root;
    match root {
        DataValue::Map(map) => {
            walk_map(
                doc,
                format,
                &file_text,
                &prefix,
                tier,
                file_secret,
                scrubber,
                map,
                cst,
                &[],
                out,
            );
        }
        other => {
            push_leaf(
                doc,
                adapter_id,
                file_text,
                prefix,
                tier,
                file_secret,
                scrubber,
                &[],
                format == Format::Fish,
                other,
                cst.span.start,
                out,
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn walk_map(
    doc: &Document,
    format: Format,
    file_text: &str,
    prefix: &str,
    tier: u8,
    file_secret: bool,
    scrubber: &SecretScrubber,
    map: &codex_proto::Map,
    cst_object: &Node,
    segments: &[String],
    out: &mut Vec<IndexNode>,
) {
    let adapter_id = format.id();
    for (key, value) in map.iter() {
        let member = find_member(cst_object, key);
        let anchor = member
            .map(|node| node.span.start)
            .unwrap_or(cst_object.span.start);
        let mut next_segments = segments.to_vec();
        if format == Format::Fish {
            let fish_role = if matches!(value, DataValue::List(_)) {
                FishRole::Variable
            } else {
                let source_text = member
                    .and_then(|node| fish_span_text(doc, node))
                    .unwrap_or_default();
                let trimmed = source_text.trim_start();
                if trimmed.starts_with("function ") || trimmed.starts_with("function\t") {
                    FishRole::Function
                } else if trimmed.starts_with("abbr") {
                    FishRole::Abbreviation
                } else {
                    FishRole::Variable
                }
            };
            match fish_role {
                FishRole::Function => {
                    next_segments.push("functions".to_string());
                    next_segments.push(key.to_string());
                }
                FishRole::Abbreviation => {
                    next_segments.push("abbreviations".to_string());
                    next_segments.push(key.to_string());
                }
                FishRole::Variable => next_segments.push(key.to_string()),
            }
        } else {
            next_segments.push(key.to_string());
        }
        match value {
            DataValue::Map(child_map) => {
                let child_cst = member
                    .and_then(|node| node.member_value())
                    .unwrap_or(cst_object);
                walk_map(
                    doc,
                    format,
                    file_text,
                    prefix,
                    tier,
                    file_secret,
                    scrubber,
                    child_map,
                    child_cst,
                    &next_segments,
                    out,
                );
            }
            leaf => {
                push_leaf(
                    doc,
                    adapter_id,
                    file_text.to_string(),
                    prefix.to_string(),
                    tier,
                    file_secret,
                    scrubber,
                    &next_segments,
                    adapter_id == "fish",
                    leaf,
                    anchor,
                    out,
                );
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FishRole {
    Variable,
    Function,
    Abbreviation,
}

fn find_member<'a>(object: &'a Node, key: &str) -> Option<&'a Node> {
    object
        .children
        .iter()
        .rev()
        .find(|node| node.kind == NodeKind::Member && node.name.as_deref() == Some(key))
}

fn fish_span_text(doc: &Document, node: &Node) -> Option<String> {
    let text = doc.text();
    let start = node.span.start;
    let end = node.span.end;
    text.get(start..end).map(|slice| slice.to_string())
}

#[allow(clippy::too_many_arguments)]
fn push_leaf(
    doc: &Document,
    adapter_id: &str,
    file_text: String,
    prefix: String,
    tier: u8,
    file_secret: bool,
    scrubber: &SecretScrubber,
    segments: &[String],
    fish: bool,
    value: &DataValue,
    anchor: usize,
    out: &mut Vec<IndexNode>,
) {
    let dotted = segments.join(".");
    let cell_path = if segments.is_empty() {
        prefix.clone()
    } else {
        let formatted = segments
            .iter()
            .map(|segment| format_segment(segment))
            .collect::<Vec<_>>()
            .join(".");
        format!("{prefix}.{formatted}")
    };
    let (kind, desc, ops) = if fish {
        let last = segments.last().map(String::as_str).unwrap_or("");
        if segments
            .get(segments.len().saturating_sub(2))
            .is_some_and(|parent| parent == "functions")
        {
            (
                "block",
                format!("function {last}"),
                ops_for(adapter_id, value),
            )
        } else if segments
            .get(segments.len().saturating_sub(2))
            .is_some_and(|parent| parent == "abbreviations")
        {
            (
                "block",
                format!("abbreviation {last}"),
                ops_for(adapter_id, value),
            )
        } else {
            let desc = match value {
                DataValue::List(items) => format!(
                    "{last} assignment; {} {}",
                    items.len(),
                    if items.len() == 1 { "entry" } else { "entries" }
                ),
                _ => format!("{last} block"),
            };
            ("block", desc, ops_for(adapter_id, value))
        }
    } else {
        let value_type = infer_value_type(segments.last().map(String::as_str).unwrap_or(""), value);
        let desc = match value {
            DataValue::List(items) => {
                format!("config key {dotted}; {value_type}; {} items", items.len())
            }
            _ => format!("config key {dotted}; {value_type}"),
        };
        ("key", desc, ops_for(adapter_id, value))
    };
    let value_type = infer_value_type(segments.last().map(String::as_str).unwrap_or(""), value);
    let raw = render_value(value);
    let scrub_outcome = scrubber.scrub(&raw);
    let key_secret = segments
        .iter()
        .any(|segment| scrubber.is_secret_key(segment));
    let whole_secret = scrub_outcome.found && scrub_outcome.text.trim() == REDACTED;
    let secret = file_secret || key_secret || whole_secret;
    let binary = is_binary_value(value);
    let big = is_big_value(value);
    let preview = if secret {
        SECRET_PREVIEW.to_string()
    } else {
        cap_preview(&scrub_outcome.text)
    };
    let value_text = text_for(&scrub_outcome.text, secret, binary, big);
    let hash = hash_bytes(&canonical_value_bytes(value));
    let (line, col) = source_location(doc, adapter_id, anchor);
    let source = format!("{file_text}:{line}:{col}");
    out.push(IndexNode::generated(
        cell_path, tier, kind, preview, value_type, source, hash, desc, ops, secret, value_text,
    ));
}

fn ops_for(adapter_id: &str, value: &DataValue) -> Vec<String> {
    // All three adapters are writable and support `set`/`rollback`; lists additionally support
    // `append`/`remove`.
    let mut ops = vec!["set".to_string()];
    if matches!(value, DataValue::List(_)) && matches!(adapter_id, "fish" | "toml" | "json") {
        ops.push("append".to_string());
        ops.push("remove".to_string());
    }
    ops.push("rollback".to_string());
    ops
}

fn source_location(doc: &Document, adapter_id: &str, anchor: usize) -> (u32, u32) {
    // Fish CST spans are offsets into the text view; JSON/TOML spans are absolute bytes and
    // include the UTF-8 BOM base when present.
    let base = if adapter_id == "fish" || !doc.has_bom() {
        0
    } else {
        3
    };
    let local = anchor.saturating_sub(base);
    codex_proto::span::line_col(doc.text(), local)
}

/// Format one cell-path segment: bare when safe, double-quoted with `\"`/`\\` escapes otherwise.
pub(crate) fn format_segment(segment: &str) -> String {
    let mut chars = segment.chars();
    let safe_first = chars
        .next()
        .is_some_and(|ch| ch.is_ascii_alphabetic() || ch == '_');
    let safe_rest = segment
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-');
    if safe_first && safe_rest {
        segment.to_string()
    } else {
        format!("\"{}\"", escape_cell_text(segment))
    }
}

fn escape_cell_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            other => out.push(other),
        }
    }
    out
}
