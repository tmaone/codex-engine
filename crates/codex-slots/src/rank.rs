//! The candidate index and the ranking / uniqueness rule (§14.4, §14.6).

use codex_graph::Graph;
use codex_proto::CellPath;
use serde::{Deserialize, Serialize};

use crate::deny::{DenySet, Effect, Excluded};
use crate::kind::{Provenance, SlotType};

/// How many candidates a popup shows at most (§14.5).
pub const MAX_SHOWN: usize = 5;

/// One candidate in the index.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Candidate {
    /// The candidate value.
    pub value: String,
    /// Where the candidate came from.
    pub provenance: Provenance,
    /// Context score (0..=1; history frequency, recency).
    #[serde(default = "one")]
    pub context: f64,
    /// Capability fit score (0..=1; how well the candidate fits the op).
    #[serde(default = "one")]
    pub capability_fit: f64,
    /// The index source (`fs`, `history`, `type`, `capability`, `pkg`, `card`, `plane`).
    #[serde(default)]
    pub source: Option<String>,
    /// The scored value (set by ranking; 0 in a fresh index entry).
    #[serde(default)]
    pub score: f64,
}

fn one() -> f64 {
    1.0
}

impl Candidate {
    /// A candidate with default context and capability fit.
    pub fn new(value: impl Into<String>, provenance: Provenance) -> Self {
        Self {
            value: value.into(),
            provenance,
            context: 1.0,
            capability_fit: 1.0,
            source: None,
            score: 0.0,
        }
    }

    /// Attach an index source.
    pub fn with_source(mut self, source: impl Into<String>) -> Self {
        self.source = Some(source.into());
        self
    }

    /// Attach a context score.
    pub fn with_context(mut self, context: f64) -> Self {
        self.context = context.clamp(0.0, 1.0);
        self
    }

    /// Attach a capability fit score.
    pub fn with_capability_fit(mut self, fit: f64) -> Self {
        self.capability_fit = fit.clamp(0.0, 1.0);
        self
    }
}

/// The outcome of resolving a slot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "resolution", rename_all = "kebab-case")]
pub enum Resolution {
    /// A unique, non-inferred, read-only fill — filled silently.
    Filled {
        /// The fill value.
        value: String,
        /// Its provenance.
        provenance: Provenance,
    },
    /// More than one candidate: always shown with a counter (`2/5`), never a silent pick.
    Ambiguous {
        /// The candidates shown (≤ [`MAX_SHOWN`]), best first.
        candidates: Vec<Candidate>,
        /// How many are shown.
        shown: usize,
        /// How many candidates exist in total.
        total: usize,
        /// The counter text (`shown/total`).
        counter: String,
    },
    /// No candidate survived the constraints: closest candidates and why excluded.
    Unresolved {
        /// The query.
        query: String,
        /// The closest candidates (by match, even when denied).
        closest: Vec<Candidate>,
        /// Candidates excluded and why.
        excluded: Vec<Excluded>,
        /// Human reasons for the unresolved outcome.
        reasons: Vec<String>,
    },
}

impl Resolution {
    /// Whether the slot filled silently.
    pub fn is_filled(&self) -> bool {
        matches!(self, Resolution::Filled { .. })
    }
}

/// The candidate index: a pure function of the graph (§14.6).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CandidateIndex {
    entries: Vec<Candidate>,
}

impl CandidateIndex {
    /// An empty index.
    pub fn new() -> Self {
        Self::default()
    }

    /// Build an index from entries.
    pub fn from_entries(entries: Vec<Candidate>) -> Self {
        Self { entries }
    }

    /// The entries.
    pub fn entries(&self) -> &[Candidate] {
        &self.entries
    }

    /// Add an entry.
    pub fn push(&mut self, candidate: Candidate) {
        self.entries.push(candidate);
    }

    /// Build a path index from the `fs` domain: the children of `dir` (observed).
    pub fn from_graph_dir(graph: &Graph, dir: &str) -> Self {
        let mut index = Self::new();
        if let Ok(path) = format!("fs.{dir}").parse::<CellPath>()
            && let Ok(children) = graph.children(&path)
        {
            for child in children {
                let name = child
                    .path
                    .segments
                    .last()
                    .map(|segment| match &segment.kind {
                        codex_proto::SegmentKind::Key(name) => name.clone(),
                        other => format!("{other:?}"),
                    })
                    .unwrap_or_default();
                if name.is_empty() {
                    continue;
                }
                let full = format!("{}/{}", dir.trim_end_matches('/'), name);
                index.push(Candidate::new(full, Provenance::Observed).with_source("fs"));
            }
        }
        index
    }

    /// Inherit values from the planes (§14.4 union): read `env.<NAME>` for each name that
    /// exists in the graph, marked `inherited`.
    pub fn inherited(graph: &Graph, names: &[&str]) -> Vec<Candidate> {
        let mut out = Vec::new();
        for name in names {
            if let Ok(path) = format!("env.{name}").parse::<CellPath>()
                && let Ok(cell) = graph.resolve(&path)
                && let Some(value) = cell.value.as_str()
            {
                out.push(
                    Candidate::new(value.to_string(), Provenance::Inherited).with_source("plane"),
                );
            }
        }
        out
    }

    /// Resolve a slot against this index.
    ///
    /// The uniqueness rule of §14.4: a slot fills silently only when the candidate set is
    /// exactly one, its provenance is not `inferred`, and its effect is read-only. Zero →
    /// `unresolved` with the closest candidates and why excluded. More than one → `ambiguous`
    /// with a counter.
    pub fn resolve(
        &self,
        slot_type: &SlotType,
        query: &str,
        effect: Effect,
        deny: &DenySet,
    ) -> Resolution {
        let mut excluded: Vec<Excluded> = Vec::new();
        let mut scored: Vec<Candidate> = Vec::new();
        let mut closest: Vec<Candidate> = Vec::new();

        for entry in &self.entries {
            let mut candidate = entry.clone();
            let match_score = match_score(query, &candidate.value);
            candidate.score = match_score
                * candidate.provenance.weight()
                * context_weight(candidate.context)
                * context_weight(candidate.capability_fit);
            if match_score > 0.0 {
                closest.push(candidate.clone());
            }
            if let Some(reason) = deny.deny_reason(&candidate.value, effect) {
                excluded.push(Excluded {
                    value: candidate.value.clone(),
                    reason,
                });
                continue;
            }
            if match_score <= 0.0 {
                continue;
            }
            scored.push(candidate);
        }

        scored.sort_by(|a, b| {
            b.score
                .partial_cmp(&a.score)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.value.cmp(&b.value))
        });
        closest.sort_by(|a, b| {
            b.score
                .partial_cmp(&a.score)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.value.cmp(&b.value))
        });
        closest.truncate(MAX_SHOWN);

        if scored.is_empty() {
            let mut reasons = Vec::new();
            if excluded.is_empty() {
                reasons.push(format!(
                    "no {} candidate matches `{query}`",
                    slot_type.name()
                ));
            } else {
                reasons.push(format!(
                    "{} candidate(s) matched `{query}` but were excluded by the deny sets",
                    excluded.len()
                ));
            }
            return Resolution::Unresolved {
                query: query.to_string(),
                closest,
                excluded,
                reasons,
            };
        }

        if scored.len() == 1 {
            let only = &scored[0];
            // Inferred proposals and write effects are never a silent single fill.
            if only.provenance != Provenance::Inferred && effect == Effect::Read {
                return Resolution::Filled {
                    value: only.value.clone(),
                    provenance: only.provenance,
                };
            }
        }

        let total = scored.len();
        let top = scored[0].score;
        let mut strong: Vec<Candidate> = scored
            .iter()
            .filter(|candidate| candidate.score >= top * 0.6)
            .cloned()
            .collect();
        strong.truncate(MAX_SHOWN);
        let shown = strong.len();
        let counter = format!("{shown}/{total}");
        Resolution::Ambiguous {
            candidates: strong,
            shown,
            total,
            counter,
        }
    }
}

/// A candidate's context weight: `context` in 0..=1 mapped to `0.5..=1.0`.
fn context_weight(value: f64) -> f64 {
    0.5 + 0.5 * value.clamp(0.0, 1.0)
}

/// How well `value` matches `query` (0 when it does not match at all).
///
/// Exact 1.0, prefix 0.9, substring 0.7, fuzzy subsequence 0.4. Never alphabetical-only.
pub fn match_score(query: &str, value: &str) -> f64 {
    let query = query.trim();
    if query.is_empty() {
        return 1.0;
    }
    let q = query.to_ascii_lowercase();
    let v = value.to_ascii_lowercase();
    if v == q {
        return 1.0;
    }
    // compare both the whole value and its last path component / basename
    let base = v.rsplit('/').next().unwrap_or(&v);
    let q_base = q.rsplit('/').next().unwrap_or(&q);
    if base == q_base {
        return 1.0;
    }
    if v.starts_with(&q) || base.starts_with(q_base) {
        return 0.9;
    }
    if v.contains(&q) || base.contains(q_base) {
        return 0.7;
    }
    if is_subsequence(q_base, base) {
        return 0.4;
    }
    0.0
}

fn is_subsequence(needle: &str, haystack: &str) -> bool {
    let mut chars = haystack.chars();
    for ch in needle.chars() {
        if !chars.any(|candidate| candidate == ch) {
            return false;
        }
    }
    true
}
