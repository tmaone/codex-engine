//! ORD-144/T149: popularity, ranking weights/redistribution, pros/cons and candidates.

use codex_graph::Resolver;
use codex_pkg::capability::CapabilityResolver;
use codex_pkg::classify::{classify_record, fit_score};
use codex_pkg::popularity::{
    BREW_METRIC, BREW_SOURCE, BREW_WINDOW, brew_popularity, ecosystem_max,
    normalisation_formula_note, normalised_score,
};
use codex_pkg::rank::{
    DEFAULT_WEIGHTS, LicenceClass, assess_licence, rank_candidates, rank_record,
};
use codex_pkg::record::{CatalogueRecord, Manager, Popularity};
use codex_pkg::store::Store;
use codex_pkg::{capability, ingest};
use codex_proto::CellPath;

fn record(name: &str, version: &str, summary: &str, licence: &[&str]) -> CatalogueRecord {
    let mut record = CatalogueRecord::new(name, version, summary);
    record.licence = licence.iter().map(|value| (*value).to_string()).collect();
    record
}

fn classification(record: &CatalogueRecord) -> codex_pkg::Classification {
    classify_record(record)
}

fn popularity(value: f64) -> Popularity {
    Popularity {
        metric: BREW_METRIC.to_string(),
        value,
        window: BREW_WINDOW.to_string(),
        source: BREW_SOURCE.to_string(),
        date: "2026-12-30".to_string(),
    }
}

#[test]
fn brew_analytics_parses_90d_and_absent_is_none() {
    let json = r#"{
      "formulae": [
        {"name": "has", "versions": {"stable": "1.0"}, "desc": "Has analytics",
         "license": "MIT", "analytics": {"install": {"30d": 10, "90d": 1234, "365d": 9999}}},
        {"name": "keyed", "versions": {"stable": "1.0"}, "desc": "Keyed analytics",
         "license": "MIT", "analytics": {"install": {"90d": {"keyed": 42}}}},
        {"name": "absent", "versions": {"stable": "1.0"}, "desc": "No analytics",
         "license": "MIT"}
      ],
      "casks": [{"token": "cask-demo", "version": "1.0", "desc": "Cask"}]
    }"#;
    let records = ingest::brew::parse_with_date(json, "2026-12-30").expect("brew parse");
    let has = records.iter().find(|r| r.name == "has").expect("has");
    let pop = has.popularity.as_ref().expect("popularity present");
    assert_eq!(pop.metric, "install");
    assert_eq!(pop.value, 1234.0);
    assert_eq!(pop.window, "90d");
    assert_eq!(pop.source, "brew-analytics");
    assert_eq!(pop.date, "2026-12-30");
    let keyed = records.iter().find(|r| r.name == "keyed").expect("keyed");
    assert_eq!(keyed.popularity.as_ref().map(|p| p.value), Some(42.0));
    assert!(
        records
            .iter()
            .find(|r| r.name == "absent")
            .expect("absent")
            .popularity
            .is_none()
    );
    assert!(
        records
            .iter()
            .find(|r| r.name == "cask-demo")
            .expect("cask")
            .popularity
            .is_none()
    );
    let entry = serde_json::json!({"analytics": {"install": {"90d": 7}}});
    assert_eq!(
        brew_popularity(&entry, "x", "2026-12-30").map(|p| p.value),
        Some(7.0)
    );
}

#[test]
fn normalisation_is_within_ecosystem_log_ratio() {
    assert_eq!(normalised_score(100.0, 100.0), Some(1.0));
    assert_eq!(normalised_score(0.0, 100.0), Some(0.0));
    let half = normalised_score(9.0, 99.0).expect("half"); // ln(10)/ln(100) = 0.5
    assert!((half - 0.5).abs() < 1e-12, "{half}");
    assert_eq!(normalised_score(-1.0, 100.0), None);
    assert_eq!(normalised_score(1.0, f64::NAN), None);
    assert!(normalisation_formula_note().contains("ln(1 + value)"));

    let a = popularity(10.0);
    let b = popularity(100.0);
    let other_source = Popularity {
        metric: BREW_METRIC.to_string(),
        value: 9999.0,
        window: BREW_WINDOW.to_string(),
        source: "other".to_string(),
        date: "2026-12-30".to_string(),
    };
    let max = ecosystem_max(
        [&a, &b, &other_source],
        BREW_METRIC,
        BREW_WINDOW,
        BREW_SOURCE,
    );
    assert_eq!(max, Some(100.0), "never cross-source/cross-ecosystem");
}

#[test]
fn weights_redistribute_when_popularity_and_size_are_missing() {
    assert_eq!(
        DEFAULT_WEIGHTS,
        [
            ("fit", 0.45),
            ("popularity", 0.20),
            ("maintenance", 0.15),
            ("licence", 0.10),
            ("size", 0.10)
        ]
    );
    let rec = record("demo", "1.0", "Efficient duplicate file finder", &["MIT"]);
    let classification = classification(&rec);
    let fit = fit_score("dedupe.files", &classification);
    let ranked = rank_record(
        &rec,
        Manager::Brew,
        fit,
        None,
        false,
        &[Manager::Brew],
        &classification,
    );
    assert_eq!(ranked.missing, vec!["popularity", "size"]);
    assert_eq!(ranked.weights_used["fit"], 0.45 / 0.70);
    assert_eq!(ranked.weights_used["popularity"], 0.0);
    assert_eq!(ranked.weights_used["size"], 0.0);
    let weight_sum: f64 = ranked.weights_used.values().sum();
    assert!((weight_sum - 1.0).abs() < 1e-12);
    assert!((ranked.score - 1.0).abs() < 1e-12);
    assert_eq!(ranked.components.len(), 5);
    assert!(ranked.explanation.contains("missing=popularity,size"));
    assert!(ranked.explanation.contains("fit=1.0000"));
    assert!(ranked.pros.iter().any(|p| p == "permissive licence (MIT)"));
    assert!(ranked.pros.iter().any(|p| p == "not deprecated"));
    assert!(ranked.pros.iter().any(|p| p == "light deps (0)"));
    assert!(ranked.cons.iter().any(|c| c == "single-manager"));
    assert!(ranked.cons.iter().any(|c| c == "no popularity data (brew)"));
    assert!(ranked.cons.iter().any(|c| c == "no install size known"));
}

#[test]
fn popularity_score_and_top_five_pros_are_evidence_based() {
    let mut rec = record("demo", "1.0", "Duplicate file finder", &["MIT"]);
    rec.popularity = Some(popularity(50.0));
    let classification = classification(&rec);
    let ranked = rank_record(
        &rec,
        Manager::Brew,
        1.0,
        Some(100.0),
        true,
        &[Manager::Brew],
        &classification,
    );
    assert_eq!(ranked.missing, vec!["size"]);
    assert_eq!(ranked.weights_used["popularity"], 0.20 / 0.90);
    assert_eq!(ranked.weights_used["fit"], 0.45 / 0.90);
    let expected_pop = 50.0_f64.mul_add(1.0, 1.0).ln() / 100.0_f64.mul_add(1.0, 1.0).ln();
    let expected = 0.45 / 0.90 + (0.20 / 0.90) * expected_pop + 0.15 / 0.90 + 0.10 / 0.90;
    assert!(
        (ranked.score - expected).abs() < 1e-12,
        "{} vs {expected}",
        ranked.score
    );
    assert!(
        ranked
            .pros
            .iter()
            .any(|p| p == "popular (top 5 % of brew by 90-day installs)")
    );
    assert!(!ranked.cons.iter().any(|c| c.contains("no popularity data")));
}

#[test]
fn licence_table_is_recorded_and_unknown_is_half_without_invented_claims() {
    let mit = assess_licence(&["MIT".to_string()]);
    assert_eq!((mit.score, mit.class), (1.0, LicenceClass::Permissive));
    let gpl = assess_licence(&["GPL-3.0-or-later".to_string()]);
    assert_eq!((gpl.score, gpl.class), (0.5, LicenceClass::Copyleft));
    let apache = assess_licence(&["Apache-2.0".to_string()]);
    assert_eq!(
        (apache.score, apache.class),
        (1.0, LicenceClass::Permissive)
    );
    let bsd = assess_licence(&["BSD-3-Clause".to_string()]);
    assert_eq!((bsd.score, bsd.class), (1.0, LicenceClass::Permissive));
    let isc = assess_licence(&["ISC".to_string()]);
    assert_eq!((isc.score, isc.class), (1.0, LicenceClass::Permissive));
    let unknown = assess_licence(&["Proprietary".to_string()]);
    assert_eq!((unknown.score, unknown.class), (0.5, LicenceClass::Unknown));
    let empty = assess_licence(&[]);
    assert_eq!((empty.score, empty.class), (0.5, LicenceClass::Unknown));

    let gpl_record = record("rmlint", "1.0", "dupes", &["GPL-3.0-or-later"]);
    let ranked = rank_record(
        &gpl_record,
        Manager::Brew,
        1.0,
        None,
        false,
        &[Manager::Brew],
        &classification(&gpl_record),
    );
    assert!(
        ranked
            .cons
            .iter()
            .any(|c| c == "copyleft licence (GPL-3.0-or-later)")
    );
    assert!(!ranked.pros.iter().any(|p| p.contains("permissive")));

    let mut deprecated = record("old", "", "unrelated", &[]);
    deprecated.deprecated = true;
    let ranked = rank_record(
        &deprecated,
        Manager::Nix,
        1.0,
        None,
        false,
        &[Manager::Nix],
        &classification(&deprecated),
    );
    assert!(ranked.cons.iter().any(|c| c == "deprecated"));
    assert!(ranked.cons.iter().any(|c| c == "no popularity data (nix)"));
    assert!(ranked.cons.iter().any(|c| c == "single-manager"));
    assert!(!ranked.pros.iter().any(|p| p == "not deprecated"));
    assert!(!ranked.pros.iter().any(|p| p.starts_with("permissive")));
    assert!(
        ranked.components.iter().any(|c| c.input == "maintenance"
            && c.raw == Some(0.0)
            && c.note.contains("deprecated"))
    );
}

#[test]
fn manager_multiplicity_produces_in_brew_and_nix_pro() {
    let brew_record = record("shared", "1.0", "shared tool", &["MIT"]);
    let nix_record = record("shared", "1.0", "shared tool", &["MIT"]);
    let entries = [(Manager::Brew, &brew_record), (Manager::Nix, &nix_record)];
    let ranked = rank_candidates(&entries, None, None, None).expect("rank");
    assert_eq!(ranked.len(), 2);
    for candidate in &ranked {
        assert!(candidate.pros.iter().any(|p| p == "in brew and nix"));
        assert!(!candidate.cons.iter().any(|c| c == "single-manager"));
    }
}

#[test]
fn ranking_is_deterministic_with_name_then_manager_tie_break() {
    let alpha = record("alpha", "1.0", "duplicate files", &["MIT"]);
    let beta = record("Beta", "1.0", "duplicate files", &["MIT"]);
    let alpha_nix = record("alpha", "1.0", "duplicate files", &["MIT"]);
    let entries = [
        (Manager::Nix, &alpha_nix),
        (Manager::Brew, &beta),
        (Manager::Brew, &alpha),
    ];
    let first = rank_candidates(&entries, Some("dedupe.files"), None, None).expect("rank");
    let second = rank_candidates(&entries, Some("dedupe.files"), None, None).expect("rank");
    assert_eq!(first, second);
    let names: Vec<(&str, &str)> = first
        .iter()
        .map(|candidate| (candidate.name.as_str(), candidate.manager.as_str()))
        .collect();
    assert_eq!(
        names,
        vec![("alpha", "brew"), ("alpha", "nix"), ("Beta", "brew")]
    );
    let filtered = rank_candidates(&entries, Some("dedupe.files"), Some(Manager::Nix), None)
        .expect("rank filtered");
    assert_eq!(filtered.len(), 1);
    assert_eq!(filtered[0].manager, "nix");
    let limited = rank_candidates(&entries, Some("dedupe.files"), None, Some(1)).expect("limit");
    assert_eq!(limited.len(), 1);
}

#[test]
fn resolver_and_seed_candidates_answer_the_dupe_finder_query() {
    let dir = tempfile::tempdir().expect("tempdir");
    let store = Store::at(dir.path());
    let list = capability::candidates(&store, "dedupe.files", None, None).expect("candidates");
    let names: Vec<&str> = list
        .iter()
        .map(|candidate| candidate.name.as_str())
        .collect();
    for expected in ["fclones", "fdupes", "jdupes", "rmlint"] {
        assert!(names.contains(&expected), "missing {expected} in {names:?}");
    }
    assert!(list.windows(2).all(|pair| pair[0].score >= pair[1].score));
    for candidate in &list {
        assert_eq!(candidate.manager, "brew");
        assert_eq!(candidate.missing, vec!["popularity", "size"]);
        assert!((candidate.weights_used.values().sum::<f64>() - 1.0).abs() < 1e-12);
        assert!(!candidate.explanation.is_empty());
        assert!(!candidate.components.is_empty());
        assert!(!candidate.pros.is_empty());
        assert!(!candidate.cons.is_empty());
    }
    let resolver = CapabilityResolver::with_store(store.clone());
    let cell_path: CellPath = "capability.dedupe.files.candidates".parse().expect("path");
    let cell = resolver.resolve(&cell_path).expect("cell");
    let value = cell
        .facets
        .value(codex_proto::Facet::Value)
        .expect("value")
        .to_json();
    let array = value.as_array().expect("array");
    assert_eq!(array.len(), list.len());
    assert!(
        array
            .iter()
            .any(|item| item["name"] == "fclones" && item["cons"].is_array())
    );

    let unknown = capability::candidates(&store, "no.such.capability", None, None);
    assert!(unknown.is_err());
}
