//! Hybrid recall: lexical and dense lists fused by Reciprocal Rank Fusion, the §25.3 router and
//! the response record (M3-DoR D4; §26.4; T144).
//!
//! **RRF.** `score(d) = Σ_s w_s / (k + rank_s(d))` with `k = 60` (§26.4), weights lexical `1.0`
//! and dense `0.8` (fuzzy `0.4` is recorded for the M6 signal). Ranks are 1-based positions in
//! each list; a document's provenance records every list it came from, its rank there and that
//! list's weight. Ties break on provenance (more lists first, then the larger best contribution,
//! then the better rank) and insertion order — never alphabetically.
//!
//! **Router** (§25.3). The query-shape classifier already used by M2 decides the class; the class
//! decides the mode: `natural_language` (and `package_intent`, when the classifier produces it)
//! → **hybrid**; `literal_path`, `path_prefix`, `name_ish`, `flag_lookup` → **lexical** (the
//! existing M2 route). An explicit `--mode lexical|hybrid|semantic` wins over the router.
//!
//! **Degradation.** An absent or unverified embedder, no semantic sidecar, a contract-hash or
//! schema mismatch, or a runtime degraded over budget: the dense half is recorded as
//! `degraded: "semantic"` (with the reason) and the answer is the lexical list — never an error.
//!
//! The dense list is the semantic sidecar's hits in unit-id order; an id resolves to a §25.1 card
//! through the lexical list or `card_for_path`. Unit ids that are not cell paths are counted in
//! `dense_unresolved` and omitted (a node-unit sidecar is T145's rebuild).

use std::collections::BTreeMap;

use codex_models::{ModelRuntime, OrtEmbedder};
use codex_proto::{CodexError, ErrorCode, ErrorPayload};
use serde::{Deserialize, Serialize};

use crate::card::{Card, MatchKind};
use crate::dict::PathDictionary;
use crate::layout::IndexLayout;
use crate::query::{QueryShape, classify};
use crate::recall::{RecallOptions, RecallRoute, card_for_path, load_dictionary, recall};
use crate::semantic::{SemanticQueryStatus, open_active, semantic_query};

/// RRF's rank constant (§26.4, Cormack et al. 2009).
pub const RRF_K: usize = 60;
/// The lexical list's RRF weight.
pub const WEIGHT_LEXICAL: f64 = 1.0;
/// The dense list's RRF weight.
pub const WEIGHT_DENSE: f64 = 0.8;
/// The fuzzy list's weight (recorded for the M6 signal; not fused in T144).
pub const WEIGHT_FUZZY: f64 = 0.4;
/// The lexically-fetched list depth per requested result (`fetch = clamp(4 * limit, 20, 200)`).
pub const FETCH_PER_LIMIT: usize = 4;
/// The smallest fetched list depth.
pub const FETCH_MIN: usize = 20;
/// The largest fetched list depth.
pub const FETCH_MAX: usize = 200;

/// The `--mode` selector (the explicit override).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RecallMode {
    /// Let the router decide from the query class (the default).
    #[default]
    Auto,
    /// BM25 lexical only (exactly the lexical order).
    Lexical,
    /// Lexical + dense fused by RRF.
    Hybrid,
    /// Dense only (the semantic sidecar's order).
    Semantic,
}

impl RecallMode {
    /// The wire name (`auto`, `lexical`, `hybrid`, `semantic`).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            RecallMode::Auto => "auto",
            RecallMode::Lexical => "lexical",
            RecallMode::Hybrid => "hybrid",
            RecallMode::Semantic => "semantic",
        }
    }
}

/// The mode a query class routes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ChosenMode {
    /// The lexical (or legacy M2) route.
    Lexical,
    /// Lexical + dense RRF.
    Hybrid,
    /// Dense only.
    Semantic,
}

impl ChosenMode {
    /// The wire name (`lexical`, `hybrid`, `semantic`).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            ChosenMode::Lexical => "lexical",
            ChosenMode::Hybrid => "hybrid",
            ChosenMode::Semantic => "semantic",
        }
    }
}

/// The wire name of a query class (`literal_path`, `path_prefix`, `name_ish`,
/// `natural_language`, `flag_lookup`, `package_intent`).
#[must_use]
pub const fn shape_name(shape: QueryShape) -> &'static str {
    match shape {
        QueryShape::LiteralPath => "literal_path",
        QueryShape::PathPrefix => "path_prefix",
        QueryShape::NameIsh => "name_ish",
        QueryShape::NaturalLanguage => "natural_language",
        QueryShape::FlagLookup => "flag_lookup",
        QueryShape::PackageIntent => "package_intent",
    }
}

/// The router's class table: description-shaped queries go hybrid (dense + lexical), everything
/// address- or name-shaped stays lexical (§25.3).
#[must_use]
pub const fn decide(shape: QueryShape) -> ChosenMode {
    match shape {
        QueryShape::NaturalLanguage | QueryShape::PackageIntent => ChosenMode::Hybrid,
        QueryShape::LiteralPath
        | QueryShape::PathPrefix
        | QueryShape::NameIsh
        | QueryShape::FlagLookup => ChosenMode::Lexical,
    }
}

/// Where one fused id came from: which list and its 1-based rank there.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Provenance {
    /// The list name: `lexical` or `dense`.
    pub list: String,
    /// The 1-based rank in that list.
    pub rank: usize,
    /// The list's RRF weight.
    pub weight: f64,
}

/// One fused id with its RRF score and provenance.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FusedId {
    /// The document id (a cell path for the lexical list; a sidecar unit id for the dense list).
    pub id: String,
    /// `Σ w_s / (k + rank_s)`.
    pub rrf: f64,
    /// Every list the id appeared in, in list order.
    pub provenance: Vec<Provenance>,
}

/// Fuse ranked id lists with Reciprocal Rank Fusion: `score = Σ weight / (k + rank)`, rank 1-based.
///
/// Order: RRF score descending; ties by the number of lists (more first), the largest single
/// contribution, the best rank, then the id's first appearance — never alphabetically.
#[must_use]
pub fn rrf_fuse(lists: &[(&str, f64, Vec<String>)], k: usize) -> Vec<FusedId> {
    let mut fused: Vec<FusedId> = Vec::new();
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    for (name, weight, ids) in lists {
        for (position, id) in ids.iter().enumerate() {
            let rank = position + 1;
            let contribution = *weight / (k as f64 + rank as f64);
            if let Some(&index) = seen.get(id) {
                fused[index].rrf += contribution;
                fused[index].provenance.push(Provenance {
                    list: (*name).to_string(),
                    rank,
                    weight: *weight,
                });
            } else {
                seen.insert(id.clone(), fused.len());
                fused.push(FusedId {
                    id: id.clone(),
                    rrf: contribution,
                    provenance: vec![Provenance {
                        list: (*name).to_string(),
                        rank,
                        weight: *weight,
                    }],
                });
            }
        }
    }
    fused.sort_by(|left, right| {
        right
            .rrf
            .total_cmp(&left.rrf)
            .then_with(|| right.provenance.len().cmp(&left.provenance.len()))
            .then_with(|| {
                let left_best = left
                    .provenance
                    .iter()
                    .map(|entry| entry.weight / (k as f64 + entry.rank as f64))
                    .fold(0.0f64, f64::max);
                let right_best = right
                    .provenance
                    .iter()
                    .map(|entry| entry.weight / (k as f64 + entry.rank as f64))
                    .fold(0.0f64, f64::max);
                right_best.total_cmp(&left_best)
            })
            .then_with(|| {
                let left_rank = left
                    .provenance
                    .iter()
                    .map(|entry| entry.rank)
                    .min()
                    .unwrap_or(usize::MAX);
                let right_rank = right
                    .provenance
                    .iter()
                    .map(|entry| entry.rank)
                    .min()
                    .unwrap_or(usize::MAX);
                left_rank.cmp(&right_rank)
            })
    });
    // `sort_by` is stable: complete ties keep first-appearance order (never alphabetical)
    fused
}

/// One result of a hybrid (or explicit-mode) recall: the §25.1 card plus its provenance and
/// fused score.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HybridCard {
    /// The §25.1 card (its `match` field is `hybrid`, `semantic`, `lexical` or the legacy kind).
    #[serde(flatten)]
    pub card: Card,
    /// Which lists the id came from, with ranks and weights.
    pub provenance: Vec<Provenance>,
    /// The RRF score when lists were fused (omitted on a pure lexical or dense answer).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rrf: Option<f64>,
}

/// The hybrid recall response: one object with the query class, the chosen mode, the recorded
/// degradation and the results with provenance.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HybridResult {
    /// The query as submitted.
    pub query: String,
    /// The router's query class (`literal_path`, `path_prefix`, `name_ish`, `natural_language`,
    /// `flag_lookup`, `package_intent`).
    pub class: String,
    /// The mode that answered (`lexical`, `hybrid`, `semantic`).
    pub mode: String,
    /// The mode that was requested (`auto`, `lexical`, `hybrid`, `semantic`).
    pub requested: String,
    /// `"semantic"` when the dense half could not run and the lexical list answered instead.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub degraded: Option<String>,
    /// The recorded reason for the degradation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub degraded_reason: Option<String>,
    /// The lists that actually ran, in order (`lexical`, `dense`).
    pub route_used: Vec<String>,
    /// The total number of candidate ids before the limit truncation.
    pub total: usize,
    /// Dense ids that are not cell paths and were omitted (a node-unit sidecar is T145).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub dense_unresolved: usize,
    /// The ranked results, each with provenance.
    pub results: Vec<HybridCard>,
}

fn is_zero(value: &usize) -> bool {
    *value == 0
}

/// The fetched list depth for a requested `limit`.
#[must_use]
pub fn fetch_depth(limit: usize) -> usize {
    limit
        .saturating_mul(FETCH_PER_LIMIT)
        .clamp(FETCH_MIN, FETCH_MAX)
}

/// Read the path dictionary with the recall error mapping (absent dictionary → not found).
pub fn path_dictionary(layout: &IndexLayout) -> Result<PathDictionary, CodexError> {
    load_dictionary(layout)
}

/// Classify `query` and apply the router's class table: returns `(shape, chosen mode)`.
pub fn route(layout: &IndexLayout, query: &str) -> Result<(QueryShape, ChosenMode), CodexError> {
    let dictionary = load_dictionary(layout)?;
    let shape = classify(query, &dictionary);
    Ok((shape, decide(shape)))
}

enum DenseOutcome {
    Available(Vec<String>),
    Degraded(String),
}

fn dense_list(
    layout: &IndexLayout,
    query: &str,
    k: usize,
    runtime: Option<&dyn ModelRuntime>,
) -> Result<DenseOutcome, CodexError> {
    let owned: OrtEmbedder;
    let runtime_ref: &dyn ModelRuntime = match runtime {
        Some(runtime) => runtime,
        None => {
            owned = OrtEmbedder::from_env();
            &owned
        }
    };
    if let Some(degrade) = runtime_ref.degradation() {
        return Ok(DenseOutcome::Degraded(degrade.reason));
    }
    if let Ok(None) = open_active(layout) {
        return Ok(DenseOutcome::Degraded(
            "no active semantic namespace (run `codex graph index semantic-build`)".to_string(),
        ));
    }
    match semantic_query(layout, runtime_ref, query, k) {
        Ok(answer) => match answer.status {
            SemanticQueryStatus::Ready => Ok(DenseOutcome::Available(
                answer.hits.into_iter().map(|hit| hit.id).collect(),
            )),
            SemanticQueryStatus::Degraded { reason } => Ok(DenseOutcome::Degraded(reason)),
        },
        // a contract/schema mismatch or a missing sidecar degrades the dense half, never errors
        Err(error)
            if matches!(
                error.code(),
                ErrorCode::IndexVersion | ErrorCode::NotFound | ErrorCode::Unavailable
            ) =>
        {
            Ok(DenseOutcome::Degraded(error.to_string()))
        }
        Err(error) => Err(error),
    }
}

fn validation(message: &str) -> CodexError {
    CodexError::Coded(ErrorPayload::new(
        ErrorCode::Validation,
        message.to_string(),
    ))
}

/// Hybrid recall for `query` in `mode` (the router's choice when `mode` is [`RecallMode::Auto`]).
///
/// `runtime` overrides the embedder (tests pass a `TinyEmbedder`); `None` resolves the ONNX
/// embedder from the environment. The function is read-only: it never writes to the index or the
/// graph. A degraded dense half is recorded (`degraded: "semantic"`), never an error.
pub fn hybrid_recall(
    layout: &IndexLayout,
    query: &str,
    mode: RecallMode,
    limit: usize,
    runtime: Option<&dyn ModelRuntime>,
) -> Result<HybridResult, CodexError> {
    let _meta = layout.load_meta_checked()?;
    if query.trim().is_empty() {
        return Err(validation("empty query"));
    }
    let dictionary = load_dictionary(layout)?;
    let shape = classify(query, &dictionary);
    let chosen = match mode {
        RecallMode::Auto => decide(shape),
        RecallMode::Lexical => ChosenMode::Lexical,
        RecallMode::Hybrid => ChosenMode::Hybrid,
        RecallMode::Semantic => ChosenMode::Semantic,
    };
    let mut result = HybridResult {
        query: query.to_string(),
        class: shape_name(shape).to_string(),
        mode: chosen.as_str().to_string(),
        requested: mode.as_str().to_string(),
        degraded: None,
        degraded_reason: None,
        route_used: Vec::new(),
        total: 0,
        dense_unresolved: 0,
        results: Vec::new(),
    };
    if limit == 0 {
        return Ok(result);
    }

    if chosen == ChosenMode::Lexical {
        // exact order: the legacy route for an Auto router call, BM25 only for `--mode lexical`
        let lexical_route = if mode == RecallMode::Auto {
            RecallRoute::Auto
        } else {
            RecallRoute::Lexical
        };
        let outcome = recall(
            layout,
            query,
            RecallOptions {
                limit,
                route: lexical_route,
            },
        )?;
        let list_label = if lexical_route == RecallRoute::Auto {
            "recall"
        } else {
            "lexical"
        };
        result.route_used = vec![list_label.to_string()];
        result.total = outcome.total;
        result.results = outcome
            .cards
            .into_iter()
            .map(|card| {
                let rank = card.rank as usize;
                HybridCard {
                    card,
                    provenance: vec![Provenance {
                        list: list_label.to_string(),
                        rank,
                        weight: WEIGHT_LEXICAL,
                    }],
                    rrf: None,
                }
            })
            .collect();
        return Ok(result);
    }

    // hybrid or semantic: fetch the lexical list, attempt the dense list
    let fetch = fetch_depth(limit);
    let lexical_cards = recall(
        layout,
        query,
        RecallOptions {
            limit: fetch,
            route: RecallRoute::Lexical,
        },
    )?
    .cards;
    let lexical_ids: Vec<String> = lexical_cards
        .iter()
        .map(|card| card.cell_path.clone())
        .collect();
    let lexical_by_path: BTreeMap<String, Card> = lexical_cards
        .iter()
        .cloned()
        .map(|card| (card.cell_path.clone(), card))
        .collect();

    let dense = dense_list(layout, query, fetch, runtime)?;
    let dense_ids = match dense {
        DenseOutcome::Available(ids) => {
            result.route_used = vec!["lexical".to_string(), "dense".to_string()];
            Some(ids)
        }
        DenseOutcome::Degraded(reason) => {
            result.degraded = Some("semantic".to_string());
            result.degraded_reason = Some(reason);
            result.route_used = vec!["lexical".to_string()];
            None
        }
    };

    let Some(dense_ids) = dense_ids else {
        // degraded: answer with the lexical list, provenance recorded, exit 0
        result.total = lexical_cards.len();
        result.results = lexical_cards
            .into_iter()
            .enumerate()
            .map(|(index, mut card)| {
                let rank = index + 1;
                card.rank = rank as u32;
                HybridCard {
                    card,
                    provenance: vec![Provenance {
                        list: "lexical".to_string(),
                        rank,
                        weight: WEIGHT_LEXICAL,
                    }],
                    rrf: None,
                }
            })
            .collect();
        result.results.truncate(limit);
        return Ok(result);
    };

    if chosen == ChosenMode::Semantic {
        // dense only: the sidecar's order (ids that resolve to a card)
        result.total = dense_ids.len();
        let mut unresolved = 0usize;
        for (position, id) in dense_ids.iter().enumerate() {
            let rank = position + 1;
            let resolved = match lexical_by_path.get(id) {
                Some(card) => Some(card.clone()),
                None => card_for_path(layout, id)?,
            };
            let Some(mut card) = resolved else {
                unresolved += 1;
                continue;
            };
            card.rank = rank as u32;
            card.match_kind = MatchKind::Semantic;
            result.results.push(HybridCard {
                card,
                provenance: vec![Provenance {
                    list: "dense".to_string(),
                    rank,
                    weight: WEIGHT_DENSE,
                }],
                rrf: None,
            });
            if result.results.len() >= limit {
                break;
            }
        }
        result.dense_unresolved = unresolved;
        return Ok(result);
    }

    // hybrid: RRF over the lexical and dense lists
    let fused = rrf_fuse(
        &[
            ("lexical", WEIGHT_LEXICAL, lexical_ids.clone()),
            ("dense", WEIGHT_DENSE, dense_ids.clone()),
        ],
        RRF_K,
    );
    result.total = fused.len();
    let mut unresolved = 0usize;
    for entry in &fused {
        if result.results.len() >= limit {
            break;
        }
        let from_lexical = entry
            .provenance
            .iter()
            .any(|source| source.list == "lexical");
        let from_dense = entry.provenance.iter().any(|source| source.list == "dense");
        let resolved = match lexical_by_path.get(&entry.id) {
            Some(card) => Some(card.clone()),
            None => card_for_path(layout, &entry.id)?,
        };
        let Some(mut card) = resolved else {
            unresolved += 1;
            continue;
        };
        card.match_kind = if from_lexical && from_dense {
            MatchKind::Hybrid
        } else if from_dense {
            MatchKind::Semantic
        } else {
            MatchKind::Lexical
        };
        let rank = result.results.len() + 1;
        card.rank = rank as u32;
        result.results.push(HybridCard {
            card,
            provenance: entry.provenance.clone(),
            rrf: Some(entry.rrf),
        });
    }
    result.dense_unresolved = unresolved;
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(items: &[&str]) -> Vec<String> {
        items.iter().map(|item| (*item).to_string()).collect()
    }

    #[test]
    fn rrf_scores_follow_the_formula_and_break_ties_by_provenance() {
        let fused = rrf_fuse(
            &[
                ("lexical", WEIGHT_LEXICAL, list(&["a", "b", "c"])),
                ("dense", WEIGHT_DENSE, list(&["c", "d"])),
            ],
            RRF_K,
        );
        // a: 1/61; b: 1/62; c: 1/63 + 0.8/61; d: 0.8/62
        let score = |id: &str| {
            fused
                .iter()
                .find(|entry| entry.id == id)
                .map(|entry| entry.rrf)
                .expect("id present")
        };
        assert!((score("a") - 1.0 / 61.0).abs() < 1e-12);
        assert!((score("b") - 1.0 / 62.0).abs() < 1e-12);
        assert!((score("c") - (1.0 / 63.0 + 0.8 / 61.0)).abs() < 1e-12);
        assert!((score("d") - 0.8 / 62.0).abs() < 1e-12);
        let order: Vec<&str> = fused.iter().map(|entry| entry.id.as_str()).collect();
        assert_eq!(order, vec!["c", "a", "b", "d"], "{order:?}");
        let c = fused.iter().find(|entry| entry.id == "c").expect("c");
        assert_eq!(c.provenance.len(), 2);
        assert_eq!(c.provenance[0].list, "lexical");
        assert_eq!(c.provenance[0].rank, 3);
        assert_eq!(c.provenance[1].list, "dense");
        assert_eq!(c.provenance[1].rank, 1);

        // a tie in score breaks on provenance (two lists beat one), not alphabetically
        let tie = rrf_fuse(
            &[
                ("lexical", 1.0, list(&["zzz"])),
                ("dense", 0.8, list(&["aaa"])),
            ],
            60,
        );
        // 1/61 (zzz) > 0.8/61 (aaa) already; build a true tie: same weight, same rank
        assert_eq!(tie[0].id, "zzz", "higher contribution wins");
        let tie2 = rrf_fuse(
            &[
                ("lexical", 1.0, list(&["aaa", "zzz"])),
                ("dense", 0.8, list(&["zzz"])),
            ],
            60,
        );
        // zzz: 1/62 + 0.8/61 = 0.02924…; aaa: 1/61 = 0.01639 → zzz first, no alpha involvement
        assert_eq!(tie2[0].id, "zzz");
        // stable order for complete ties: first list first
        let stable = rrf_fuse(&[("lexical", 1.0, list(&["b", "a"]))], 60);
        assert_eq!(stable[0].id, "b");
        assert_eq!(stable[1].id, "a");
    }

    #[test]
    fn the_router_table_maps_classes_to_modes() {
        assert_eq!(decide(QueryShape::NaturalLanguage), ChosenMode::Hybrid);
        assert_eq!(decide(QueryShape::PackageIntent), ChosenMode::Hybrid);
        for shape in [
            QueryShape::LiteralPath,
            QueryShape::PathPrefix,
            QueryShape::NameIsh,
            QueryShape::FlagLookup,
        ] {
            assert_eq!(decide(shape), ChosenMode::Lexical);
        }
        assert_eq!(shape_name(QueryShape::NaturalLanguage), "natural_language");
        assert_eq!(shape_name(QueryShape::LiteralPath), "literal_path");
        assert_eq!(fetch_depth(10), 40);
        assert_eq!(fetch_depth(1), 20);
        assert_eq!(fetch_depth(100), 200);
        assert_eq!(RecallMode::Auto.as_str(), "auto");
        assert_eq!(ChosenMode::Semantic.as_str(), "semantic");
    }
}
