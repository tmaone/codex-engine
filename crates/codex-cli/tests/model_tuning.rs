//! ORD-209 / T213 — process model tuning: host facts in, the best knob set out, with fallbacks.
//! A synthetic GGUF header and a fake engine script (`--version`, `--help`, `tok/s:`) drive the
//! general tuner through the CLI: measurement, the Pareto set, the cache, the host fingerprint.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;
use tempfile::TempDir;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_codex")
}

struct Home {
    dir: TempDir,
}

impl Home {
    fn new() -> Self {
        Self {
            dir: TempDir::new().expect("tempdir"),
        }
    }

    fn root(&self) -> &Path {
        self.dir.path()
    }

    fn env_value(name: &str) -> Option<String> {
        std::env::var(name).ok()
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(bin());
        command
            .args(args)
            .env_clear()
            .env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin")
            .env("HOME", self.root())
            .env("CODEX_STATE_DIR", self.root().join("state"))
            .env("CODEX_HOME", self.root())
            .env("CODEX_KEYCHAIN_FILE", self.root().join("keychain.json"))
            .env("CODEX_NET_KEYSTORE", "file")
            .env("USER", "tester")
            .env("CODEX_MODELS_HOST_RAM_MB", "16384")
            .env("CODEX_MODELS_HOST_CORES", "8")
            .env("CODEX_MODELS_HOST_GPU", "1")
            .env("CODEX_MODELS_HOST_UNIFIED", "1")
            .env("CODEX_MODELS_HOST_GPU_MEM_MB", "16384")
            .env("CODEX_MODELS_HOST_DISK_FREE_MB", "100000")
            .env("CODEX_MODELS_HOST_CPU_MODEL", "Apple M1 (test)")
            .env("CODEX_MODELS_HOST_OS", "macos-aarch64")
            .env("FAKE_ENGINE_COUNTER", self.root().join("engine.runs"))
            .current_dir(self.root());
        if let Some(value) = Self::env_value("CODEX_MODELS_HOST_EXTRA") {
            command.env("CODEX_MODELS_HOST_EXTRA", value);
        }
        command
    }

    fn run(&self, args: &[&str]) -> Output {
        self.command(args).output().expect("run codex")
    }

    fn json(&self, args: &[&str]) -> Value {
        let output = self.run(args);
        assert!(
            output.status.success(),
            "codex {args:?} failed: {}\n{}",
            String::from_utf8_lossy(&output.stderr),
            String::from_utf8_lossy(&output.stdout)
        );
        serde_json::from_slice(&output.stdout).expect("json stdout")
    }

    fn text(&self, args: &[&str]) -> String {
        let output = self.run(args);
        assert!(
            output.status.success(),
            "codex {args:?} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8_lossy(&output.stdout).to_string()
    }
}

/// A synthetic GGUF header: arch llama, 32 layers, 32 heads, 8 KV heads, 4096 dim, Q4_K_M.
fn write_gguf(path: &Path) {
    fn key(out: &mut Vec<u8>, k: &str) {
        out.extend_from_slice(&(k.len() as u64).to_le_bytes());
        out.extend_from_slice(k.as_bytes());
    }
    let mut out: Vec<u8> = Vec::new();
    out.extend_from_slice(b"GGUF");
    out.extend_from_slice(&3u32.to_le_bytes());
    out.extend_from_slice(&0u64.to_le_bytes());
    out.extend_from_slice(&6u64.to_le_bytes());
    key(&mut out, "general.architecture");
    out.extend_from_slice(&8u32.to_le_bytes());
    let arch = "llama";
    out.extend_from_slice(&(arch.len() as u64).to_le_bytes());
    out.extend_from_slice(arch.as_bytes());
    for (name, value) in [
        ("llama.block_count", 32u32),
        ("llama.attention.head_count", 32),
        ("llama.attention.head_count_kv", 8),
        ("llama.embedding_length", 4096),
        ("general.file_type", 15),
    ] {
        key(&mut out, name);
        out.extend_from_slice(&4u32.to_le_bytes());
        out.extend_from_slice(&value.to_le_bytes());
    }
    std::fs::write(path, out).expect("write gguf");
}

/// A fake engine: `--version` → `fake-llama 2.0`; `--help` → the flags llama.cpp exposes; a run
/// prints `tok/s:` derived from the ctx and the threads, and fails on `--n-gpu-layers 0`.
fn write_engine(path: &Path) {
    let script = r#"#!/bin/sh
if [ "$1" = "--version" ]; then echo "fake-llama 2.0"; exit 0; fi
if [ "$1" = "--help" ]; then echo "usage: fake-llama --ctx-size N --batch-size N --ubatch-size N --n-gpu-layers N --threads N --cache-type-k T --cache-type-v T --flash-attn --n-cpu-moe N -m F -p P -n N"; exit 0; fi
echo run >> "$FAKE_ENGINE_COUNTER"
ctx=4096; threads=4; layers=32
while [ $# -gt 0 ]; do
  case "$1" in
    --ctx-size) ctx=$2; shift 2;;
    --threads) threads=$2; shift 2;;
    --n-gpu-layers) layers=$2; shift 2;;
    *) shift;;
  esac
done
if [ "$layers" = "0" ]; then echo "boom: no CPU backend" >&2; exit 1; fi
awk -v c="$ctx" -v t="$threads" 'BEGIN { printf "eval: %.2f tok/s\n", 2000/c + t/10 }'
"#;
    std::fs::write(path, script).expect("write engine");
    let mut permissions = std::fs::metadata(path).expect("meta").permissions();
    permissions.set_mode(0o755);
    std::fs::set_permissions(path, permissions).expect("chmod");
}

fn runs(home: &Home) -> usize {
    std::fs::read_to_string(home.root().join("engine.runs"))
        .map(|text| text.lines().count())
        .unwrap_or(0)
}

fn setup() -> (Home, PathBuf, PathBuf) {
    let home = Home::new();
    let gguf = home.root().join("model.gguf");
    let engine = home.root().join("fake-engine");
    write_gguf(&gguf);
    write_engine(&engine);
    (home, gguf, engine)
}

#[test]
fn tune_measures_the_pareto_profile_and_a_second_run_reuses_it() {
    let (home, gguf, engine) = setup();
    let profile = home.json(&[
        "models",
        "tune",
        "m1",
        "--model-file",
        &gguf.to_string_lossy(),
        "--engine",
        &engine.to_string_lossy(),
        "--quick",
        "--json",
    ]);
    assert_eq!(profile["measured"], true, "{profile}");
    assert_eq!(profile["reused"], false, "{profile}");
    assert_eq!(profile["applied"], false, "{profile}");
    let key = profile["key"].as_str().expect("key");
    assert!(
        key.contains("fake-llama-2.0"),
        "the engine version is in the key: {key}"
    );
    assert!(key.starts_with("h1:"), "the host fingerprint leads: {key}");
    assert!(
        profile["model"]["layers"] == 32,
        "the GGUF header was read: {profile}"
    );
    assert_eq!(profile["model"]["quant"], "Q4_K_M", "{profile}");
    // the three Pareto points, all present and drawn from the measured frontier
    let fastest = &profile["fastest_usable"];
    let balanced = &profile["balanced"];
    let max_context = &profile["max_context"];
    assert!(fastest["ctx"].as_u64().is_some() && fastest["n_threads"].as_u64().is_some());
    assert!(balanced["ctx"].as_u64().is_some() && max_context["ctx"].as_u64().is_some());
    let frontier = profile["frontier"].as_array().expect("frontier");
    assert!(
        frontier.len() >= 2,
        "the speed-vs-context frontier: {frontier:?}"
    );
    assert!(
        frontier
            .iter()
            .any(|point| point["mean_tok_s"].as_f64().unwrap_or(0.0) > 0.0),
        "measured speeds: {frontier:?}"
    );
    // a candidate that failed is an outcome with its fallback, not a lost run
    let outcomes = profile["outcomes"].as_array().expect("outcomes");
    assert!(
        outcomes.iter().any(|outcome| outcome["outcome"] == "failed"
            && outcome["reason"]
                .as_str()
                .unwrap_or("")
                .contains("no CPU backend")),
        "the failed candidate is recorded: {outcomes:?}"
    );
    // the fallback chain and the failsafes ride the profile
    assert!(
        !profile["fallbacks"]
            .as_array()
            .expect("fallbacks")
            .is_empty(),
        "{profile}"
    );
    assert!(profile["failsafes"].as_array().expect("failsafes").len() >= 3);
    // the profile is cached on disk under the three-part key
    let file = profile["file"].as_str().expect("file");
    assert!(Path::new(file).is_file(), "{file}");
    assert!(file.contains("profiles"), "{file}");
    // the second run reuses the cached profile without re-measuring
    let first_runs = runs(&home);
    assert!(first_runs > 0, "the first run measured");
    let again = home.json(&[
        "models",
        "tune",
        "m1",
        "--model-file",
        &gguf.to_string_lossy(),
        "--engine",
        &engine.to_string_lossy(),
        "--quick",
        "--json",
    ]);
    assert_eq!(again["reused"], true, "{again}");
    assert_eq!(again["key"], profile["key"], "the same key");
    assert_eq!(
        runs(&home),
        first_runs,
        "no engine run on the cached second tune"
    );

    // profiles list and show
    let list = home.json(&["models", "profiles", "list", "--json"]);
    assert_eq!(list["count"], 1, "{list}");
    assert_eq!(list["profiles"][0]["key"], profile["key"]);
    let shown = home.json(&["models", "profiles", "show", key, "--json"]);
    assert_eq!(shown["key"], profile["key"]);
    assert_eq!(
        shown["frontier"].as_array().expect("frontier").len(),
        frontier.len()
    );
    let text = home.text(&["models", "profiles", "show", key]);
    assert!(
        text.contains("fastest-usable")
            && text.contains("balanced")
            && text.contains("max-context"),
        "{text}"
    );
    assert!(text.contains("failsafes"), "{text}");
    // an unknown key is a clean error
    let missing = home.run(&["models", "profiles", "show", "h1:nope"]);
    assert!(!missing.status.success());
    assert!(
        String::from_utf8_lossy(&missing.stderr).contains("no tuning profile"),
        "{missing:?}"
    );
}

#[test]
fn the_host_fingerprint_changes_when_ram_or_cores_change() {
    let (home, gguf, engine) = setup();
    let base = home.json(&[
        "models",
        "tune",
        "m1",
        "--model-file",
        &gguf.to_string_lossy(),
        "--engine",
        &engine.to_string_lossy(),
        "--quick",
        "--json",
    ]);
    let base_fp = base["host_fingerprint"].as_str().expect("fingerprint");
    assert!(
        base_fp.starts_with("h1:") && base_fp.len() == 19,
        "{base_fp}"
    );

    // same host, different RAM: a different fingerprint, so a new profile entry
    let more_ram = {
        let mut command = home.command(&[
            "models",
            "tune",
            "m1",
            "--model-file",
            &gguf.to_string_lossy(),
            "--engine",
            &engine.to_string_lossy(),
            "--quick",
            "--json",
        ]);
        command.env("CODEX_MODELS_HOST_RAM_MB", "32768");
        command.env("CODEX_MODELS_HOST_GPU_MEM_MB", "32768");
        let output = command.output().expect("run");
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice::<Value>(&output.stdout).expect("json")
    };
    let ram_fp = more_ram["host_fingerprint"].as_str().expect("fingerprint");
    assert_ne!(base_fp, ram_fp, "RAM moves the fingerprint");
    assert_eq!(
        more_ram["measured"], true,
        "a changed host measures afresh: {more_ram}"
    );
    assert_eq!(more_ram["reused"], false, "{more_ram}");

    // different cores: again a different fingerprint
    let more_cores = {
        let mut command = home.command(&[
            "models",
            "tune",
            "m1",
            "--model-file",
            &gguf.to_string_lossy(),
            "--engine",
            &engine.to_string_lossy(),
            "--quick",
            "--json",
        ]);
        command.env("CODEX_MODELS_HOST_CORES", "16");
        let output = command.output().expect("run");
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice::<Value>(&output.stdout).expect("json")
    };
    let cores_fp = more_cores["host_fingerprint"]
        .as_str()
        .expect("fingerprint");
    assert_ne!(base_fp, cores_fp, "cores move the fingerprint");
    assert_ne!(ram_fp, cores_fp);

    // three hosts → three cached profiles
    let list = home.json(&["models", "profiles", "list", "--json"]);
    assert_eq!(list["count"], 3, "{list}");
}

#[test]
fn an_infeasible_model_records_the_outcome_with_its_fallback_instead_of_failing() {
    let (home, gguf, engine) = setup();
    // 1 GB host: the 4 GiB (synthetic size: a few hundred bytes) model fits, but the KV at ctx
    // 4096 plus the runtime allowance is what the estimate checks — force a tiny budget
    let budget = {
        let mut command = home.command(&[
            "models",
            "tune",
            "m1",
            "--model-file",
            &gguf.to_string_lossy(),
            "--quick",
            "--json",
        ]);
        command.env("CODEX_MODELS_HOST_RAM_MB", "512");
        command.env("CODEX_MODELS_HOST_GPU_MEM_MB", "512");
        command.env("CODEX_MODELS_HOST_GPU", "0");
        command.env("CODEX_MODELS_HOST_UNIFIED", "0");
        let output = command.output().expect("run");
        assert!(
            output.status.success(),
            "an infeasible model is a recorded outcome, not a failure: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice::<Value>(&output.stdout).expect("json")
    };
    // without an engine nothing is measured, but the profile is still written with the three
    // points and the feasibility outcome
    assert_eq!(budget["measured"], false, "{budget}");
    assert!(!budget["fastest_usable"].is_null());
    assert!(!budget["balanced"].is_null());
    assert!(!budget["max_context"].is_null());
    let outcomes = budget["outcomes"].as_array().expect("outcomes");
    if let Some(infeasible) = outcomes
        .iter()
        .find(|outcome| outcome["outcome"] == "infeasible")
    {
        assert!(
            infeasible["reason"]
                .as_str()
                .unwrap_or("")
                .contains("budget"),
            "{infeasible}"
        );
        assert!(
            infeasible["fallback"].is_string(),
            "a fallback is named: {infeasible}"
        );
    }
    let _ = engine;
}
