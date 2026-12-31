//! The catalog (§22.7): `sessions/catalog.jsonl`, one card-lite line per closed session, and the
//! query over cards: list, find (text/tags/topics/cwd/outcome), rebuild from the files.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::card::{CARD_BYTES, Card};
use crate::file::read_session;

/// One catalog line: the card's index fields (§22.7).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardLite {
    pub id: String,
    pub created: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closed: Option<String>,
    pub cwd: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_root: Option<String>,
    #[serde(default)]
    pub steps: u64,
    #[serde(default)]
    pub outcome: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub topics: Vec<String>,
    #[serde(default)]
    pub summary_short: String,
    pub path: String,
    /// `open` / `closed` / `private`.
    pub status: String,
}

impl CardLite {
    /// The lite line of a card recorded at `path`.
    pub fn from_card(card: &Card, path: &Path) -> Self {
        Self {
            id: card.id.clone(),
            created: card.created.clone(),
            closed: card.closed.clone(),
            cwd: card.cwd_start.clone(),
            project_root: card.project.root.clone(),
            steps: card.counts.steps,
            outcome: card.outcome.clone(),
            tags: card.tags.clone(),
            topics: card.topics.clone(),
            summary_short: card.summary_short.clone(),
            path: path.display().to_string(),
            status: card.status.clone(),
        }
    }

    /// A lowercased haystack of the card-lite fields (id, cwd, project, tags, topics, summary,
    /// outcome).
    pub fn haystack(&self) -> String {
        let mut text = String::new();
        text.push_str(&self.id);
        text.push(' ');
        text.push_str(&self.cwd);
        text.push(' ');
        if let Some(root) = &self.project_root {
            text.push_str(root);
            text.push(' ');
        }
        text.push_str(&self.tags.join(" "));
        text.push(' ');
        text.push_str(&self.topics.join(" "));
        text.push(' ');
        text.push_str(&self.summary_short);
        text.push(' ');
        if let Some(outcome) = &self.outcome {
            text.push_str(outcome);
        }
        text.to_lowercase()
    }
}

/// The catalog path under a session root.
pub fn catalog_path(session_root: &Path) -> PathBuf {
    session_root.join("catalog.jsonl")
}

/// Append one card-lite line to the catalog (at close).
pub fn append_card_lite(session_root: &Path, card: &Card, path: &Path) -> Result<(), String> {
    let lite = CardLite::from_card(card, path);
    let catalog = catalog_path(session_root);
    if let Some(parent) = catalog.parent() {
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let mut line = serde_json::to_vec(&lite).map_err(|error| error.to_string())?;
    line.push(b'\n');
    use std::io::Write;
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&catalog)
        .map_err(|error| error.to_string())?;
    file.write_all(&line).map_err(|error| error.to_string())?;
    file.flush().map_err(|error| error.to_string())
}

/// List the catalog; when the catalog is absent, scan the session files' cards instead
/// (§22.7: the catalog is a derived convenience, never the source of truth). Newest first.
pub fn list(session_root: &Path) -> Vec<CardLite> {
    let catalog = catalog_path(session_root);
    let mut cards: Vec<CardLite> = Vec::new();
    if let Ok(text) = std::fs::read_to_string(&catalog) {
        for line in text.lines() {
            if line.trim().is_empty() {
                continue;
            }
            if let Ok(lite) = serde_json::from_str::<CardLite>(line) {
                cards.push(lite);
            }
        }
    }
    // merge the card slots of sessions not yet in the catalog (a running session has its card
    // from the moment it opens; the catalog line lands at close, §22.7)
    let mut seen: std::collections::BTreeSet<String> =
        cards.iter().map(|card| card.id.clone()).collect();
    for card in scan_cards(session_root) {
        if seen.insert(card.id.clone()) {
            cards.push(card);
        }
    }
    cards.sort_by(|a, b| b.created.cmp(&a.created).then_with(|| a.id.cmp(&b.id)));
    cards
}

/// Scan every `.session` file under `session_root` and read its card slot.
pub fn scan_cards(session_root: &Path) -> Vec<CardLite> {
    let mut out = Vec::new();
    let mut stack = vec![session_root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|ext| ext == "session")
                && let Ok(mut file) = std::fs::File::open(&path)
            {
                use std::io::Read;
                let mut slot = vec![0u8; CARD_BYTES];
                if file.read_exact(&mut slot).is_ok()
                    && let Ok(card) = Card::parse(&slot)
                {
                    out.push(CardLite::from_card(&card, &path));
                }
            }
        }
    }
    out
}

/// Find cards by text: every whitespace-separated term must appear in the card-lite haystack
/// (case-insensitive). Newest first.
pub fn find(session_root: &Path, query: &str) -> Vec<CardLite> {
    let terms: Vec<String> = query
        .split_whitespace()
        .map(|term| term.to_lowercase())
        .collect();
    if terms.is_empty() {
        return list(session_root);
    }
    list(session_root)
        .into_iter()
        .filter(|card| {
            let haystack = card.haystack();
            terms.iter().all(|term| haystack.contains(term))
        })
        .collect()
}

/// Rebuild the catalog from the session files: one card-lite line per session, newest first
/// (covers open and closed sessions so a crash prefix is visible too).
pub fn reindex(session_root: &Path) -> Result<usize, String> {
    let cards = scan_cards(session_root);
    let mut sorted = cards;
    sorted.sort_by(|a, b| a.created.cmp(&b.created).then_with(|| a.id.cmp(&b.id)));
    let catalog = catalog_path(session_root);
    let mut text = String::new();
    for card in &sorted {
        text.push_str(&serde_json::to_string(card).map_err(|error| error.to_string())?);
        text.push('\n');
    }
    std::fs::write(&catalog, text).map_err(|error| error.to_string())?;
    Ok(sorted.len())
}

/// Read a session by id (searches the catalog, then scans).
pub fn get(session_root: &Path, id: &str) -> Option<CardLite> {
    list(session_root)
        .into_iter()
        .find(|card| card.id == id || card.id.starts_with(id) || card.path.contains(id))
}

/// Read a session file by id.
pub fn read_by_id(
    session_root: &Path,
    id: &str,
) -> Result<(CardLite, crate::file::SessionFile), String> {
    let card = get(session_root, id).ok_or_else(|| format!("no session matches `{id}`"))?;
    let parsed = read_session(Path::new(&card.path))?;
    Ok((card, parsed))
}
