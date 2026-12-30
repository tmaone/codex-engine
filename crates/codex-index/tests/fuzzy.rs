//! Nucleo fuzzy matching: exact literal short-circuit, prefix filtering for path-like queries,
//! mid-segment, typo, case, unicode, empty query, limit and stable tie ordering.

use codex_index::{FuzzyHit, PathDictionary, fuzzy_match};

fn fixture() -> PathDictionary {
    PathDictionary::from_paths([
        "config.café",
        "config.cafe",
        "shell.fish.config.confd",
        "shell.fish.config.paths",
        "shell.fish.update.completions",
        "systemd.services.worker_processes",
        "worker_processes",
    ])
}

fn paths(hits: &[FuzzyHit]) -> Vec<&str> {
    hits.iter().map(|hit| hit.path.as_str()).collect()
}

#[test]
fn exact_dictionary_entry_is_a_single_literal_hit() {
    let dict = fixture();
    let hits = fuzzy_match(&dict, "shell.fish.config.paths", 5);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].path, "shell.fish.config.paths");
    assert_eq!(hits[0].score, u32::MAX);
    // limit 0 still returns nothing.
    assert!(fuzzy_match(&dict, "shell.fish.config.paths", 0).is_empty());
}

#[test]
fn path_like_query_filters_to_the_prefix_first() {
    let dict = fixture();
    let hits = fuzzy_match(&dict, "shell.fish.config", 10);
    let mut found = paths(&hits);
    found.sort_unstable();
    assert_eq!(
        found,
        ["shell.fish.config.confd", "shell.fish.config.paths"]
    );
    for hit in &hits {
        assert!(hit.path.starts_with("shell.fish.config"));
    }
    assert!(
        hits.iter()
            .all(|hit| !hit.path.contains("update") && !hit.path.contains("worker")),
        "prefix filter leaked non-prefix entries: {hits:?}"
    );
    let limited = fuzzy_match(&dict, "shell.fish", 2);
    assert_eq!(limited.len(), 2);
    assert!(limited.iter().all(|hit| hit.path.starts_with("shell.fish")));

    // Dot-prefix with no dictionary entry is a PathPrefix-shaped query and filters to nothing.
    assert!(fuzzy_match(&dict, "shell.fish.nope", 5).is_empty());
}

#[test]
fn path_like_prefix_is_case_insensitive_when_direct_range_is_empty() {
    let dict = fixture();
    let hits = fuzzy_match(&dict, "SHELL.FISH.CONFIG", 10);
    assert_eq!(hits.len(), 2);
    assert!(
        hits.iter()
            .all(|hit| hit.path.starts_with("shell.fish.config"))
    );
}

#[test]
fn mid_segment_and_name_queries_score_the_whole_dictionary() {
    let dict = fixture();
    let config_hits = fuzzy_match(&dict, "config", 10);
    assert!(
        config_hits
            .iter()
            .any(|hit| hit.path == "shell.fish.config.paths"),
        "mid-segment query missed shell.fish.config.paths: {config_hits:?}"
    );
    assert!(
        config_hits
            .iter()
            .any(|hit| hit.path == "shell.fish.config.confd")
    );

    let process_hits = fuzzy_match(&dict, "processes", 10);
    assert!(
        process_hits
            .iter()
            .any(|hit| hit.path == "worker_processes"),
        "mid-segment query missed worker_processes: {process_hits:?}"
    );
}

#[test]
fn typo_query_finds_worker_processes() {
    let dict = fixture();
    let hits = fuzzy_match(&dict, "wrker", 10);
    assert!(
        hits.iter().any(|hit| hit.path == "worker_processes"),
        "typo query missed worker_processes: {hits:?}"
    );
}

#[test]
fn matching_is_case_insensitive() {
    let dict = fixture();
    for query in ["WORKER", "Worker", "wOrKeR"] {
        let hits = fuzzy_match(&dict, query, 10);
        assert!(
            hits.iter().any(|hit| hit.path == "worker_processes"),
            "case query {query} missed worker_processes: {hits:?}"
        );
    }
}

#[test]
fn unicode_is_matched_with_normalization() {
    let dict = fixture();
    let exact = fuzzy_match(&dict, "config.café", 5);
    assert_eq!(exact.len(), 1);
    assert_eq!(exact[0].path, "config.café");

    let normalized = fuzzy_match(&dict, "cafe", 10);
    assert!(
        normalized.iter().any(|hit| hit.path == "config.café"),
        "normalized query missed café: {normalized:?}"
    );
    let upper = fuzzy_match(&dict, "CAFÉ", 10);
    assert!(
        upper.iter().any(|hit| hit.path == "config.café"),
        "uppercase unicode query missed café: {upper:?}"
    );
}

#[test]
fn empty_and_whitespace_queries_return_nothing() {
    let dict = fixture();
    assert!(fuzzy_match(&dict, "", 10).is_empty());
    assert!(fuzzy_match(&dict, "   ", 10).is_empty());
    assert!(fuzzy_match(&dict, "\t\n", 10).is_empty());
    assert!(fuzzy_match(&PathDictionary::default(), "anything", 10).is_empty());
}

#[test]
fn limit_truncates_and_scores_are_sorted_descending() {
    let dict = fixture();
    let all = fuzzy_match(&dict, "s", 100);
    assert!(all.len() > 2);
    for pair in all.windows(2) {
        assert!(pair[0].score >= pair[1].score, "not score-sorted: {all:?}");
    }
    let limited = fuzzy_match(&dict, "s", 2);
    assert_eq!(limited.len(), 2);
    assert_eq!(limited, all[..2]);
}

#[test]
fn ties_are_stable_and_break_by_length_then_lexicographic() {
    let dict = PathDictionary::from_paths(["ab.cf", "ab.ce", "ab.cd"]);
    let hits = fuzzy_match(&dict, "ab", 10);
    assert_eq!(hits.len(), 3);
    assert_eq!(hits[0].score, hits[1].score);
    assert_eq!(hits[1].score, hits[2].score);
    assert_eq!(paths(&hits), ["ab.cd", "ab.ce", "ab.cf"]);

    let longer = PathDictionary::from_paths(["ab.ce.x", "ab.ce"]);
    let longer_hits = fuzzy_match(&longer, "ab", 10);
    assert_eq!(longer_hits[0].score, longer_hits[1].score);
    assert_eq!(paths(&longer_hits), ["ab.ce", "ab.ce.x"]);

    let baseline = fuzzy_match(&dict, "ab", 10);
    assert_eq!(baseline, hits);
    for _ in 0..5 {
        assert_eq!(fuzzy_match(&dict, "ab", 10), baseline);
    }
}
