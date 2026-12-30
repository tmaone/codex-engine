//! ORD-145/T150: Nix meta sweep, options and counter-offer.

use std::collections::BTreeMap;
use std::path::PathBuf;

use codex_pkg::nix;
use codex_pkg::nix::{
    META_SCHEMA_VERSION, NixMetaCache, NixMetaRecord, NixSweepReport, OptionParser, SWEEP_PLATFORM,
    SweepRunner,
};
use codex_pkg::record::{CatalogueRecord, Manager};
use codex_pkg::store::Store;

fn record(name: &str, version: &str, summary: &str) -> CatalogueRecord {
    CatalogueRecord::new(name, version, summary)
}

#[test]
fn sweep_report_is_well_formed_and_serializes() {
    let report = NixSweepReport {
        ok: true,
        count: 123,
        elapsed_ms: 456,
        schema_version: META_SCHEMA_VERSION,
        platform: SWEEP_PLATFORM.to_string(),
        nixpkgs_rev: "27.05.20261230.c844c73".to_string(),
        error: None,
    };
    let json = serde_json::to_value(&report).expect("serialize");
    assert_eq!(json["ok"], true);
    assert_eq!(json["count"], 123);
    assert_eq!(json["platform"], "aarch64-darwin");
    assert!(json["error"].is_null());
}

#[test]
fn meta_cache_save_and_load_roundtrip() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut records = BTreeMap::new();
    records.insert(
        "hello".to_string(),
        NixMetaRecord {
            attr: "hello".to_string(),
            pname: "hello".to_string(),
            version: "2.12.3".to_string(),
            description: "Program that greets".to_string(),
            license: vec!["GPL-3.0-or-later".to_string()],
            main_program: Some("hello".to_string()),
            platforms: vec!["aarch64-darwin".to_string()],
            position: Some("pkgs/by-name/he/hello/package.nix:55".to_string()),
            outputs: vec!["out".to_string()],
            build_inputs: vec![],
            configure_flags: vec![],
            env: BTreeMap::new(),
            references: vec![],
            closure_size: None,
        },
    );
    let cache = NixMetaCache::new(
        "27.05.20261230.c844c73".to_string(),
        SWEEP_PLATFORM.to_string(),
        records,
    );
    cache.save(dir.path()).expect("save");
    let loaded = NixMetaCache::load(dir.path()).expect("load");
    assert_eq!(loaded.nixpkgs_rev, "27.05.20261230.c844c73");
    assert_eq!(loaded.records.len(), 1);
    assert_eq!(loaded.records["hello"].version, "2.12.3");
}

#[test]
fn sweep_runner_returns_absent_when_nix_not_found() {
    let dir = tempfile::tempdir().expect("tempdir");
    let runner = SweepRunner::new(dir.path());
    // The test environment may or may not have nix; we just check the report shape.
    let report = runner.run().expect("run returns report");
    assert_eq!(report.schema_version, META_SCHEMA_VERSION);
    assert_eq!(report.platform, SWEEP_PLATFORM);
    // Either ok with count > 0, or not ok with an error message.
    if report.ok {
        assert!(report.count > 0);
        assert!(report.error.is_none());
    } else {
        assert!(report.error.is_some());
        assert_eq!(report.count, 0);
    }
}

#[test]
fn option_parser_returns_missing_records_when_files_absent() {
    // Use a non-existent nixpkgs root to force missing files.
    let parser = OptionParser::new(Some(PathBuf::from("/nonexistent/nixpkgs")));
    let records = parser.parse().expect("parse returns records");
    // All three expected files are missing.
    let missing: Vec<_> = records
        .iter()
        .filter(|r| r.option_type == "missing")
        .collect();
    assert_eq!(missing.len(), 3, "expected three missing records");
    for record in &missing {
        assert!(record.description.as_ref().unwrap().contains("not found"));
    }
}

#[test]
fn counter_offer_check_returns_none_when_not_in_nix() {
    let dir = tempfile::tempdir().expect("tempdir");
    let store = Store::at(dir.path());
    let offer = nix::CounterOffer::check(&store, Manager::Brew, "nonexistent").expect("check");
    assert!(offer.is_none());
}

#[test]
fn counter_offer_returns_nix_attr_when_package_in_both() {
    let dir = tempfile::tempdir().expect("tempdir");
    let store = Store::at(dir.path());
    // Write a brew record and a nix record with the same name.
    let brew_rec = record("hello", "1.0", "Greeting");
    let nix_rec = record("hello", "2.12.3", "Program that greets");
    store
        .write_manager(&codex_pkg::ManagerStore::new(
            Manager::Brew,
            None,
            "seed",
            vec![brew_rec],
        ))
        .expect("write brew");
    store
        .write_manager(&codex_pkg::ManagerStore::new(
            Manager::Nix,
            None,
            "seed",
            vec![nix_rec],
        ))
        .expect("write nix");
    let offer = nix::CounterOffer::check(&store, Manager::Brew, "hello").expect("check");
    assert!(offer.is_some());
    let offer = offer.unwrap();
    assert_eq!(offer.query, "hello");
    assert_eq!(offer.from_manager, "brew");
    assert_eq!(offer.nix_attr, "hello");
    assert!(offer.evidence.contains("hello"));
    assert!(offer.nix_record.is_some());
}

#[test]
fn sweep_report_error_field_serializes() {
    let report = NixSweepReport {
        ok: false,
        count: 0,
        elapsed_ms: 100,
        schema_version: META_SCHEMA_VERSION,
        platform: SWEEP_PLATFORM.to_string(),
        nixpkgs_rev: String::new(),
        error: Some("nix binary not available".to_string()),
    };
    let json = serde_json::to_value(&report).expect("serialize");
    assert_eq!(json["ok"], false);
    assert_eq!(json["error"], "nix binary not available");
}
