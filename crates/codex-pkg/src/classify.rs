//! Deterministic capability classification over the recorded vocabulary (§13.7; ORD-144).
//!
//! The vocabulary is compiled into `crates/codex-pkg/vocabulary/capabilities.json`. Matching
//! is case-insensitive and word-boundary aware over a record's name, summary and description.
//! Every match is kept, with the matched terms as evidence; specialisations inherit their
//! parent category along the `parent` relation. No embedding or kNN (that is M3.5+).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

use regex::{Regex, RegexBuilder};
use serde::{Deserialize, Serialize};

use crate::record::CatalogueRecord;

/// The embedded capability vocabulary JSON (also committed at
/// `crates/codex-pkg/vocabulary/capabilities.json`).
pub const VOCABULARY_JSON: &str = include_str!("../vocabulary/capabilities.json");

/// One recorded capability entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Capability {
    /// Stable capability id (for example `dedupe.files` or `compress.archive.zip`).
    pub id: String,
    /// Parent capability for a specialisation (for example `compress.archive`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    /// Human description of the capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Word-boundary-aware keywords.
    #[serde(default)]
    pub keywords: Vec<String>,
    /// Optional regex patterns (case-insensitive, Rust `regex` syntax).
    #[serde(default)]
    pub regex: Vec<String>,
}

/// The recorded capability vocabulary file shape.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Vocabulary {
    /// Vocabulary schema version.
    #[serde(default)]
    pub version: u32,
    /// Build/recording date of the vocabulary.
    #[serde(default)]
    pub built: String,
    /// Provenance/usage notes recorded with the vocabulary.
    #[serde(default)]
    pub notes: String,
    /// The capability entries, in the recorded order.
    #[serde(default)]
    pub capabilities: Vec<Capability>,
}

/// The classifier result: categories plus the evidence map `{category: [matched terms]}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Classification {
    /// All matched categories (including inherited parents), sorted.
    pub categories: Vec<String>,
    /// Matched terms per category, sorted and deduplicated.
    pub evidence: BTreeMap<String, Vec<String>>,
}

impl Classification {
    /// Whether a category matched.
    pub fn has(&self, category: &str) -> bool {
        self.evidence.contains_key(category)
    }
}

#[derive(Debug, Clone)]
struct CompiledCapability {
    id: String,
    parent: Option<String>,
    keywords: Vec<(String, Regex)>,
    regexes: Vec<Regex>,
}

#[derive(Debug, Clone)]
struct Classifier {
    vocabulary: Vocabulary,
    compiled: Vec<CompiledCapability>,
    ids: BTreeSet<String>,
}

impl Classifier {
    fn empty() -> Self {
        Self {
            vocabulary: Vocabulary::default(),
            compiled: Vec::new(),
            ids: BTreeSet::new(),
        }
    }

    fn from_json(text: &str) -> Result<Self, String> {
        let vocabulary: Vocabulary = serde_json::from_str(text)
            .map_err(|error| format!("capability vocabulary: {error}"))?;
        let mut ids = BTreeSet::new();
        for capability in &vocabulary.capabilities {
            if capability.id.trim().is_empty() {
                return Err("capability vocabulary contains an empty id".to_string());
            }
            if !ids.insert(capability.id.clone()) {
                return Err(format!("duplicate capability id `{}`", capability.id));
            }
        }
        let mut compiled = Vec::new();
        for capability in &vocabulary.capabilities {
            if let Some(parent) = &capability.parent
                && !ids.contains(parent)
            {
                return Err(format!(
                    "capability `{}` has unknown parent `{parent}`",
                    capability.id
                ));
            }
            let mut keywords = Vec::new();
            for keyword in &capability.keywords {
                let pattern = keyword_pattern(keyword);
                let regex = RegexBuilder::new(&pattern)
                    .case_insensitive(true)
                    .build()
                    .map_err(|error| {
                        format!(
                            "capability `{}` keyword `{keyword}`: {error}",
                            capability.id
                        )
                    })?;
                keywords.push((keyword.to_lowercase(), regex));
            }
            let mut regexes = Vec::new();
            for pattern in &capability.regex {
                let regex = RegexBuilder::new(pattern)
                    .case_insensitive(true)
                    .build()
                    .map_err(|error| {
                        format!("capability `{}` regex `{pattern}`: {error}", capability.id)
                    })?;
                regexes.push(regex);
            }
            compiled.push(CompiledCapability {
                id: capability.id.clone(),
                parent: capability.parent.clone(),
                keywords,
                regexes,
            });
        }
        Ok(Self {
            vocabulary,
            compiled,
            ids,
        })
    }

    fn classify(&self, text: &str) -> Classification {
        let mut evidence: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for capability in &self.compiled {
            let mut direct = BTreeSet::new();
            for (keyword, regex) in &capability.keywords {
                if regex.is_match(text) {
                    direct.insert(keyword.clone());
                }
            }
            for regex in &capability.regexes {
                for found in regex.find_iter(text) {
                    direct.insert(found.as_str().to_lowercase());
                }
            }
            if direct.is_empty() {
                continue;
            }
            let mut current = Some(capability);
            while let Some(entry) = current {
                let bucket = evidence.entry(entry.id.clone()).or_default();
                bucket.extend(direct.iter().cloned());
                current = entry
                    .parent
                    .as_deref()
                    .and_then(|parent| self.compiled.iter().find(|item| item.id == parent));
            }
        }
        let evidence: BTreeMap<String, Vec<String>> = evidence
            .into_iter()
            .map(|(category, terms)| (category, terms.into_iter().collect()))
            .collect();
        let categories = evidence.keys().cloned().collect();
        Classification {
            categories,
            evidence,
        }
    }
}

fn keyword_pattern(keyword: &str) -> String {
    let trimmed = keyword.trim();
    let mut pattern = String::new();
    let starts_alnum = trimmed
        .chars()
        .next()
        .is_some_and(|character| character.is_alphanumeric());
    let ends_alnum = trimmed
        .chars()
        .next_back()
        .is_some_and(|character| character.is_alphanumeric());
    if starts_alnum {
        pattern.push_str(r"\b");
    }
    pattern.push_str(&regex::escape(trimmed));
    if ends_alnum {
        pattern.push_str(r"\b");
    }
    pattern
}

static CLASSIFIER: LazyLock<Classifier> = LazyLock::new(|| {
    Classifier::from_json(VOCABULARY_JSON).unwrap_or_else(|_| Classifier::empty())
});

/// The parsed, committed capability vocabulary.
pub fn vocabulary() -> &'static Vocabulary {
    &CLASSIFIER.vocabulary
}

/// Every capability id in the vocabulary, sorted.
pub fn capability_ids() -> Vec<String> {
    CLASSIFIER.ids.iter().cloned().collect()
}

/// Whether a capability id is recorded in the vocabulary.
pub fn has_capability(id: &str) -> bool {
    CLASSIFIER.ids.contains(id)
}

/// Classify arbitrary text against the vocabulary.
pub fn classify(text: &str) -> Classification {
    CLASSIFIER.classify(text)
}

/// Classify a catalogue record over name, summary and description.
pub fn classify_record(record: &CatalogueRecord) -> Classification {
    let mut text = String::new();
    text.push_str(&record.name);
    text.push(' ');
    text.push_str(&record.summary);
    if let Some(description) = &record.description {
        text.push(' ');
        text.push_str(description);
    }
    CLASSIFIER.classify(&text)
}

/// Set `record.categories` from the deterministic classifier and return the full
/// classification (categories + evidence).
pub fn apply_categories(record: &mut CatalogueRecord) -> Classification {
    let classification = classify_record(record);
    record.categories = classification.categories.clone();
    classification
}

/// Fit input for a capability query: 1.0 for a matched category, 0.0 otherwise.
pub fn fit_score(capability: &str, classification: &Classification) -> f64 {
    if classification.has(capability) {
        1.0
    } else {
        0.0
    }
}
