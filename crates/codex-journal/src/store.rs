//! The derived session store (§22.7; protocol 39): a rebuildable cache of session cards and
//! record texts under `<session-root>/store/<id>.json`, so `codex j session find` searches full
//! text, the TUI's sessions view has a live list, and `session.<id>` cells resolve from one place.
//!
//! The store is derived and droppable: the journal files are the source of truth, `rebuild`
//! rewrites the whole store from them in one pass, and `find` falls back to reading the journals
//! when the store is absent.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::catalog::{self, CardLite};
use crate::file::{SessionFile, read_session};
use crate::record::Record;
use crate::writer::SessionWriter;

/// One record kept in the store: the full-text search fields only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoreRecord {
    pub seq: u64,
    pub kind: String,
    pub ts: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

impl StoreRecord {
    fn from_record(record: &Record) -> Self {
        Self {
            seq: record.seq,
            kind: record.kind.as_str().to_string(),
            ts: record.ts.clone(),
            text: record.text.clone(),
        }
    }
}

/// One session's derived document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoreSession {
    pub card: CardLite,
    #[serde(default)]
    pub records: Vec<StoreRecord>,
    #[serde(default)]
    pub has_footer: bool,
    #[serde(default)]
    pub bytes: u64,
}

impl StoreSession {
    /// The lowercased full-text haystack: the card fields plus every record's text.
    pub fn haystack(&self) -> String {
        let mut text = self.card.haystack();
        for record in &self.records {
            if let Some(body) = &record.text {
                text.push(' ');
                text.push_str(body);
            }
        }
        text.to_lowercase()
    }
}

/// The store directory under a session root.
pub fn store_dir(session_root: &Path) -> PathBuf {
    session_root.join("store")
}

/// The store file of one session.
pub fn store_path(session_root: &Path, id: &str) -> PathBuf {
    store_dir(session_root).join(format!("{id}.json"))
}

/// Write the derived document of a parsed session.
pub fn write_session(
    session_root: &Path,
    lite: &CardLite,
    parsed: &SessionFile,
) -> Result<(), String> {
    let dir = store_dir(session_root);
    std::fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    let doc = StoreSession {
        card: lite.clone(),
        records: parsed
            .records
            .iter()
            .map(StoreRecord::from_record)
            .collect(),
        has_footer: parsed.footer.is_some(),
        bytes: parsed.size,
    };
    let text = serde_json::to_string(&doc).map_err(|error| error.to_string())?;
    let path = store_path(session_root, &lite.id);
    let temp = path.with_extension("json.tmp");
    std::fs::write(&temp, text).map_err(|error| error.to_string())?;
    std::fs::rename(&temp, &path).map_err(|error| error.to_string())
}

/// Read a session journal and write its derived document.
pub fn write_from_path(session_root: &Path, path: &Path) -> Result<(), String> {
    let parsed = read_session(path)?;
    let lite = CardLite::from_card(&parsed.card, path);
    write_session(session_root, &lite, &parsed)
}

/// Write the derived document from an open writer (the live TUI session).
pub fn write_from_writer(session_root: &Path, writer: &SessionWriter) -> Result<(), String> {
    let dir = store_dir(session_root);
    std::fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    let lite = CardLite::from_card(writer.card(), writer.path());
    let doc = StoreSession {
        card: lite,
        records: writer
            .records()
            .iter()
            .map(StoreRecord::from_record)
            .collect(),
        has_footer: false,
        bytes: writer.offset(),
    };
    let text = serde_json::to_string(&doc).map_err(|error| error.to_string())?;
    let path = store_path(session_root, writer.id());
    let temp = path.with_extension("json.tmp");
    std::fs::write(&temp, text).map_err(|error| error.to_string())?;
    std::fs::rename(&temp, &path).map_err(|error| error.to_string())
}

/// Rebuild the whole store from the journals: one document per `.session` file, stale documents
/// removed. Returns the number of sessions written.
pub fn rebuild(session_root: &Path) -> Result<usize, String> {
    let dir = store_dir(session_root);
    std::fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    let mut keep = std::collections::BTreeSet::new();
    let mut count = 0usize;
    for lite in catalog::scan_cards(session_root) {
        let path = PathBuf::from(&lite.path);
        if let Ok(parsed) = read_session(&path) {
            write_session(session_root, &lite, &parsed)?;
            keep.insert(format!("{}.json", lite.id));
            count += 1;
        }
    }
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.ends_with(".json") && !keep.contains(&name) {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
    Ok(count)
}

/// Load every document in the store; an absent store yields an empty list.
pub fn load(session_root: &Path) -> Vec<StoreSession> {
    let mut docs = Vec::new();
    let Ok(entries) = std::fs::read_dir(store_dir(session_root)) else {
        return docs;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().is_none_or(|ext| ext != "json") {
            continue;
        }
        if let Ok(text) = std::fs::read_to_string(&path)
            && let Ok(doc) = serde_json::from_str::<StoreSession>(&text)
        {
            docs.push(doc);
        }
    }
    docs
}

/// Full-text search over the store: every whitespace-separated term must appear in a session's
/// card fields or its record texts (case-insensitive). When the store is empty the journals are
/// read directly (the store is a cache). Newest first.
pub fn find(session_root: &Path, query: &str) -> Vec<CardLite> {
    let terms: Vec<String> = query
        .split_whitespace()
        .map(|term| term.to_lowercase())
        .collect();
    let mut docs = load(session_root);
    if docs.is_empty() {
        for lite in catalog::scan_cards(session_root) {
            if let Ok(parsed) = read_session(Path::new(&lite.path)) {
                docs.push(StoreSession {
                    card: lite,
                    records: parsed
                        .records
                        .iter()
                        .map(StoreRecord::from_record)
                        .collect(),
                    has_footer: parsed.footer.is_some(),
                    bytes: parsed.size,
                });
            }
        }
    }
    if terms.is_empty() {
        let mut cards: Vec<CardLite> = docs.into_iter().map(|doc| doc.card).collect();
        cards.sort_by(|a, b| b.created.cmp(&a.created).then_with(|| a.id.cmp(&b.id)));
        return cards;
    }
    let mut hits: Vec<CardLite> = docs
        .into_iter()
        .filter(|doc| {
            let haystack = doc.haystack();
            terms.iter().all(|term| haystack.contains(term))
        })
        .map(|doc| doc.card)
        .collect();
    hits.sort_by(|a, b| b.created.cmp(&a.created).then_with(|| a.id.cmp(&b.id)));
    hits
}
