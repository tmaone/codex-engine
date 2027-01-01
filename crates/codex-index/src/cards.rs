//! The card corpus for the semantic evaluation (T145; M3-DoR D6): the finished `cards-full`
//! release loaded as card documents, the lexical nodes and the dense units built from the
//! **same card ids**, so the lexical and dense lists share ids and RRF overlap is real.
//!
//! `cards-full` is `data/lingual/releases/<id>/records/card.description.jsonl`: one record per
//! (snapshot, program) with the produced description `text`. The card id is
//! `<family-dir>/<snapshot>/<program>` — the `data/cards` `card_id` (`family-dir` is the
//! snapshot without its `-YYYY-MM-DD` date suffix). The corpus is read-only input to a
//! measurement: nothing here writes to `data/`.

use std::path::Path;

use codex_proto::{CodexError, ErrorCode, ErrorPayload};

use crate::node::IndexNode;
use crate::semantic::{SemanticUnit, c0_text};

/// The longest `value_preview` kept for a card node (chars).
pub const CARD_PREVIEW_MAX: usize = 120;

/// One card of the finished release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardDoc {
    /// The card id: `<family-dir>/<snapshot>/<program>`.
    pub id: String,
    /// The program name (the card's judged unit).
    pub program: String,
    /// The snapshot (`alpine-3.24-arm64-2026-12-26`, …).
    pub snapshot: String,
    /// The family (`alpine`, `macos`, …).
    pub family: String,
    /// The produced description (`card.description` text).
    pub text: String,
}

fn validation(message: String) -> CodexError {
    CodexError::Coded(ErrorPayload::new(ErrorCode::Validation, message))
}

/// The family directory of a snapshot: the snapshot without its trailing `-YYYY-MM-DD`.
#[must_use]
pub fn family_dir(snapshot: &str) -> String {
    let bytes = snapshot.as_bytes();
    if bytes.len() >= 11 {
        let tail = &snapshot[snapshot.len() - 11..];
        let date = tail.strip_prefix('-').unwrap_or("");
        let parts: Vec<&str> = date.split('-').collect();
        if parts.len() == 3
            && parts[0].len() == 4
            && parts[1].len() == 2
            && parts[2].len() == 2
            && parts
                .iter()
                .all(|part| part.chars().all(|c| c.is_ascii_digit()))
        {
            return snapshot[..snapshot.len() - 11].to_string();
        }
    }
    snapshot.to_string()
}

/// The card id of a `(snapshot, program)` pair: `<family-dir>/<snapshot>/<program>`.
#[must_use]
pub fn card_id(snapshot: &str, program: &str) -> String {
    format!("{}/{snapshot}/{program}", family_dir(snapshot))
}

/// The program of a card id (its last path component).
#[must_use]
pub fn program_of(card_id: &str) -> &str {
    card_id.rsplit('/').next().unwrap_or(card_id)
}

/// Load the cards of a `cards-full` release (`records/card.description.jsonl`) sorted by id.
pub fn load_cards_full(path: &Path) -> Result<Vec<CardDoc>, CodexError> {
    let text = std::fs::read_to_string(path).map_err(|error| {
        validation(format!(
            "cannot read the cards-full release `{}`: {error}",
            path.display()
        ))
    })?;
    let mut docs = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let record: serde_json::Value = serde_json::from_str(line).map_err(|error| {
            validation(format!(
                "cannot parse `{}` line {}: {error}",
                path.display(),
                index + 1
            ))
        })?;
        let snapshot = record
            .get("snapshot")
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| {
                validation(format!(
                    "`{}` line {} has no snapshot",
                    path.display(),
                    index + 1
                ))
            })?;
        let program = record
            .pointer("/subject/program")
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| {
                validation(format!(
                    "`{}` line {} has no subject.program",
                    path.display(),
                    index + 1
                ))
            })?;
        let family = record
            .get("family")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("");
        let body = record
            .get("text")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("");
        docs.push(CardDoc {
            id: card_id(snapshot, program),
            program: program.to_string(),
            snapshot: snapshot.to_string(),
            family: family.to_string(),
            text: body.to_string(),
        });
    }
    docs.sort_by(|left, right| left.id.cmp(&right.id));
    docs.dedup_by(|left, right| left.id == right.id);
    Ok(docs)
}

/// The lexical nodes of the cards: one node per card, cell path = the card id, indexed text =
/// the description. The hash is blake3 of the card id (64 hex).
#[must_use]
pub fn card_nodes(docs: &[CardDoc]) -> Vec<IndexNode> {
    docs.iter()
        .map(|doc| IndexNode {
            cell_path: doc.id.clone(),
            tier: 2,
            kind: "card".to_string(),
            value_preview: preview_of(&doc.text),
            value_type: "Card".to_string(),
            source: "lingual:card".to_string(),
            hash: blake3::hash(doc.id.as_bytes()).to_hex().to_string(),
            desc: String::new(),
            desc_origin: "lingual".to_string(),
            ops: Vec::new(),
            secret: false,
            value_text: doc.text.clone(),
        })
        .collect()
}

fn preview_of(text: &str) -> String {
    let collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.chars().count() > CARD_PREVIEW_MAX {
        let mut short: String = collapsed.chars().take(CARD_PREVIEW_MAX - 1).collect();
        short.push('…');
        short
    } else {
        collapsed
    }
}

/// The dense units of the cards: unit id = the card id, unit text = the description (the
/// `C0` lead sentence is kept beside it by [`card_c0`] for reference only).
#[must_use]
pub fn card_units(docs: &[CardDoc]) -> Vec<SemanticUnit> {
    docs.iter()
        .map(|doc| SemanticUnit {
            id: doc.id.clone(),
            text: doc.text.clone(),
        })
        .collect()
}

/// The §25.9 C0 text of a card (`<program> — <first sentence>`), for the record and for a
/// caller that wants the short form instead of the full description.
#[must_use]
pub fn card_c0(doc: &CardDoc) -> String {
    c0_text(&doc.program, &doc.text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn family_dir_strips_only_the_date_suffix() {
        assert_eq!(
            family_dir("alpine-3.24-arm64-2026-12-26"),
            "alpine-3.24-arm64"
        );
        assert_eq!(family_dir("arch-arm64-2026-12-26"), "arch-arm64");
        assert_eq!(
            family_dir("macos-27.3-arm64-2026-12-23"),
            "macos-27.3-arm64"
        );
        assert_eq!(family_dir("no-date"), "no-date");
        assert_eq!(
            card_id("arch-arm64-2026-12-26", "addr2line"),
            "arch-arm64/arch-arm64-2026-12-26/addr2line"
        );
        assert_eq!(
            program_of("arch-arm64/arch-arm64-2026-12-26/addr2line"),
            "addr2line"
        );
    }

    #[test]
    fn a_tiny_release_loads_into_nodes_and_units_with_one_id() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("card.description.jsonl");
        let line = serde_json::json!({
            "record_id": "ling:arch-arm64-2026-12-26/prog:addr2line/card.description/r1",
            "snapshot": "arch-arm64-2026-12-26",
            "family": "arch",
            "subject": {"type": "program", "id": "prog:addr2line", "program": "addr2line"},
            "text": "addr2line converts addresses into file names and line numbers. More text."
        });
        std::fs::write(&path, format!("{line}\n")).expect("write");
        let docs = load_cards_full(&path).expect("load");
        assert_eq!(docs.len(), 1);
        assert_eq!(docs[0].id, "arch-arm64/arch-arm64-2026-12-26/addr2line");
        assert_eq!(docs[0].program, "addr2line");
        let nodes = card_nodes(&docs);
        assert_eq!(nodes.len(), 1);
        assert_eq!(nodes[0].cell_path, docs[0].id);
        assert_eq!(nodes[0].kind, "card");
        assert_eq!(nodes[0].hash.len(), 64);
        assert_eq!(nodes[0].value_text, docs[0].text);
        let units = card_units(&docs);
        assert_eq!(units[0].id, docs[0].id, "the same id in both lists");
        assert_eq!(units[0].text, docs[0].text);
        assert_eq!(
            card_c0(&docs[0]),
            "addr2line — addr2line converts addresses into file names and line numbers"
        );
    }

    #[test]
    fn a_missing_release_is_a_typed_error() {
        let dir = tempfile::tempdir().expect("tempdir");
        let error = load_cards_full(&dir.path().join("nope.jsonl")).expect_err("error");
        assert_eq!(error.code(), ErrorCode::Validation);
    }
}
