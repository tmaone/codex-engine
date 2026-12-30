//! T123 `codex recall` end-to-end with a temporary HOME/XDG/`CODEX_CACHE_DIR`: rebuild then
//! recall (JSON and table), literal path, fuzzy typo vs lexical override, collapse `more`, no
//! results note, absent index, semantic route refusal and planted-secret exclusion.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;
use tempfile::TempDir;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_codex")
}

fn runtime_secret() -> String {
    format!("sk-{}", "C3".repeat(12))
}

struct Fixture {
    dir: TempDir,
    home: PathBuf,
    cache: PathBuf,
    config_home: PathBuf,
    bin_dir: PathBuf,
    fish_config: PathBuf,
    secret: String,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let home = dir.path().join("home");
        let cache = dir.path().join("cache");
        let config_home = dir.path().join("codex-config");
        let bin_dir = dir.path().join("bin");
        let fish_dir = home.join(".config").join("fish");
        fs::create_dir_all(&fish_dir).expect("fish dirs");
        fs::create_dir_all(config_home.join("fn").join("files")).expect("fn dirs");
        fs::create_dir_all(&bin_dir).expect("bin dir");
        let fish_config = fish_dir.join("config.fish");
        let secret = runtime_secret();
        let mut body = String::from("set -gx PATH /usr/local/bin /usr/bin\n");
        body.push_str("set -gx WORKER_PROCESSES 4\n");
        for index in 1..=5 {
            body.push_str(&format!("set -gx CASCADE_{index} cascade\n"));
        }
        body.push_str(&format!("set -gx OPENAI_API_KEY {secret}\n"));
        fs::write(&fish_config, body).expect("write config.fish");
        write_executable(&bin_dir.join("git"));
        write_executable(&bin_dir.join("ls"));
        Self {
            dir,
            home,
            cache,
            config_home,
            bin_dir,
            fish_config,
            secret,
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
            .output()
            .expect("run codex")
    }

    fn rebuild(&self) {
        let output = self.codex(&["index", "rebuild", "--json"]);
        assert_eq!(
            output.status.code(),
            Some(0),
            "rebuild failed: {}",
            stderr_of(&output)
        );
    }

    fn config_cell(&self, suffix: &str) -> String {
        format!("config.\"{}\".{suffix}", self.fish_config.display())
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
fn recall_before_rebuild_is_not_found_and_semantic_is_validation() {
    let fixture = Fixture::new();
    let missing = fixture.codex(&["recall", "worker_processes"]);
    assert_eq!(missing.status.code(), Some(1), "output: {missing:?}");
    assert!(stdout_of(&missing).is_empty());
    let stderr = stderr_of(&missing);
    assert!(stderr.contains("E_NOT_FOUND"), "stderr: {stderr}");
    assert!(stderr.contains("codex index rebuild"), "stderr: {stderr}");

    let semantic = fixture.codex(&["recall", "anything", "--route", "semantic"]);
    assert_eq!(semantic.status.code(), Some(1), "output: {semantic:?}");
    assert!(stdout_of(&semantic).is_empty());
    let stderr = stderr_of(&semantic);
    assert!(stderr.contains("E_VALIDATION"), "stderr: {stderr}");
    assert!(
        stderr.contains("semantic route is not enabled"),
        "stderr: {stderr}"
    );
}

#[test]
fn recall_json_and_table_surfaces_work_after_rebuild() {
    let fixture = Fixture::new();
    fixture.rebuild();

    let literal = fixture.codex(&["recall", &fixture.config_cell("PATH"), "--json"]);
    assert_eq!(
        literal.status.code(),
        Some(0),
        "stderr: {}",
        stderr_of(&literal)
    );
    let cards: Value = serde_json::from_str(&stdout_of(&literal)).expect("cards json");
    let cards = cards.as_array().expect("cards array");
    assert_eq!(cards.len(), 1);
    let card = &cards[0];
    assert_eq!(card["rank"], 1);
    assert_eq!(card["match"], "fuzzy");
    assert_eq!(card["cell_path"], fixture.config_cell("PATH"));
    assert_eq!(card["value_preview"], "[/usr/local/bin, /usr/bin]");
    assert!(card.get("more").is_none(), "more omitted when None: {card}");
    assert_eq!(card["stale"], false);
    assert!(card["hint"].as_str().expect("hint").contains("codex get "));
    assert_eq!(card["hash"].as_str().expect("hash").len(), 16);

    let table = fixture.codex(&["recall", "worker_processes"]);
    assert_eq!(
        table.status.code(),
        Some(0),
        "stderr: {}",
        stderr_of(&table)
    );
    let out = stdout_of(&table);
    let mut lines = out.lines();
    let header = lines.next().expect("header");
    for column in ["#", "match", "cell_path", "value", "source"] {
        assert!(header.contains(column), "header missing {column}: {header}");
    }
    let row = lines.next().expect("row");
    assert!(row.contains("config.fish"), "{row}");
    assert!(row.contains("WORKER_PROCESSES"), "{row}");
    assert!(row.contains("fuzzy") || row.contains("lexical"), "{row}");
}

#[test]
fn collapse_more_route_overrides_and_no_results_note() {
    let fixture = Fixture::new();
    fixture.rebuild();

    let collapse = fixture.codex(&["recall", "cascade", "--json"]);
    assert_eq!(
        collapse.status.code(),
        Some(0),
        "stderr: {}",
        stderr_of(&collapse)
    );
    let cards: Value = serde_json::from_str(&stdout_of(&collapse)).expect("cards json");
    let cards = cards.as_array().expect("cards array");
    assert_eq!(cards.len(), 1, "five cascade cells collapse: {cards:?}");
    assert_eq!(cards[0]["more"], 4);
    assert_eq!(cards[0]["match"], "fuzzy");
    assert!(
        cards[0]["cell_path"]
            .as_str()
            .expect("cell_path")
            .contains("CASCADE_")
    );

    let fuzzy = fixture.codex(&["recall", "wrker_processes", "--route", "fuzzy", "--json"]);
    assert_eq!(
        fuzzy.status.code(),
        Some(0),
        "stderr: {}",
        stderr_of(&fuzzy)
    );
    let fuzzy_cards: Value = serde_json::from_str(&stdout_of(&fuzzy)).expect("fuzzy json");
    let fuzzy_cards = fuzzy_cards.as_array().expect("fuzzy array");
    assert!(fuzzy_cards.iter().any(|card| {
        card["cell_path"]
            .as_str()
            .is_some_and(|path| path.ends_with(".WORKER_PROCESSES"))
    }));
    assert!(fuzzy_cards.iter().all(|card| card["match"] == "fuzzy"));

    let lexical = fixture.codex(&["recall", "wrker_processes", "--route", "lexical", "--json"]);
    assert_eq!(
        lexical.status.code(),
        Some(0),
        "stderr: {}",
        stderr_of(&lexical)
    );
    let lexical_stdout = stdout_of(&lexical);
    if !lexical_stdout.trim().is_empty() {
        let lexical_cards: Value = serde_json::from_str(&lexical_stdout).expect("lexical json");
        let lexical_cards = lexical_cards.as_array().expect("lexical array");
        assert!(lexical_cards.iter().all(|card| card["match"] == "lexical"));
        assert!(!lexical_cards.iter().any(|card| {
            card["cell_path"]
                .as_str()
                .is_some_and(|path| path.ends_with(".WORKER_PROCESSES"))
        }));
    }

    let no_results = fixture.codex(&["recall", "zzzzqqqq", "--route", "lexical", "--json"]);
    assert_eq!(
        no_results.status.code(),
        Some(0),
        "no-results exit: {no_results:?}"
    );
    assert!(stdout_of(&no_results).is_empty());
    assert!(
        stderr_of(&no_results).contains("no matches"),
        "stderr: {}",
        stderr_of(&no_results)
    );

    let limited = fixture.codex(&[
        "recall",
        "where does my PATH get set",
        "--limit",
        "1",
        "--json",
    ]);
    assert_eq!(
        limited.status.code(),
        Some(0),
        "stderr: {}",
        stderr_of(&limited)
    );
    let limited_cards: Value = serde_json::from_str(&stdout_of(&limited)).expect("limited json");
    assert!(limited_cards.as_array().expect("array").len() <= 1);

    // A flag-shaped query is accepted (FlagLookup -> lexical M2 fallback), not a clap usage error.
    let flag_query = fixture.codex(&["recall", "--cask", "--route", "lexical"]);
    assert_eq!(
        flag_query.status.code(),
        Some(0),
        "flag query: {flag_query:?}"
    );
}

#[test]
fn planted_secret_is_absent_from_cli_output() {
    let fixture = Fixture::new();
    fixture.rebuild();
    let secret = &fixture.secret;

    let masked = fixture.codex(&["recall", "OPENAI", "--json"]);
    assert_eq!(
        masked.status.code(),
        Some(0),
        "stderr: {}",
        stderr_of(&masked)
    );
    let out = stdout_of(&masked);
    assert!(!out.contains(secret), "secret leaked: {out}");
    let cards: Value = serde_json::from_str(&out).expect("cards json");
    let cards = cards.as_array().expect("cards");
    let card = cards
        .iter()
        .find(|card| {
            card["cell_path"]
                .as_str()
                .is_some_and(|path| path.ends_with(".OPENAI_API_KEY"))
        })
        .expect("secret card present");
    assert_eq!(card["value_preview"], "••••••");

    let secret_query = fixture.codex(&["recall", secret, "--json"]);
    assert_eq!(
        secret_query.status.code(),
        Some(0),
        "stderr: {}",
        stderr_of(&secret_query)
    );
    assert!(stdout_of(&secret_query).is_empty());
    assert!(!stdout_of(&secret_query).contains(secret));
    assert!(stderr_of(&secret_query).contains("no matches"));
    let _ = fixture._dir_path();
}
