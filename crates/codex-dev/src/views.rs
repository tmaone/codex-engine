//! `dev.files.<type>` views (§12.5, R158): structure as a view over the fs node. `fs` owns the
//! bytes; a view owns only derived structure (headings, links, keys, columns) and is offered only
//! when its toolset is enabled. Lists are bounded (≤ 200 entries).

use std::path::{Path, PathBuf};

use serde_json::{Value as JsonValue, json};

const MAX_ENTRIES: usize = 200;

/// The filetypes with a view.
pub const VIEW_TYPES: &[&str] = &["md", "json", "toml", "csv"];

/// The fields each view offers.
pub fn view_fields(filetype: &str) -> Vec<&'static str> {
    match filetype {
        "md" => vec!["headings", "links", "words", "code_blocks", "frontmatter"],
        "json" => vec!["keys", "valid", "size"],
        "toml" => vec!["tables", "valid", "size"],
        "csv" => vec!["columns", "rows"],
        _ => Vec::new(),
    }
}

/// The view type a file path names by its extension (`md`, `json`, `toml`, `csv`).
pub fn infer_type(file: &str) -> Option<&'static str> {
    let lower = file.to_ascii_lowercase();
    if lower.ends_with(".md") || lower.ends_with(".markdown") {
        Some("md")
    } else if lower.ends_with(".json") {
        Some("json")
    } else if lower.ends_with(".toml") {
        Some("toml")
    } else if lower.ends_with(".csv") {
        Some("csv")
    } else {
        None
    }
}

/// The MIME type of a view type (`dev.files.types.<mime>`).
pub fn mime_of(filetype: &str) -> &'static str {
    match filetype {
        "md" => "text/markdown",
        "json" => "application/json",
        "toml" => "application/toml",
        "csv" => "text/csv",
        _ => "application/octet-stream",
    }
}

/// The view type for a MIME type (`dev.files.types.<mime>`).
pub fn type_of_mime(mime: &str) -> Option<&'static str> {
    VIEW_TYPES
        .iter()
        .copied()
        .find(|filetype| mime_of(filetype) == mime)
}

/// The path a view reads: an absolute path as given, a relative path against the graph root
/// (never the process cwd — T185: a view does not change meaning with the caller's cwd).
pub fn resolve_path(root: &Path, file: &str) -> PathBuf {
    let path = Path::new(file);
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        root.join(path)
    }
}

/// Resolve `dev.files.<type>.<file>.<field>` against `root`.
pub fn view(root: &Path, filetype: &str, file: &str, field: &str) -> Result<JsonValue, String> {
    let path = resolve_path(root, file);
    let text = std::fs::read_to_string(&path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    match filetype {
        "md" => markdown_view(&text, field),
        "json" => json_view(&text, field),
        "toml" => toml_view(&text, field),
        "csv" => csv_view(&text, field),
        other => Err(format!(
            "no view for `{other}` (views: {})",
            VIEW_TYPES.join(", ")
        )),
    }
}

fn markdown_view(text: &str, field: &str) -> Result<JsonValue, String> {
    match field {
        "headings" => {
            let mut headings = Vec::new();
            let mut in_fence = false;
            for (index, line) in text.lines().enumerate() {
                let trimmed = line.trim_start();
                if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
                    in_fence = !in_fence;
                    continue;
                }
                if in_fence {
                    continue;
                }
                if trimmed.starts_with('#') {
                    let level = trimmed.chars().take_while(|c| *c == '#').count();
                    let rest = trimmed.trim_start_matches('#').trim();
                    if (1..=6).contains(&level) && !rest.is_empty() && headings.len() < MAX_ENTRIES
                    {
                        headings.push(json!({"level": level, "text": rest.trim_end_matches('#').trim(), "line": index + 1}));
                    }
                }
            }
            Ok(json!(headings))
        }
        "links" => {
            let mut links = Vec::new();
            let mut rest = text;
            while let Some(start) = rest.find("](") {
                let before = &rest[..start];
                let text_part = before
                    .rfind('[')
                    .map(|bracket| &before[bracket + 1..])
                    .unwrap_or("");
                let after = &rest[start + 2..];
                let end = after.find(')').unwrap_or(0);
                if links.len() < MAX_ENTRIES {
                    links.push(json!({"text": text_part, "url": &after[..end]}));
                }
                rest = &after[end.min(after.len())..];
                if rest.is_empty() {
                    break;
                }
            }
            Ok(json!(links))
        }
        "words" => Ok(json!(text.split_whitespace().count())),
        "code_blocks" => {
            let fences = text
                .lines()
                .filter(|line| {
                    let t = line.trim_start();
                    t.starts_with("```") || t.starts_with("~~~")
                })
                .count();
            Ok(json!(fences / 2))
        }
        "frontmatter" => {
            let mut keys = Vec::new();
            if text.starts_with("---") {
                for line in text.lines().skip(1) {
                    if line.trim() == "---" {
                        break;
                    }
                    if let Some((key, _)) = line.split_once(':') {
                        keys.push(json!(key.trim()));
                    }
                }
            }
            Ok(json!(keys))
        }
        other => Err(format!(
            "no md field `{other}` (fields: {})",
            view_fields("md").join(", ")
        )),
    }
}

fn json_view(text: &str, field: &str) -> Result<JsonValue, String> {
    match field {
        "valid" => Ok(json!(serde_json::from_str::<JsonValue>(text).is_ok())),
        "keys" => {
            let Ok(value) = serde_json::from_str::<JsonValue>(text) else {
                return Ok(json!([]));
            };
            let keys: Vec<String> = value
                .as_object()
                .map(|object| object.keys().cloned().collect())
                .unwrap_or_default();
            Ok(json!(
                keys.into_iter().take(MAX_ENTRIES).collect::<Vec<_>>()
            ))
        }
        "size" => Ok(json!(text.len())),
        other => Err(format!(
            "no json field `{other}` (fields: {})",
            view_fields("json").join(", ")
        )),
    }
}

fn toml_view(text: &str, field: &str) -> Result<JsonValue, String> {
    let parsed: Option<toml::Value> = toml::from_str(text).ok();
    match field {
        "valid" => Ok(json!(parsed.is_some())),
        "tables" => {
            let tables: Vec<String> = parsed
                .and_then(|value| value.as_table().cloned())
                .map(|table| {
                    table
                        .iter()
                        .filter(|(_, v)| v.is_table())
                        .map(|(k, _)| k.clone())
                        .take(MAX_ENTRIES)
                        .collect()
                })
                .unwrap_or_default();
            Ok(json!(tables))
        }
        "size" => Ok(json!(text.len())),
        other => Err(format!(
            "no toml field `{other}` (fields: {})",
            view_fields("toml").join(", ")
        )),
    }
}

fn csv_view(text: &str, field: &str) -> Result<JsonValue, String> {
    let mut lines = text.lines().filter(|line| !line.trim().is_empty());
    let header = lines.next().unwrap_or("");
    match field {
        "columns" => {
            let columns: Vec<String> = header
                .split(',')
                .map(|c| c.trim().trim_matches('"').to_string())
                .take(MAX_ENTRIES)
                .collect();
            Ok(json!(columns))
        }
        "rows" => Ok(json!(lines.count())),
        other => Err(format!(
            "no csv field `{other}` (fields: {})",
            view_fields("csv").join(", ")
        )),
    }
}
