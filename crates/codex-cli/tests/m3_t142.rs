//! T142 / ORD-168 — the `codex embed` probe: hermetic tiny path, the degraded path (exit 0,
//! semantic off), and the real model when it resolves from the home model cache.

use std::path::Path;
use std::process::Command;

fn codex(home: &Path, extra: &[(&str, &str)], args: &[&str]) -> (bool, String, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_codex"));
    command
        .args(args)
        .env("HOME", home)
        .env("XDG_CONFIG_HOME", home.join(".config"))
        .env("CODEX_CONFIG_HOME", home.join(".config/codex"))
        .env("CODEX_STATE_DIR", home.join("state"))
        .env("PATH", "/usr/bin:/bin")
        .env_remove("CODEX_MODEL_DIR");
    for (key, value) in extra {
        command.env(key, value);
    }
    let output = command.output().expect("run codex");
    (
        output.status.success(),
        String::from_utf8_lossy(&output.stdout).to_string(),
        String::from_utf8_lossy(&output.stderr).to_string(),
    )
}

#[test]
fn embed_tiny_is_hermetic_and_reports_the_contract() {
    let home = tempfile::tempdir().expect("tempdir");
    let (ok, out, err) = codex(home.path(), &[], &["embed", "--tiny", "hello world"]);
    assert!(ok, "{out}\n{err}");
    assert!(out.contains("runtime: tiny-hash-384"), "{out}");
    assert!(
        out.contains("dims: 384 · pooling cls · normalise true · quant int8"),
        "{out}"
    );
    assert!(out.contains("vector: norm 1.000000"), "{out}");
    let (ok, out, err) = codex(home.path(), &[], &["embed", "--tiny", "--json", "hello"]);
    assert!(ok, "{out}\n{err}");
    let value: serde_json::Value = serde_json::from_str(&out).expect("json");
    assert_eq!(value["dims"], 384);
    assert_eq!(value["vectors"][0]["dims"], 384);
    let norm = value["vectors"][0]["norm"].as_f64().expect("norm");
    assert!((norm - 1.0).abs() < 1e-5, "{norm}");
    assert_eq!(value["contract_hash"].as_str().expect("hash").len(), 64);
}

#[test]
fn embed_without_a_model_degrades_with_exit_zero() {
    let home = tempfile::tempdir().expect("tempdir");
    let nope = home.path().join("nope");
    let nope_text = nope.to_string_lossy().to_string();
    let (ok, out, err) = codex(
        home.path(),
        &[("CODEX_MODEL_DIR", &nope_text)],
        &["embed", "anything"],
    );
    assert!(ok, "a degraded embed is not an error exit: {out}\n{err}");
    assert!(
        out.contains("degraded: semantic off — model file model.onnx not found"),
        "{out}"
    );
    assert!(out.contains("dims") || out.contains("contract"), "{out}");
    // --json without a model still exits zero and names the degradation
    let (ok, out, _) = codex(
        home.path(),
        &[("CODEX_MODEL_DIR", &nope_text)],
        &["embed", "--json", "anything"],
    );
    assert!(ok, "{out}");
    assert!(out.contains("degraded: semantic off"), "{out}");
}

/// The real model (skipped, with the reason printed, when it does not resolve on this host).
#[test]
fn embed_real_model_when_the_model_dir_resolves() {
    let cache = std::path::PathBuf::from(std::env::var("HOME").unwrap_or_default())
        .join(".cache/codex/models");
    if !cache.join("bge-small-en-v1.5/model.onnx").is_file() {
        eprintln!(
            "SKIPPED (real model): {} not present",
            cache.join("bge-small-en-v1.5/model.onnx").display()
        );
        return;
    }
    let home = tempfile::tempdir().expect("tempdir");
    let cache_text = cache.to_string_lossy().to_string();
    let (ok, out, err) = codex(
        home.path(),
        &[("CODEX_MODEL_DIR", &cache_text)],
        &[
            "embed",
            "--json",
            "the quick brown fox",
            "database migration",
        ],
    );
    assert!(ok, "{out}\n{err}");
    let value: serde_json::Value = serde_json::from_str(&out).expect("json");
    assert_eq!(value["model_id"], "bge-small-en-v1.5");
    assert_eq!(value["dims"], 384);
    assert!(value["degraded"].is_null(), "{out}");
    assert_eq!(value["vectors"][0]["dims"], 384);
    let norm = value["vectors"][0]["norm"].as_f64().expect("norm");
    assert!((norm - 1.0).abs() < 1e-4, "{norm}");
    assert_ne!(
        value["vectors"][0]["head"][0],
        value["vectors"][1]["head"][0]
    );
}
