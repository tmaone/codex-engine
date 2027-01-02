//! T142 / ORD-168 — `codex-models`: the contract hash, the hermetic `TinyEmbedder`, the
//! degradation path, and the real `OrtEmbedder` on bge-small-en-v1.5 when the model file resolves.

use std::time::{Duration, SystemTime};

use codex_models::{
    EmbedderContract, IDLE_UNLOAD_SECS, ModelError, ModelRuntime, OrtConfig, OrtEmbedder,
    RuntimeState, TinyEmbedder, l2_norm, quantise_int8, resolve,
};

fn env_of(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> + 'static {
    let owned: Vec<(String, String)> = pairs
        .iter()
        .map(|(key, value)| ((*key).to_string(), (*value).to_string()))
        .collect();
    move |name| {
        owned
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.clone())
    }
}

#[test]
fn contract_hash_is_stable_across_runs_and_mints_a_new_namespace_on_any_change() {
    let contract = EmbedderContract::bge_small_en_v1_5();
    let hash = contract.contract_hash();
    // a second call in the same process, and a re-parse of the canonical JSON, give the same hash
    assert_eq!(hash, EmbedderContract::bge_small_en_v1_5().contract_hash());
    let reparsed: EmbedderContract =
        serde_json::from_str(&contract.canonical_json()).expect("canonical JSON round-trips");
    assert_eq!(reparsed, contract);
    assert_eq!(reparsed.contract_hash(), hash);
    // changing max_length mints a new namespace
    let changed = EmbedderContract {
        max_length: 512,
        ..contract.clone()
    };
    assert_ne!(changed.contract_hash(), hash);
    // the tiny embedder answers under its own model id (never the real namespace)
    let tiny = TinyEmbedder::new();
    assert_ne!(tiny.contract_hash(), hash);
    assert_eq!(tiny.contract_hash(), tiny.contract().contract_hash());
}

#[test]
fn tiny_embedder_returns_normalised_deterministic_vectors_with_a_lazy_load_and_idle_unload() {
    let embedder = TinyEmbedder::new();
    let start = embedder.state();
    assert!(!start.loaded, "nothing loads before the first embed");
    assert_eq!(start.last_used_unix, None);
    assert_eq!(start.loads, 0);

    let vectors = embedder
        .embed(&["alpha text", "beta text"])
        .expect("tiny embed");
    assert_eq!(vectors.len(), 2);
    for vector in &vectors {
        assert_eq!(vector.len(), 384);
        assert!((l2_norm(vector) - 1.0).abs() < 1e-5, "L2 normalised");
    }
    // same text → same vector, in a batch or alone
    let again = embedder.embed(&["alpha text"]).expect("tiny embed");
    assert_eq!(again[0], vectors[0]);
    // different text → a different vector
    assert_ne!(vectors[0], vectors[1]);
    // int8 quantisation is available for the sidecar (D3)
    let codes = quantise_int8(&vectors[0]);
    assert_eq!(codes.len(), 384);

    let loaded = embedder.state();
    assert!(loaded.loaded);
    assert_eq!(loaded.loads, 1, "loaded once, reused on the second call");
    assert!(loaded.last_used_unix.is_some());

    // not idle yet: 100 s later the runtime stays loaded
    let soon = SystemTime::now() + Duration::from_secs(100);
    let still = embedder.tick(soon);
    assert!(still.loaded, "100 s idle is inside the 300 s window");
    assert_eq!(still.idle_unloads, 0);

    // past the idle window: unloaded, counted as an idle unload, last_used kept
    let later = SystemTime::now() + Duration::from_secs(IDLE_UNLOAD_SECS + 5);
    let unloaded = embedder.tick(later);
    assert!(!unloaded.loaded, "idle unload after 5 minutes");
    assert_eq!(unloaded.unloads, 1);
    assert_eq!(unloaded.idle_unloads, 1);
    assert_eq!(unloaded.last_used_unix, loaded.last_used_unix);
    assert_eq!(unloaded.loads, 1);

    // a call after the unload loads again (a second load), and an explicit unload counts once
    embedder.embed(&["gamma"]).expect("embed after unload");
    let reloaded = embedder.state();
    assert!(reloaded.loaded);
    assert_eq!(reloaded.loads, 2);
    let manual = embedder.unload();
    assert!(!manual.loaded);
    assert_eq!(manual.unloads, 2);
    assert_eq!(
        manual.idle_unloads, 1,
        "an explicit unload is not an idle unload"
    );
    assert_eq!(manual, embedder.unload(), "a second unload is a no-op");
}

#[test]
fn tiny_embedder_batch_limit_is_the_contract_batch() {
    let embedder = TinyEmbedder::new();
    let texts: Vec<String> = (0..40).map(|n| format!("text {n}")).collect();
    let refs: Vec<&str> = texts.iter().map(String::as_str).collect();
    let error = embedder
        .embed(&refs)
        .expect_err("batch over the contract limit");
    assert!(matches!(error, ModelError::BadInput(_)), "{error}");
    assert!(embedder.state().loads == 0, "a refused batch loads nothing");
}

#[test]
fn a_missing_model_file_is_a_recorded_degradation_not_an_error() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let home = tmp.path().to_string_lossy().to_string();
    let nope = tmp
        .path()
        .join("no-models-here")
        .to_string_lossy()
        .to_string();
    let env = env_of(&[("HOME", &home), ("CODEX_MODEL_DIR", &nope)]);
    let model = resolve(&env);
    assert!(!model.found);
    let embedder = OrtEmbedder::open(
        EmbedderContract::bge_small_en_v1_5(),
        model,
        OrtConfig::default(),
    );
    assert!(!embedder.available());
    let degrade = embedder.degradation().expect("recorded degradation");
    assert!(degrade.semantic_off);
    assert!(
        degrade.reason.contains("model.onnx not found"),
        "{}",
        degrade.reason
    );
    assert!(
        degrade.reason.contains("no-models-here"),
        "{}",
        degrade.reason
    );
    // embedding answers Unavailable (semantic off), never a panic and never a startup error
    let error = embedder.embed(&["anything"]).expect_err("degraded embed");
    assert!(matches!(error, ModelError::Unavailable(_)), "{error}");
    let state: RuntimeState = embedder.state();
    assert!(!state.loaded);
    assert_eq!(state.loads, 0);
}

#[test]
fn a_sha256_mismatch_degrades_with_the_reason_recorded() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let root = tmp.path().join("models");
    let dir = root.join("bge-small-en-v1.5");
    std::fs::create_dir_all(&dir).expect("mkdir");
    std::fs::write(dir.join("model.onnx"), b"not the real model").expect("write");
    std::fs::write(dir.join("tokenizer.json"), b"{}").expect("write");
    let root_text = root.to_string_lossy().to_string();
    let env = env_of(&[("HOME", "/nonexistent"), ("CODEX_MODEL_DIR", &root_text)]);
    let model = resolve(&env);
    assert!(model.found);
    let embedder = OrtEmbedder::open(
        EmbedderContract::bge_small_en_v1_5(),
        model.clone(),
        OrtConfig::default(),
    );
    let degrade = embedder.degradation().expect("recorded degradation");
    assert!(
        degrade.reason.contains("sha256 mismatch"),
        "{}",
        degrade.reason
    );
    assert!(matches!(
        embedder.embed(&["x"]).expect_err("degraded"),
        ModelError::Unavailable(_)
    ));
    // with the digest cleared the same directory is usable as a contract (loader would try), i.e.
    // the check is the sha, not the presence of the file
    let mut relaxed = EmbedderContract::bge_small_en_v1_5();
    relaxed.file_sha256 = String::new();
    let embedder = OrtEmbedder::open(relaxed, model, OrtConfig::default());
    assert!(embedder.available(), "{:?}", embedder.degradation());
}

/// ORD-215 (T219) adopted floor lever: the shipped config pins the CPU execution provider by
/// default, and a CPU-pinned session loads and embeds with the real model when present.
#[test]
fn ort_default_config_pins_the_cpu_execution_provider() {
    let config = OrtConfig::default();
    assert!(
        config.cpu_only,
        "cpu_only is the default floor lever (ORD-215)"
    );
    let embedder = OrtEmbedder::from_env();
    assert!(embedder.config().cpu_only);
    if !embedder.available() {
        eprintln!(
            "SKIPPED (real model): {}",
            embedder
                .degradation()
                .map(|d| d.reason)
                .unwrap_or_else(|| "degraded".to_string())
        );
        return;
    }
    let vectors = embedder
        .embed(&["a cpu-pinned embedding", "second text"])
        .expect("cpu-pinned embed");
    assert_eq!(vectors.len(), 2);
    for vector in &vectors {
        assert_eq!(vector.len(), 384);
        assert!((l2_norm(vector) - 1.0).abs() < 1e-4, "L2 normalised");
    }
    let state: RuntimeState = embedder.state();
    assert!(state.loaded);
    assert_eq!(state.loads, 1);
}

/// The real model: when bge-small-en-v1.5 resolves from `CODEX_MODEL_DIR` / the config home /
/// `~/.cache/codex/models`, embed through `OrtEmbedder`; otherwise the test is skipped with the
/// resolution reason printed (D7).
#[test]
fn ort_embedder_embeds_with_the_real_model_when_present() {
    let embedder = OrtEmbedder::from_env();
    if !embedder.available() {
        eprintln!(
            "SKIPPED (real model): {}",
            embedder
                .degradation()
                .map(|d| d.reason)
                .unwrap_or_else(|| "degraded".to_string())
        );
        return;
    }
    assert_eq!(embedder.contract().dims, 384);
    assert_eq!(embedder.contract().max_length, 256);
    let start = embedder.state();
    assert!(!start.loaded, "lazy: not loaded before the first embed");

    let texts = [
        "the quick brown fox jumps over the lazy dog",
        "a database migration rewrites the schema in place",
        "zsh rc writes go through the adapter",
    ];
    let cold = SystemTime::now();
    let vectors = embedder.embed(&texts).expect("real embed");
    let cold_ms = cold.elapsed().map(|d| d.as_millis()).unwrap_or(0);
    assert_eq!(vectors.len(), 3);
    for vector in &vectors {
        assert_eq!(vector.len(), 384);
        assert!((l2_norm(vector) - 1.0).abs() < 1e-4, "L2 normalised");
        assert!(vector.iter().all(|v| v.is_finite()));
    }
    let loaded = embedder.state();
    assert!(loaded.loaded);
    assert_eq!(loaded.loads, 1);
    assert!(loaded.last_used_unix.is_some());

    // warm run: same vectors (deterministic), and the same text in a batch vs alone
    let warm = SystemTime::now();
    let again = embedder.embed(&texts).expect("warm embed");
    let warm_ms = warm.elapsed().map(|d| d.as_millis()).unwrap_or(0);
    let mut max_diff = 0.0f32;
    for (a, b) in vectors.iter().zip(&again) {
        for (x, y) in a.iter().zip(b) {
            max_diff = max_diff.max((x - y).abs());
        }
    }
    assert!(
        max_diff <= 1e-5,
        "same text → same vector (max diff {max_diff})"
    );
    let single = embedder.embed(&[texts[0]]).expect("single embed");
    let single_diff = vectors[0]
        .iter()
        .zip(&single[0])
        .map(|(a, b)| (a - b).abs())
        .fold(0.0f32, f32::max);
    assert!(
        single_diff <= 1e-4,
        "batch vs single differ (padding class fixed): max diff {single_diff}"
    );
    // a 1-token text and a ~30-token text both give 384-dim vectors (padding class 8, max 256)
    let varied = embedder
        .embed(&["x", "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen twenty"])
        .expect("varied lengths");
    assert_eq!(varied[0].len(), 384);
    assert_eq!(varied[1].len(), 384);
    assert!(l2_norm(&varied[0]) > 0.99);

    // the idle rule: 301 s later the session unloads, a call reloads it
    let idle = embedder.tick(SystemTime::now() + Duration::from_secs(IDLE_UNLOAD_SECS + 1));
    assert!(!idle.loaded);
    assert_eq!(idle.idle_unloads, 1);
    embedder
        .embed(&[texts[0]])
        .expect("embed after idle unload");
    assert_eq!(embedder.state().loads, 2);

    eprintln!(
        "real model: cold(first embed incl. load) {cold_ms} ms, warm(batch of 3) {warm_ms} ms, max diff warm {max_diff:.2e}, batch-vs-single {single_diff:.2e}"
    );
}
