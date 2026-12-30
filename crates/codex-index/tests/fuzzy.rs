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

fn corpus_typo_fixture() -> PathDictionary {
    PathDictionary::from_paths([
        // The ten T124 transposition/separator misses and their exact corpus cells.
        "config.\"corpus/cargo/config.toml\".profile.release.codegen-units",
        "config.\"corpus/cargo/config.toml\".net.git-fetch-with-cli",
        "config.\"corpus/starship.toml\".directory.truncate_to_repo",
        "config.\"corpus/lazygit/config.toml\".git.disableForcePushing",
        "config.\"corpus/docker/daemon.json\".default-address-pools",
        "config.\"corpus/docker/daemon.json\".live-restore",
        "config.\"corpus/npm/npmrc.toml\".behavior.engine-strict",
        "config.\"corpus/wezterm/wezterm.toml\".hide_tab_bar_if_only_one_tab",
        "config.\"corpus/bat/config.toml\".theme-dark",
        "config.\"corpus/editorconfig/config.toml\".languages.python.quote-style",
        // Non-target corpus cells: wrong-domain and common-word distractions.
        "config.\"corpus/git/config.toml\".core.editor",
        "config.\"corpus/git/config.toml\".alias.br",
        "config.\"corpus/npm/npmrc.toml\".behavior.save-exact",
        "config.\"corpus/bat/config.toml\".theme-light",
        "config.\"corpus/bat/config.toml\".file.show-line-numbers",
        "config.\"corpus/cargo/config.toml\".alias.cl",
        "config.\"corpus/starship.toml\".palette",
        "config.\"corpus/kube/contexts.toml\".clusters.dev.server",
        "config.\"corpus/aws/config.toml\".profile.prod.region",
        "config.\"corpus/zed/settings.json\".buffer_font_size",
    ])
}

#[test]
fn corpus_typos_and_separator_mismatch_find_their_cells() {
    let dict = corpus_typo_fixture();
    let cases = [
        (
            "codegn_units",
            "config.\"corpus/cargo/config.toml\".profile.release.codegen-units",
        ),
        (
            "git-fecth-with-cli",
            "config.\"corpus/cargo/config.toml\".net.git-fetch-with-cli",
        ),
        (
            "truncate_to_ropo",
            "config.\"corpus/starship.toml\".directory.truncate_to_repo",
        ),
        (
            "disableForcePusching",
            "config.\"corpus/lazygit/config.toml\".git.disableForcePushing",
        ),
        (
            "defualt-address-pools",
            "config.\"corpus/docker/daemon.json\".default-address-pools",
        ),
        (
            "live-restroe",
            "config.\"corpus/docker/daemon.json\".live-restore",
        ),
        (
            "engnie-strict",
            "config.\"corpus/npm/npmrc.toml\".behavior.engine-strict",
        ),
        (
            "hide_tab_bar_if_only_one_tba",
            "config.\"corpus/wezterm/wezterm.toml\".hide_tab_bar_if_only_one_tab",
        ),
        ("theme-drak", "config.\"corpus/bat/config.toml\".theme-dark"),
        (
            "quote-stlye",
            "config.\"corpus/editorconfig/config.toml\".languages.python.quote-style",
        ),
    ];
    for (query, target) in cases {
        let hits = fuzzy_match(&dict, query, 10);
        assert_eq!(
            hits.first().map(|hit| hit.path.as_str()),
            Some(target),
            "query {query:?} did not rank {target:?} first: {hits:?}"
        );
        // Edit-band hits rank below real nucleo subsequence hits.
        assert!(
            hits[0].score <= 3,
            "edit hit should be in the low band: {hits:?}"
        );
    }
}

#[test]
fn edit_pass_keeps_non_matches_as_misses() {
    let dict = corpus_typo_fixture();
    for query in ["zzzzzzzzzz", "qwxjkv", "totally-unrelated"] {
        let hits = fuzzy_match(&dict, query, 10);
        assert!(
            hits.is_empty(),
            "random query {query:?} should not match: {hits:?}"
        );
    }
    // A typo in one domain must not pull in a same-length wrong-domain path.
    let hits = fuzzy_match(&dict, "theme-drak", 10);
    assert!(hits.iter().all(|hit| {
        !hit.path.contains("core.editor")
            && !hit.path.contains("alias.br")
            && !hit.path.contains("theme-light")
    }));
    let hits = fuzzy_match(&dict, "codegn_units", 10);
    assert!(
        hits.iter()
            .all(|hit| !hit.path.contains("behavior.save-exact") && !hit.path.contains("alias.cl"))
    );
}

#[test]
fn common_words_do_not_drown_the_exact_segment_hit() {
    let dict = corpus_typo_fixture();
    let exact = fuzzy_match(&dict, "theme-dark", 10);
    assert_eq!(
        exact.first().map(|hit| hit.path.as_str()),
        Some("config.\"corpus/bat/config.toml\".theme-dark"),
        "exact segment hit drowned: {exact:?}"
    );
    let mut mrr = 0.0;
    for query in ["theme-dark", "quote-style", "engine-strict"] {
        let hits = fuzzy_match(&dict, query, 10);
        if let Some(rank) = hits.iter().position(|hit| {
            hit.path.ends_with(match query {
                "theme-dark" => "theme-dark",
                "quote-style" => "quote-style",
                _ => "engine-strict",
            })
        }) {
            mrr += 1.0 / (rank as f64 + 1.0);
        }
    }
    assert!(mrr / 3.0 >= 0.65, "common-word MRR too low: {}", mrr / 3.0);
    assert!(
        exact[0].score > 3,
        "exact segment should outrank the edit band"
    );
}

#[test]
fn prefilter_stats_cover_the_dictionary_and_cache() {
    let dict = corpus_typo_fixture();
    let first = dict.prepare_fuzzy();
    let second = dict.prepare_fuzzy();
    assert_eq!(first.paths, dict.len());
    assert_eq!(first.candidate_cap, 20_000);
    assert_eq!(first.min_query_chars, 3);
    assert!(first.prefilter_bytes > 0);
    assert!(first.total_bytes >= first.dictionary_bytes + first.prefilter_bytes);
    assert_eq!(first.paths, second.paths);
    assert_eq!(first.postings, second.postings);
    assert_eq!(first.segments, second.segments);
    assert_eq!(first.build_ms, second.build_ms);
}
