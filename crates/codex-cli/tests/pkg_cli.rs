//! ORD-143/T148: `codex pkg` CLI over the seed and a warmed store with an empty PATH
//! (no network, no manager commands in queries).

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};

use codex_pkg::{CatalogueRecord, Manager, ManagerStore, Store};

struct Fixture {
    _dir: tempfile::TempDir,
    home: PathBuf,
    cache: PathBuf,
    empty_path: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let home = dir.path().join("home");
        let cache = dir.path().join("cache");
        let empty_path = dir.path().join("empty-path");
        fs::create_dir_all(&home).expect("home");
        fs::create_dir_all(&cache).expect("cache");
        fs::create_dir_all(&empty_path).expect("empty path");
        Self {
            _dir: dir,
            home,
            cache,
            empty_path,
        }
    }

    fn command(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_codex"))
            .args(args)
            .env("HOME", &self.home)
            .env("CODEX_CACHE_DIR", &self.cache)
            .env("XDG_CONFIG_HOME", self.home.join(".config"))
            .env("XDG_CACHE_HOME", self.home.join(".cache"))
            .env("PATH", &self.empty_path)
            .output()
            .expect("run codex")
    }

    fn ok_json(&self, args: &[&str]) -> serde_json::Value {
        let output = self.command(args);
        assert!(
            output.status.success(),
            "command {args:?} failed: stdout={} stderr={}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice(&output.stdout).expect("json output")
    }
}

#[test]
fn seed_catalog_queries_work_with_empty_path() {
    let fixture = Fixture::new();
    let brew = fixture.ok_json(&["pkg", "catalog", "brew", "a2ps", "--json"]);
    assert_eq!(brew["name"], "a2ps");
    assert!(!brew["version"].as_str().unwrap_or("").is_empty());
    assert_eq!(brew["homepage"], "https://www.gnu.org/software/a2ps/");
    assert!(brew["licence"].is_array());
    assert_eq!(brew["popularity"], serde_json::Value::Null);

    let count = fixture.ok_json(&["pkg", "count", "debian", "--json"]);
    assert_eq!(count["manager"], "debian");
    assert_eq!(count["count"], 100);
    assert_eq!(count["from_store"], false);
    assert_eq!(count["refreshed_at"], serde_json::Value::Null);

    let cell = fixture.ok_json(&["get", "pkg.brew.catalog@count", "--json"]);
    assert_eq!(cell["value"], 250);
    let refreshed = fixture.ok_json(&["get", "pkg.brew@refreshed", "--json"]);
    assert_eq!(refreshed["value"], serde_json::Value::Null);
    let record = fixture.ok_json(&["get", "pkg.brew.catalog.a2ps", "--json"]);
    assert_eq!(record["value"]["name"], "a2ps");
}

#[test]
fn warmed_store_answers_completely_without_network_or_manager_binaries() {
    let fixture = Fixture::new();
    let store = Store::at(&fixture.cache);
    let mut record = CatalogueRecord::new("offline-demo", "9.9.9", "Warmed offline record");
    record.homepage = Some("https://example.invalid/offline".to_string());
    record.licence = vec!["MIT".to_string()];
    record.deps = vec!["libc6".to_string()];
    store
        .write_manager(&ManagerStore::new(
            Manager::Brew,
            Some("2026-12-30T12:00:00Z".to_string()),
            "fixture",
            vec![record],
        ))
        .expect("write store");

    let brew = fixture.ok_json(&["pkg", "catalog", "brew", "Offline-Demo", "--json"]);
    assert_eq!(brew["name"], "offline-demo");
    assert_eq!(brew["version"], "9.9.9");
    assert_eq!(brew["summary"], "Warmed offline record");
    assert_eq!(brew["homepage"], "https://example.invalid/offline");
    assert_eq!(brew["licence"][0], "MIT");
    assert_eq!(brew["deps"][0], "libc6");

    let count = fixture.ok_json(&["pkg", "count", "brew", "--json"]);
    assert_eq!(count["count"], 1);
    assert_eq!(count["from_store"], true);
    assert_eq!(count["refreshed_at"], "2026-12-30T12:00:00Z");
    let refreshed = fixture.ok_json(&["get", "pkg.brew@refreshed", "--json"]);
    assert_eq!(refreshed["value"], "2026-12-30T12:00:00Z");
}

#[test]
fn refresh_json_reports_absent_nix_without_a_sweep_cache() {
    let fixture = Fixture::new();
    let report = fixture.ok_json(&["pkg", "refresh", "--manager", "nix", "--json"]);
    assert_eq!(report["schema_version"], 1);
    assert_eq!(report["managers"].as_array().expect("managers").len(), 1);
    let item = &report["managers"][0];
    assert_eq!(item["manager"], "nix");
    assert_eq!(item["status"], "absent");
    assert_eq!(item["count"], 0);
    assert!(
        item["reason"]
            .as_str()
            .unwrap_or("")
            .contains("nix binary not available")
    );
    assert!(!fixture.cache.join("pkg/nix.json").exists());
    assert!(!fixture.cache.join("jobs/pkg-refresh.lock").exists());
}

#[test]
fn refresh_rejects_an_unknown_manager() {
    let fixture = Fixture::new();
    let output = fixture.command(&["pkg", "refresh", "--manager", "bogus", "--json"]);
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("E_VALIDATION"), "{stderr}");
    assert!(stderr.contains("unknown package manager"), "{stderr}");
}

#[test]
fn candidates_and_capability_cell_answer_offline_on_the_seed() {
    let fixture = Fixture::new();
    let candidates = fixture.ok_json(&["pkg", "candidates", "dedupe.files", "--json"]);
    let list = candidates.as_array().expect("candidate array");
    let names: Vec<&str> = list
        .iter()
        .filter_map(|item| item["name"].as_str())
        .collect();
    for name in ["fclones", "fdupes", "jdupes", "rmlint"] {
        assert!(names.contains(&name), "missing {name} in {names:?}");
    }
    for item in list {
        assert!(item["score"].is_number());
        assert!(item["weights_used"].is_object());
        assert!(item["missing"].is_array());
        assert!(item["pros"].is_array());
        assert!(item["cons"].is_array());
        assert!(
            item["explanation"]
                .as_str()
                .is_some_and(|text| !text.is_empty())
        );
    }
    let limited = fixture.ok_json(&[
        "pkg",
        "candidates",
        "dedupe.files",
        "--manager",
        "brew",
        "--limit",
        "2",
        "--json",
    ]);
    assert_eq!(limited.as_array().expect("array").len(), 2);

    let cell = fixture.ok_json(&["get", "capability.dedupe.files@candidates", "--json"]);
    let value = cell["facets"]["value"].as_array().expect("cell array");
    assert!(
        value
            .iter()
            .any(|item| item["name"] == "fclones" && item["pros"].is_array())
    );

    let classified =
        fixture.ok_json(&["pkg", "classify", "delete", "duplicate", "files", "--json"]);
    assert!(
        classified["categories"]
            .as_array()
            .expect("categories")
            .iter()
            .any(|category| category == "dedupe.files")
    );
    assert!(classified["evidence"]["dedupe.files"].is_array());

    let record = fixture.ok_json(&["pkg", "classify", "--record", "brew:fclones", "--json"]);
    assert!(
        record["categories"]
            .as_array()
            .expect("categories")
            .iter()
            .any(|category| category == "dedupe.files")
    );
}
