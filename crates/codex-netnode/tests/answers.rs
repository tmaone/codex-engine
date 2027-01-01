//! T210 (ORD-206) — consult-before-compute in the engine: the model calls and the capability
//! judgment of `codex-netnode::answers` over an explicit answer store (a temp dir, hermetic).

use codex_netnode::answers::{self, AnswerStore, Reuse};
use serde_json::json;

#[test]
fn a_repeated_infer_does_not_recompute() {
    let dir = tempfile::tempdir().expect("tempdir");
    let store = AnswerStore::open(dir.path());
    let first = answers::infer_with(
        &store,
        "local",
        "coding",
        "say hi",
        16,
        None,
        None,
        None,
        Reuse::Class,
    );
    assert!(!first.reused, "the first call computes");
    assert_eq!(first.hits, 1);
    assert!(first.key.starts_with("model.infer:"));
    let second = answers::infer_with(
        &store,
        "local",
        "coding",
        "say hi",
        16,
        None,
        None,
        None,
        Reuse::Class,
    );
    assert!(second.reused, "the second call reuses the stored answer");
    assert_eq!(second.answer, first.answer);
    assert_eq!(second.hits, 2);
    assert_eq!(store.list().len(), 1, "one entry for the one request");
    let entry = store.find(&first.key).expect("entry");
    assert_eq!(entry.kind, "model.infer");
    assert_eq!(entry.provenance.node, "local");
    assert_eq!(entry.provenance.capability_class, "model.infer");
    assert!(entry.provenance.model_hash.starts_with("m1:"));
    assert_eq!(entry.determinism, "deterministic");
    // a different prompt is a different key
    let other = answers::infer_with(
        &store,
        "local",
        "coding",
        "say bye",
        16,
        None,
        None,
        None,
        Reuse::Class,
    );
    assert!(!other.reused);
    assert_ne!(other.key, first.key);
}

#[test]
fn the_determinism_rule_gates_the_reuse() {
    let dir = tempfile::tempdir().expect("tempdir");
    let store = AnswerStore::open(dir.path());
    // a stochastic call (temperature > 0, no seed): the second call recomputes unless pinned
    let first = answers::infer_with(
        &store,
        "local",
        "coding",
        "roll",
        8,
        None,
        Some(0.9),
        None,
        Reuse::Class,
    );
    assert!(!first.reused);
    let second = answers::infer_with(
        &store,
        "local",
        "coding",
        "roll",
        8,
        None,
        Some(0.9),
        None,
        Reuse::Class,
    );
    assert!(
        !second.reused,
        "a stochastic call reuses an answer only when pinned"
    );
    // pinned: now it reuses
    store.pin(&first.key).expect("pin");
    let third = answers::infer_with(
        &store,
        "local",
        "coding",
        "roll",
        8,
        None,
        Some(0.9),
        None,
        Reuse::Class,
    );
    assert!(
        third.reused,
        "a pinned answer is reused by a stochastic call"
    );
    // a seeded call is keyed normally (the seed is in the request)
    let seeded = answers::infer_with(
        &store,
        "local",
        "coding",
        "roll",
        8,
        None,
        Some(0.9),
        Some(7),
        Reuse::Class,
    );
    assert!(!seeded.reused);
    let seeded_again = answers::infer_with(
        &store,
        "local",
        "coding",
        "roll",
        8,
        None,
        Some(0.9),
        Some(7),
        Reuse::Class,
    );
    assert!(seeded_again.reused, "a seeded call reuses its own answer");
    let other_seed = answers::infer_with(
        &store,
        "local",
        "coding",
        "roll",
        8,
        None,
        Some(0.9),
        Some(8),
        Reuse::Class,
    );
    assert!(!other_seed.reused, "a different seed is a different key");
}

#[test]
fn embed_and_rerank_consult_the_store_and_the_judgment_is_stored_with_provenance() {
    let dir = tempfile::tempdir().expect("tempdir");
    let store = AnswerStore::open(dir.path());
    let embed = answers::embed_with(&store, "local", "embed", "hello world");
    assert!(!embed.reused);
    let again = answers::embed_with(&store, "local", "embed", "hello world");
    assert!(again.reused);
    assert_eq!(again.answer, embed.answer);

    let documents = vec!["alpha".to_string(), "beta".to_string()];
    let rerank = answers::rerank_with(&store, "local", "rerank", "alpha", &documents);
    assert!(!rerank.reused);
    let rerank_again = answers::rerank_with(&store, "local", "rerank", "alpha", &documents);
    assert!(rerank_again.reused);

    // the capability judgment: does this binary satisfy the config? A fake binary whose
    // `--version` prints a version.
    let binary = dir.path().join("fake-tool");
    std::fs::write(&binary, "#!/bin/sh\necho \"fake-tool 1.2.3\"\n")
        .expect("write the fake binary");
    let mut permissions = std::fs::metadata(&binary).expect("metadata").permissions();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        permissions.set_mode(0o755);
    }
    std::fs::set_permissions(&binary, permissions).expect("chmod");
    let binary = binary.to_string_lossy().to_string();
    let config = json!({"min_version": "0.1.0", "requires": ["codex.jobs", "codex.model.infer"]});
    let judged = answers::judge_with(&store, "local", &binary, &config).expect("judge");
    assert!(!judged.reused);
    assert_eq!(judged.answer["satisfied"], true, "{}", judged.answer);
    assert_eq!(judged.answer["version"], "fake-tool 1.2.3");
    let entry = store.find(&judged.key).expect("judgment entry");
    assert_eq!(entry.kind, "judgment.capability");
    assert_eq!(entry.provenance.capability_class, "judgment.capability");
    assert_eq!(entry.provenance.node, "local");
    assert_eq!(entry.provenance.runtime, "fake-tool 1.2.3");
    assert_eq!(entry.determinism, "deterministic");
    // the same judgment is reused; a stricter config is a different key and fails
    let again = answers::judge_with(&store, "local", &binary, &config).expect("judge again");
    assert!(again.reused);
    let strict = json!({"min_version": "9.0.0"});
    let failed = answers::judge_with(&store, "local", &binary, &strict).expect("judge strict");
    assert!(!failed.reused);
    assert_eq!(failed.answer["satisfied"], false, "{}", failed.answer);
    let reasons = failed.answer["reasons"].to_string();
    assert!(reasons.contains("below 9.0.0"), "{reasons}");
    // an unknown required capability is a reason
    let missing = json!({"requires": ["no.such.capability"]});
    let refused = answers::judge_with(&store, "local", &binary, &missing).expect("judge missing");
    assert_eq!(refused.answer["satisfied"], false, "{}", refused.answer);
}
