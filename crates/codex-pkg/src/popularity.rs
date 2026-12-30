//! Popularity fields and within-ecosystem normalisation (§13.6; ORD-144/T149).
//!
//! Only data already carried by an ingest is used: Homebrew formula entries may carry
//! `analytics.install.90d`; Nix/Debian/Arch/Alpine carry none in their local indexes. No
//! network lookup or guess is performed. A popularity score is normalised **within its
//! manager ecosystem** with `ln(1 + value) / ln(1 + ecosystem_max)`.

use std::sync::LazyLock;

use serde_json::Value;

use crate::record::Popularity;

/// Homebrew's 90-day install metric name.
pub const BREW_METRIC: &str = "install";
/// Window used for Homebrew analytics.
pub const BREW_WINDOW: &str = "90d";
/// Source label for Homebrew analytics.
pub const BREW_SOURCE: &str = "brew-analytics";
/// The deterministic normalisation formula recorded in ranking explanations.
pub const NORMALISATION_FORMULA: &str = "ln(1 + value) / ln(1 + ecosystem_max)";

/// The deterministic normalisation formula, as a note for explanations.
pub fn normalisation_formula_note() -> &'static str {
    NORMALISATION_FORMULA
}
/// Conventional date used when the embedded provenance cannot be read.
const FALLBACK_DATE: &str = "2026-12-30";

/// The compiled provenance JSON embedded from `seed/pkg/provenance.json`.
const PROVENANCE_JSON: &str = include_str!("../../../seed/pkg/provenance.json");

static DEFAULT_DATE: LazyLock<String> = LazyLock::new(|| {
    let parsed: Option<Value> = serde_json::from_str(PROVENANCE_JSON).ok();
    let date = parsed
        .as_ref()
        .and_then(|value| {
            value
                .get("managers")
                .and_then(|managers| managers.get("brew"))
                .and_then(|brew| brew.get("date"))
                .and_then(Value::as_str)
        })
        .or_else(|| {
            parsed
                .as_ref()
                .and_then(|value| value.get("built"))
                .and_then(Value::as_str)
        })
        .unwrap_or(FALLBACK_DATE);
    date.to_string()
});

/// The provenance date attached to ingest-time popularity (`<provenance date>`).
pub fn provenance_date() -> String {
    DEFAULT_DATE.clone()
}

/// Extract Homebrew's 90-day install count from a formula entry or an analytics object.
///
/// Accepts both shapes seen in Homebrew data:
/// `analytics.install.90d` as a number, or an object keyed by formula name (with a numeric
/// value or a `{count: n}` object). Missing/absent analytics returns `None` (never guessed).
pub fn brew_install_90d(analytics: &Value, name: &str) -> Option<f64> {
    let window = analytics.get("install")?.get(BREW_WINDOW)?;
    let value = match window {
        Value::Number(number) => number.as_f64(),
        Value::Object(map) => {
            let keyed = map
                .get(name)
                .or_else(|| map.get(&name.replace('-', "_")))
                .or_else(|| {
                    map.iter()
                        .find(|(key, _)| key.eq_ignore_ascii_case(name))
                        .map(|(_, value)| value)
                });
            match keyed {
                Some(Value::Number(number)) => number.as_f64(),
                Some(Value::Object(inner)) => inner
                    .get("count")
                    .and_then(Value::as_number)
                    .and_then(serde_json::Number::as_f64),
                _ => None,
            }
        }
        _ => None,
    }?;
    value
        .is_finite()
        .then_some(value)
        .filter(|value| *value >= 0.0)
}

/// Build the [`Popularity`] field for a Homebrew formula entry when analytics is present.
pub fn brew_popularity(entry: &Value, name: &str, date: &str) -> Option<Popularity> {
    let analytics = entry.get("analytics")?;
    let value = brew_install_90d(analytics, name)?;
    Some(Popularity {
        metric: BREW_METRIC.to_string(),
        value,
        window: BREW_WINDOW.to_string(),
        source: BREW_SOURCE.to_string(),
        date: date.to_string(),
    })
}

/// Within-ecosystem normalisation: `ln(1 + value) / ln(1 + max)` clamped to `0..=1`.
///
/// Returns `None` when the values are not finite or negative; a zero/zero ecosystem maps to
/// `Some(0.0)` (there is data, the ecosystem has no installs).
pub fn normalised_score(value: f64, ecosystem_max: f64) -> Option<f64> {
    if !value.is_finite() || !ecosystem_max.is_finite() || value < 0.0 || ecosystem_max < 0.0 {
        return None;
    }
    if ecosystem_max == 0.0 {
        return Some(0.0);
    }
    if value > ecosystem_max {
        return Some(1.0);
    }
    let denominator = ecosystem_max.mul_add(1.0, 1.0).ln();
    if denominator <= 0.0 {
        return Some(0.0);
    }
    let score = value.mul_add(1.0, 1.0).ln() / denominator;
    Some(score.clamp(0.0, 1.0))
}

/// Normalise one [`Popularity`] field against the ecosystem maximum.
pub fn normalised(popularity: &Popularity, ecosystem_max: f64) -> Option<f64> {
    normalised_score(popularity.value, ecosystem_max)
}

/// The maximum popularity value in one ecosystem, for the same metric/window/source.
pub fn ecosystem_max<'a>(
    popularities: impl IntoIterator<Item = &'a Popularity>,
    metric: &str,
    window: &str,
    source: &str,
) -> Option<f64> {
    let mut max: Option<f64> = None;
    for popularity in popularities {
        if popularity.metric != metric
            || popularity.window != window
            || popularity.source != source
            || !popularity.value.is_finite()
            || popularity.value < 0.0
        {
            continue;
        }
        max = Some(match max {
            Some(current) if current >= popularity.value => current,
            _ => popularity.value,
        });
    }
    max
}
