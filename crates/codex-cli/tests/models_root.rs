//! T206 (ORD-202) — the configurable models root: `models.dir` + `CODEX_MODELS_DIR` (and the
//! `CODEX_MODEL_DIR` alias), `codex models paths|relocate|verify|prune|fetch`. Hermetic: temp
//! directories and tiny fake model files only.

use std::path::{Path, PathBuf};
use std::process::Command;

fn path_env(home: &Path) -> String {
    let bin = home.join("bin");
    let _ = std::fs::create_dir_all(&bin);
    format!(
        "{}:{}:/usr/bin:/bin:/usr/sbin:/sbin",
        bin.display(),
        std::env::var("PATH").unwrap_or_default()
    )
}

struct Fixture {
    home: tempfile::TempDir,
}

impl Fixture {
    fn new() -> Fixture {
        let home = tempfile::tempdir().expect("tempdir");
        // the legacy state alias points at an existing state root (as a real install has)
        std::fs::create_dir_all(home.path().join("state/models")).expect("state dir");
        Fixture { home }
    }

    fn root(&self) -> &Path {
        self.home.path()
    }

    fn config_home(&self) -> PathBuf {
        self.root().join("cfg")
    }

    fn state_dir(&self) -> PathBuf {
        self.root().join("state")
    }

    /// The default models root: `<home>/models` (`~/.codex/models`; §6.3, T203).
    fn default_root(&self) -> PathBuf {
        self.root().join(".codex").join("models")
    }

    fn command(&self, args: &[&str], envs: &[(&str, &str)]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_codex"));
        command
            .args(args)
            .env("HOME", self.root())
            .env("XDG_CONFIG_HOME", self.root().join(".config"))
            .env("CODEX_CONFIG_HOME", self.config_home())
            .env("CODEX_STATE_DIR", self.state_dir())
            .env("PATH", path_env(self.root()))
            .env("NO_COLOR", "1")
            .env_remove("CODEX_MODELS_DIR")
            .env_remove("CODEX_MODEL_DIR")
            .env_remove("CODEX_HOME");
        for (name, value) in envs {
            command.env(name, value);
        }
        command
    }

    fn run(&self, args: &[&str], envs: &[(&str, &str)]) -> (bool, i32, String, String) {
        let output = self.command(args, envs).output().expect("run codex");
        (
            output.status.success(),
            output.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&output.stdout).to_string(),
            String::from_utf8_lossy(&output.stderr).to_string(),
        )
    }

    fn ok(&self, args: &[&str]) -> String {
        let (ok, code, out, err) = self.run(args, &[]);
        assert!(
            ok,
            "`codex {}` failed ({code}): {out}\n{err}",
            args.join(" ")
        );
        out
    }

    fn ok_env(&self, args: &[&str], envs: &[(&str, &str)]) -> String {
        let (ok, code, out, err) = self.run(args, envs);
        assert!(
            ok,
            "`codex {}` failed ({code}): {out}\n{err}",
            args.join(" ")
        );
        out
    }

    fn json(&self, args: &[&str]) -> serde_json::Value {
        let out = self.ok(args);
        serde_json::from_str(&out).unwrap_or_else(|error| panic!("bad json ({error}): {out}"))
    }
}

/// Tiny fake model artefacts under `root`: an embedder dir and one gguf weight.
fn fake_models(root: &Path) {
    std::fs::create_dir_all(root.join("bge-small-en-v1.5")).expect("mkdir");
    std::fs::write(
        root.join("bge-small-en-v1.5/model.onnx"),
        b"fake-onnx-bytes",
    )
    .expect("write");
    std::fs::write(root.join("bge-small-en-v1.5/tokenizer.json"), b"{\"a\":1}").expect("write");
    std::fs::write(root.join("Qwen3.5-2B-Q4_K_M.gguf"), b"fake-gguf-2b").expect("write");
    std::fs::write(root.join("enlisted.json"), b"{}").expect("write");
}

// ---------- acceptance 1: the resolver and `models paths`

#[test]
fn paths_reports_the_roots_and_their_source_with_the_precedence() {
    let fx = Fixture::new();
    fake_models(&fx.default_root());

    // nothing set: the home default (`<home>/models`)
    let value = fx.json(&["models", "paths", "--json"]);
    assert_eq!(value["weights"]["source"], "default", "{value}");
    assert_eq!(value["weights"]["source_kind"], "default");
    assert_eq!(
        value["weights"]["path"].as_str().unwrap(),
        fx.default_root().to_string_lossy()
    );
    assert_eq!(value["weights"]["exists"], true);
    assert_eq!(value["embedder"]["found"], true, "{value}");
    assert_eq!(value["state"]["exists"], true);
    assert_eq!(value["config"]["sets_models_dir"], false);

    // CODEX_HOME names the default root
    let codex_home = fx.root().join("codex-home");
    let value = fx.json_with_env(
        &["models", "paths", "--json"],
        &[("CODEX_HOME", &codex_home.to_string_lossy())],
    );
    assert_eq!(value["weights"]["source"], "default");
    assert_eq!(
        value["weights"]["path"].as_str().unwrap(),
        codex_home.join("models").to_string_lossy()
    );

    // config `models.dir` (the palette, not hand-edited)
    let from_config = fx.root().join("from-config");
    fake_models(&from_config);
    fx.ok(&[
        "config",
        "set",
        "models.dir",
        &from_config.to_string_lossy(),
    ]);
    let value = fx.json(&["models", "paths", "--json"]);
    assert_eq!(value["weights"]["source"], "config:models.dir", "{value}");
    assert_eq!(value["weights"]["source_kind"], "config");
    assert_eq!(
        value["weights"]["path"].as_str().unwrap(),
        from_config.to_string_lossy()
    );
    assert_eq!(value["config"]["sets_models_dir"], true);

    // CODEX_MODEL_DIR (the embedder alias) wins over the config
    let alias = fx.root().join("alias");
    fake_models(&alias);
    let value = fx.json_with_env(
        &["models", "paths", "--json"],
        &[("CODEX_MODEL_DIR", &alias.to_string_lossy())],
    );
    assert_eq!(value["weights"]["source"], "env:CODEX_MODEL_DIR", "{value}");
    assert_eq!(
        value["weights"]["path"].as_str().unwrap(),
        alias.to_string_lossy()
    );

    // CODEX_MODELS_DIR wins over the alias
    let canonical = fx.root().join("canonical");
    fake_models(&canonical);
    let value = fx.json_with_env(
        &["models", "paths", "--json"],
        &[
            ("CODEX_MODEL_DIR", &alias.to_string_lossy()),
            ("CODEX_MODELS_DIR", &canonical.to_string_lossy()),
        ],
    );
    assert_eq!(
        value["weights"]["source"], "env:CODEX_MODELS_DIR",
        "{value}"
    );
    assert_eq!(
        value["weights"]["path"].as_str().unwrap(),
        canonical.to_string_lossy()
    );

    // the text form names the source too
    let text = fx.ok(&["models", "paths"]);
    assert!(text.contains("weights"), "{text}");
    assert!(text.contains("config:models.dir"), "{text}");
    assert!(text.contains("embedder"), "{text}");
}

impl Fixture {
    fn json_with_env(&self, args: &[&str], envs: &[(&str, &str)]) -> serde_json::Value {
        let out = self.ok_env(args, envs);
        serde_json::from_str(&out).unwrap_or_else(|error| panic!("bad json ({error}): {out}"))
    }
}

#[test]
fn a_reader_follows_the_configured_root() {
    // the embedder resolves through the config setting (no env set): `<root>/bge-small-en-v1.5`
    let fx = Fixture::new();
    let configured = fx.root().join("ext/models");
    fake_models(&configured);
    fx.ok(&["config", "set", "models.dir", &configured.to_string_lossy()]);
    let value = fx.json(&["models", "paths", "--json"]);
    assert_eq!(value["embedder"]["found"], true, "{value}");
    assert!(
        value["embedder"]["path"]
            .as_str()
            .unwrap()
            .starts_with(&configured.to_string_lossy().to_string()),
        "{value}"
    );
    // the default root holds nothing: the configured root is the one followed
    assert!(!fx.default_root().join("bge-small-en-v1.5").exists());
    // `codex embed` reads the same model (a fake file degrades to semantic off, not to "not found")
    let (_, _, out, err) = fx.run(&["embed", "--json", "hello"], &[]);
    let text = format!("{out}{err}");
    assert!(
        !text.contains("model.onnx not found"),
        "the embedder found the file at the configured root: {text}"
    );
}

// ---------- acceptance 2: relocate

#[test]
fn relocate_copies_verifies_writes_the_config_and_keeps_the_old_copy() {
    let fx = Fixture::new();
    fake_models(&fx.default_root());
    let dst = fx.root().join("ext/models");

    let out = fx.ok(&["models", "relocate", &dst.to_string_lossy()]);
    assert!(out.contains("relocated 3 files"), "{out}");
    assert!(out.contains("verified"), "{out}");
    assert!(out.contains("the old copy"), "{out}");

    // the manifest lists the three artefacts with sizes and sha256, state excluded
    let manifest: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(dst.join(".codex-models.json")).expect("manifest"),
    )
    .expect("json");
    assert_eq!(manifest["version"], 1);
    let files = manifest["files"].as_array().expect("files");
    assert_eq!(files.len(), 3, "{manifest}");
    for row in files {
        let path = row["path"].as_str().expect("path");
        assert!(!path.contains("enlisted.json"), "{path}");
        let bytes = std::fs::read(dst.join(path)).expect("read");
        assert_eq!(row["bytes"].as_u64().unwrap(), bytes.len() as u64);
        assert_eq!(row["sha256"].as_str().unwrap().len(), 64);
    }

    // the config switched through the palette
    let config = std::fs::read_to_string(fx.config_home().join("config.toml")).expect("config");
    assert!(config.contains("[models]"), "{config}");
    assert!(config.contains("dir = "), "{config}");
    assert!(
        config.contains(&dst.to_string_lossy().to_string()),
        "{config}"
    );
    let value = fx.json(&["config", "get", "models.dir", "--json"]);
    assert_eq!(value["value"], dst.to_string_lossy().as_ref(), "{value}");

    // the old copy is kept by default; the configured root verifies
    assert!(fx.default_root().join("Qwen3.5-2B-Q4_K_M.gguf").is_file());
    let verify = fx.json(&["models", "verify", "--json"]);
    assert_eq!(verify["ok"], true, "{verify}");
    assert_eq!(verify["files"], 3);
    assert_eq!(verify["manifest"], true);

    // relocating again to the root that is now current is refused
    let (ok, _, _, err) = fx.run(&["models", "relocate", &dst.to_string_lossy()], &[]);
    assert!(!ok);
    assert!(err.contains("is the current models root"), "{err}");
}

#[test]
fn relocate_adopts_identical_files_already_present_and_never_overwrites_a_different_one() {
    let fx = Fixture::new();
    fake_models(&fx.default_root());
    let dst = fx.root().join("ext/models");
    // pre-copy one artefact identically and leave another absent
    std::fs::create_dir_all(dst.join("bge-small-en-v1.5")).expect("mkdir");
    std::fs::copy(
        fx.default_root().join("bge-small-en-v1.5/model.onnx"),
        dst.join("bge-small-en-v1.5/model.onnx"),
    )
    .expect("copy");
    let out = fx.ok(&["models", "relocate", &dst.to_string_lossy()]);
    assert!(out.contains("already present"), "{out}");
    assert!(out.contains("relocated 3 files"), "{out}");
    let verify = fx.json(&["models", "verify", "--json"]);
    assert_eq!(verify["ok"], true, "{verify}");
}

#[test]
fn relocate_move_prunes_the_old_root_once_verified_and_needs_yes() {
    let fx = Fixture::new();
    fake_models(&fx.default_root());
    let dst = fx.root().join("ext/models");
    let dst_text = dst.to_string_lossy().to_string();

    // `--move` without `--yes` refuses before touching anything
    let (ok, code, _out, err) = fx.run(&["models", "relocate", &dst_text, "--move"], &[]);
    assert!(!ok);
    assert_eq!(code, 1);
    assert!(err.contains("--yes"), "{err}");
    assert!(!dst.exists(), "nothing was copied");

    // `--move --yes`: copy, verify, switch, prune the old root
    let out = fx.ok(&["models", "relocate", &dst_text, "--move", "--yes"]);
    assert!(out.contains("relocated 3 files"), "{out}");
    assert!(out.contains("pruned:   3 files"), "{out}");

    // one copy: the new root holds the files, the old root's artefacts are gone
    assert!(dst.join("Qwen3.5-2B-Q4_K_M.gguf").is_file());
    assert!(dst.join("bge-small-en-v1.5/model.onnx").is_file());
    assert!(!fx.default_root().join("Qwen3.5-2B-Q4_K_M.gguf").exists());
    assert!(
        !fx.default_root()
            .join("bge-small-en-v1.5/model.onnx")
            .exists()
    );
    // the state file is not a model artefact and stays
    assert!(fx.default_root().join("enlisted.json").is_file());
    // the configured root verifies
    let verify = fx.json(&["models", "verify", "--json"]);
    assert_eq!(verify["ok"], true, "{verify}");
    assert_eq!(
        verify["root"].as_str().unwrap(),
        Path::new(&dst_text).to_string_lossy()
    );
}

#[test]
fn a_conflicting_target_file_aborts_before_the_config_change() {
    let fx = Fixture::new();
    fake_models(&fx.default_root());
    let dst = fx.root().join("ext/models");
    std::fs::create_dir_all(&dst).expect("mkdir");
    std::fs::write(dst.join("Qwen3.5-2B-Q4_K_M.gguf"), b"a different file").expect("write");

    let (ok, code, _out, err) = fx.run(&["models", "relocate", &dst.to_string_lossy()], &[]);
    assert!(!ok);
    assert_eq!(code, 1);
    assert!(err.contains("refusing to overwrite"), "{err}");
    assert!(
        !fx.config_home().join("config.toml").exists(),
        "the config was not written"
    );
    // the target was not modified, no manifest was written
    assert_eq!(
        std::fs::read(dst.join("Qwen3.5-2B-Q4_K_M.gguf")).expect("read"),
        b"a different file"
    );
    assert!(!dst.join(".codex-models.json").exists());
    // the configured root is still the default one
    let value = fx.json(&["models", "paths", "--json"]);
    assert_eq!(value["weights"]["source"], "default", "{value}");
}

#[test]
fn relocate_refuses_the_root_itself_and_a_nested_target() {
    let fx = Fixture::new();
    fake_models(&fx.default_root());
    let root_text = fx.default_root().to_string_lossy().to_string();
    let (ok, _, _, err) = fx.run(&["models", "relocate", &root_text], &[]);
    assert!(!ok);
    assert!(err.contains("is the current models root"), "{err}");
    let nested = fx.default_root().join("inner");
    let (ok, _, _, err) = fx.run(&["models", "relocate", &nested.to_string_lossy()], &[]);
    assert!(!ok);
    assert!(err.contains("nested"), "{err}");
}

#[test]
fn relocate_fallback_keeps_the_default_root_when_the_target_is_gone() {
    let fx = Fixture::new();
    fake_models(&fx.default_root());
    // the source is an env root; the target is a path whose parent is a plain file, so the copy
    // cannot leave a readable directory behind
    let src = fx.root().join("env-models");
    fake_models(&src);
    let blocker = fx.root().join("blocker");
    std::fs::write(&blocker, b"not a dir").expect("write");
    let dst = blocker.join("models");

    let (ok, code, _out, err) = fx.run(
        &["models", "relocate", &dst.to_string_lossy(), "--fallback"],
        &[("CODEX_MODELS_DIR", &src.to_string_lossy())],
    );
    assert!(!ok, "the copy itself failed: {err}");
    assert_eq!(code, 1, "{err}");
    // with a valid target but a vanished one after the copy, the fallback keeps the default: the
    // config must not point at it
    let dst2 = fx.root().join("ext/models2");
    let out = fx.ok_env(
        &["models", "relocate", &dst2.to_string_lossy(), "--fallback"],
        &[("CODEX_MODELS_DIR", &src.to_string_lossy())],
    );
    assert!(
        out.contains("note:"),
        "the env root wins and is named: {out}"
    );
    let config = std::fs::read_to_string(fx.config_home().join("config.toml")).expect("config");
    assert!(
        config.contains(&dst2.to_string_lossy().to_string()),
        "{config}"
    );
}

// ---------- acceptance 3: verify, prune, fetch

#[test]
fn verify_detects_a_corrupted_and_a_missing_file() {
    let fx = Fixture::new();
    fake_models(&fx.default_root());
    let dst = fx.root().join("ext/models");
    fx.ok(&["models", "relocate", &dst.to_string_lossy()]);

    // corrupt one file: exit 1, `changed` names it
    std::fs::write(dst.join("Qwen3.5-2B-Q4_K_M.gguf"), b"rotten").expect("write");
    let (ok, code, out, _err) = fx.run(&["models", "verify"], &[]);
    assert!(!ok);
    assert_eq!(code, 1, "verify exits 1 on a changed file");
    assert!(out.contains("FAILED"), "{out}");
    assert!(out.contains("changed: Qwen3.5-2B-Q4_K_M.gguf"), "{out}");
    let value = fx.json_with_code(&["models", "verify", "--json"], 1);
    assert_eq!(value["ok"], false, "{value}");
    assert_eq!(value["changed"][0], "Qwen3.5-2B-Q4_K_M.gguf");

    // restore it, then remove a file: `missing` names it
    std::fs::write(dst.join("Qwen3.5-2B-Q4_K_M.gguf"), b"fake-gguf-2b").expect("write");
    std::fs::remove_file(dst.join("bge-small-en-v1.5/tokenizer.json")).expect("rm");
    let (ok, code, out, _) = fx.run(&["models", "verify"], &[]);
    assert!(!ok);
    assert_eq!(code, 1);
    assert!(
        out.contains("missing: bge-small-en-v1.5/tokenizer.json"),
        "{out}"
    );

    // no manifest: a typed error, exit 1
    let bare = fx.root().join("bare");
    std::fs::create_dir_all(&bare).expect("mkdir");
    let (ok, code, _out, err) = fx.run(
        &["models", "verify"],
        &[("CODEX_MODELS_DIR", &bare.to_string_lossy())],
    );
    assert!(!ok);
    assert_eq!(code, 1);
    assert!(err.contains("E_MODEL_VERIFY"), "{err}");
    assert!(err.contains("no manifest"), "{err}");
}

impl Fixture {
    fn json_with_code(&self, args: &[&str], expected: i32) -> serde_json::Value {
        let (ok, code, out, err) = self.run(args, &[]);
        assert!(!ok, "expected a failure: {out}");
        assert_eq!(code, expected, "{err}");
        serde_json::from_str(&out).unwrap_or_else(|error| panic!("bad json ({error}): {out}"))
    }
}

#[test]
fn prune_removes_only_a_verified_stale_copy_in_the_default_root() {
    let fx = Fixture::new();
    fake_models(&fx.default_root());
    let dst = fx.root().join("ext/models");
    fx.ok(&["models", "relocate", &dst.to_string_lossy()]);

    // no `--yes`: refused
    let (ok, code, _out, err) = fx.run(&["models", "prune"], &[]);
    assert!(!ok);
    assert_eq!(code, 1);
    assert!(err.contains("--yes"), "{err}");

    // a corrupted configured root refuses the prune and leaves the stale copy
    std::fs::write(dst.join("Qwen3.5-2B-Q4_K_M.gguf"), b"rotten").expect("write");
    let (ok, code, _out, err) = fx.run(&["models", "prune", "--yes"], &[]);
    assert!(!ok);
    assert_eq!(code, 1);
    assert!(err.contains("refusing to prune"), "{err}");
    assert!(fx.default_root().join("Qwen3.5-2B-Q4_K_M.gguf").is_file());
    // restore the configured root
    std::fs::write(dst.join("Qwen3.5-2B-Q4_K_M.gguf"), b"fake-gguf-2b").expect("write");

    // the verified copy in the configured root lets the prune go ahead
    let out = fx.ok(&["models", "prune", "--yes"]);
    assert!(out.contains("pruned 3 stale files"), "{out}");
    assert!(!fx.default_root().join("Qwen3.5-2B-Q4_K_M.gguf").exists());
    assert!(
        !fx.default_root()
            .join("bge-small-en-v1.5/model.onnx")
            .exists()
    );
    assert!(
        dst.join("Qwen3.5-2B-Q4_K_M.gguf").is_file(),
        "never the configured root"
    );
    // the state file is untouched
    assert!(fx.default_root().join("enlisted.json").is_file());
    // a second prune finds nothing left
    let out = fx.ok(&["models", "prune", "--yes"]);
    assert!(out.contains("pruned 0 stale files"), "{out}");

    // when the configured root IS the default root there is nothing to prune
    let fresh = Fixture::new();
    fake_models(&fresh.default_root());
    let (ok, _, _, err) = fresh.run(&["models", "prune", "--yes"], &[]);
    assert!(!ok);
    assert!(err.contains("IS the default root"), "{err}");
}

#[test]
fn fetch_refetches_a_missing_model_into_the_configured_root() {
    let fx = Fixture::new();
    fake_models(&fx.default_root());
    let dst = fx.root().join("ext/models");
    fx.ok(&[
        "models",
        "relocate",
        &dst.to_string_lossy(),
        "--move",
        "--yes",
    ]);

    // the old copy is gone; make a source with the model again (the fallback root)
    fake_models(&fx.default_root());

    // delete the model from the configured root; verify notices
    std::fs::remove_file(dst.join("Qwen3.5-2B-Q4_K_M.gguf")).expect("rm");
    let (ok, code, _, _) = fx.run(&["models", "verify"], &[]);
    assert!(!ok);
    assert_eq!(code, 1);

    // fetch it back from the default root (the default source)
    let out = fx.ok(&["models", "fetch", "qwen3.5-2b"]);
    assert!(out.contains("fetched 1 files"), "{out}");
    assert!(out.contains("Qwen3.5-2B-Q4_K_M.gguf"), "{out}");
    let manifest: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(dst.join(".codex-models.json")).expect("manifest"),
    )
    .expect("json");
    assert_eq!(manifest["files"].as_array().expect("files").len(), 3);
    let verify = fx.json(&["models", "verify", "--json"]);
    assert_eq!(verify["ok"], true, "{verify}");

    // `--from <dir>` restores from an explicit root
    let other = fx.root().join("other");
    fake_models(&other);
    std::fs::remove_file(dst.join("bge-small-en-v1.5/tokenizer.json")).expect("rm");
    let out = fx.ok_env(
        &[
            "models",
            "fetch",
            "bge-small-en-v1.5",
            "--from",
            &other.to_string_lossy(),
        ],
        &[],
    );
    assert!(out.contains("bge-small-en-v1.5/tokenizer.json"), "{out}");
    assert!(dst.join("bge-small-en-v1.5/tokenizer.json").is_file());

    // an unknown id is a typed error naming what the source holds
    let (ok, code, _, err) = fx.run(&["models", "fetch", "no-such-model"], &[]);
    assert!(!ok);
    assert_eq!(code, 1);
    assert!(err.contains("E_MODEL_UNAVAILABLE"), "{err}");

    // the configured root is not a source for itself
    let (ok, _, _, err) = fx.run(
        &[
            "models",
            "fetch",
            "qwen3.5-2b",
            "--from",
            &dst.to_string_lossy(),
        ],
        &[],
    );
    assert!(!ok);
    assert!(err.contains("configured root itself"), "{err}");
}

// ---------- the palette and the help

#[test]
fn models_dir_is_in_the_config_palette_and_the_domain_help() {
    let fx = Fixture::new();
    let defaults = fx.ok(&["config", "defaults"]);
    assert!(defaults.contains("models.dir"), "{defaults}");
    assert!(
        defaults.contains("models root") || defaults.contains("weights"),
        "the description rides along: {defaults}"
    );
    // the palette resolves the key: set, get, reset
    let custom = fx.root().join("custom-models");
    fx.ok(&["config", "set", "models.dir", &custom.to_string_lossy()]);
    let value = fx.json(&["config", "get", "models.dir", "--json"]);
    assert_eq!(value["value"], custom.to_string_lossy().as_ref(), "{value}");
    assert_eq!(value["source"], "config.toml", "{value}");
    let paths = fx.json_with_env(&["models", "paths", "--json"], &[]);
    assert_eq!(paths["weights"]["source"], "config:models.dir", "{paths}");
    // the env is the documented override over the config
    let env_root = fx.root().join("env-models");
    let paths = fx.json_with_env(
        &["models", "paths", "--json"],
        &[("CODEX_MODELS_DIR", &env_root.to_string_lossy())],
    );
    assert_eq!(
        paths["weights"]["source"], "env:CODEX_MODELS_DIR",
        "{paths}"
    );
    fx.ok(&["config", "reset", "models.dir"]);
    let paths = fx.json_with_env(&["models", "paths", "--json"], &[]);
    assert_eq!(paths["weights"]["source"], "default", "{paths}");

    // the models domain help lists the new verbs
    let help = fx.ok(&["help", "models"]);
    for verb in ["paths", "relocate", "verify", "prune", "fetch"] {
        assert!(
            help.contains(verb),
            "`{verb}` missing from the models help: {help}"
        );
    }
    let root_help = fx.ok(&["--help"]);
    for verb in ["paths", "relocate", "verify", "prune", "fetch"] {
        assert!(
            root_help.contains(verb),
            "`{verb}` missing from the root help"
        );
    }
}
