//! The unit corpus for the dense sidecar (M3-DoR D3; §25.9 C0).
//!
//! Two unit kinds come from the harvested dataset under a data root (`data/` by default, or
//! `CODEX_SEMANTIC_UNITS_DIR`):
//!
//! - **cards** — `cards/_manifest.json` lists the snapshots; every `<snapshot>/<name>/card.json`
//!   is one unit. The unit text is §25.9's **C0**: `name — first sentence of synopsis` (the first
//!   sentence is cut at the first period or 160 chars).
//! - **programs** — `programs/_index.json` lists the snapshots; every line of
//!   `<snapshot>/programs.jsonl` is one unit. The programs record carries no prose, so the unit
//!   text is `name — class program, at ≤real_path≤` (C0's shape over the fields that exist).
//!
//! Units are sorted by id and deduplicated, so the same corpus always encodes in the same order.

use std::fs;
use std::path::{Path, PathBuf};

use codex_proto::{CodexError, ErrorCode, ErrorPayload};

/// The environment variable that overrides the data root.
pub const UNITS_DIR_ENV: &str = "CODEX_SEMANTIC_UNITS_DIR";
/// The default data root (relative to the working directory).
pub const DEFAULT_UNITS_DIR: &str = "data";
/// The longest first sentence kept by the C0 text builder.
pub const C0_SENTENCE_MAX: usize = 160;

/// Which unit corpus to load.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnitKind {
    /// Program cards (`data/cards`).
    Cards,
    /// Program records (`data/programs`).
    Programs,
    /// Both corpora.
    All,
}

impl UnitKind {
    /// The kind as stored in the metadata (`cards`, `programs`, `all`).
    #[must_use]
    pub fn as_str(&self) -> &'static str {
        match self {
            UnitKind::Cards => "cards",
            UnitKind::Programs => "programs",
            UnitKind::All => "all",
        }
    }

    /// Parse a kind from its canonical name.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "cards" => Some(UnitKind::Cards),
            "programs" => Some(UnitKind::Programs),
            "all" => Some(UnitKind::All),
            _ => None,
        }
    }
}

/// One unit to embed: a stable id and its text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SemanticUnit {
    /// The unit id (the card id for cards; `<snapshot>/<name>` for programs).
    pub id: String,
    /// The unit text (C0 for cards; the programs record's fields).
    pub text: String,
}

fn not_found(message: String) -> CodexError {
    CodexError::Coded(ErrorPayload::new(ErrorCode::NotFound, message))
}

fn malformed(message: String) -> CodexError {
    CodexError::Coded(ErrorPayload::new(ErrorCode::Validation, message))
}

/// The data root: `CODEX_SEMANTIC_UNITS_DIR` when set and non-empty, else `data`.
#[must_use]
pub fn units_root() -> PathBuf {
    match std::env::var(UNITS_DIR_ENV) {
        Ok(value) if !value.trim().is_empty() => PathBuf::from(value),
        _ => PathBuf::from(DEFAULT_UNITS_DIR),
    }
}

/// The first sentence of `text`: cut at the first period followed by a space or end, trimmed,
/// capped at [`C0_SENTENCE_MAX`] chars (with an ellipsis when cut).
#[must_use]
pub fn first_sentence(text: &str) -> String {
    let collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let cut = collapsed
        .find(". ")
        .map(|index| index + 1)
        .or_else(|| {
            if collapsed.ends_with('.') {
                Some(collapsed.len())
            } else {
                None
            }
        })
        .unwrap_or(collapsed.len());
    let sentence = collapsed[..cut].trim().trim_end_matches('.').trim();
    if sentence.chars().count() > C0_SENTENCE_MAX {
        let mut short: String = sentence.chars().take(C0_SENTENCE_MAX).collect();
        short.push('…');
        short
    } else {
        sentence.to_string()
    }
}

/// The C0 unit text: `name — first sentence` (or just the name when there is no sentence).
#[must_use]
pub fn c0_text(name: &str, synopsis: &str) -> String {
    let sentence = first_sentence(synopsis);
    if sentence.is_empty() {
        name.to_string()
    } else {
        format!("{name} — {sentence}")
    }
}

fn string_at<'a>(value: &'a serde_json::Value, pointer: &str) -> Option<&'a str> {
    value.pointer(pointer).and_then(serde_json::Value::as_str)
}

/// Load every card under `root/cards`: each snapshot listed in `_manifest.json`, each subdirectory
/// with a `card.json`.
pub fn load_cards(root: &Path) -> Result<Vec<SemanticUnit>, CodexError> {
    let manifest_path = root.join("cards").join("_manifest.json");
    if !manifest_path.is_file() {
        return Err(not_found(format!(
            "cards manifest not found at `{}` — set {UNITS_DIR_ENV} to the data root",
            manifest_path.display()
        )));
    }
    let manifest: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&manifest_path).map_err(|error| {
            malformed(format!(
                "cannot read `{}`: {error}",
                manifest_path.display()
            ))
        })?)
        .map_err(|error| {
            malformed(format!(
                "cannot parse `{}`: {error}",
                manifest_path.display()
            ))
        })?;
    let mut snapshots: Vec<String> = manifest
        .get("snapshots")
        .and_then(serde_json::Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    snapshots.sort();
    let mut units = Vec::new();
    for snapshot in snapshots {
        let snapshot_dir = root.join("cards").join(&snapshot);
        let Ok(entries) = fs::read_dir(&snapshot_dir) else {
            continue;
        };
        let mut names: Vec<String> = entries
            .filter_map(Result::ok)
            .filter(|entry| entry.path().is_dir())
            .map(|entry| entry.file_name().to_string_lossy().to_string())
            .collect();
        names.sort();
        for name in names {
            let card_path = snapshot_dir.join(&name).join("card.json");
            let Ok(text) = fs::read_to_string(&card_path) else {
                continue;
            };
            let Ok(card) = serde_json::from_str::<serde_json::Value>(&text) else {
                continue;
            };
            let program_name = string_at(&card, "/program/value/name").unwrap_or(&name);
            let synopsis = string_at(&card, "/synopsis/value/text")
                .or_else(|| string_at(&card, "/description/value/text"))
                .unwrap_or("");
            let id = string_at(&card, "/card_id")
                .map(str::to_string)
                .unwrap_or_else(|| format!("{snapshot}/{name}"));
            units.push(SemanticUnit {
                id,
                text: c0_text(program_name, synopsis),
            });
        }
    }
    Ok(units)
}

/// Load every program under `root/programs`: each snapshot listed in `_index.json`, each line of
/// its `programs.jsonl`.
pub fn load_programs(root: &Path) -> Result<Vec<SemanticUnit>, CodexError> {
    let index_path = root.join("programs").join("_index.json");
    if !index_path.is_file() {
        return Err(not_found(format!(
            "programs index not found at `{}` — set {UNITS_DIR_ENV} to the data root",
            index_path.display()
        )));
    }
    let index: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&index_path).map_err(|error| {
            malformed(format!("cannot read `{}`: {error}", index_path.display()))
        })?)
        .map_err(|error| malformed(format!("cannot parse `{}`: {error}", index_path.display())))?;
    let mut snapshots: Vec<String> = index
        .get("snapshots")
        .and_then(serde_json::Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    item.get("snapshot")
                        .and_then(serde_json::Value::as_str)
                        .map(str::to_string)
                })
                .collect()
        })
        .unwrap_or_default();
    snapshots.sort();
    let mut units = Vec::new();
    for snapshot in snapshots {
        let jsonl = root.join("programs").join(&snapshot).join("programs.jsonl");
        let Ok(text) = fs::read_to_string(&jsonl) else {
            continue;
        };
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            let Ok(record) = serde_json::from_str::<serde_json::Value>(line) else {
                continue;
            };
            let Some(name) = record.get("name").and_then(serde_json::Value::as_str) else {
                continue;
            };
            let class = record
                .get("class")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("program");
            let real_path = record
                .get("real_path")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("");
            let owner = record
                .get("owner")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("");
            let mut text = format!("{name} — {class} program");
            if !owner.is_empty() && owner != name {
                text.push_str(&format!(", owner {owner}"));
            }
            if !real_path.is_empty() {
                text.push_str(&format!(", at {real_path}"));
            }
            units.push(SemanticUnit {
                id: format!("{snapshot}/{name}"),
                text,
            });
        }
    }
    Ok(units)
}

/// Load the units of one kind from `root`, sorted by id, deduplicated, and optionally cut to the
/// first `limit` units.
pub fn load_units(
    root: &Path,
    kind: UnitKind,
    limit: Option<usize>,
) -> Result<Vec<SemanticUnit>, CodexError> {
    let mut units = match kind {
        UnitKind::Cards => load_cards(root)?,
        UnitKind::Programs => load_programs(root)?,
        UnitKind::All => {
            let mut all = load_cards(root)?;
            all.extend(load_programs(root)?);
            all
        }
    };
    units.sort_by(|left, right| left.id.cmp(&right.id));
    units.dedup_by(|left, right| left.id == right.id);
    if let Some(limit) = limit {
        units.truncate(limit);
    }
    Ok(units)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn c0_text_takes_name_and_the_first_sentence() {
        assert_eq!(
            c0_text("jq", "Command-line JSON processor. Usage: jq [options]."),
            "jq — Command-line JSON processor"
        );
        assert_eq!(c0_text("sed", "stream editor"), "sed — stream editor");
        assert_eq!(c0_text("bare", ""), "bare");
        assert_eq!(
            c0_text("wrap", "A sentence that ends with a period."),
            "wrap — A sentence that ends with a period"
        );
        let long = "x".repeat(400);
        let text = first_sentence(&format!("{long}. more"));
        assert!(text.ends_with('…'));
        assert_eq!(text.chars().count(), C0_SENTENCE_MAX + 1);
        assert_eq!(UnitKind::parse("cards"), Some(UnitKind::Cards));
        assert_eq!(UnitKind::parse("nope"), None);
    }
}
