//! ORD-143/T148: record model, the five ingests, seed, store and resolver.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::Command;

use codex_graph::Resolver;
use codex_pkg::ingest;
use codex_pkg::record::CatalogueRecord;
use codex_pkg::{Manager, ManagerStore, PkgResolver, Seed, Store, normalised, sha256_hex};
use codex_proto::CellPath;

fn record(name: &str, version: &str) -> CatalogueRecord {
    CatalogueRecord::new(name, version, format!("summary for {name}"))
}

fn mode_of(path: &std::path::Path) -> u32 {
    fs::metadata(path).expect("metadata").permissions().mode() & 0o777
}

#[test]
fn brew_parses_formula_and_cask_fields() {
    let json = r#"{
      "formulae": [{
        "name": "demo", "versions": {"stable": "1.2.3"}, "desc": "Demo tool",
        "homepage": "https://example.invalid/demo", "license": "MIT",
        "dependencies": ["bar", "baz"], "aliases": ["d"], "keg_only": true,
        "deprecated": true
      }],
      "casks": [{
        "token": "demo-cask", "version": "2.0", "desc": "Cask demo",
        "homepage": "https://example.invalid/cask", "depends_on": {"formula": ["demo"]}
      }]
    }"#;
    let records = ingest::brew::parse(json).expect("brew parse");
    assert_eq!(records.len(), 2);
    let formula = &records[0];
    assert_eq!(formula.name, "demo");
    assert_eq!(formula.version, "1.2.3");
    assert_eq!(formula.summary, "Demo tool");
    assert_eq!(
        formula.homepage.as_deref(),
        Some("https://example.invalid/demo")
    );
    assert_eq!(formula.licence, vec!["MIT"]);
    assert_eq!(formula.deps, vec!["bar", "baz"]);
    assert!(formula.deprecated);
    assert!(formula.tags.contains(&"d".to_string()));
    assert!(formula.tags.contains(&"keg_only".to_string()));
    assert_eq!(formula.popularity, None);

    let cask = &records[1];
    assert_eq!(cask.name, "demo-cask");
    assert_eq!(cask.version, "2.0");
    assert_eq!(cask.summary, "Cask demo");
    assert!(cask.licence.is_empty(), "cask has no license key -> []");
    assert_eq!(cask.deps, vec!["demo"]);
    assert_eq!(cask.popularity, None);
}

#[test]
fn nix_parses_meta_map_without_popularity() {
    let json = r#"{
      "hello": {
        "description": "Program that greets", "version": "2.12.3",
        "license": {"spdxId": "GPL-3.0-or-later", "fullName": "GPL"},
        "mainProgram": "hello", "platforms": ["x86_64-linux", "aarch64-darwin"],
        "position": "pkgs/hello.nix:1", "homepage": "https://example.invalid/hello"
      },
      "nolicense": {"description": "No license", "license": []}
    }"#;
    let records = ingest::nix::parse(json).expect("nix parse");
    assert_eq!(records.len(), 2);
    let hello = records.iter().find(|r| r.name == "hello").expect("hello");
    assert_eq!(hello.version, "2.12.3");
    assert_eq!(hello.summary, "Program that greets");
    assert_eq!(hello.main_program.as_deref(), Some("hello"));
    assert_eq!(hello.licence, vec!["GPL-3.0-or-later"]);
    assert_eq!(hello.tags, vec!["x86_64-linux", "aarch64-darwin"]);
    assert_eq!(hello.popularity, None);
    assert_eq!(
        hello.homepage.as_deref(),
        Some("https://example.invalid/hello")
    );
    let nolicense = records
        .iter()
        .find(|r| r.name == "nolicense")
        .expect("nolicense");
    assert!(nolicense.licence.is_empty());
    assert_eq!(nolicense.main_program, None);
}

#[test]
fn debian_parses_description_deps_alternatives_and_keeps_licence_empty() {
    let text = "Package: demo\nVersion: 1.0-1\nDepends: libc6 (>= 2.39), alt-a | alt-b, foo:any\nDescription: Short demo\n Long line one.\n Second line.\nHomepage: https://example.invalid/deb\nSection: utils\n\nPackage: plain\nVersion: 2\nDescription: Just a summary\n";
    let records = ingest::debian::parse(text).expect("debian parse");
    assert_eq!(records.len(), 2);
    let demo = records.iter().find(|r| r.name == "demo").expect("demo");
    assert_eq!(demo.version, "1.0-1");
    assert_eq!(demo.summary, "Short demo");
    assert_eq!(
        demo.description.as_deref(),
        Some("Long line one.\nSecond line.")
    );
    assert_eq!(
        demo.homepage.as_deref(),
        Some("https://example.invalid/deb")
    );
    assert_eq!(demo.deps, vec!["libc6", "alt-a", "foo"]);
    assert!(demo.licence.is_empty(), "Debian index has no licence field");
    assert_eq!(demo.tags, vec!["utils"]);
    assert_eq!(demo.popularity, None);
    let plain = records.iter().find(|r| r.name == "plain").expect("plain");
    assert_eq!(plain.description, None);
    assert_eq!(plain.licence, Vec::<String>::new());
}

#[test]
fn arch_parses_desc_records_and_strips_dep_constraints() {
    let text = "%FILENAME%\ndemo-1.0-1-x86_64.pkg.tar.zst\n\n%NAME%\ndemo\n\n%VERSION%\n1.0-1\n\n%DESC%\nDemo arch package\n\n%URL%\nhttps://example.invalid/arch\n\n%LICENSE%\nMIT\n\n%DEPENDS%\nglibc>=2.38\nlibfoo\n\n%GROUPS%\nbase\n\n%FILENAME%\nsecond-2.0-1-x86_64.pkg.tar.zst\n\n%NAME%\nsecond\n\n%VERSION%\n2.0-1\n\n%DESC%\nSecond package\n";
    let records = ingest::arch::parse(text).expect("arch parse");
    assert_eq!(records.len(), 2);
    let demo = records.iter().find(|r| r.name == "demo").expect("demo");
    assert_eq!(demo.version, "1.0-1");
    assert_eq!(demo.summary, "Demo arch package");
    assert_eq!(
        demo.homepage.as_deref(),
        Some("https://example.invalid/arch")
    );
    assert_eq!(demo.licence, vec!["MIT"]);
    assert_eq!(demo.deps, vec!["glibc", "libfoo"]);
    assert_eq!(demo.tags, vec!["base"]);
    assert_eq!(demo.popularity, None);
    assert_eq!(
        records
            .iter()
            .find(|r| r.name == "second")
            .expect("second")
            .version,
        "2.0-1"
    );
}

#[test]
fn alpine_parses_apkindex_fields() {
    let text = "C:checksum\nP:demo\nV:1.2-r0\nT:Demo alpine\nU:https://example.invalid/apk\nL:MIT\nD:busybox>=1.36 musl\np:demo-sub\n\nC:next\nP:second\nV:2.0-r0\nT:Second\n";
    let records = ingest::alpine::parse(text).expect("alpine parse");
    assert_eq!(records.len(), 2);
    let demo = records.iter().find(|r| r.name == "demo").expect("demo");
    assert_eq!(demo.version, "1.2-r0");
    assert_eq!(demo.summary, "Demo alpine");
    assert_eq!(
        demo.homepage.as_deref(),
        Some("https://example.invalid/apk")
    );
    assert_eq!(demo.licence, vec!["MIT"]);
    assert_eq!(demo.deps, vec!["busybox", "musl"]);
    assert_eq!(demo.popularity, None);
    assert!(
        records
            .iter()
            .find(|r| r.name == "second")
            .expect("second")
            .licence
            .is_empty()
    );
}

#[test]
fn embedded_seed_parses_all_five_samples_and_lookups_are_case_folded() {
    let seed = Seed::parse_embedded().expect("embedded seed parses");
    assert_eq!(seed.records(Manager::Brew).len(), 250);
    assert_eq!(seed.records(Manager::Nix).len(), 100);
    assert_eq!(seed.records(Manager::Debian).len(), 100);
    assert_eq!(seed.records(Manager::Arch).len(), 100);
    assert_eq!(seed.records(Manager::Alpine).len(), 100);
    assert_eq!(seed.count(), 650);
    let store = Store::at(std::env::temp_dir().join("codex-pkg-seed-test"));
    let brew = store.catalogue(Manager::Brew).expect("brew seed");
    assert!(!brew.from_store);
    assert!(brew.refreshed_at.is_none());
    let a2ps = brew.find("A2PS").expect("case-folded lookup");
    assert_eq!(a2ps.name, "a2ps");
    assert!(!a2ps.version.is_empty());
    let debian = store.catalogue(Manager::Debian).expect("debian seed");
    assert!(
        debian
            .records
            .iter()
            .all(|record| record.licence.is_empty())
    );
    assert!(
        debian
            .records
            .iter()
            .all(|record| record.popularity.is_none())
    );
}

#[test]
fn store_round_trip_is_atomic_sorted_and_verified() {
    let dir = tempfile::tempdir().expect("tempdir");
    let store = Store::at(dir.path());
    let doc = ManagerStore::new(
        Manager::Brew,
        Some("2026-12-30T12:00:00Z".to_string()),
        "fixture",
        vec![record("Zeta", "2"), record("alpha", "1")],
    );
    let written = store.write_manager(&doc).expect("write");
    assert_eq!(written.count, 2);
    assert_eq!(
        written.records[0].name, "alpha",
        "store sorts by normalised name"
    );
    let path = store.manager_path(Manager::Brew);
    assert_eq!(mode_of(&path), 0o600);
    assert_eq!(mode_of(&store.pkg_dir()), 0o700);
    let read = store
        .read_manager(Manager::Brew)
        .expect("read")
        .expect("present");
    assert_eq!(read, written);
    assert_eq!(
        read.sha256,
        sha256_hex(&serde_json::to_vec(&read.records).expect("encode"))
    );
    assert!(store.read_manager(Manager::Nix).expect("missing").is_none());

    let mut corrupted = fs::read_to_string(&path).expect("read text");
    corrupted = corrupted.replace("alpha", "alphx");
    fs::write(&path, corrupted).expect("corrupt");
    assert!(
        store.read_manager(Manager::Brew).is_err(),
        "sha/count drift is caught"
    );
}

#[test]
fn resolver_exposes_record_count_refreshed_and_children() {
    let dir = tempfile::tempdir().expect("tempdir");
    let store = Store::at(dir.path());
    let mut rec = record("Ripgrep", "14.1.0");
    rec.deps = vec!["pcre2".to_string()];
    rec.licence = vec!["MIT".to_string()];
    store
        .write_manager(&ManagerStore::new(
            Manager::Brew,
            Some("2026-12-30T12:00:00Z".to_string()),
            "fixture",
            vec![rec],
        ))
        .expect("write");
    let resolver = PkgResolver::with_store(store);
    let cell_path: CellPath = "pkg.brew.catalog.ripgrep".parse().expect("path");
    let cell = resolver.resolve(&cell_path).expect("record cell");
    let value = cell.facets.value(codex_proto::Facet::Value).expect("value");
    let json = value.to_json();
    assert_eq!(json["name"], "Ripgrep");
    assert_eq!(json["deps"][0], "pcre2");
    assert_eq!(json["licence"][0], "MIT");

    let count: CellPath = "pkg.brew.catalog.count".parse().expect("count path");
    let count_cell = resolver.resolve(&count).expect("count cell");
    assert_eq!(
        count_cell
            .facets
            .value(codex_proto::Facet::Value)
            .expect("value")
            .to_json(),
        serde_json::json!(1)
    );

    let refreshed: CellPath = "pkg.brew.refreshed".parse().expect("refreshed path");
    let refreshed_cell = resolver.resolve(&refreshed).expect("refreshed cell");
    assert_eq!(
        refreshed_cell
            .facets
            .value(codex_proto::Facet::Value)
            .expect("value")
            .to_json(),
        serde_json::json!("2026-12-30T12:00:00Z")
    );

    let children = resolver
        .children(&"pkg.brew.catalog".parse().unwrap())
        .expect("children");
    let paths: Vec<String> = children.iter().map(|cell| cell.path.to_string()).collect();
    assert!(paths.contains(&"pkg.brew.catalog.count".to_string()));
    assert!(paths.contains(&"pkg.brew.catalog.Ripgrep".to_string()));
    let _ = normalised("Ripgrep");
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|path| path.parent())
        .expect("repo root")
        .to_path_buf()
}

fn copy_dir(from: &std::path::Path, to: &std::path::Path) {
    fs::create_dir_all(to).expect("mkdir");
    for entry in fs::read_dir(from).expect("read dir") {
        let entry = entry.expect("entry");
        let source = entry.path();
        let target = to.join(entry.file_name());
        if source.is_dir() {
            copy_dir(&source, &target);
        } else {
            fs::copy(&source, &target).expect("copy");
        }
    }
}

#[test]
fn seed_check_matches_committed_and_detects_mutation() {
    let python = Command::new("python3").arg("--version").output();
    if python.is_err() {
        eprintln!("skipping build_pkg_seed check: python3 not available");
        return;
    }
    let root = repo_root();
    let script = root.join("harvest/seed/build_pkg_seed.py");
    let status = Command::new("python3")
        .arg(&script)
        .arg("--check")
        .current_dir(&root)
        .status()
        .expect("run build_pkg_seed --check");
    assert!(status.success(), "committed seed check failed");

    let temp = tempfile::tempdir().expect("tempdir");
    let copy_root = temp.path();
    let copied_script = copy_root.join("harvest/seed/build_pkg_seed.py");
    fs::create_dir_all(copied_script.parent().expect("parent")).expect("harvest dir");
    fs::copy(&script, &copied_script).expect("copy script");
    copy_dir(&root.join("seed/pkg"), &copy_root.join("seed/pkg"));
    let ok = Command::new("python3")
        .arg(&copied_script)
        .arg("--check")
        .current_dir(copy_root)
        .status()
        .expect("run copied check");
    assert!(ok.success(), "copied seed check should pass");

    let source = copy_root.join("seed/pkg/sources/debian/Packages");
    let mut mutated = fs::read(&source).expect("read Packages");
    mutated.extend_from_slice(b"\nPackage: injected\n");
    fs::write(&source, mutated).expect("mutate Packages");
    let bad = Command::new("python3")
        .arg(&copied_script)
        .arg("--check")
        .current_dir(copy_root)
        .status()
        .expect("run mutated check");
    assert!(!bad.success(), "mutated seed check must fail");
}
