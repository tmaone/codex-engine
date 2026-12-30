//! T113 `codex fn list [--json]` end-to-end: table, JSON records, empty registry, bad-file
//! diagnostics and exit codes.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;
use tempfile::TempDir;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_codex")
}

struct Fixture {
    _dir: TempDir,
    config_home: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let config_home = dir.path().join("codex-home");
        std::fs::create_dir_all(config_home.join("fn")).expect("fn root");
        Self {
            _dir: dir,
            config_home,
        }
    }

    fn write_fn(&self, relative: &str, contents: &str) -> PathBuf {
        let path = self.config_home.join("fn").join(relative);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).expect("mkdir");
        }
        std::fs::write(&path, contents).expect("write fn");
        path
    }

    fn codex(&self, args: &[&str]) -> Output {
        Command::new(bin())
            .args(args)
            .env_clear()
            .env("PATH", "/bin:/usr/bin")
            .env("HOME", self._dir.path())
            .env("CODEX_CONFIG_HOME", &self.config_home)
            .output()
            .expect("run codex")
    }

    fn codex_without_config_home(&self, args: &[&str]) -> Output {
        Command::new(bin())
            .args(args)
            .env_clear()
            .env("PATH", "/bin:/usr/bin")
            .output()
            .expect("run codex")
    }
}

fn stdout_of(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).expect("utf-8 stdout")
}

fn stderr_of(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).expect("utf-8 stderr")
}

fn good_files(fixture: &Fixture) {
    fixture.write_fn(
        "files/markdowns.codex",
        "#: List markdown files\nfn files.markdowns(dir: ExistingPath{dir} = \".\") {\n  dir\n}\n",
    );
    fixture.write_fn(
        "tools/greet.codex",
        "#: Say hello\nfn tools.greet(name) {\n  \"hi \" + name\n}\n",
    );
}

const MARKDOWNS_ID: &str = "fn.user.files.markdowns";
const GREET_ID: &str = "fn.user.tools.greet";

#[test]
fn fn_list_table_sorted_by_name() {
    let fixture = Fixture::new();
    good_files(&fixture);
    let output = fixture.codex(&["fn", "list"]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr: {}",
        stderr_of(&output)
    );
    assert!(output.stderr.is_empty(), "stderr: {}", stderr_of(&output));
    let out = stdout_of(&output);
    let lines: Vec<&str> = out.lines().collect();
    assert!(lines.len() >= 3, "{out}");
    assert!(lines[0].starts_with("name"), "{out}");
    for header in ["name", "params", "source", "desc"] {
        assert!(lines[0].contains(header), "header {header} missing: {out}");
    }
    let markdowns = lines
        .iter()
        .find(|line| line.starts_with("files.markdowns"))
        .unwrap_or_else(|| panic!("missing markdowns row: {out}"));
    let greet = lines
        .iter()
        .find(|line| line.starts_with("tools.greet"))
        .unwrap_or_else(|| panic!("missing greet row: {out}"));
    assert!(out.find("files.markdowns").unwrap() < out.find("tools.greet").unwrap());
    assert!(
        markdowns.contains("dir: ExistingPath{dir} = …"),
        "{markdowns}"
    );
    assert!(
        markdowns.contains("files/markdowns.codex:2:1"),
        "{markdowns}"
    );
    assert!(markdowns.contains("List markdown files"), "{markdowns}");
    assert!(greet.contains("name: Any"), "{greet}");
    assert!(greet.contains("tools/greet.codex:2:1"), "{greet}");
    assert!(greet.contains("Say hello"), "{greet}");
}

#[test]
fn fn_list_json_array_of_records() {
    let fixture = Fixture::new();
    good_files(&fixture);
    let output = fixture.codex(&["fn", "list", "--json"]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr: {}",
        stderr_of(&output)
    );
    assert!(output.stderr.is_empty(), "stderr: {}", stderr_of(&output));
    let value: Value = serde_json::from_str(&stdout_of(&output)).expect("json");
    let array = value.as_array().expect("array");
    assert_eq!(array.len(), 2);
    assert_eq!(array[0]["id"], MARKDOWNS_ID);
    assert_eq!(array[0]["@desc"], "List markdown files");
    assert_eq!(array[0]["@kind"], "routine");
    assert_eq!(array[0]["@switches"][0]["name"], "dir");
    assert_eq!(array[0]["@switches"][0]["type"], "ExistingPath{dir}");
    assert_eq!(array[0]["@switches"][0]["default"], true);
    let source = array[0]["@source"].as_str().expect("source string");
    assert!(source.ends_with("files/markdowns.codex:2:1"), "{source}");
    assert_eq!(
        array[0]["embedding"],
        "files.markdowns — List markdown files (params: dir: ExistingPath{dir})"
    );
    assert_eq!(array[1]["id"], GREET_ID);
    assert_eq!(array[1]["@switches"][0]["type"], "Any");
    assert_eq!(array[1]["@switches"][0]["default"], false);
    assert_eq!(
        array[1]["embedding"],
        "tools.greet — Say hello (params: name: Any)"
    );
}

#[test]
fn fn_list_empty_registry_note_and_exit_zero() {
    let fixture = Fixture::new();
    let output = fixture.codex(&["fn", "list"]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr: {}",
        stderr_of(&output)
    );
    assert!(output.stderr.is_empty(), "stderr: {}", stderr_of(&output));
    assert_eq!(stdout_of(&output), "no mounted functions\n");
    let json = fixture.codex(&["fn", "list", "--json"]);
    assert_eq!(json.status.code(), Some(0));
    assert_eq!(stdout_of(&json), "no mounted functions\n");
}

#[test]
fn fn_list_bad_file_reported_on_stderr_and_exit_zero() {
    let fixture = Fixture::new();
    good_files(&fixture);
    let bad = fixture.write_fn("broken.codex", "fn files.broken( {\n  not codex\n");
    let output = fixture.codex(&["fn", "list"]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "bad file must not fail the command: {}",
        stderr_of(&output)
    );
    let out = stdout_of(&output);
    assert!(out.contains("files.markdowns"), "{out}");
    assert!(out.contains("tools.greet"), "{out}");
    assert!(!out.contains("files.broken"), "{out}");
    let err = stderr_of(&output);
    assert!(err.starts_with("warning: skipped "), "{err}");
    assert!(err.contains(&bad.display().to_string()), "{err}");
    assert!(err.lines().count() >= 1);
    // JSON mode also keeps the valid records and reports the diagnostic.
    let json = fixture.codex(&["fn", "list", "--json"]);
    assert_eq!(json.status.code(), Some(0));
    assert!(!stderr_of(&json).is_empty());
    let value: Value = serde_json::from_str(&stdout_of(&json)).expect("json");
    assert_eq!(value.as_array().expect("array").len(), 2);
}

#[test]
fn fn_list_missing_config_home_exits_one() {
    let fixture = Fixture::new();
    let output = fixture.codex_without_config_home(&["fn", "list"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(stdout_of(&output).is_empty());
    let err = stderr_of(&output);
    assert!(err.starts_with("E_VALIDATION: "), "{err}");
    assert!(err.contains("config home"), "{err}");
}

#[test]
fn fn_list_bad_subcommand_is_clap_usage_exit_two() {
    let fixture = Fixture::new();
    let output = fixture.codex(&["fn"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(!stderr_of(&output).is_empty());
    let _ = Path::new(".");
}
