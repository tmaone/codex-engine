//! ORD-152 M6.5 acceptance: the intent compiler through the CLI — the dry-run names every
//! enumerated item set, a missing `jq` becomes an `ensure` step, a Photos import verifies against
//! the library's own count, and undo reverses the DAG.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;
use tempfile::TempDir;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_codex")
}

struct Fixture {
    _dir: TempDir,
    home: PathBuf,
    state: PathBuf,
    extra_bin: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let home = dir.path().join("home");
        let state = dir.path().join("state");
        let extra_bin = dir.path().join("bin");
        std::fs::create_dir_all(&home).expect("home");
        std::fs::create_dir_all(&state).expect("state");
        std::fs::create_dir_all(&extra_bin).expect("bin");
        Self {
            _dir: dir,
            home,
            state,
            extra_bin,
        }
    }

    fn write(&self, rel: &str, bytes: &str) -> PathBuf {
        let path = self.home.join(rel);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).expect("parent");
        }
        std::fs::write(&path, bytes).expect("write");
        path
    }

    fn write_script(&self, name: &str, body: &str) -> PathBuf {
        let path = self.extra_bin.join(name);
        std::fs::write(&path, body).expect("script");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = std::fs::metadata(&path).expect("meta").permissions();
            perms.set_mode(0o755);
            std::fs::set_permissions(&path, perms).expect("chmod");
        }
        path
    }

    fn codex_with_path(&self, args: &[&str], path: &str) -> Output {
        Command::new(bin())
            .args(args)
            .env_clear()
            .env("PATH", path)
            .env("HOME", &self.home)
            .env("CODEX_STATE_DIR", &self.state)
            .env("USER", "tester")
            .output()
            .expect("run codex")
    }

    /// The CLI with the normal PATH plus the fixture bin dir (and the state env).
    fn codex(&self, args: &[&str]) -> Output {
        let path = format!(
            "{}:/usr/bin:/bin:/usr/sbin:/sbin",
            self.extra_bin.to_string_lossy()
        );
        self.codex_with_path(args, &path)
    }

    fn json(&self, args: &[&str]) -> Value {
        let output = self.codex(args);
        assert!(
            output.status.success(),
            "codex {args:?} failed: {}\n{}",
            String::from_utf8_lossy(&output.stderr),
            String::from_utf8_lossy(&output.stdout)
        );
        serde_json::from_slice(&output.stdout).expect("json stdout")
    }
}

#[test]
fn photo_intent_dry_run_names_every_enumerated_set() {
    let fixture = Fixture::new();
    for i in 1..=3 {
        fixture.write(&format!("Downloads/photo{i}.jpg"), "jpeg-bytes");
    }
    fixture.write("Downloads/old.jpg", "old");
    // An old file (mtime 2020-01-01) is outside the 7-day window.
    let old = fixture.home.join("Downloads/old.jpg");
    let status = Command::new("touch")
        .args(["-t", "202001010000"])
        .arg(&old)
        .status()
        .expect("touch");
    assert!(status.success());

    let record = fixture.json(&[
        "intent",
        "plan",
        "move my recent photos I have downloaded to my photos archive",
        "--json",
    ]);
    assert_eq!(record["state"], "planned");
    let enumerated = record["dry_run"]["enumerated"]
        .as_array()
        .expect("enumerated");
    assert_eq!(enumerated.len(), 1);
    assert_eq!(enumerated[0]["selector"], "recent(7d)+downloaded+image");
    assert_eq!(enumerated[0]["count"], 3);
    assert!(
        enumerated[0]["root"]
            .as_str()
            .unwrap_or("")
            .ends_with("/Downloads")
    );
    assert!(
        enumerated[0]["provenance"]
            .as_array()
            .expect("provenance")
            .iter()
            .any(|signal| signal == "downloads-dir")
    );
    // the dry-run names the set in its own diff too
    let diff = record["dry_run"]["diff"].as_array().expect("diff");
    assert!(diff.iter().any(|line| {
        line.as_str()
            .unwrap_or("")
            .contains("recent(7d)+downloaded+image: 3")
    }));
    // the destination is the photos archive
    assert!(
        record["plan"]["destination"]
            .as_str()
            .unwrap_or("")
            .ends_with("/Pictures/archive")
    );
}

#[test]
fn csv_intent_dry_run_names_every_enumerated_set() {
    let fixture = Fixture::new();
    fixture.write("data/project/dump/one.csv", "a,b\n1,2\n");
    fixture.write("data/project/dump/two.csv", "a,b\n3,4\n");
    let record = fixture.json(&[
        "intent",
        "plan",
        "Index and organise the recently produced csv dataset in ~/data/project/dump according to json format, and by day.",
        "--json",
    ]);
    let dry = &record["dry_run"];
    let enumerated = dry["enumerated"].as_array().expect("enumerated");
    assert_eq!(enumerated.len(), 1);
    assert_eq!(enumerated[0]["selector"], "recent(7d)+csv");
    assert_eq!(enumerated[0]["count"], 2);
    assert!(
        enumerated[0]["root"]
            .as_str()
            .unwrap_or("")
            .ends_with("/data/project/dump")
    );
    // grouped by day under by-day/<date>/
    let steps = dry["steps"].as_array().expect("steps");
    assert!(steps.iter().any(|step| step["op"] == "transform"));
    assert!(steps.iter().any(|step| {
        step["op"] == "mkdir" && step["argv"][1].as_str().unwrap_or("").contains("/by-day/")
    }));
}

#[test]
fn missing_jq_becomes_an_ensure_step() {
    let fixture = Fixture::new();
    fixture.write("dump/one.csv", "a,b\n1,2\n");
    // A brew stub on an otherwise empty PATH: no system directory is searched, so the tool the
    // capability claims is really absent (on usrmerge Linux `/bin` is `/usr/bin`, which ships
    // jq; on macOS it does not) and the manager the registry picks is the stub's.
    fixture.write_script("brew", "#!/bin/sh\necho \"brew $*\"\n");
    let path = fixture.extra_bin.to_string_lossy().to_string();
    let output = fixture.codex_with_path(
        &[
            "intent",
            "plan",
            "Index and organise the recently produced csv dataset in ~/dump according to json format, and by day.",
            "--json",
        ],
        &path,
    );
    assert!(
        output.status.success(),
        "plan failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let record: Value = serde_json::from_slice(&output.stdout).expect("json");
    let steps = record["dry_run"]["steps"].as_array().expect("steps");
    let ensure = steps
        .iter()
        .find(|step| step["op"] == "ensure")
        .expect("ensure step");
    assert_eq!(ensure["tool"], "brew");
    assert_eq!(ensure["argv"], serde_json::json!(["install", "jq"]));
    assert_eq!(
        ensure["preview"],
        serde_json::json!(["install", "-n", "jq"])
    );
    assert_eq!(ensure["compensable"], false);
    // the licence stays a column: every candidate is shown
    let capability = &record["dry_run"]["capabilities"][0];
    assert_eq!(capability["capability"], "format.json");
    assert_eq!(capability["state"], "ensure");
    let candidates = capability["candidates"].as_array().expect("candidates");
    assert!(
        candidates
            .iter()
            .any(|c| c["tool"] == "jq" && c["licence"] == "MIT")
    );
    assert!(
        candidates
            .iter()
            .any(|c| c["tool"] == "mlr" && c["licence"] == "BSD-2-Clause")
    );
}

#[test]
fn photos_import_verifies_against_the_library_count() {
    let fixture = Fixture::new();
    let library = fixture.home.join("Library.sqlite");
    let status = Command::new("sqlite3")
        .arg(&library)
        .arg("CREATE TABLE ZASSET (Z_PK INTEGER PRIMARY KEY); INSERT INTO ZASSET (Z_PK) VALUES (1),(2);")
        .status()
        .expect("sqlite3");
    assert!(status.success(), "fixture library created");
    for i in 1..=3 {
        fixture.write(&format!("src/p{i}.jpg"), "jpeg");
    }
    fixture.write_script(
        "photos-import",
        "#!/bin/sh\ndb=\"$1\"; n=\"$2\"; i=0\nwhile [ \"$i\" -lt \"$n\" ]; do\n  sqlite3 \"$db\" \"INSERT INTO ZASSET (Z_PK) SELECT COALESCE(MAX(Z_PK),0)+1 FROM ZASSET;\" || exit 1\n  i=$((i+1))\ndone\n",
    );
    let record = fixture.json(&[
        "intent",
        "run",
        "import my photos in ~/src to ~/Library.sqlite",
        "--json",
    ]);
    assert_eq!(record["state"], "verified", "{}", record["state"]);
    assert_eq!(record["outcome"]["ok"], true);
    let checks = record["outcome"]["verification"]["checks"]
        .as_array()
        .expect("checks");
    assert_eq!(checks.len(), 1);
    assert_eq!(checks[0]["ok"], true);
    assert!(
        checks[0]["check"]
            .as_str()
            .unwrap_or("")
            .contains("photos library count")
    );
    // the library's own count is the authority
    let count = Command::new("sqlite3")
        .arg(&library)
        .arg("SELECT COUNT(*) FROM ZASSET;")
        .output()
        .expect("sqlite3 count");
    assert_eq!(String::from_utf8_lossy(&count.stdout).trim(), "5");
}

#[test]
fn undo_reverses_the_dag() {
    let fixture = Fixture::new();
    for i in 1..=3 {
        fixture.write(&format!("Downloads/a{i}.jpg"), "jpeg");
    }
    let run = fixture.json(&[
        "intent",
        "run",
        "move my recent photos I have downloaded to my photos archive",
        "--json",
    ]);
    assert_eq!(run["state"], "verified");
    let archive = fixture.home.join("Pictures/archive");
    assert_eq!(files_in(&archive), 3);
    assert_eq!(files_in(&fixture.home.join("Downloads")), 0);
    let id = run["id"].as_str().expect("id");

    let undone = fixture.json(&["intent", "undo", id, "--json"]);
    assert_eq!(undone["state"], "undone");
    assert_eq!(undone["undo"]["ok"], true);
    let steps = undone["undo"]["steps"].as_array().expect("undo steps");
    assert_eq!(steps.len(), 4);
    // reverse DAG order: the last move is undone first, the mkdir last
    assert_eq!(steps[0]["id"], "s4");
    assert_eq!(steps[3]["id"], "s1");
    assert_eq!(files_in(&fixture.home.join("Downloads")), 3);
    assert!(!archive.exists());
}

fn files_in(dir: &Path) -> usize {
    std::fs::read_dir(dir)
        .map(|entries| entries.flatten().filter(|e| e.path().is_file()).count())
        .unwrap_or(0)
}
