//! The card — the fixed 8 KiB preamble (§22.3, §22.4): built from the records, fitted into its
//! slot by a recorded truncation order, and replayed on its own.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::record::{Kind, Record};
use crate::time;

/// The fixed size of the card slot (bytes).
pub const CARD_BYTES: usize = 8192;

/// The format string.
pub const FORMAT: &str = "codex-session/1";

/// Who the session ran as.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Identity {
    pub uid: Option<String>,
    pub user: Option<String>,
    pub host: Option<String>,
}

/// The project the session ran in.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Project {
    pub root: Option<String>,
    pub git_branch: Option<String>,
    pub head: Option<String>,
}

/// The counted kinds.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Counts {
    pub steps: u64,
    pub prompts: u64,
    pub evals: u64,
    pub calls: u64,
    pub plans: u64,
    pub commits: u64,
    pub errors: u64,
    pub hosts: u64,
}

/// The mutation summary (`{n, files, layers, undoable}`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mutations {
    pub n: u64,
    pub files: Vec<String>,
    pub undoable: u64,
}

/// The top entities touched.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entities {
    #[serde(default)]
    pub cells: Vec<String>,
    #[serde(default)]
    pub files: Vec<String>,
    #[serde(default)]
    pub commands: Vec<String>,
    #[serde(default)]
    pub domains: Vec<String>,
}

/// One outline entry: a jump target inside the file (`{heading, seq, offset}`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutlineEntry {
    pub heading: String,
    pub seq: u64,
    pub offset: u64,
}

/// The card fields (§22.4).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Card {
    pub format: String,
    pub version: u32,
    pub id: String,
    /// `open`, `closed`, `private`.
    pub status: String,
    pub created: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closed: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_s: Option<u64>,
    #[serde(default)]
    pub identity: Identity,
    /// Steps per actor (`user`, `agent:<id>`, `system`).
    #[serde(default)]
    pub actors: BTreeMap<String, u64>,
    pub cwd_start: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cwd_end: Option<String>,
    #[serde(default)]
    pub project: Project,
    #[serde(default)]
    pub counts: Counts,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub topics: Vec<String>,
    #[serde(default)]
    pub entities: Entities,
    #[serde(default)]
    pub mutations: Mutations,
    #[serde(default)]
    pub summary_short: String,
    #[serde(default)]
    pub summary_long: String,
    #[serde(default)]
    pub outline: Vec<OutlineEntry>,
    #[serde(default)]
    pub digests: Digests,
    #[serde(default)]
    pub redactions: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    /// The seq of the newest preamble checkpoint record, while open.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checkpoint: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resumed_from: Option<String>,
    /// `None` (heuristic) or `model:<id>` — a card never claims a model summary is a computed fact.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary_src: Option<String>,
}

/// The integrity fields (`{records_blake3, size}` plus the close footer `{end, records, blake3}`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Digests {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub records_blake3: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub records: Option<u64>,
}

/// What the card alone can replay: the whole step count, the outline ranges and the verdict.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Replay {
    /// Total steps the card records.
    pub total_steps: u64,
    /// One section per outline entry, covering `from_seq..=to_seq`.
    pub sections: Vec<ReplaySection>,
    pub outcome: Option<String>,
    pub summary_short: String,
    pub tags: Vec<String>,
    pub counts: Counts,
}

/// A section of the card-only replay.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplaySection {
    pub heading: String,
    pub from_seq: u64,
    pub to_seq: u64,
    pub offset: u64,
}

impl Card {
    /// A fresh card for a session that just opened.
    pub fn open(id: &str, created_ms: u64, cwd: &str, identity: Identity) -> Self {
        Self {
            format: FORMAT.to_string(),
            version: 1,
            id: id.to_string(),
            status: "open".to_string(),
            created: time::format_rfc3339(created_ms),
            closed: None,
            duration_s: None,
            identity,
            actors: BTreeMap::new(),
            cwd_start: cwd.to_string(),
            cwd_end: None,
            project: Project::default(),
            counts: Counts::default(),
            outcome: None,
            tags: Vec::new(),
            topics: Vec::new(),
            entities: Entities::default(),
            mutations: Mutations::default(),
            summary_short: String::new(),
            summary_long: String::new(),
            outline: Vec::new(),
            digests: Digests::default(),
            redactions: 0,
            location: None,
            checkpoint: None,
            next: None,
            resumed_from: None,
            summary_src: None,
        }
    }

    /// Build the full card from the records and the session metadata.
    ///
    /// Everything is computed from the records (counts, actors, entities, topics, outline,
    /// tags, summaries) — nothing here is model-written.
    pub fn build(&self, records: &[Record], offsets: &[u64], closed_ms: Option<u64>) -> Card {
        let mut card = self.clone();
        card.counts = Counts {
            steps: records.len() as u64,
            prompts: count_kind(records, Kind::Prompt),
            evals: count_kind(records, Kind::Eval),
            calls: count_kind(records, Kind::Call),
            plans: count_kind(records, Kind::Plan),
            commits: count_kind(records, Kind::Commit),
            errors: count_kind(records, Kind::Error),
            hosts: count_kind(records, Kind::HostStart),
        };
        card.actors.clear();
        for record in records {
            *card.actors.entry(record.actor.clone()).or_insert(0) += 1;
        }
        if let Some(last) = records.last() {
            if let Some(outcome) = &last.outcome {
                card.outcome = Some(outcome.clone());
            } else if card.outcome.is_none() {
                card.outcome = Some(match last.kind {
                    Kind::Error | Kind::Refuse => "error".to_string(),
                    _ => "ok".to_string(),
                });
            }
            if let Some(cwd) = &last.cwd {
                card.cwd_end = Some(cwd.clone());
            }
        }
        if card.outcome.is_none() && records.is_empty() {
            card.outcome = Some("incomplete".to_string());
        }
        // entities and topics from step text
        let mut cells: BTreeMap<String, u32> = BTreeMap::new();
        let mut commands: BTreeMap<String, u32> = BTreeMap::new();
        let mut files: BTreeMap<String, u32> = BTreeMap::new();
        let mut words: BTreeMap<String, u32> = BTreeMap::new();
        let mut tags: Vec<String> = Vec::new();
        for record in records {
            if let Some(target) = &record.target {
                if target.contains('.') && !target.starts_with('/') {
                    *cells.entry(target.clone()).or_insert(0) += 1;
                }
                if target.contains('/') {
                    *files.entry(target.clone()).or_insert(0) += 1;
                }
            }
            if let Some(text) = &record.text {
                match record.kind {
                    Kind::Prompt => {
                        let trimmed = text.trim();
                        if let Some(first) = trimmed.split_whitespace().next()
                            && !first.is_empty()
                            && first
                                .chars()
                                .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
                        {
                            *commands.entry(first.to_string()).or_insert(0) += 1;
                        }
                    }
                    Kind::Error | Kind::Refuse | Kind::Commit | Kind::Note => {}
                    _ => {}
                }
                for word in tokenize(text) {
                    *words.entry(word).or_insert(0) += 1;
                }
            }
        }
        card.entities = Entities {
            cells: top_keys(&cells, 8),
            files: top_keys(&files, 8),
            commands: top_keys(&commands, 8),
            domains: Vec::new(),
        };
        let mut topics: Vec<(String, u32)> = words.into_iter().filter(|(_, n)| *n >= 2).collect();
        topics.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        card.topics = topics.into_iter().take(12).map(|(word, _)| word).collect();
        // derived tags
        let derived = [
            "fish", "path", "edit", "recall", "git", "build", "install", "search", "session",
            "config",
        ];
        for tag in derived {
            let hit = card.topics.iter().any(|topic| topic == tag)
                || records.iter().any(|record| {
                    record
                        .text
                        .as_deref()
                        .is_some_and(|text| text.to_ascii_lowercase().contains(tag))
                });
            if hit {
                tags.push(tag.to_string());
            }
        }
        if records
            .iter()
            .any(|record| record.kind == Kind::Commit || record.kind == Kind::Plan)
            && !tags.iter().any(|tag| tag == "edit")
        {
            tags.push("edit".to_string());
        }
        tags.sort();
        tags.dedup();
        card.tags = tags;
        // mutations
        let committed: Vec<&Record> = records
            .iter()
            .filter(|record| record.kind == Kind::Commit)
            .collect();
        card.mutations = Mutations {
            n: committed.len() as u64,
            files: committed
                .iter()
                .filter_map(|record| record.target.clone())
                .collect::<Vec<_>>()
                .into_iter()
                .fold(Vec::new(), |mut acc, file| {
                    if !acc.contains(&file) {
                        acc.push(file);
                    }
                    acc
                }),
            undoable: committed.len() as u64,
        };
        // outline: a heading every ten steps, plus the first prompt of each block
        let mut outline: Vec<OutlineEntry> = Vec::new();
        for (index, record) in records.iter().enumerate() {
            if record.seq == 1 || record.seq % 10 == 1 {
                let heading = format!(
                    "steps {}–{} · {}",
                    record.seq,
                    (record.seq + 9).min(records.len() as u64),
                    record
                        .text
                        .clone()
                        .unwrap_or_else(|| record.kind.as_str().to_string())
                        .chars()
                        .take(48)
                        .collect::<String>()
                );
                let offset = offsets.get(index).copied().unwrap_or(0);
                outline.push(OutlineEntry {
                    heading,
                    seq: record.seq,
                    offset,
                });
            }
        }
        card.outline = outline;
        // summaries (heuristic; summary_src stays None)
        let first_prompt = records
            .iter()
            .find(|record| record.kind == Kind::Prompt && record.text.is_some())
            .and_then(|record| record.text.clone())
            .unwrap_or_default();
        let first_line = first_prompt.lines().next().unwrap_or("").trim().to_string();
        let outcome = card
            .outcome
            .clone()
            .unwrap_or_else(|| "incomplete".to_string());
        card.summary_short = format!(
            "{} · {outcome} · {} steps",
            truncate_chars(&first_line, 150),
            card.counts.steps
        );
        card.summary_long = format!(
            "{} — {} steps ({} prompts, {} evals, {} commits), outcome {outcome}, cwd {}; tags: {}",
            truncate_chars(&first_line, 400),
            card.counts.steps,
            card.counts.prompts,
            card.counts.evals,
            card.counts.commits,
            card.cwd_start,
            card.tags.join(", ")
        );
        if let Some(closed_ms) = closed_ms {
            card.status = "closed".to_string();
            card.closed = Some(time::format_rfc3339(closed_ms));
            let created_ms = time::parse_rfc3339(&card.created).unwrap_or(0);
            card.duration_s = Some(closed_ms.saturating_sub(created_ms) / 1000);
        }
        card
    }

    /// Replay what the card alone can say: every step covered by an outline section, the totals,
    /// the verdict. Deterministic and pure.
    pub fn replay(&self) -> Replay {
        let total = self.counts.steps;
        let mut sections = Vec::new();
        for (index, entry) in self.outline.iter().enumerate() {
            let next_seq = self
                .outline
                .get(index + 1)
                .map(|next| next.seq.saturating_sub(1))
                .unwrap_or(total.max(entry.seq));
            sections.push(ReplaySection {
                heading: entry.heading.clone(),
                from_seq: entry.seq,
                to_seq: next_seq.max(entry.seq),
                offset: entry.offset,
            });
        }
        // a card without outline entries still replays its total as one unnamed section
        if sections.is_empty() && total > 0 {
            sections.push(ReplaySection {
                heading: "session".to_string(),
                from_seq: 1,
                to_seq: total,
                offset: 0,
            });
        }
        Replay {
            total_steps: total,
            sections,
            outcome: self.outcome.clone(),
            summary_short: self.summary_short.clone(),
            tags: self.tags.clone(),
            counts: self.counts.clone(),
        }
    }

    /// Fit the card into the 8 KiB slot: JSON padded with spaces. The truncation rule, applied
    /// in order until it fits: `summary_long` → 300 chars, then to empty; `outline` → 8 entries;
    /// `entities` → 4 per list; `topics` → 5; `summary_short` → 120 chars; `actors` → 4 entries.
    /// A card still over 8 KiB after all of that is an error (never a silent cut).
    pub fn fit(&self) -> Result<Vec<u8>, String> {
        let mut card = self.clone();
        type FitStep = Box<dyn Fn(&mut Card)>;
        let steps: Vec<FitStep> = vec![
            Box::new(|card| card.summary_long = truncate_chars(&card.summary_long, 300)),
            Box::new(|card| card.summary_long.clear()),
            Box::new(|card| card.outline.truncate(8)),
            Box::new(|card| {
                card.entities.cells.truncate(4);
                card.entities.files.truncate(4);
                card.entities.commands.truncate(4);
                card.entities.domains.truncate(4);
            }),
            Box::new(|card| card.topics.truncate(5)),
            Box::new(|card| card.summary_short = truncate_chars(&card.summary_short, 120)),
            Box::new(|card| {
                while card.actors.len() > 4 {
                    let key = card.actors.keys().next().cloned();
                    match key {
                        Some(key) => {
                            card.actors.remove(&key);
                        }
                        None => break,
                    }
                }
                card.entities = Entities::default();
                card.outline.truncate(4);
            }),
        ];
        let encode = |card: &Card| -> Vec<u8> {
            let mut bytes = serde_json::to_vec(card).unwrap_or_default();
            if bytes.len() > CARD_BYTES {
                return bytes;
            }
            bytes.resize(CARD_BYTES, b' ');
            bytes
        };
        let mut bytes = serde_json::to_vec(&card).map_err(|error| error.to_string())?;
        if bytes.len() <= CARD_BYTES {
            bytes.resize(CARD_BYTES, b' ');
            return Ok(bytes);
        }
        for step in steps {
            step(&mut card);
            let encoded = encode(&card);
            if encoded.len() == CARD_BYTES {
                return Ok(encoded);
            }
        }
        Err(format!(
            "card of session {} is {} bytes and does not fit {CARD_BYTES} after truncation",
            card.id,
            serde_json::to_vec(&card).map(|b| b.len()).unwrap_or(0)
        ))
    }

    /// Parse a padded card slot.
    pub fn parse(bytes: &[u8]) -> Result<Card, String> {
        let text = std::str::from_utf8(bytes).map_err(|error| error.to_string())?;
        serde_json::from_str(text.trim()).map_err(|error| error.to_string())
    }
}

fn count_kind(records: &[Record], kind: Kind) -> u64 {
    records.iter().filter(|record| record.kind == kind).count() as u64
}

fn top_keys(map: &BTreeMap<String, u32>, limit: usize) -> Vec<String> {
    let mut entries: Vec<(String, u32)> = map.iter().map(|(k, v)| (k.clone(), *v)).collect();
    entries.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    entries
        .into_iter()
        .take(limit)
        .map(|(key, _)| key)
        .collect()
}

fn tokenize(text: &str) -> Vec<String> {
    const STOP: [&str; 16] = [
        "the", "a", "an", "to", "of", "in", "and", "is", "it", "on", "for", "with", "this", "that",
        "be", "or",
    ];
    text.split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '-' || ch == '_'))
        .map(|word| word.to_ascii_lowercase())
        .filter(|word| word.len() >= 3 && !STOP.contains(&word.as_str()))
        .collect()
}

fn truncate_chars(text: &str, limit: usize) -> String {
    text.chars().take(limit).collect()
}
