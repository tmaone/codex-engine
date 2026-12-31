//! The preamble query (§22.7): the short, deterministic, bounded lookup a session runs at start —
//! the most recent sessions relevant to the cwd and the first verb.

use std::path::Path;

use crate::catalog::{self, CardLite};

/// How many sessions the preamble reads at most (bounded).
pub const SCAN_LIMIT: usize = 200;
/// How many cards the preamble returns at most.
pub const RETURN_LIMIT: usize = 5;
/// How many hint lines it returns at most.
pub const HINT_LIMIT: usize = 3;

/// The preamble result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preamble {
    /// The ranked cards (at most [`RETURN_LIMIT`]).
    pub cards: Vec<CardLite>,
    /// The short hint lines (at most [`HINT_LIMIT`]).
    pub hints: Vec<String>,
    /// How many catalog cards were considered (at most [`SCAN_LIMIT`]).
    pub scanned: usize,
}

/// Run the preamble query for `cwd` and `verb` over the sessions under `session_root`.
///
/// Ranking (descending): cwd match (exact 3, prefix 2, none 0) + verb token in tags/topics/
/// summary (2) + recency index (0..1 by position in the newest-first catalog). Deterministic:
/// ties break on `created` desc, then `id`. Bounded: reads at most [`SCAN_LIMIT`] cards and
/// returns at most [`RETURN_LIMIT`].
pub fn preamble(session_root: &Path, cwd: &str, verb: &str) -> Preamble {
    let all = catalog::list(session_root);
    let scanned = all.len().min(SCAN_LIMIT);
    let verb = verb.trim().to_lowercase();
    let mut scored: Vec<(u32, usize, &CardLite)> = Vec::new();
    for (index, card) in all.iter().take(SCAN_LIMIT).enumerate() {
        let mut score = 0u32;
        if card.cwd == cwd {
            score += 3;
        } else if card.cwd.starts_with(cwd)
            || cwd.starts_with(card.cwd.as_str())
            || card
                .project_root
                .as_deref()
                .is_some_and(|root| cwd == root || cwd.starts_with(root))
        {
            score += 2;
        }
        if !verb.is_empty() {
            let in_tags = card.tags.iter().any(|tag| tag.eq_ignore_ascii_case(&verb));
            let in_topics = card
                .topics
                .iter()
                .any(|topic| topic.eq_ignore_ascii_case(&verb));
            let in_summary = card.summary_short.to_lowercase().contains(&verb);
            if in_tags || in_topics || in_summary {
                score += 2;
            }
        }
        // recency: the catalog is newest first; keep the rank fractional
        let recency = 100u32.saturating_sub(index as u32 % 100);
        scored.push((score * 1000 + recency, index, card));
    }
    scored.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then_with(|| b.2.created.cmp(&a.2.created))
            .then_with(|| a.2.id.cmp(&b.2.id))
    });
    let cards: Vec<CardLite> = scored
        .iter()
        .take(RETURN_LIMIT)
        .map(|(_, _, card)| (*card).clone())
        .collect();
    let mut hints: Vec<String> = Vec::new();
    for card in &cards {
        if hints.len() >= HINT_LIMIT {
            break;
        }
        let where_ = if card.cwd == cwd { "here" } else { "related" };
        hints.push(format!(
            "{where_}: {} · {} steps · {} — {}",
            card.created.chars().take(16).collect::<String>(),
            card.steps,
            card.id.chars().take(8).collect::<String>(),
            card.summary_short
        ));
    }
    Preamble {
        cards,
        hints,
        scanned,
    }
}

/// Render the preamble as the lines the prompt or a session pane prints: the hints, or a
/// placeholder when the journal is empty.
pub fn preamble_lines(preamble: &Preamble) -> Vec<String> {
    if preamble.hints.is_empty() {
        return vec![format!(
            "no earlier sessions ({} scanned)",
            preamble.scanned
        )];
    }
    preamble.hints.clone()
}
