//! Shared value helpers for the T121 node sources: canonical bytes, rendering, type inference,
//! ownership tiers and the whole-value secret test.

use std::path::{Path, PathBuf};

use codex_proto::DataValue;
use serde_json::Value as Json;

use crate::node::{VALUE_TEXT_BIG_THRESHOLD, cap_value_text, hash_bytes};

/// Canonical JSON bytes of a `DataValue`: compact JSON with every object's keys sorted. This is
/// the byte string the content hash is taken over; formatting in the source file never matters.
pub(crate) fn canonical_value_bytes(value: &DataValue) -> Vec<u8> {
    let json = canonical_json(value.to_json());
    serde_json::to_vec(&json).unwrap_or_default()
}

fn canonical_json(value: Json) -> Json {
    match value {
        Json::Object(map) => {
            let mut keys: Vec<String> = map.keys().cloned().collect();
            keys.sort();
            let mut sorted = serde_json::Map::new();
            for key in keys {
                if let Some(v) = map.get(&key) {
                    sorted.insert(key, canonical_json(v.clone()));
                }
            }
            Json::Object(sorted)
        }
        Json::Array(items) => Json::Array(items.into_iter().map(canonical_json).collect()),
        other => other,
    }
}

/// The full 64-hex content hash of `value` (canonical bytes).
pub(crate) fn value_hash(value: &DataValue) -> String {
    hash_bytes(&canonical_value_bytes(value))
}

/// Whether a value contains raw bytes (binary; `value_text` stays empty).
pub(crate) fn is_binary_value(value: &DataValue) -> bool {
    match value {
        DataValue::Bytes(_) => true,
        DataValue::List(items) => items.iter().any(is_binary_value),
        DataValue::Map(map) => map.values().any(is_binary_value),
        _ => false,
    }
}

/// Whether the value is "big" under the 64 KiB embedding threshold (canonical bytes > 64 KiB).
pub(crate) fn is_big_value(value: &DataValue) -> bool {
    canonical_value_bytes(value).len() > VALUE_TEXT_BIG_THRESHOLD
}

/// Render a `DataValue` as the preview/text string: strings unquoted, lists as `[a, b]`, maps as
/// `{k: v}`. The result is passed through `SecretScrubber` before capping.
pub(crate) fn render_value(value: &DataValue) -> String {
    match value {
        DataValue::Null => "null".to_string(),
        DataValue::Bool(b) => b.to_string(),
        DataValue::Int(i) => i.to_string(),
        DataValue::Float(f) => format!("{f}"),
        DataValue::Str(s) => s.clone(),
        DataValue::Bytes(bytes) => format!("<binary {} bytes>", bytes.len()),
        DataValue::Path(path) => path.display().to_string(),
        DataValue::List(items) => {
            let parts: Vec<String> = items.iter().map(render_value).collect();
            format!("[{}]", parts.join(", "))
        }
        DataValue::Map(map) => {
            let parts: Vec<String> = map
                .iter()
                .map(|(key, value)| format!("{key}: {}", render_value(value)))
                .collect();
            format!("{{{}}}", parts.join(", "))
        }
        other => other.to_json().to_string(),
    }
}

/// Whether a key name is a path-list key (`PATH`, `*_PATH`, `paths`, `*_paths`).
pub(crate) fn key_is_path_like(key: &str) -> bool {
    let lower = key.to_ascii_lowercase();
    lower == "path"
        || lower == "paths"
        || lower.ends_with("_path")
        || lower.ends_with("_paths")
        || lower.ends_with("path")
}

/// Infer the value type label from the parsed value (and the key for path-list inference).
pub(crate) fn infer_value_type(key: &str, value: &DataValue) -> String {
    match value {
        DataValue::Null => "Null".to_string(),
        DataValue::Bool(_) => "Bool".to_string(),
        DataValue::Int(_) => "Int".to_string(),
        DataValue::Float(_) => "Float".to_string(),
        DataValue::Str(_) => "Str".to_string(),
        DataValue::Bytes(_) => "Bytes".to_string(),
        DataValue::Path(_) => "Path".to_string(),
        DataValue::List(items) => {
            if items.is_empty() {
                if key_is_path_like(key) {
                    return "List<Path>".to_string();
                }
                return "List<Any>".to_string();
            }
            let all_str = items
                .iter()
                .all(|item| matches!(item, DataValue::Str(_) | DataValue::Path(_)));
            if all_str && key_is_path_like(key) {
                return "List<Path>".to_string();
            }
            let mut inner: Option<String> = None;
            let mut same = true;
            for item in items {
                let ty = infer_value_type("", item);
                match &inner {
                    None => inner = Some(ty),
                    Some(first) if *first != ty => same = false,
                    _ => {}
                }
            }
            let inner = if same {
                inner.unwrap_or_else(|| "Any".to_string())
            } else {
                "Any".to_string()
            };
            format!("List<{inner}>")
        }
        DataValue::Map(_) => "Map".to_string(),
        DataValue::Table(_) => "Table".to_string(),
        DataValue::Ref(_) => "Ref".to_string(),
        DataValue::Error(_) => "Error".to_string(),
        DataValue::Size(_) => "Size".to_string(),
        DataValue::Duration(_) => "Duration".to_string(),
        DataValue::Percent(_) => "Percent".to_string(),
        DataValue::Date(_) => "Date".to_string(),
        DataValue::Regex(_) => "Regex".to_string(),
        DataValue::Range(_) => "Range".to_string(),
    }
}

/// The lexical text for a node. Secret, binary and big values are left empty; otherwise the
/// scrubbed text is capped at 4 KiB.
pub(crate) fn text_for(raw_scrubbed: &str, secret: bool, binary: bool, big: bool) -> String {
    if secret || binary || big {
        return String::new();
    }
    cap_value_text(raw_scrubbed)
}

/// The ownership tier for a filesystem path:
/// * 0 — system: under `/etc`;
/// * 1 — project: inside a git worktree (a `.git` ancestor), or a relative path that resolves to
///   one;
/// * 2 — user/other: home (including `~/.config`), `~`-prefixed paths, temporary and other paths.
pub(crate) fn ownership_tier(path: &Path) -> u8 {
    if path.starts_with(Path::new("/etc")) {
        return 0;
    }
    let resolved: PathBuf = if path.is_relative() {
        match std::env::current_dir() {
            Ok(cwd) => cwd.join(path),
            Err(_) => path.to_path_buf(),
        }
    } else {
        path.to_path_buf()
    };
    if has_git_ancestor(&resolved) {
        return 1;
    }
    let display = path.to_string_lossy();
    if display == "~" || display.starts_with("~/") {
        return 2;
    }
    if let Some(home) = std::env::var_os("HOME")
        && resolved.starts_with(PathBuf::from(home))
    {
        return 2;
    }
    2
}

fn has_git_ancestor(path: &Path) -> bool {
    let mut current = Some(path);
    while let Some(dir) = current {
        if dir.join(".git").exists() {
            return true;
        }
        current = dir.parent();
    }
    false
}

/// The config tier is the ownership tier (system 0, project 1, user 2).
pub(crate) fn config_tier(path: &Path) -> u8 {
    ownership_tier(path)
}
