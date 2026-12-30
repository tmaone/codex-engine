//! T122 `codex index rebuild|status` end-to-end with temporary HOME/XDG/CODEX_CACHE_DIR:
//! status before rebuild is E_NOT_FOUND (exit 1), rebuild --json then status --json round-trips
//! the stats and meta, and the text surfaces report the summary and metadata.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;
use tempfile::TempDir;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_codex")
}

struct Fixture {
    dir: TempDir,
    home: PathBuf,
    cache: PathBuf,
    config_home: PathBuf,
    bin_dir: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let home = dir.path().join("home");
        let cache = dir.path().join("cache");
        let config_home = dir.path().join("codex-config");
        let bin_dir = dir.path().join("bin");
        fs::create_dir_all(home.join(".config").join("fish").join("conf.d")).expect("fish dirs");
        fs::create_dir_all(config_home.join("fn").join("files")).expect("fn dirs");
        fs::create_dir_all(&bin_dir).expect("bin dir");
        fs::write(
            home.join(".config/fish/config.fish"),
            "set -gx EDITOR vim\n",
        )
        .expect("write config.fish");
        fs::write(
            home.join(".config/fish/conf.d/extra.fish"),
            "set -gx GREETING hello\n",
        )
        .expect("write conf.d");
        fs::write(
            config_home.join("fn/files/markdowns.codex"),
            "#: List markdown files\nexport fn files.markdowns(dir: ExistingPath{dir} = \".\") {\n  dir\n}\n",
        )
        .expect("write fn");
        write_executable(&bin_dir.join("git"));
        write_executable(&bin_dir.join("ls"));
        Self {
            dir,
            home,
            cache,
            config_home,
            bin_dir,
        }
    }

    fn codex(&self, args: &[&str]) -> Output {
        Command::new(bin())
            .args(args)
            .env_clear()
            .env("PATH", &self.bin_dir)
            .env("HOME", &self.home)
            .env("CODEX_CACHE_DIR", &self.cache)
            .env("CODEX_CONFIG_HOME", &self.config_home)
            .env("CODEX_TEST_VALUE", "cobalt-heron")
            .output()
            .expect("run codex")
    }

    fn _dir_path(&self) -> &Path {
        self.dir.path()
    }
}

fn write_executable(path: &Path) {
    fs::write(path, "#!/bin/sh\nexit 0\n").expect("write bin");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).expect("chmod bin");
    }
}

fn stdout_of(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).expect("utf-8 stdout")
}

fn stderr_of(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).expect("utf-8 stderr")
}

#[test]
fn status_before_rebuild_is_not_found_with_rebuild_hint() {
    let fixture = Fixture::new();
    let output = fixture.codex(&["index", "status", "--json"]);
    assert_eq!(output.status.code(), Some(1), "status: {output:?}");
    assert!(
        stdout_of(&output).is_empty(),
        "stdout: {}",
        stdout_of(&output)
    );
    let stderr = stderr_of(&output);
    assert!(stderr.contains("E_NOT_FOUND"), "stderr: {stderr}");
    assert!(
        stderr.contains("codex index rebuild"),
        "stderr must carry the rebuild hint: {stderr}"
    );
    let text = fixture.codex(&["index", "status"]);
    assert_eq!(text.status.code(), Some(1));
    assert!(stderr_of(&text).contains("E_NOT_FOUND"));
    assert!(stderr_of(&text).contains("codex index rebuild"));
}

#[test]
fn rebuild_json_then_status_json_round_trip() {
    let fixture = Fixture::new();
    let rebuild = fixture.codex(&["index", "rebuild", "--json"]);
    assert_eq!(
        rebuild.status.code(),
        Some(0),
        "stderr: {}",
        stderr_of(&rebuild)
    );
    assert!(rebuild.stderr.is_empty(), "stderr: {}", stderr_of(&rebuild));
    let stats: Value = serde_json::from_str(&stdout_of(&rebuild)).expect("stats json");
    assert_eq!(stats["nodes"], 10, "5 env + 2 bin + 2 fish + 1 fn: {stats}");
    assert_eq!(stats["secret_nodes"], 0);
    assert_eq!(stats["domains"], 4);
    assert_eq!(stats["dict_len"], 10);

    let status = fixture.codex(&["index", "status", "--json"]);
    assert_eq!(
        status.status.code(),
        Some(0),
        "stderr: {}",
        stderr_of(&status)
    );
    assert!(status.stderr.is_empty(), "stderr: {}", stderr_of(&status));
    let meta: Value = serde_json::from_str(&stdout_of(&status)).expect("meta json");
    let keys: Vec<&str> = meta
        .as_object()
        .expect("meta object")
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        keys,
        vec![
            "schema_version",
            "chunker_version",
            "embed_model",
            "built_at",
            "counts",
            "tantivy_version"
        ]
    );
    assert_eq!(meta["schema_version"], 2);
    assert_eq!(meta["chunker_version"], 1);
    assert_eq!(meta["embed_model"], Value::Null);
    assert_eq!(meta["tantivy_version"], "0.27.0");
    assert_eq!(meta["built_at"].as_str().expect("built_at").len(), 20);
    assert_eq!(meta["counts"], stats);
    assert_eq!(meta["counts"]["dict_len"], 10);

    let index_root = fixture.cache.join("index");
    assert!(index_root.join("meta.json").is_file());
    assert!(index_root.join("paths.dict").is_file());
    assert!(index_root.join("tantivy").is_dir());
}

#[test]
fn rebuild_and_status_text_surfaces() {
    let fixture = Fixture::new();
    let rebuild = fixture.codex(&["index", "rebuild"]);
    assert_eq!(
        rebuild.status.code(),
        Some(0),
        "stderr: {}",
        stderr_of(&rebuild)
    );
    let out = stdout_of(&rebuild);
    let first = out.lines().next().unwrap_or("");
    assert!(
        first.starts_with("indexed 10 nodes (0 secret) → "),
        "first line: {out}"
    );
    assert!(
        first.ends_with(&fixture.cache.join("index").display().to_string()),
        "first line: {out}"
    );
    assert!(out.contains("domains:"), "summary: {out}");
    for domain in ["bin=", "config=", "env=", "fn="] {
        assert!(out.contains(domain), "missing {domain} in: {out}");
    }

    let status = fixture.codex(&["index", "status"]);
    assert_eq!(
        status.status.code(),
        Some(0),
        "stderr: {}",
        stderr_of(&status)
    );
    let out = stdout_of(&status);
    assert!(out.contains("built_at:"), "{out}");
    assert!(out.contains("schema_version: 2"), "{out}");
    assert!(out.contains("chunker_version: 1"), "{out}");
    assert!(out.contains("tantivy_version: 0.27.0"), "{out}");
    assert!(out.contains("nodes: 10"), "{out}");
    assert!(out.contains("secret_nodes: 0"), "{out}");
    assert!(out.contains("domains: 4"), "{out}");
    assert!(out.contains("dict_len: 10"), "{out}");
    let _ = fixture._dir_path();
}
