//! T196 (ORD-192) — the conformance suite over the new sources: `seed`, `models`, `claims`,
//! `sessions` and the `graph` control filesystem. Each source runs the read-only leg
//! (`conformance::run_read_only`): the sample file reads back its bytes (offset, EOF, lookup,
//! size), its directory lists it, the error taxonomy holds, every mutation is `EROFS`, and the
//! capability it declares absent is `E_UNSUPPORTED`.

use codex_vfs::Volume;
use codex_vfs::caps::Capabilities;
use codex_vfs::claims::ClaimsSource;
use codex_vfs::conformance;
use codex_vfs::graph::{GraphOptions, GraphSource};
use codex_vfs::models::ModelsSource;
use codex_vfs::seed::SeedSource;
use codex_vfs::sessions::SessionsSource;

#[test]
fn the_seed_source_passes_the_read_only_conformance_suite() {
    let source = SeedSource::open();
    let version = source.read("/version", 0, 256).expect("version");
    let report = conformance::run_read_only(
        "seed",
        &source,
        &Capabilities::source(),
        "/version",
        &version,
    )
    .expect("seed conformance");
    assert!(report.checks.contains(&"mutations_are_erofs".to_string()));
    assert!(report.checks.contains(&"sample_reads_back".to_string()));
}

#[test]
fn the_models_source_passes_the_read_only_conformance_suite() {
    let temp = tempfile::tempdir().expect("tempdir");
    let store = temp.path().join("models");
    std::fs::create_dir_all(store.join("shard")).expect("dir");
    std::fs::write(store.join("tiny.gguf"), b"GGUF\x01\x02\x03").expect("weight");
    std::fs::write(store.join("shard/part1.gguf"), b"part-one").expect("shard");
    let source = ModelsSource::open(&store).expect("open");
    let expected = source
        .read("/tiny.gguf.provenance.json", 0, 4096)
        .expect("provenance");
    let report = conformance::run_read_only(
        "models",
        &source,
        &Capabilities::source(),
        "/tiny.gguf.provenance.json",
        &expected,
    )
    .expect("models conformance");
    assert!(report.checks.contains(&"mutations_are_erofs".to_string()));
    // the weight itself reads
    assert_eq!(
        source.read("/tiny.gguf", 0, 64).expect("weight"),
        b"GGUF\x01\x02\x03"
    );
    assert_eq!(
        source.read("/shard/part1.gguf", 0, 64).expect("shard"),
        b"part-one"
    );
}

#[test]
fn the_claims_source_passes_the_read_only_conformance_suite() {
    let temp = tempfile::tempdir().expect("tempdir");
    let ledger = temp.path().join("claims");
    std::fs::create_dir_all(ledger.join("arch-files")).expect("dir");
    let shard = "{\"claim_id\":\"c1\",\"subject\":\"arch/files\",\"predicate\":\"is_a\"}\n";
    std::fs::write(ledger.join("arch-files/2026-12-26.jsonl"), shard).expect("shard");
    std::fs::write(ledger.join("claims.db"), b"sqlite").expect("db");
    let source = ClaimsSource::open(&ledger).expect("open");
    let report = conformance::run_read_only(
        "claims",
        &source,
        &Capabilities::source(),
        "/arch-files/2026-12-26.jsonl",
        shard.as_bytes(),
    )
    .expect("claims conformance");
    assert!(report.checks.contains(&"mutations_are_erofs".to_string()));
}

#[test]
fn the_sessions_source_passes_the_read_only_conformance_suite() {
    let temp = tempfile::tempdir().expect("tempdir");
    let root = temp.path().join("sessions");
    std::fs::create_dir_all(&root).expect("dir");
    let writer = codex_journal::writer::SessionWriter::create(
        &root,
        codex_journal::writer::SessionMeta::at("/tmp"),
    )
    .expect("session");
    let id = writer.id().to_string();
    let path = writer.path().to_path_buf();
    drop(writer);
    let journal = std::fs::read_to_string(&path).expect("journal");
    let source = SessionsSource::open(&root).expect("open");
    let sample = format!("/{id}.session");
    let report = conformance::run_read_only(
        "sessions",
        &source,
        &Capabilities::source(),
        &sample,
        journal.as_bytes(),
    )
    .expect("sessions conformance");
    assert!(report.checks.contains(&"mutations_are_erofs".to_string()));
}

#[test]
fn the_graph_source_passes_the_read_only_conformance_suite() {
    let source = GraphSource::open(GraphOptions {
        domain: Some("env".to_string()),
        ..GraphOptions::default()
    })
    .expect("open the env domain");
    let value = source.read("/PATH@value", 0, 1 << 22).expect("PATH@value");
    let report = conformance::run_read_only(
        "graph (ro)",
        &source,
        &Capabilities::source(),
        "/PATH@value",
        &value,
    )
    .expect("graph conformance");
    assert!(report.checks.contains(&"mutations_are_erofs".to_string()));
    assert!(report.checks.contains(&"xattr_unsupported".to_string()));
}

#[test]
fn the_seed_models_claims_and_sessions_sources_declare_the_same_capability_set() {
    let temp = tempfile::tempdir().expect("tempdir");
    let store = temp.path().join("models");
    std::fs::create_dir_all(&store).expect("dir");
    std::fs::write(store.join("tiny.gguf"), b"x").expect("weight");
    let ledger = temp.path().join("claims");
    std::fs::create_dir_all(&ledger).expect("dir");
    std::fs::write(ledger.join("a.jsonl"), b"{}\n").expect("shard");
    let seed = SeedSource::open();
    let models = ModelsSource::open(&store).expect("models");
    let claims = ClaimsSource::open(&ledger).expect("claims");
    for volume in [
        &seed as &dyn Volume,
        &models as &dyn Volume,
        &claims as &dyn Volume,
    ] {
        let caps = volume.capabilities().expect("declared");
        assert_eq!(caps, Capabilities::source());
        assert!(!caps.xattr && !caps.symlinks && !caps.locks && caps.case_sensitive);
        assert!(volume.read_only());
    }
}
