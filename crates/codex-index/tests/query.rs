//! §25.3 query-shape table: literal path, path prefix, name-ish, natural language, flag lookup;
//! PackageIntent is present but never produced in M2.

use codex_index::{PathDictionary, QueryShape, classify, is_path_like};

fn dict() -> PathDictionary {
    PathDictionary::from_paths([
        "shell.fish.config.paths",
        "shell.fish.config.confd",
        "fs./etc/hosts",
    ])
}

#[test]
fn section_25_3_examples_classify_as_expected() {
    let dict = dict();
    assert_eq!(
        classify("shell.fish.config.paths", &dict),
        QueryShape::LiteralPath
    );
    assert_eq!(classify("shell.fish.config", &dict), QueryShape::PathPrefix);
    assert_eq!(classify("worker_processes", &dict), QueryShape::NameIsh);
    assert_eq!(
        classify("where does my PATH get set", &dict),
        QueryShape::NaturalLanguage
    );
    assert_eq!(classify("--cask", &dict), QueryShape::FlagLookup);
}

#[test]
fn literal_path_requires_the_exact_dictionary_entry() {
    let dict = dict();
    assert_eq!(classify("fs./etc/hosts", &dict), QueryShape::LiteralPath);
    assert_eq!(
        classify("shell.fish.config.confd", &dict),
        QueryShape::LiteralPath
    );
    // Same shape without the entry is a path prefix, not a literal hit.
    assert_eq!(
        classify("shell.fish.config.paths", &PathDictionary::default()),
        QueryShape::PathPrefix
    );
    assert_eq!(classify("fs./etc/passwd", &dict), QueryShape::PathPrefix);
}

#[test]
fn path_like_markers_are_dot_slash_and_bracket() {
    let dict = dict();
    assert!(is_path_like("shell.fish.config"));
    assert!(is_path_like("fs./etc/hosts"));
    assert!(is_path_like("shell.fish.colors["));
    assert!(is_path_like("shell.fish.colors[\"red\"]"));
    assert!(!is_path_like("worker_processes"));
    assert!(!is_path_like("where does my PATH get set"));

    assert_eq!(
        classify("shell.fish.colors[", &dict),
        QueryShape::PathPrefix
    );
    assert_eq!(
        classify("shell.fish.colors[\"red\"]", &dict),
        QueryShape::PathPrefix
    );
}

#[test]
fn flag_lookups_cover_double_dash_single_dash_and_quotes() {
    let dict = dict();
    for query in [
        "--cask",
        "--json",
        "\"--cask\"",
        "'--verbose'",
        "\"--cask\" --json",
        "-prune",
        "\"-prune\"",
        "  --cask  ",
    ] {
        assert_eq!(
            classify(query, &dict),
            QueryShape::FlagLookup,
            "query: {query:?}"
        );
    }
    // Not flags: lone dash, negative numbers, quoted prose, repeated-dash words.
    for query in ["-", "-1", "\"sort by numeric reverse\"", "sort-by-numeric"] {
        assert_ne!(
            classify(query, &dict),
            QueryShape::FlagLookup,
            "query: {query:?}"
        );
    }
}

#[test]
fn whitespace_and_empty_queries_are_natural_language() {
    let dict = dict();
    for query in ["", "   ", "worker processes", "where is my PATH"] {
        assert_eq!(
            classify(query, &dict),
            QueryShape::NaturalLanguage,
            "query: {query:?}"
        );
    }
}

#[test]
fn name_ish_queries_have_no_spaces_and_no_path_markers() {
    let dict = dict();
    for query in ["worker_processes", "PATH", "worker-processes", "nf"] {
        assert_eq!(
            classify(query, &dict),
            QueryShape::NameIsh,
            "query: {query:?}"
        );
    }
}

#[test]
fn package_intent_variant_exists_but_m2_never_returns_it() {
    let dict = dict();
    for query in [
        "terminal file manager",
        "package for git",
        "worker_processes",
        "shell.fish.config",
        "--cask",
        "shell.fish.config.paths",
    ] {
        assert_ne!(
            classify(query, &dict),
            QueryShape::PackageIntent,
            "M2 must not classify package intent yet: {query:?}"
        );
    }
    // The variant is still available for M5 callers/tests.
    assert_ne!(QueryShape::PackageIntent, QueryShape::NameIsh);
}
