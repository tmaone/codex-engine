//! Type-universe seed tests (ORD-142/T147): merged record provenance, `.ts` two claimants,
//! `.m4`/`.h` collisions, embedded version stability, and the deterministic Python build check.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use codex_ground::{Seed, seed_version};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .expect("crates/codex-ground has a repo root")
        .to_path_buf()
}

#[test]
fn embedded_seed_has_provenance_version_built_and_null_refreshed() {
    let seed = Seed::embedded();
    let version = seed.version();
    assert_eq!(version.len(), 64);
    assert!(version.chars().all(|ch| ch.is_ascii_hexdigit()));
    assert_eq!(version, seed_version());
    assert!(!seed.built().is_empty());
    assert_eq!(seed.refreshed(), None);

    let provenance: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(repo_root().join("seed/provenance.json")).expect("provenance"),
    )
    .expect("provenance JSON");
    let built = provenance["date"].as_str().expect("provenance date");
    assert_eq!(seed.built(), built);

    let record = seed.record("image/png").expect("image/png record");
    assert_eq!(record.mime, "image/png");
    assert!(record.extensions.iter().any(|ext| ext.as_ref() == "png"));
    assert!(record.globs.iter().any(|glob| glob == "*.png"));
    let sources: Vec<&str> = record.sources.iter().map(|s| s.source.as_str()).collect();
    for expected in [
        "iana",
        "mime-db",
        "mime.types",
        "shared-mime-info",
        "macos-uti",
        "libmagic",
    ] {
        assert!(
            sources.contains(&expected),
            "image/png missing source {expected}"
        );
    }
    assert!(record.sources.iter().all(|s| s.date == built));
}

#[test]
fn ts_reports_exactly_two_candidates_with_expected_sources() {
    let seed = Seed::embedded();
    let candidates = seed.candidates("ts");
    assert_eq!(candidates.len(), 2, "candidates: {candidates:?}");
    assert_eq!(candidates[0].mime, "text/typescript");
    assert_eq!(candidates[0].language.as_deref(), Some("TypeScript"));
    assert!(
        candidates[0]
            .sources
            .iter()
            .any(|source| source == "linguist")
    );
    assert_eq!(candidates[1].mime, "video/mp2t");
    assert!(
        candidates[1]
            .sources
            .iter()
            .any(|source| source == "mime-db")
    );
    assert!(candidates[1].sources.iter().any(|source| source == "iana"));
    assert!(candidates[0].confidence > candidates[1].confidence);

    let tsx = seed.candidates("tsx");
    assert!(
        tsx.iter()
            .any(|candidate| candidate.mime == "text/typescript")
    );
}

#[test]
fn m4_and_h_collisions_are_present() {
    let seed = Seed::embedded();
    let m4 = seed.candidates("m4");
    assert!(m4.len() >= 2, "m4 should have multiple claimants: {m4:?}");
    assert!(
        m4.iter()
            .any(|candidate| candidate.language.as_deref() == Some("M4"))
    );

    let h = seed.candidates("h");
    assert!(h.len() >= 2, "h should have multiple claimants: {h:?}");
    let mimes: Vec<&str> = h.iter().map(|candidate| candidate.mime.as_str()).collect();
    assert!(mimes.contains(&"text/x-c"));
    assert!(mimes.contains(&"text/x-c++"));
    assert!(mimes.contains(&"text/x-objc"));
}

#[test]
fn fixture_seed_parses_per_source_provenance() {
    let fixture = r#"{
      "built": "2026-01-02",
      "refreshed": null,
      "types": {
        "application/x-demo": {
          "mime": "application/x-demo",
          "extensions": ["demo"],
          "globs": ["*.demo"],
          "aliases": ["application/x-demo-alias"],
          "sources": [
            {"source": "mime-db", "date": "2026-01-02"},
            {"source": "shared-mime-info", "date": "2026-01-01"}
          ],
          "magic_rules": ["demo-magic"],
          "parent": "application/x-parent",
          "language": "Demo",
          "view": null,
          "capabilities": []
        }
      },
      "extensions": {
        "demo": [
          {"mime": "application/x-demo", "language": "Demo", "confidence": 0.95, "sources": ["linguist"]},
          {"mime": "text/x-demo", "confidence": 0.75, "sources": ["mime.types"]}
        ]
      },
      "filename_rules": [],
      "magic_rules": [],
      "uti_mimes": {"public.demo": "application/x-demo"}
    }"#;
    let seed = Seed::from_json(fixture).expect("fixture parses");
    let record = seed.record("application/x-demo").expect("record");
    assert_eq!(record.extensions.len(), 1);
    assert_eq!(record.globs, vec!["*.demo".to_string()]);
    assert_eq!(record.aliases, vec!["application/x-demo-alias".to_string()]);
    assert_eq!(record.sources.len(), 2);
    assert_eq!(record.sources[1].source, "shared-mime-info");
    assert_eq!(record.sources[1].date, "2026-01-01");
    assert_eq!(record.parent.as_deref(), Some("application/x-parent"));
    assert_eq!(record.language.as_deref(), Some("Demo"));
    assert_eq!(seed.candidates("demo").len(), 2);
    assert_eq!(seed.uti_mime("public.demo"), Some("application/x-demo"));
}

fn copy_dir(source: &Path, destination: &Path) {
    fs::create_dir_all(destination).expect("create dir");
    for entry in fs::read_dir(source).expect("read dir") {
        let entry = entry.expect("entry");
        let path = entry.path();
        let target = destination.join(entry.file_name());
        if path.is_dir() {
            copy_dir(&path, &target);
        } else {
            fs::copy(&path, &target).expect("copy file");
        }
    }
}

#[test]
fn build_types_check_matches_committed_and_detects_mutated_seed() {
    let python = Command::new("python3").arg("--version").output();
    if python.is_err() {
        eprintln!("skipping build_types check: python3 not available");
        return;
    }
    let root = repo_root();
    let script = root.join("harvest/seed/build_types.py");
    let status = Command::new("python3")
        .arg(&script)
        .arg("--check")
        .current_dir(&root)
        .status()
        .expect("run build_types --check");
    assert!(status.success(), "committed seed check failed");

    let temp = tempfile::tempdir().expect("tempdir");
    let copy_root = temp.path();
    let copied_script = copy_root.join("harvest/seed/build_types.py");
    fs::create_dir_all(copied_script.parent().expect("script parent")).expect("harvest dir");
    fs::copy(&script, &copied_script).expect("copy script");
    copy_dir(&root.join("seed/sources"), &copy_root.join("seed/sources"));
    fs::copy(
        root.join("seed/provenance.json"),
        copy_root.join("seed/provenance.json"),
    )
    .expect("copy provenance");
    fs::copy(
        root.join("seed/types.json"),
        copy_root.join("seed/types.json"),
    )
    .expect("copy seed");

    let ok = Command::new("python3")
        .arg(&copied_script)
        .arg("--check")
        .current_dir(copy_root)
        .status()
        .expect("run copied check");
    assert!(ok.success(), "copy check should pass");

    let types_path = copy_root.join("seed/types.json");
    let mut mutated = fs::read(&types_path).expect("read types");
    mutated.extend_from_slice(b" \n");
    fs::write(&types_path, mutated).expect("mutate types");
    let bad = Command::new("python3")
        .arg(&copied_script)
        .arg("--check")
        .current_dir(copy_root)
        .status()
        .expect("run mutated check");
    assert!(!bad.success(), "mutated seed check must fail");
}
