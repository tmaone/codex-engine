//! ORD-144/T149: deterministic capability vocabulary and classifier evidence.

use codex_pkg::classify::{
    VOCABULARY_JSON, apply_categories, classify, classify_record, fit_score, has_capability,
    vocabulary,
};
use codex_pkg::record::CatalogueRecord;

fn record(name: &str, summary: &str, description: Option<&str>) -> CatalogueRecord {
    let mut record = CatalogueRecord::new(name, "1.0", summary);
    record.description = description.map(str::to_string);
    record
}

#[test]
fn vocabulary_file_is_recorded_and_in_the_expected_size_range() {
    let vocab = vocabulary();
    assert!(
        (30..=60).contains(&vocab.capabilities.len()),
        "vocabulary size {}",
        vocab.capabilities.len()
    );
    for required in [
        "dedupe.files",
        "format.json",
        "serve.http",
        "lint.markdown",
        "convert.image",
        "compress.archive",
        "compress.archive.zip",
    ] {
        assert!(has_capability(required), "missing capability {required}");
    }
    assert!(VOCABULARY_JSON.contains("\"dedupe.files\""));
    let zip = vocab
        .capabilities
        .iter()
        .find(|capability| capability.id == "compress.archive.zip")
        .expect("zip capability");
    assert_eq!(zip.parent.as_deref(), Some("compress.archive"));
}

#[test]
fn dedupe_files_matches_the_four_dupe_tools_from_their_descriptions() {
    let fixtures = [
        (
            "fclones",
            "Efficient Duplicate File Finder",
            Some("parallel duplicate file finder"),
            "duplicate",
        ),
        (
            "fdupes",
            "Identify or delete duplicate files",
            None,
            "duplicate",
        ),
        (
            "jdupes",
            "Duplicate file finder and an enhanced fork of 'fdupes'",
            None,
            "duplicate",
        ),
        (
            "rmlint",
            "Extremely fast tool to remove dupes and other lint from your filesystem",
            None,
            "dupes",
        ),
    ];
    for (name, summary, description, expected_term) in fixtures {
        let record = record(name, summary, description);
        let classification = classify_record(&record);
        assert!(
            classification
                .categories
                .iter()
                .any(|c| c == "dedupe.files"),
            "{name}: {:?}",
            classification.categories
        );
        let terms = classification
            .evidence
            .get("dedupe.files")
            .expect("dedupe evidence");
        assert!(
            terms.iter().any(|term| term == expected_term),
            "{name}: {:?}",
            terms
        );
        assert_eq!(fit_score("dedupe.files", &classification), 1.0);
    }
}

#[test]
fn specialisation_records_child_and_parent_categories_with_evidence() {
    let record = record(
        "zipper",
        "ZIP archive utility",
        Some("create and unzip archives"),
    );
    let classification = classify_record(&record);
    assert!(classification.has("compress.archive.zip"));
    assert!(classification.has("compress.archive"));
    assert!(
        !classification
            .evidence
            .get("compress.archive.zip")
            .expect("child evidence")
            .is_empty()
    );
    assert!(
        !classification
            .evidence
            .get("compress.archive")
            .expect("parent evidence")
            .is_empty()
    );
}

#[test]
fn no_match_is_empty_and_ambiguous_records_all_matches() {
    let nothing = classify("quadratic equations in algebra");
    assert!(nothing.categories.is_empty());
    assert!(nothing.evidence.is_empty());

    let record = record("json-dupe", "JSON duplicate file finder", None);
    let classification = classify_record(&record);
    assert!(classification.has("dedupe.files"));
    assert!(classification.has("format.json"));
    assert!(classification.has("search.files"));
    // All matches are kept; no single winner is chosen.
    assert!(classification.categories.len() >= 2);
    for category in &classification.categories {
        assert!(
            !classification
                .evidence
                .get(category)
                .map(Vec::is_empty)
                .unwrap_or(true),
            "missing evidence for {category}"
        );
    }
}

#[test]
fn matching_is_case_insensitive_word_boundary_aware_and_keeps_evidence_shape() {
    let upper = classify("DUPLICATE FILES");
    assert!(upper.has("dedupe.files"));
    let boundary = classify("deduplicator of duplicates");
    assert!(boundary.has("dedupe.files"));
    let non_boundary = classify("reduping a nonword");
    assert!(!non_boundary.has("dedupe.files"));
    let record = record("x", "archive tool", None);
    let mut record = record;
    let classification = apply_categories(&mut record);
    assert_eq!(record.categories, classification.categories);
    assert!(!classification.evidence.is_empty());
}
