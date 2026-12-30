//! Weighted candidate ranking with transparent explanations (§13.6; ORD-144/T149).
//!
//! Default weights are exactly `fit 0.45`, `popularity 0.20`, `maintenance 0.15`,
//! `licence 0.10`, `size 0.10`. Missing inputs (size is never in the catalogue index;
//! popularity is absent for managers without a signal) have their weight redistributed
//! proportionally over the present inputs, and both `weights_used` and `missing` are part of
//! every candidate.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::classify::{self, Classification};
use crate::popularity;
use crate::record::{CatalogueRecord, Manager};

/// Default ranking weights, in the fixed input order.
pub const DEFAULT_WEIGHTS: [(&str, f64); 5] = [
    ("fit", 0.45),
    ("popularity", 0.20),
    ("maintenance", 0.15),
    ("licence", 0.10),
    ("size", 0.10),
];

/// The five ranking inputs in the recorded order.
pub const INPUT_NAMES: [&str; 5] = ["fit", "popularity", "maintenance", "licence", "size"];

/// Licence family used by the recorded licence table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LicenceClass {
    /// MIT/Apache/BSD/ISC and similar permissive licences: score 1.0.
    Permissive,
    /// Weak/strong copyleft: score 0.5.
    Copyleft,
    /// Unknown/absent/mixed unknown: score 0.5.
    Unknown,
}

impl LicenceClass {
    /// Canonical label used in explanations and pros/cons.
    pub const fn as_str(self) -> &'static str {
        match self {
            LicenceClass::Permissive => "permissive",
            LicenceClass::Copyleft => "copyleft",
            LicenceClass::Unknown => "unknown",
        }
    }
}

/// One input's contribution to a candidate score.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScoreComponent {
    /// Input name (`fit`, `popularity`, `maintenance`, `licence`, `size`).
    pub input: String,
    /// Raw input value, `None` when missing.
    pub raw: Option<f64>,
    /// Effective weight after missing-input redistribution (0.0 when missing).
    pub weight: f64,
    /// `raw * weight` when present, otherwise 0.0.
    pub contribution: f64,
    /// Recorded reason/table note for the raw value.
    pub note: String,
}

/// A ranked capability candidate with evidence-based pros/cons and explanation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RankedCandidate {
    /// Package name as the manager reports it.
    pub name: String,
    /// Manager name (`brew`, `nix`, …).
    pub manager: String,
    /// Package version.
    pub version: String,
    /// Weighted score in `0..=1` (after redistribution of missing inputs).
    pub score: f64,
    /// Effective weights actually used (missing inputs have weight 0.0).
    pub weights_used: BTreeMap<String, f64>,
    /// Inputs missing from the record, in the recorded input order.
    pub missing: Vec<String>,
    /// Evidence-based pros, each naming its evidence.
    pub pros: Vec<String>,
    /// Evidence-based cons, each naming its evidence.
    pub cons: Vec<String>,
    /// One-line summary when the index has one.
    pub summary: String,
    /// Licence expressions as the index reports them.
    pub licence: Vec<String>,
    /// Categories assigned by the deterministic classifier.
    pub categories: Vec<String>,
    /// Per-input components (raw, effective weight, contribution, note).
    pub components: Vec<ScoreComponent>,
    /// Human-readable score explanation (why this score; never hidden).
    pub explanation: String,
}

/// The licence table: permissive MIT/Apache/BSD/ISC → 1.0, copyleft → 0.5, unknown → 0.5.
#[derive(Debug, Clone, PartialEq)]
pub struct LicenceAssessment {
    /// Raw score from the licence table.
    pub score: f64,
    /// Licence family.
    pub class: LicenceClass,
    /// Label used in evidence lines (joined licence strings, or `unknown`).
    pub label: String,
    /// Recorded note for the ranking explanation.
    pub note: String,
}

fn contains_copyleft(token: &str) -> bool {
    ["gpl", "agpl", "lgpl", "mpl", "epl", "cddl"]
        .iter()
        .any(|marker| token.contains(marker))
}

fn contains_permissive(token: &str) -> bool {
    [
        "mit",
        "apache",
        "bsd",
        "isc",
        "unlicense",
        "zlib",
        "0bsd",
        "cc0",
        "public domain",
    ]
    .iter()
    .any(|marker| token.contains(marker))
}

/// Assess a record's licence list against the recorded table.
pub fn assess_licence(licences: &[String]) -> LicenceAssessment {
    let cleaned: Vec<&str> = licences
        .iter()
        .map(String::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .collect();
    if cleaned.is_empty() {
        return LicenceAssessment {
            score: 0.5,
            class: LicenceClass::Unknown,
            label: "unknown".to_string(),
            note: "no licence in index (unknown -> 0.5)".to_string(),
        };
    }
    let lowered: Vec<String> = cleaned.iter().map(|text| text.to_lowercase()).collect();
    let joined = cleaned.join(", ");
    if let Some(copyleft) = lowered.iter().find(|token| contains_copyleft(token)) {
        let label = cleaned
            .iter()
            .zip(lowered.iter())
            .find(|(_, token)| token.contains(copyleft.as_str()))
            .map(|(original, _)| (*original).to_string())
            .unwrap_or(joined.clone());
        return LicenceAssessment {
            score: 0.5,
            class: LicenceClass::Copyleft,
            label,
            note: "copyleft licence -> 0.5".to_string(),
        };
    }
    let all_permissive = lowered.iter().all(|token| contains_permissive(token));
    if all_permissive {
        return LicenceAssessment {
            score: 1.0,
            class: LicenceClass::Permissive,
            label: joined,
            note: "permissive licence -> 1.0".to_string(),
        };
    }
    LicenceAssessment {
        score: 0.5,
        class: LicenceClass::Unknown,
        label: joined,
        note: "unknown licence -> 0.5".to_string(),
    }
}

fn input_raw_values(
    fit: f64,
    popularity_score: Option<f64>,
    maintenance: f64,
    licence: f64,
) -> [Option<f64>; 5] {
    [
        Some(fit.clamp(0.0, 1.0)),
        popularity_score,
        Some(maintenance.clamp(0.0, 1.0)),
        Some(licence.clamp(0.0, 1.0)),
        None, // install size is not in the catalogue index
    ]
}

fn default_weight(input: &str) -> f64 {
    DEFAULT_WEIGHTS
        .iter()
        .find(|(name, _)| *name == input)
        .map(|(_, weight)| *weight)
        .unwrap_or(0.0)
}

fn join_managers(managers: &[Manager]) -> String {
    let names: Vec<&str> = managers.iter().map(|manager| manager.as_str()).collect();
    match names.as_slice() {
        [] => String::new(),
        [one] => (*one).to_string(),
        [first, second] => format!("{first} and {second}"),
        _ => {
            let (last, head) = names.split_last().unwrap_or((&"", &[]));
            format!("{} and {last}", head.join(", "))
        }
    }
}

fn format_install_value(value: f64) -> String {
    if value.fract().abs() < f64::EPSILON {
        format!("{value:.0}")
    } else {
        format!("{value:.1}")
    }
}

fn pros_and_cons(
    record: &CatalogueRecord,
    manager: Manager,
    popularity_score: Option<f64>,
    popularity_top5: bool,
    licence: &LicenceAssessment,
    managers_for_name: &[Manager],
) -> (Vec<String>, Vec<String>) {
    let mut pros = Vec::new();
    let mut cons = Vec::new();
    if managers_for_name.len() > 1 {
        pros.push(format!("in {}", join_managers(managers_for_name)));
    } else {
        cons.push("single-manager".to_string());
    }
    match &record.popularity {
        Some(popularity) => {
            if popularity_top5 {
                pros.push(format!(
                    "popular (top 5 % of {} by 90-day installs)",
                    manager.as_str()
                ));
            } else if popularity.value > 0.0 && popularity_score.is_some() {
                pros.push(format!(
                    "popularity {} installs/90d ({}, {})",
                    format_install_value(popularity.value),
                    popularity.source,
                    popularity.date
                ));
            }
        }
        None => cons.push(format!("no popularity data ({})", manager.as_str())),
    }
    match licence.class {
        LicenceClass::Permissive => {
            pros.push(format!("permissive licence ({})", licence.label));
        }
        LicenceClass::Copyleft => {
            cons.push(format!("copyleft licence ({})", licence.label));
        }
        LicenceClass::Unknown => {}
    }
    if record.deprecated {
        cons.push("deprecated".to_string());
    } else {
        pros.push("not deprecated".to_string());
    }
    if record.deps.len() <= 3 {
        pros.push(format!("light deps ({})", record.deps.len()));
    }
    cons.push("no install size known".to_string());
    (pros, cons)
}

/// Rank one record with explicit context.
///
/// `popularity_max` is the ecosystem maximum for the record's popularity metric (within the
/// manager ecosystem, never cross-ecosystem); `top5` marks the record in the top 5 % of that
/// ecosystem by the same metric; `managers_for_name` lists the managers that carry the same
/// package name (for the `in brew and nix`/`single-manager` evidence).
pub fn rank_record(
    record: &CatalogueRecord,
    manager: Manager,
    fit: f64,
    popularity_max: Option<f64>,
    top5: bool,
    managers_for_name: &[Manager],
    classification: &Classification,
) -> RankedCandidate {
    let fit = if fit.is_finite() {
        fit.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let popularity_score = record.popularity.as_ref().and_then(|popularity| {
        let max = popularity_max.unwrap_or(popularity.value);
        popularity::normalised(popularity, max)
    });
    let maintenance_note;
    let maintenance = if record.deprecated {
        maintenance_note = "deprecated -> 0".to_string();
        0.0
    } else if !record.version.trim().is_empty() {
        maintenance_note =
            "version present -> 1.0 (index carries no release date; coarsened)".to_string();
        1.0
    } else {
        maintenance_note = "no version -> 0".to_string();
        0.0
    };
    let licence = assess_licence(&record.licence);
    let raws = input_raw_values(fit, popularity_score, maintenance, licence.score);
    let missing: Vec<String> = INPUT_NAMES
        .iter()
        .zip(raws.iter())
        .filter(|(_, raw)| raw.is_none())
        .map(|(name, _)| (*name).to_string())
        .collect();
    let present_weight: f64 = INPUT_NAMES
        .iter()
        .zip(raws.iter())
        .filter(|(_, raw)| raw.is_some())
        .map(|(name, _)| default_weight(name))
        .sum();
    let mut weights_used = BTreeMap::new();
    let mut components = Vec::new();
    let mut score = 0.0;
    let mut terms = Vec::new();
    for (index, name) in INPUT_NAMES.iter().enumerate() {
        let raw = raws[index];
        let weight = match raw {
            Some(_) if present_weight > 0.0 => default_weight(name) / present_weight,
            _ => 0.0,
        };
        weights_used.insert((*name).to_string(), weight);
        let contribution = raw.map(|value| value * weight).unwrap_or(0.0);
        score += contribution;
        let note = match *name {
            "fit" => format!("capability category match -> {:.4}", raw.unwrap_or(0.0)),
            "popularity" => match &record.popularity {
                Some(popularity) => format!(
                    "{} ({} value {} {}); {}",
                    popularity::NORMALISATION_FORMULA,
                    popularity.source,
                    format_install_value(popularity.value),
                    popularity.window,
                    popularity.date
                ),
                None => format!("no popularity signal ({})", manager.as_str()),
            },
            "maintenance" => maintenance_note.clone(),
            "licence" => licence.note.clone(),
            "size" => "install size not in index -> missing".to_string(),
            _ => String::new(),
        };
        if raw.is_some() {
            terms.push(format!("{name}={:.4}*{weight:.4}", raw.unwrap_or(0.0)));
        }
        components.push(ScoreComponent {
            input: (*name).to_string(),
            raw,
            weight,
            contribution,
            note,
        });
    }
    let missing_text = if missing.is_empty() {
        "none".to_string()
    } else {
        missing.join(",")
    };
    let explanation = format!(
        "score {score:.6} = {}; missing={}; weights redistributed proportionally over present inputs",
        if terms.is_empty() {
            "no inputs".to_string()
        } else {
            terms.join(" + ")
        },
        missing_text
    );
    let (pros, cons) = pros_and_cons(
        record,
        manager,
        popularity_score,
        top5,
        &licence,
        managers_for_name,
    );
    RankedCandidate {
        name: record.name.clone(),
        manager: manager.as_str().to_string(),
        version: record.version.clone(),
        score,
        weights_used,
        missing,
        pros,
        cons,
        summary: record.summary.clone(),
        licence: record.licence.clone(),
        categories: classification.categories.clone(),
        components,
        explanation,
    }
}

fn popularity_stats(
    entries: &[(Manager, &CatalogueRecord)],
) -> (
    BTreeMap<String, BTreeSet<Manager>>,
    BTreeMap<Manager, Vec<f64>>,
) {
    let mut managers_by_name: BTreeMap<String, BTreeSet<Manager>> = BTreeMap::new();
    let mut values_by_manager: BTreeMap<Manager, Vec<f64>> = BTreeMap::new();
    for (manager, record) in entries {
        managers_by_name
            .entry(record.normalised_name())
            .or_default()
            .insert(*manager);
        if let Some(popularity) = &record.popularity
            && popularity.value.is_finite()
            && popularity.value >= 0.0
        {
            values_by_manager
                .entry(*manager)
                .or_default()
                .push(popularity.value);
        }
    }
    (managers_by_name, values_by_manager)
}

fn is_top5(values: &[f64], value: f64) -> bool {
    if values.is_empty() {
        return false;
    }
    let greater = values.iter().filter(|other| **other > value).count();
    greater as f64 / values.len() as f64 <= 0.05
}

/// Rank catalogue entries for a capability (or all entries when `capability` is `None`).
///
/// Classification, popularity normalisation and manager multiplicity are computed over the
/// full set of entries; `manager_filter` only restricts the returned candidates. The result
/// is ordered by score descending with a deterministic `(name, manager)` tie-break.
pub fn rank_candidates(
    entries: &[(Manager, &CatalogueRecord)],
    capability: Option<&str>,
    manager_filter: Option<Manager>,
    limit: Option<usize>,
) -> Result<Vec<RankedCandidate>, codex_proto::CodexError> {
    if let Some(category) = capability
        && !classify::has_capability(category)
    {
        return Err(codex_proto::CodexError::NotFound {
            path: format!("capability.{category}"),
            candidates: classify::capability_ids(),
        });
    }
    let (managers_by_name, values_by_manager) = popularity_stats(entries);
    let mut candidates = Vec::new();
    for (manager, record) in entries {
        let classification = classify::classify_record(record);
        let fit = match capability {
            Some(category) => {
                if !classification.has(category) {
                    continue;
                }
                classify::fit_score(category, &classification)
            }
            None => 1.0,
        };
        if let Some(filter) = manager_filter
            && *manager != filter
        {
            continue;
        }
        let managers = managers_by_name
            .get(&record.normalised_name())
            .map(|set| set.iter().copied().collect::<Vec<_>>())
            .unwrap_or_else(|| vec![*manager]);
        let values = values_by_manager.get(manager);
        let popularity_max = values.and_then(|values| values.iter().copied().reduce(f64::max));
        let value = record
            .popularity
            .as_ref()
            .map(|popularity| popularity.value);
        let top5 = value.is_some_and(|value| values.is_some_and(|values| is_top5(values, value)));
        candidates.push(rank_record(
            record,
            *manager,
            fit,
            popularity_max,
            top5,
            &managers,
            &classification,
        ));
    }
    candidates.sort_by(|left, right| {
        right
            .score
            .total_cmp(&left.score)
            .then_with(|| left.name.to_lowercase().cmp(&right.name.to_lowercase()))
            .then_with(|| left.manager.cmp(&right.manager))
    });
    if let Some(limit) = limit {
        candidates.truncate(limit);
    }
    Ok(candidates)
}
