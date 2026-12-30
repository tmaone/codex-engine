//! T136 CLI smoke: `codex switches derive/list`, `bin.rg` cells/facets, and the typed-call
//! refusal before spawn (`bin.rg(glob = 42)` → `E_TYPE`, no marker; `bin.rg(nonsense = 1)` →
//! `E_VALIDATION`, no marker; a valid typed call reaches a marker-writing fake binary).

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Command, Output};

use serde_json::Value;
use tempfile::TempDir;

const RG_HELP: &str = "\
usage: rg [OPTIONS] PATTERN [PATH...]
  -g, --glob <GLOB>            Include files matching GLOB
  -m, --max-count <NUM>        Limit matches to NUM
  --color=always|auto|never    Color mode
  --[no-]hidden                Search hidden files
  -i, --ignore-case            Ignore case
";

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_codex")
}

struct Fixture {
    _dir: TempDir,
    home: PathBuf,
    bindir: PathBuf,
    cache: PathBuf,
    corpus: PathBuf,
    marker: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let home = dir.path().to_path_buf();
        let bindir = home.join("bin");
        let cache = home.join("cache");
        let corpus = home.join("corpus");
        let marker = home.join("spawned.marker");
        fs::create_dir_all(&bindir).expect("bin");
        fs::create_dir_all(corpus.join("raw/help/rg")).expect("corpus help dir");
        fs::write(corpus.join("raw/help/rg/1.out"), RG_HELP).expect("rg help");
        let rg = bindir.join("rg");
        fs::write(
            &rg,
            "#!/bin/sh\nprintf 'ran %s\\n' \"$*\"\ntouch \"$MARKER\"\nexit 0\n",
        )
        .expect("fake rg");
        fs::set_permissions(&rg, fs::Permissions::from_mode(0o755)).expect("exec");
        Self {
            _dir: dir,
            home,
            bindir,
            cache,
            corpus,
            marker,
        }
    }

    fn codex(&self, args: &[&str]) -> Output {
        Command::new(bin())
            .args(args)
            .current_dir(&self.home)
            .env_clear()
            .env("PATH", format!("{}:/usr/bin:/bin", self.bindir.display()))
            .env("HOME", &self.home)
            .env("PWD", &self.home)
            .env("CODEX_CACHE_DIR", &self.cache)
            .env("CODEX_PROGRAMS_CORPUS", &self.corpus)
            .env("MARKER", &self.marker)
            .output()
            .expect("run codex")
    }

    fn run_script(&self, name: &str, source: &str) -> Output {
        let path = self.home.join(name);
        fs::write(&path, source).expect("script");
        self.codex(&["run", &path.to_string_lossy()])
    }
}

fn stdout_of(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).expect("stdout")
}

fn stderr_of(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).expect("stderr")
}

fn expect_ok(output: Output) -> String {
    assert!(
        output.status.success(),
        "status {:?}, stderr: {}",
        output.status.code(),
        stderr_of(&output)
    );
    stdout_of(&output)
}

fn expect_fail(output: Output) -> String {
    assert_eq!(
        output.status.code(),
        Some(1),
        "stdout: {}",
        stdout_of(&output)
    );
    stderr_of(&output)
}

fn json_of(text: &str) -> Value {
    serde_json::from_str(text).expect("json")
}

#[test]
fn switches_derive_list_and_bin_cells_facets() {
    let fixture = Fixture::new();
    let derived = json_of(&expect_ok(fixture.codex(&["switches", "derive", "--json"])));
    assert_eq!(derived["schema_version"], 1);
    assert!(
        derived["effective"]
            .as_array()
            .is_some_and(|list| list.iter().any(|v| v == "rg")),
        "{derived}"
    );
    assert_eq!(derived["bins"]["rg"]["origin"], "parsed");
    let cache = fixture.cache.join("switches.json");
    assert!(cache.is_file());
    assert_eq!(
        fs::metadata(&cache).expect("cache").permissions().mode() & 0o777,
        0o600
    );

    let listed = json_of(&expect_ok(fixture.codex(&["switches", "list", "--json"])));
    assert_eq!(listed["bins"]["rg"]["origin"], "parsed");
    let text = expect_ok(fixture.codex(&["switches", "list"]));
    assert!(text.contains("effective"), "{text}");
    assert!(text.contains("bin.rg"), "{text}");

    let container = json_of(&expect_ok(fixture.codex(&[
        "get",
        "bin.rg.switches",
        "--json",
    ])));
    assert!(
        container["facets"]["value"]["glob"]["takes_value"].as_bool() == Some(true),
        "{container}"
    );
    let leaf = json_of(&expect_ok(fixture.codex(&[
        "get",
        "bin.rg.switches.glob",
        "--json",
    ])));
    assert_eq!(leaf["facets"]["value"]["long"], "--glob");
    assert_eq!(leaf["facets"]["value"]["value_type"], "Glob");

    let facets = json_of(&expect_ok(fixture.codex(&[
        "get",
        "bin.rg@switches",
        "--json",
    ])));
    assert!(
        facets["facets"]["switches"]
            .as_array()
            .is_some_and(|list| list.len() >= 5),
        "{facets}"
    );
    let help = json_of(&expect_ok(fixture.codex(&["get", "bin.rg@help", "--json"])));
    assert!(
        help["facets"]["help"]
            .as_str()
            .is_some_and(|text| text.starts_with("usage: rg")),
        "{help}"
    );
}

#[test]
fn wrong_named_type_refused_before_spawn_with_e_type() {
    let fixture = Fixture::new();
    let error = expect_fail(fixture.run_script("refuse.codex", "bin.rg(glob = 42)\n"));
    assert!(error.contains("E_TYPE"), "{error}");
    assert!(error.contains("glob"), "{error}");
    assert!(error.contains("Glob"), "{error}");
    assert!(
        !fixture.marker.exists(),
        "the probe binary must not be spawned on refusal"
    );

    let valid = fixture.run_script("valid.codex", "bin.rg(\"x\", glob = \"*.rs\")\n");
    let output = expect_ok(valid);
    assert!(output.contains("--glob=*.rs"), "{output}");
    assert!(
        fixture.marker.exists(),
        "the valid call must reach the binary"
    );
}

#[test]
fn unknown_named_switch_refused_with_e_validation_before_spawn() {
    let fixture = Fixture::new();
    let error = expect_fail(fixture.run_script("unknown.codex", "bin.rg(nonsense = 1)\n"));
    assert!(error.contains("E_VALIDATION"), "{error}");
    assert!(error.contains("rg"), "{error}");
    assert!(error.contains("nonsense"), "{error}");
    assert!(!fixture.marker.exists(), "no spawn on unknown switch");
}
