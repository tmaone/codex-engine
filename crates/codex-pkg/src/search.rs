//! Offline text search over the package store (§13.5; M8.0-DoR D5/D9; ORD-146/T151).
//!
//! Searches the store only (no network, no live manager calls) over `name`,
//! `summary`, `description`, `categories[]`, `tags[]` with case-insensitive,
//! word-boundary-aware matching. Results are ranked by the ranking function
//! (fit → popularity → maintenance → licence → size with redistributed weights).
//! The `fit` input is a text match score normalised 0..1 across the candidate set.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::rank::{RankedCandidate, rank_record};
use crate::record::{CatalogueRecord, Manager};
use crate::store::Store;

/// Text match score weights for different fields.
/// These are combined into a raw `fit` score, then normalised 0..1 across candidates.
/// Score for exact name match (highest priority).
pub const NAME_EXACT_WEIGHT: f64 = 3.0;
/// Score for name prefix match.
pub const NAME_PREFIX_WEIGHT: f64 = 2.0;
/// Score for name substring match.
pub const NAME_CONTAINS_WEIGHT: f64 = 1.0;
/// Score for word match in summary or description.
pub const SUMMARY_DESC_WORD_WEIGHT: f64 = 0.5;
/// Score for exact match in categories or tags.
pub const CATEGORY_TAG_WEIGHT: f64 = 0.8;

/// A stop-word list for query tokenisation (recorded rule; used to drop common words).
/// These words are ignored when tokenising the query.
const STOP_WORDS: &[&str] = &[
    "a", "an", "and", "are", "as", "at", "be", "by", "for", "from", "has", "he", "in", "is", "it",
    "its", "of", "on", "that", "the", "to", "was", "were", "will", "with", "or", "but", "if",
    "then", "else", "when", "while", "do", "did", "does", "have", "had", "having", "has",
];

/// Search request parameters.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SearchRequest {
    /// Query text to search for.
    pub query: String,
    /// Optional manager filter.
    pub manager: Option<Manager>,
    /// Maximum number of results (default 10, max 100).
    pub limit: Option<usize>,
}

impl SearchRequest {
    /// Effective limit (clamped to 1..=100).
    pub fn limit(&self) -> usize {
        self.limit.unwrap_or(10).clamp(1, 100)
    }
}

/// Search response with ranked candidates.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SearchResponse {
    /// Ranked candidates with full ranking details.
    pub candidates: Vec<RankedCandidate>,
    /// Managers that were searched (for the CLI hint).
    pub searched_managers: Vec<String>,
    /// Total hits before limit.
    pub total_hits: usize,
}

/// Tokenise a query into lower-case words (split on non-alphanumeric, drop stop words).
pub fn tokenise_query(query: &str) -> Vec<String> {
    query
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty() && !STOP_WORDS.contains(word))
        .map(str::to_string)
        .collect()
}

/// Compute a text match score for a single record against query tokens.
///
/// Returns a raw score (not normalised). Components:
/// - name exact match: 3.0 per token
/// - name prefix match: 2.0 per token
/// - name contains: 1.0 per token
/// - summary/description word match: 0.5 per token
/// - category/tag exact match: 0.8 per token
pub fn text_match_score(record: &CatalogueRecord, tokens: &[String]) -> f64 {
    if tokens.is_empty() {
        return 0.0;
    }
    let mut score = 0.0;
    let name = record.name.to_lowercase();
    let summary = record.summary.to_lowercase();
    let description = record.description.as_deref().unwrap_or("").to_lowercase();
    let categories: BTreeSet<String> = record.categories.iter().map(|c| c.to_lowercase()).collect();
    let tags: BTreeSet<String> = record.tags.iter().map(|t| t.to_lowercase()).collect();

    for token in tokens {
        // Name exact match
        if name.as_str() == token {
            score += NAME_EXACT_WEIGHT;
            continue;
        }
        // Name prefix match
        if name.starts_with(token.as_str()) {
            score += NAME_PREFIX_WEIGHT;
            continue;
        }
        // Name contains
        if name.contains(token.as_str()) {
            score += NAME_CONTAINS_WEIGHT;
        }
        // Summary/description word match (word boundary aware)
        let summary_words: BTreeSet<String> = summary
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .map(str::to_string)
            .collect();
        let desc_words: BTreeSet<String> = description
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .map(str::to_string)
            .collect();
        if summary_words.contains(token) || desc_words.contains(token) {
            score += SUMMARY_DESC_WORD_WEIGHT;
        }
        // Category/tag exact match
        if categories.contains(token) || tags.contains(token) {
            score += CATEGORY_TAG_WEIGHT;
        }
    }
    score
}

/// Normalise a set of fit scores to 0..1 across the candidate set.
pub fn normalise_fit_scores(scores: &mut [f64]) {
    if scores.is_empty() {
        return;
    }
    let max = scores.iter().copied().fold(0.0, f64::max);
    if max > 0.0 {
        for score in scores {
            *score /= max;
        }
    }
}

/// Default package manager per host.
///
/// macOS → brew; Debian/Ubuntu → apt; Arch → arch; Alpine → alpine; NixOS → nix;
/// fallback → brew if present else first available.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DefaultManager {
    /// Homebrew (macOS default).
    Brew,
    /// APT (Debian/Ubuntu default).
    Apt,
    /// Pacman (Arch Linux default).
    Arch,
    /// APK (Alpine Linux default).
    Alpine,
    /// Nix (NixOS default).
    Nix,
}

impl DefaultManager {
    /// Detect the default manager for the current host.
    pub fn detect() -> Self {
        // Explicit override (also the test seam for the Debian/Linux legs): CODEX_DEFAULT_MANAGER
        // = brew | apt | arch | alpine | nix.
        if let Ok(forced) = std::env::var("CODEX_DEFAULT_MANAGER") {
            match forced.trim().to_ascii_lowercase().as_str() {
                "brew" | "homebrew" => return DefaultManager::Brew,
                "apt" | "debian" | "ubuntu" => return DefaultManager::Apt,
                "arch" | "pacman" => return DefaultManager::Arch,
                "alpine" | "apk" => return DefaultManager::Alpine,
                "nix" | "nixos" => return DefaultManager::Nix,
                _ => {}
            }
        }
        // Try to detect the OS from /etc/os-release or uname
        if let Ok(text) = std::fs::read_to_string("/etc/os-release") {
            let text = text.to_lowercase();
            if text.contains("debian") || text.contains("ubuntu") {
                return DefaultManager::Apt;
            }
            if text.contains("arch") {
                return DefaultManager::Arch;
            }
            if text.contains("alpine") {
                return DefaultManager::Alpine;
            }
            if text.contains("nixos") {
                return DefaultManager::Nix;
            }
        }
        // macOS: uname -s returns Darwin
        if let Ok(output) = std::process::Command::new("uname").arg("-s").output()
            && String::from_utf8_lossy(&output.stdout).trim() == "Darwin"
        {
            return DefaultManager::Brew;
        }
        // Fallback: check for brew
        if std::process::Command::new("brew")
            .arg("--version")
            .output()
            .is_ok()
        {
            return DefaultManager::Brew;
        }
        DefaultManager::Brew
    }

    /// Convert to `Manager` enum.
    pub fn as_manager(self) -> Manager {
        match self {
            DefaultManager::Brew => Manager::Brew,
            DefaultManager::Apt => Manager::Debian,
            DefaultManager::Arch => Manager::Arch,
            DefaultManager::Alpine => Manager::Alpine,
            DefaultManager::Nix => Manager::Nix,
        }
    }

    /// Human-readable label.
    pub fn label(self) -> &'static str {
        match self {
            DefaultManager::Brew => "brew (macOS)",
            DefaultManager::Apt => "apt (Debian/Ubuntu)",
            DefaultManager::Arch => "arch",
            DefaultManager::Alpine => "alpine",
            DefaultManager::Nix => "nix",
        }
    }
}

/// Perform the search over the store(s).
pub fn search(
    store: &Store,
    request: &SearchRequest,
) -> Result<SearchResponse, codex_proto::CodexError> {
    let tokens = tokenise_query(&request.query);
    if tokens.is_empty() {
        return Err(codex_proto::CodexError::Coded(
            codex_proto::ErrorPayload::new(
                codex_proto::ErrorCode::Validation,
                "search query must contain at least one searchable term",
            ),
        ));
    }

    let managers = match request.manager {
        Some(m) => vec![m],
        None => Manager::ALL.to_vec(),
    };

    let mut all_candidates = Vec::new();
    let mut searched_managers = Vec::new();

    for manager in managers {
        let catalogue = store.catalogue(manager)?;
        if catalogue.records.is_empty() {
            continue;
        }
        searched_managers.push(manager.as_str().to_string());

        // Compute text match scores for all records in this manager.
        let mut raw_scores = Vec::new();
        for record in &catalogue.records {
            let fit = text_match_score(record, &tokens);
            if fit > 0.0 {
                raw_scores.push((fit, record.clone()));
            }
        }
        if raw_scores.is_empty() {
            continue;
        }

        // Normalise fit scores 0..1 across this manager's matches.
        let mut fit_scores: Vec<f64> = raw_scores.iter().map(|(s, _)| *s).collect();
        normalise_fit_scores(&mut fit_scores);

        // Build ranked candidates using the shared rank function.
        for (idx, (_, record)) in raw_scores.into_iter().enumerate() {
            let fit = fit_scores[idx];
            // Reuse the ranking function with the computed fit.
            // We need to create a Classification for the fit_score (category match).
            // For text search, fit is the text match score.
            let managers_for_name = vec![manager]; // simplified; in reality we'd check other managers
            let classification = crate::classify::classify_record(&record);
            let ranked = rank_record(
                &record,
                manager,
                fit,
                None,  // popularity_max - will be computed inside if popularity exists
                false, // top5
                &managers_for_name,
                &classification,
            );
            all_candidates.push(ranked);
        }
    }

    // Sort by score descending, then name, then manager (deterministic tie-break).
    all_candidates.sort_by(|left, right| {
        right
            .score
            .total_cmp(&left.score)
            .then_with(|| left.name.to_lowercase().cmp(&right.name.to_lowercase()))
            .then_with(|| left.manager.cmp(&right.manager))
    });

    let total_hits = all_candidates.len();
    let limit = request.limit();
    all_candidates.truncate(limit);

    Ok(SearchResponse {
        candidates: all_candidates,
        searched_managers,
        total_hits,
    })
}

/// The `pkg.default` resolver cell value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DefaultManagerCell {
    /// The detected default manager.
    pub manager: String,
    /// Human-readable label.
    pub label: String,
    /// Whether the manager's catalogue is available (has records).
    pub available: bool,
}

impl DefaultManagerCell {
    /// Build the default manager cell from the store.
    pub fn from_store(store: &Store) -> Self {
        let default = DefaultManager::detect();
        let manager = default.as_manager();
        let catalogue = store.catalogue(manager).ok();
        let available = catalogue
            .as_ref()
            .map(|c| !c.records.is_empty())
            .unwrap_or(false);
        Self {
            manager: default.as_manager().as_str().to_string(),
            label: default.label().to_string(),
            available,
        }
    }
}
