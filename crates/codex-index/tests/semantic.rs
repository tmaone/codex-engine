//! T143 (ORD-173) — the semantic index sidecar: determinism, Hamming → int8 rescore against a
//! brute-force reference, the `E_INDEX_VERSION` gate, the shadow flip / rollback, and the
//! degraded embedder leaving the lexical path intact.

use std::fs;
use std::path::PathBuf;

use codex_index::IndexLayout;
use codex_index::semantic::{
    SemanticQueryStatus, SemanticUnit, UnitKind, VectorFile, brute_force, build_semantic,
    candidate_count, check_namespace, int8_dot, load_units, open_active, open_namespace,
    previous_name, read_meta, rollback, scan, semantic_query, shadow_dir,
};
use codex_models::{
    EmbedderContract, ModelRuntime, OrtConfig, OrtEmbedder, TinyEmbedder, dir::resolve,
};
use codex_proto::ErrorCode;
use tempfile::TempDir;

fn layout() -> (TempDir, IndexLayout) {
    let dir = tempfile::tempdir().expect("tempdir");
    let layout = IndexLayout::at_cache_root(dir.path());
    (dir, layout)
}

fn units(count: usize) -> Vec<SemanticUnit> {
    (0..count)
        .map(|index| SemanticUnit {
            id: format!("unit-{index:04}"),
            text: format!(
                "tool-{index} — handles kind {} records for subject {}",
                index % 17,
                index % 29
            ),
        })
        .collect()
}

fn degraded_ort() -> OrtEmbedder {
    OrtEmbedder::open(
        EmbedderContract::bge_small_en_v1_5(),
        resolve(&|_| None),
        OrtConfig::default(),
    )
}

#[test]
fn thousand_unit_build_is_byte_identical_twice_and_namespaced_by_contract() {
    let (_dir, layout) = layout();
    let runtime = TinyEmbedder::new();
    let contract_hash = runtime.contract_hash();
    let fixture = units(1000);

    let first = build_semantic(&layout, &fixture, "cards", &runtime).expect("first build");
    assert!(first.built);
    assert_eq!(first.units, 1000);
    assert_eq!(first.count, 1000);
    assert_eq!(first.namespace, contract_hash);
    assert_eq!(first.contract_hash, contract_hash);
    assert_eq!(first.eval_self_recall_at_1, "8/8");
    assert_eq!(first.bytes, 20 + 1000 * 432);

    let namespace_dir = layout.index_root().join("semantic").join(&contract_hash);
    let vectors_first = fs::read(namespace_dir.join("vectors.bin")).expect("vectors");
    assert_eq!(vectors_first.len(), 20 + 1000 * 432);
    assert_eq!(&vectors_first[..8], b"CDXSEM01");
    let meta_first = read_meta(&namespace_dir).expect("meta");
    assert_eq!(meta_first.count, 1000);
    assert_eq!(meta_first.ids.len(), 1000);
    assert_eq!(meta_first.unit_kind, "cards");
    assert_eq!(meta_first.schema_version, codex_index::SCHEMA_VERSION);
    assert_eq!(meta_first.format_version, 1);
    assert_eq!(meta_first.sign_bytes, 48);
    assert_eq!(meta_first.int8_bytes, 384);
    assert_eq!(meta_first.ids[0], "unit-0000");
    assert_eq!(meta_first.text_digests.len(), 1000);
    assert!(!meta_first.source_digest.is_empty());

    // second build: same bytes, same metadata minus timestamps; the contract namespace is the
    // same, the previous build is moved aside (N-1 kept)
    let second = build_semantic(&layout, &fixture, "cards", &runtime).expect("second build");
    assert_eq!(second.namespace, contract_hash);
    assert!(
        second.previous.is_some(),
        "the old build of the same contract is kept aside"
    );
    let vectors_second = fs::read(namespace_dir.join("vectors.bin")).expect("vectors");
    assert_eq!(
        vectors_first, vectors_second,
        "1000 units encode to the same bytes twice"
    );
    let meta_second = read_meta(&namespace_dir).expect("meta");
    let mut a = meta_first.clone();
    let mut b = meta_second.clone();
    for meta in [&mut a, &mut b] {
        meta.built_at.clear();
        meta.build_ms = 0;
        meta.ms_per_unit = 0.0;
        meta.epoch = 0;
    }
    assert_eq!(a, b, "metadata minus timestamps is identical");
    // the moved-aside namespace is still readable and holds the same vectors
    let aside = second.previous.clone().expect("previous");
    let aside_dir = layout.index_root().join("semantic").join(&aside);
    assert!(
        aside_dir.is_dir(),
        "the N-1 namespace stays on disk: {aside}"
    );
    assert_eq!(
        fs::read(aside_dir.join("vectors.bin")).expect("aside vectors"),
        vectors_first
    );
    assert!(!shadow_dir(&layout, &contract_hash).exists());

    // a different contract writes a different namespace (both readable)
    let mut contract = runtime.contract().clone();
    contract.doc_prefix = "passage: ".to_string();
    let other = TinyEmbedder::with_contract(contract);
    let other_hash = other.contract_hash();
    assert_ne!(other_hash, contract_hash);
    let third = build_semantic(&layout, &fixture, "cards", &other).expect("other contract");
    assert_eq!(third.namespace, other_hash);
    assert_eq!(third.previous.as_deref(), Some(contract_hash.as_str()));
    assert!(
        layout
            .index_root()
            .join("semantic")
            .join(&other_hash)
            .join("vectors.bin")
            .is_file()
    );
    assert!(
        layout
            .index_root()
            .join("semantic")
            .join(&contract_hash)
            .join("vectors.bin")
            .is_file()
    );
    let active = open_active(&layout).expect("active").expect("some");
    assert_eq!(active.name, other_hash);
}

#[test]
fn hamming_then_int8_rescore_matches_the_brute_force_reference() {
    let (_dir, layout) = layout();
    let runtime = TinyEmbedder::new();
    let fixture = units(150);
    build_semantic(&layout, &fixture, "cards", &runtime).expect("build");
    let active = open_active(&layout).expect("active").expect("some");
    let file = VectorFile::open(&active.dir.join("vectors.bin")).expect("vectors");

    // (a) with N covering the whole namespace (8k >= count) the two-stage scan IS the brute-force
    // reference: every unit rescored by int8 dot product, ordered score descending / index asc
    for probe in [
        "handles kind 3 records",
        "tool-17 subject 17",
        "zzz unknown text",
    ] {
        let query = runtime.embed(&[probe]).expect("embed").remove(0);
        let k = 20usize;
        let (hits, candidates) = scan(&file, &active.meta.ids, &query, k);
        assert_eq!(candidates, candidate_count(file.count, k));
        assert_eq!(candidates, 150, "N is bounded by the namespace count");
        let reference = brute_force(&file, &active.meta.ids, &query, k);
        assert_eq!(hits.len(), k, "k is honoured");
        assert_eq!(
            hits.iter().map(|hit| &hit.id).collect::<Vec<_>>(),
            reference.iter().map(|hit| &hit.id).collect::<Vec<_>>(),
            "scan and brute force agree on the order for probe `{probe}`"
        );
        for pair in hits.windows(2) {
            assert!(pair[0].score >= pair[1].score);
        }
        for hit in &hits {
            let record = file.int8(hit.index).expect("int8 record");
            let query_codes = codex_index::semantic::int8_code(&query);
            assert_eq!(hit.score, int8_dot(&query_codes, record));
        }
    }

    // (b) with the bounded candidate list (N = 8k) a self-query (the unit's own text) is found at
    // rank 1 — Hamming 0 on the sign sidecar keeps it in the candidates, the int8 rescore tops it
    for unit in ["unit-0003", "unit-0042", "unit-0117"] {
        let index = active
            .meta
            .ids
            .iter()
            .position(|id| id == unit)
            .expect("unit present");
        let text = &fixture[index].text;
        let query = runtime.embed(&[text.as_str()]).expect("embed").remove(0);
        for k in [1usize, 5] {
            let (hits, candidates) = scan(&file, &active.meta.ids, &query, k);
            assert_eq!(candidates, 8 * k, "N = 8k");
            assert_eq!(hits.len(), k);
            assert_eq!(hits[0].id, unit, "the unit retrieves itself at rank 1");
            let reference = brute_force(&file, &active.meta.ids, &query, 1);
            assert_eq!(reference[0].id, unit, "brute force agrees on rank 1");
        }
    }
}

#[test]
fn gate_refuses_a_different_contract_and_a_stale_schema_with_e_index_version() {
    let (_dir, layout) = layout();
    let runtime = TinyEmbedder::new();
    let contract_hash = runtime.contract_hash();
    let fixture = units(40);
    build_semantic(&layout, &fixture, "cards", &runtime).expect("build");

    // the same contract answers
    let answer = semantic_query(&layout, &runtime, "tool-1", 3).expect("query");
    assert_eq!(answer.status, SemanticQueryStatus::Ready);
    assert_eq!(answer.hits.len(), 3);
    assert_eq!(answer.namespace.as_deref(), Some(contract_hash.as_str()));
    assert_eq!(answer.candidates, 24);
    assert_eq!(answer.count, 40);

    // contract B is refused, naming both hashes and the rebuild command
    let mut contract = runtime.contract().clone();
    contract.model_id = "other-model".to_string();
    let other = TinyEmbedder::with_contract(contract);
    let other_hash = other.contract_hash();
    let error = semantic_query(&layout, &other, "tool-1", 3).expect_err("contract mismatch");
    assert_eq!(error.code(), ErrorCode::IndexVersion);
    let rendered = format!("{error}");
    assert!(rendered.contains(&contract_hash), "{rendered}");
    assert!(rendered.contains(&other_hash), "{rendered}");
    assert!(
        rendered.contains("codex graph index semantic-build"),
        "the rebuild command is named: {rendered}"
    );

    // a schema-version mismatch is refused the same way
    let meta_path = layout
        .index_root()
        .join("semantic")
        .join(&contract_hash)
        .join("vectors.meta.json");
    let mut meta =
        read_meta(&layout.index_root().join("semantic").join(&contract_hash)).expect("meta");
    meta.schema_version = codex_index::SCHEMA_VERSION + 1;
    fs::write(
        &meta_path,
        serde_json::to_string_pretty(&meta).expect("json"),
    )
    .expect("write");
    let error = semantic_query(&layout, &runtime, "tool-1", 3).expect_err("schema mismatch");
    assert_eq!(error.code(), ErrorCode::IndexVersion);
    let rendered = format!("{error}");
    assert!(rendered.contains("schema_version"), "{rendered}");
    assert!(
        rendered.contains("codex graph index semantic-build"),
        "{rendered}"
    );
    let namespace = open_namespace(&layout, &contract_hash).expect("namespace");
    let gate_error = check_namespace(&namespace, &contract_hash).expect_err("gate");
    assert_eq!(gate_error.code(), ErrorCode::IndexVersion);

    // a format-version bump is refused too
    meta.schema_version = codex_index::SCHEMA_VERSION;
    meta.format_version = 99;
    fs::write(
        &meta_path,
        serde_json::to_string_pretty(&meta).expect("json"),
    )
    .expect("write");
    let error = semantic_query(&layout, &runtime, "tool-1", 3).expect_err("format mismatch");
    assert_eq!(error.code(), ErrorCode::IndexVersion);
    let rendered = format!("{error}");
    assert!(rendered.contains("semantic format 99"), "{rendered}");
}

#[test]
fn shadow_flip_keeps_the_old_namespace_and_rollback_restores_it() {
    let (_dir, layout) = layout();
    let first_runtime = TinyEmbedder::new();
    let first_hash = first_runtime.contract_hash();
    build_semantic(&layout, &units(30), "cards", &first_runtime).expect("first");

    let mut contract = first_runtime.contract().clone();
    contract.query_prefix = "query: ".to_string();
    let second_runtime = TinyEmbedder::with_contract(contract);
    let second_hash = second_runtime.contract_hash();
    let second = build_semantic(&layout, &units(30), "cards", &second_runtime).expect("second");
    assert_eq!(second.namespace, second_hash);
    assert_eq!(second.previous.as_deref(), Some(first_hash.as_str()));
    assert_eq!(
        codex_index::semantic::active_name(&layout).as_deref(),
        Some(second_hash.as_str())
    );
    // no shadow directory survives the flip
    assert!(!shadow_dir(&layout, &second_hash).exists());
    // the old namespace is still readable, vectors and all
    let old = open_namespace(&layout, &first_hash).expect("old namespace");
    assert_eq!(old.meta.contract_hash, first_hash);
    assert_eq!(
        fs::read(old.dir.join("vectors.bin"))
            .expect("old vectors")
            .len(),
        20 + 30 * 432
    );
    // a query goes through the active namespace: contract A is refused there while B is active
    let error = semantic_query(&layout, &first_runtime, "tool-2", 2).expect_err("contract A");
    assert_eq!(error.code(), ErrorCode::IndexVersion);
}

#[test]
fn rollback_swaps_the_pointer_back_and_forth() {
    let (_dir, layout) = layout();
    let first_runtime = TinyEmbedder::new();
    let first_hash = first_runtime.contract_hash();
    build_semantic(&layout, &units(20), "cards", &first_runtime).expect("first");
    assert_eq!(previous_name(&layout), None);

    let mut contract = first_runtime.contract().clone();
    contract.doc_prefix = "doc: ".to_string();
    let second_runtime = TinyEmbedder::with_contract(contract);
    let second_hash = second_runtime.contract_hash();
    build_semantic(&layout, &units(20), "cards", &second_runtime).expect("second");
    assert_eq!(
        codex_index::semantic::active_name(&layout).as_deref(),
        Some(second_hash.as_str())
    );

    let out = rollback(&layout).expect("rollback");
    assert_eq!(out.from, second_hash);
    assert_eq!(out.to, first_hash);
    assert_eq!(
        codex_index::semantic::active_name(&layout).as_deref(),
        Some(first_hash.as_str())
    );
    assert_eq!(
        previous_name(&layout).as_deref(),
        Some(second_hash.as_str())
    );
    // the reference content of the active namespace is unchanged by the flip
    let active = open_active(&layout).expect("active").expect("some");
    assert_eq!(active.meta.contract_hash, first_hash);

    // rolling back again returns to the second namespace
    let out = rollback(&layout).expect("rollback again");
    assert_eq!(out.from, first_hash);
    assert_eq!(out.to, second_hash);

    // no previous pointer: a rollback with nothing kept is E_NOT_FOUND
    let empty_dir = tempfile::tempdir().expect("tempdir");
    let empty_layout = IndexLayout::at_cache_root(empty_dir.path());
    let error = rollback(&empty_layout).expect_err("nothing to roll back");
    assert_eq!(error.code(), ErrorCode::NotFound);
}

#[test]
fn a_degraded_embedder_builds_nothing_and_queries_answer_degraded() {
    let (_dir, layout) = layout();
    let runtime = TinyEmbedder::new();
    build_semantic(&layout, &units(10), "cards", &runtime).expect("build");
    let degraded = degraded_ort();
    assert!(degraded.degradation().is_some(), "no model file: degraded");
    let before = fs::read(
        layout
            .index_root()
            .join("semantic")
            .join(runtime.contract_hash())
            .join("vectors.bin"),
    )
    .expect("vectors");

    let stats = build_semantic(&layout, &units(10), "cards", &degraded).expect("degraded build");
    assert!(!stats.built);
    assert!(stats.degraded.is_some());
    assert_eq!(stats.namespace, "");
    // nothing written, the active namespace untouched
    let after = fs::read(
        layout
            .index_root()
            .join("semantic")
            .join(runtime.contract_hash())
            .join("vectors.bin"),
    )
    .expect("vectors");
    assert_eq!(before, after);

    let answer = semantic_query(&layout, &degraded, "tool", 3).expect("degraded query");
    assert!(matches!(
        answer.status,
        SemanticQueryStatus::Degraded { .. }
    ));
    assert!(answer.hits.is_empty());
}

#[test]
fn units_load_from_a_cards_and_programs_fixture_in_canonical_order() {
    let data = tempfile::tempdir().expect("tempdir");
    let root = data.path();
    let snapshot = root.join("cards/snap-1");
    fs::create_dir_all(snapshot.join("beta")).expect("dirs");
    fs::create_dir_all(snapshot.join("alpha")).expect("dirs");
    fs::write(
        root.join("cards/_manifest.json"),
        r#"{"snapshots":["snap-1"]}"#,
    )
    .expect("manifest");
    fs::write(
        snapshot.join("alpha/card.json"),
        r#"{"card_id":"snap-1/alpha","program":{"value":{"name":"alpha"}},"synopsis":{"value":{"text":"Alpha tool. Does alpha things."}}}"#,
    )
    .expect("card");
    fs::write(
        snapshot.join("beta/card.json"),
        r#"{"card_id":"snap-1/beta","program":{"value":{"name":"beta"}},"synopsis":{"value":{"text":"Beta tool"}}}"#,
    )
    .expect("card");

    let programs = root.join("programs/psnap");
    fs::create_dir_all(&programs).expect("dirs");
    fs::write(
        root.join("programs/_index.json"),
        r#"{"snapshots":[{"snapshot":"psnap"}]}"#,
    )
    .expect("index");
    fs::write(
        programs.join("programs.jsonl"),
        "{\"name\":\"zeta\",\"class\":\"user-facing\",\"owner\":\"zeta\",\"real_path\":\"/usr/bin/zeta\"}\n{\"name\":\"eta\",\"class\":\"system\",\"owner\":\"eta\",\"real_path\":\"/usr/sbin/eta\"}\n",
    )
    .expect("jsonl");

    let cards = load_units(root, UnitKind::Cards, None).expect("cards");
    assert_eq!(cards.len(), 2);
    assert_eq!(cards[0].id, "snap-1/alpha");
    assert_eq!(cards[0].text, "alpha — Alpha tool");
    assert_eq!(cards[1].id, "snap-1/beta");
    assert_eq!(cards[1].text, "beta — Beta tool");

    let progs = load_units(root, UnitKind::Programs, None).expect("programs");
    assert_eq!(progs.len(), 2);
    assert_eq!(progs[0].id, "psnap/eta");
    assert!(
        progs[0].text.contains("eta — system program"),
        "{}",
        progs[0].text
    );
    assert_eq!(progs[1].id, "psnap/zeta");
    assert!(
        progs[1].text.contains("at /usr/bin/zeta"),
        "{}",
        progs[1].text
    );

    let all = load_units(root, UnitKind::All, Some(3)).expect("all");
    assert_eq!(all.len(), 3);
    assert_eq!(all[0].id, "psnap/eta");
    assert_eq!(all[1].id, "psnap/zeta");
    assert_eq!(all[2].id, "snap-1/alpha");

    // a missing corpus is E_NOT_FOUND with the env name
    let missing = load_units(&root.join("nope"), UnitKind::Cards, None).expect_err("missing");
    assert_eq!(missing.code(), ErrorCode::NotFound);
    assert!(
        format!("{missing}").contains("CODEX_SEMANTIC_UNITS_DIR"),
        "{missing}"
    );
}

#[test]
fn vector_file_header_and_meta_round_trip() {
    let (_dir, layout) = layout();
    let runtime = TinyEmbedder::new();
    let meta = build_semantic(&layout, &units(3), "cards", &runtime).expect("build");
    let dir: PathBuf = layout.index_root().join("semantic").join(&meta.namespace);
    let file = VectorFile::open(&dir.join("vectors.bin")).expect("vectors");
    assert_eq!(file.count, 3);
    assert_eq!(file.dims, 384);
    assert_eq!(file.record_bytes, 432);
    let meta = read_meta(&dir).expect("meta");
    assert_eq!(meta.count, 3);
    assert_eq!(meta.ids, vec!["unit-0000", "unit-0001", "unit-0002"]);
    for index in 0..3 {
        assert_eq!(file.sign(index).expect("sign").len(), 48);
        assert_eq!(file.int8(index).expect("int8").len(), 384);
    }
    assert!(file.sign(3).is_none());
}
