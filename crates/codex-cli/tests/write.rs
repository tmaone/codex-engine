//! T107: the CLI write verbs — `codex set` / `codex rollback` over the gate + committer.
//! Every command runs the built binary with a temp HOME, XDG_CONFIG_HOME and CODEX_STATE_DIR.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use tempfile::TempDir;

const GOLDEN: &str = include_str!("fixtures/config.fish");
const BIN: &str = env!("CARGO_BIN_EXE_codex");

fn hex(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}

fn short(hex: &str) -> String {
    hex.chars().take(16).collect()
}

struct Env {
    _dir: TempDir,
    home: PathBuf,
    xdg: PathBuf,
    state: PathBuf,
    fish: PathBuf,
}

struct Out {
    status: Option<i32>,
    stdout: String,
    stderr: String,
}

impl Env {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let home = dir.path().join("home");
        let xdg = dir.path().join("xdg");
        let state = dir.path().join("state");
        fs::create_dir_all(&home).unwrap();
        fs::create_dir_all(xdg.join("fish/conf.d")).unwrap();
        fs::create_dir_all(xdg.join("fish/functions")).unwrap();
        let home = fs::canonicalize(&home).unwrap();
        let xdg = fs::canonicalize(&xdg).unwrap();
        let fish = xdg.join("fish");
        Self {
            _dir: dir,
            home,
            xdg,
            state,
            fish,
        }
    }

    fn write(&self, path: &Path, contents: &str) -> PathBuf {
        fs::write(path, contents).unwrap();
        path.to_path_buf()
    }

    fn fish_config(&self) -> PathBuf {
        self.fish.join("config.fish")
    }

    fn run(&self, args: &[&str]) -> Out {
        let out = Command::new(BIN)
            .args(args)
            .env_clear()
            .env("PATH", "/bin:/usr/bin")
            .env("HOME", &self.home)
            .env("XDG_CONFIG_HOME", &self.xdg)
            .env("CODEX_STATE_DIR", &self.state)
            .env("CODEX_AGENT", "test-agent")
            .output()
            .expect("run codex");
        Out {
            status: out.status.code(),
            stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        }
    }
}

fn addr_for(file: &Path, cell: &str) -> String {
    format!("config.\"{}\".{cell}", file.display())
}

fn set_mtime_past(path: &Path) -> std::time::SystemTime {
    let stamp = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000);
    let file = fs::OpenOptions::new().write(true).open(path).unwrap();
    file.set_times(fs::FileTimes::new().set_modified(stamp))
        .unwrap();
    stamp
}

fn mtime(path: &Path) -> std::time::SystemTime {
    fs::metadata(path).unwrap().modified().unwrap()
}

// ---------------------------------------------------------------------------
// set: fish goldens (text, json, dry-run)
// ---------------------------------------------------------------------------

#[test]
fn fish_set_append_remove_text_goldens() {
    let env = Env::new();
    let path = env.write(&env.fish_config(), GOLDEN);
    let addr = addr_for(&path, "PATH");
    let warning = "  warning: multiple writers; also set at: line 8, col 1\n";

    // `=` — replace PATH with ["/usr/bin", "/bin"].
    let out = env.run(&["set", &addr, "=", "[\"/usr/bin\", \"/bin\"]"]);
    assert_eq!(out.status, Some(0), "{}", out.stderr);
    assert_eq!(out.stderr, "");
    let bytes1 = GOLDEN.replace(
        "set -gx PATH /usr/local/bin /usr/bin /bin",
        "set -gx PATH /usr/bin /bin",
    );
    let h0 = hex(GOLDEN.as_bytes());
    let h1 = hex(bytes1.as_bytes());
    assert_eq!(
        out.stdout,
        format!(
            "committed: {addr} on {} (epoch 1, {} -> {})\n{warning}",
            path.display(),
            short(&h0),
            short(&h1)
        )
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), bytes1);

    // `+=` — append "/opt/homebrew/bin"; every comment stays byte-identical.
    let out = env.run(&["set", &addr, "+=", "\"/opt/homebrew/bin\""]);
    assert_eq!(out.status, Some(0), "{}", out.stderr);
    let bytes2 = bytes1.replace(
        "set -gx PATH /usr/bin /bin",
        "set -gx PATH /usr/bin /bin /opt/homebrew/bin",
    );
    let h2 = hex(bytes2.as_bytes());
    assert_eq!(
        out.stdout,
        format!(
            "committed: {addr} on {} (epoch 2, {} -> {})\n{warning}",
            path.display(),
            short(&h1),
            short(&h2)
        )
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), bytes2);

    // `-=` — remove "/bin".
    let out = env.run(&["set", &addr, "-=", "\"/bin\""]);
    assert_eq!(out.status, Some(0), "{}", out.stderr);
    let bytes3 = bytes2.replace(
        "set -gx PATH /usr/bin /bin /opt/homebrew/bin",
        "set -gx PATH /usr/bin /opt/homebrew/bin",
    );
    let h3 = hex(bytes3.as_bytes());
    assert_eq!(
        out.stdout,
        format!(
            "committed: {addr} on {} (epoch 3, {} -> {})\n{warning}",
            path.display(),
            short(&h2),
            short(&h3)
        )
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), bytes3);
    // Comments and every other line are untouched: the file differs from the golden only on
    // the PATH line.
    let original_lines: Vec<&str> = GOLDEN.lines().collect();
    let now_lines: Vec<&str> = bytes3.lines().collect();
    assert_eq!(original_lines.len(), now_lines.len());
    for (index, (before, after)) in original_lines.iter().zip(now_lines.iter()).enumerate() {
        if index == 8 {
            assert_eq!(*after, "set -gx PATH /usr/bin /opt/homebrew/bin");
        } else {
            assert_eq!(before, after, "line {}", index + 1);
        }
    }
}

#[test]
fn fish_set_json_golden() {
    let env = Env::new();
    let path = env.write(&env.fish_config(), GOLDEN);
    let addr = addr_for(&path, "PATH");
    let out = env.run(&["set", &addr, "=", "[\"/usr/bin\", \"/bin\"]", "--json"]);
    assert_eq!(out.status, Some(0), "{}", out.stderr);
    let after = GOLDEN.replace(
        "set -gx PATH /usr/local/bin /usr/bin /bin",
        "set -gx PATH /usr/bin /bin",
    );
    let expected = format!(
        "{{
  \"cell\": \"{addr_escaped}\",
  \"epoch\": 1,
  \"file\": \"{file}\",
  \"new_hash\": \"{new_hash}\",
  \"old_hash\": \"{old_hash}\",
  \"op\": \"set\",
  \"status\": \"committed\",
  \"warnings\": [
    {{
      \"kind\": \"multi-writer\",
      \"message\": \"multiple writers; also set at: line 8, col 1\"
    }}
  ]
}}
",
        addr_escaped = addr.replace('"', "\\\""),
        file = path.display(),
        new_hash = hex(after.as_bytes()),
        old_hash = hex(GOLDEN.as_bytes()),
    );
    assert_eq!(out.stdout, expected);
}

#[test]
fn dry_run_golden_writes_nothing() {
    let env = Env::new();
    let path = env.write(&env.fish_config(), GOLDEN);
    let stamp = set_mtime_past(&path);
    let addr = addr_for(&path, "PATH");
    let out = env.run(&["set", &addr, "=", "[\"/x\"]", "--dry-run"]);
    assert_eq!(out.status, Some(0), "{}", out.stderr);
    assert_eq!(out.stderr, "");
    let after = GOLDEN.replace(
        "set -gx PATH /usr/local/bin /usr/bin /bin",
        "set -gx PATH /x",
    );
    let h0 = hex(GOLDEN.as_bytes());
    let h1 = hex(after.as_bytes());
    let expected = format!(
        "dry-run: set root.PATH on {path} (fish)\n  anchor: fish_set_values at line 9, col 1\n  - set -gx PATH /usr/local/bin /usr/bin /bin\n  + set -gx PATH /x\n  warnings:\n    - multi-writer: PATH is also written at line 8, col 1\n  base blake3: {base}  result blake3: {result}  bytes {old_len} -> {new_len}\n  nothing written (dry-run)\n",
        path = path.display(),
        base = short(&h0),
        result = short(&h1),
        old_len = GOLDEN.len(),
        new_len = after.len(),
    );
    assert_eq!(out.stdout, expected);
    // Nothing written: same bytes, same mtime, and the state directory was never created.
    assert_eq!(fs::read_to_string(&path).unwrap(), GOLDEN);
    assert_eq!(mtime(&path), stamp);
    assert!(!env.state.exists(), "dry-run must not create the state dir");
    // A dry-run reloads the same plan now: unchanged base hash.
    let again = env.run(&["set", &addr, "=", "[\"/x\"]", "--dry-run"]);
    assert_eq!(again.stdout, out.stdout);

    // Commit: the mtime advances (the commit writes now).
    let out = env.run(&["set", &addr, "=", "[\"/x\"]"]);
    assert_eq!(out.status, Some(0), "{}", out.stderr);
    assert_ne!(mtime(&path), stamp);
    assert_eq!(fs::read_to_string(&path).unwrap(), after);
}

#[test]
fn set_noop_is_unchanged() {
    let env = Env::new();
    let path = env.write(&env.fish_config(), GOLDEN);
    let addr = addr_for(&path, "PATH");
    env.run(&["set", &addr, "=", "[\"/x\"]"]);
    // Setting PATH to what it already is: INV1 — nothing to write.
    let before = fs::read_to_string(&path).unwrap();
    let out = env.run(&["set", &addr, "=", "[\"/x\"]", "--json"]);
    assert_eq!(out.status, Some(0), "{}", out.stderr);
    assert_eq!(fs::read_to_string(&path).unwrap(), before);
    let json: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(json["status"], "unchanged");
    assert_eq!(json["op"], "set");
    assert_eq!(json["epoch"], serde_json::Value::Null);
    assert_eq!(json["new_hash"], serde_json::Value::Null);
    let text = env.run(&["set", &addr, "=", "[\"/x\"]"]);
    assert_eq!(
        text.stdout,
        format!(
            "unchanged: {addr} on {} — nothing to write\n",
            path.display()
        )
    );
}

// ---------------------------------------------------------------------------
// addresses: shell views and equivalence
// ---------------------------------------------------------------------------

#[test]
fn shell_view_equals_config_address_dry_run() {
    let env = Env::new();
    let path = env.write(&env.fish_config(), GOLDEN);
    let direct = addr_for(&path, "PATH");
    let view = "shell.fish.config.paths";
    let a = env.run(&[
        "set",
        &direct,
        "+=",
        "\"/opt/homebrew/bin\"",
        "--dry-run",
        "--json",
    ]);
    let b = env.run(&[
        "set",
        view,
        "+=",
        "\"/opt/homebrew/bin\"",
        "--dry-run",
        "--json",
    ]);
    assert_eq!(a.status, Some(0), "{}", a.stderr);
    assert_eq!(b.status, Some(0), "{}", b.stderr);
    // The same WritePlan (file, cell root.PATH, patch): the JSON is byte-identical.
    assert_eq!(a.stdout, b.stdout);
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        GOLDEN,
        "dry-runs write nothing"
    );
}

#[test]
fn shell_views_edit_xdg_files() {
    let env = Env::new();
    let config = env.write(&env.fish_config(), GOLDEN);
    let confd = env.write(&env.fish.join("conf.d/env.fish"), "set -gx FOO bar\n");
    let func = env.write(
        &env.fish.join("functions/greet.fish"),
        "function greet\n    echo hello\nend\n",
    );

    // shell.fish.config.paths += … → the temp fish/config.fish
    let out = env.run(&[
        "set",
        "shell.fish.config.paths",
        "+=",
        "\"/opt/homebrew/bin\"",
    ]);
    assert_eq!(out.status, Some(0), "{}", out.stderr);
    assert!(
        out.stdout
            .starts_with("committed: shell.fish.config.paths on ")
    );
    assert_eq!(
        fs::read_to_string(&config).unwrap(),
        GOLDEN.replace(
            "set -gx PATH /usr/local/bin /usr/bin /bin",
            "set -gx PATH /usr/local/bin /usr/bin /bin /opt/homebrew/bin"
        )
    );

    // shell.fish.confd.<name>.<cell> → conf.d/<name>.fish (FOO is a list variable).
    let out = env.run(&["set", "shell.fish.confd.env.FOO", "=", "[\"baz\"]"]);
    assert_eq!(out.status, Some(0), "{}", out.stderr);
    assert_eq!(fs::read_to_string(&confd).unwrap(), "set -gx FOO baz\n");

    // shell.fish.functions.<name> → the function block in functions/<name>.fish.
    let out = env.run(&[
        "set",
        "shell.fish.functions.greet",
        "=",
        "\"function greet\\n    echo hi\\nend\"",
    ]);
    assert_eq!(out.status, Some(0), "{}", out.stderr);
    assert_eq!(
        fs::read_to_string(&func).unwrap(),
        "function greet\n    echo hi\nend\n"
    );
}

// ---------------------------------------------------------------------------
// toml and json
// ---------------------------------------------------------------------------

#[test]
fn toml_and_json_commits() {
    let env = Env::new();
    let toml_path = env.write(
        &env.home.join("app.toml"),
        "# keep this comment\n[daemon]\nport = 8080\nworkers = 4\n",
    );
    let addr = addr_for(&toml_path, "daemon.workers");
    let out = env.run(&["set", &addr, "=", "8", "--json"]);
    assert_eq!(out.status, Some(0), "{}", out.stderr);
    let before = "# keep this comment\n[daemon]\nport = 8080\nworkers = 4\n";
    let after = "# keep this comment\n[daemon]\nport = 8080\nworkers = 8\n";
    assert_eq!(fs::read_to_string(&toml_path).unwrap(), after);
    let expected = format!(
        "{{
  \"cell\": \"{addr_escaped}\",
  \"epoch\": 1,
  \"file\": \"{file}\",
  \"new_hash\": \"{new_hash}\",
  \"old_hash\": \"{old_hash}\",
  \"op\": \"set\",
  \"status\": \"committed\",
  \"warnings\": []
}}
",
        addr_escaped = addr.replace('"', "\\\""),
        file = toml_path.display(),
        new_hash = hex(after.as_bytes()),
        old_hash = hex(before.as_bytes()),
    );
    assert_eq!(out.stdout, expected);

    let json_path = env.write(
        &env.home.join("settings.json"),
        "{\n  \"a\": {\n    \"b\": [1, 3]\n  },\n  \"keep\": true\n}\n",
    );
    let addr = addr_for(&json_path, "a.b");
    let out = env.run(&["set", &addr, "=", "[1, 2]"]);
    assert_eq!(out.status, Some(0), "{}", out.stderr);
    let after = "{\n  \"a\": {\n    \"b\": [1,2]\n  },\n  \"keep\": true\n}\n";
    assert_eq!(fs::read_to_string(&json_path).unwrap(), after);
    let out = env.run(&["set", &addr, "=", "\"not-a-list\""]);
    assert_eq!(out.status, Some(1));
    assert_eq!(out.stdout, "");
    assert!(out.stderr.starts_with("E_VALIDATION: "), "{}", out.stderr);
    assert_eq!(fs::read_to_string(&json_path).unwrap(), after);
}

// ---------------------------------------------------------------------------
// rollback: cells
// ---------------------------------------------------------------------------

#[test]
fn rollback_cell_restores_prior_value_and_steps() {
    let env = Env::new();
    let path = env.write(&env.home.join("counter.json"), "{\n  \"n\": 0\n}\n");
    let addr = addr_for(&path, "n");
    let r1 = env.run(&["set", &addr, "=", "1", "--json"]);
    assert_eq!(r1.status, Some(0), "{}", r1.stderr);
    let r2 = env.run(&["set", &addr, "=", "2", "--json"]);
    assert_eq!(r2.status, Some(0), "{}", r2.stderr);
    let after_two = "{\n  \"n\": 2\n}\n";
    assert_eq!(fs::read_to_string(&path).unwrap(), after_two);

    // -n 2: the value before the second-newest commit (n = 0).
    let out = env.run(&["rollback", &addr, "-n", "2"]);
    assert_eq!(out.status, Some(0), "{}", out.stderr);
    let h_after_two = hex(after_two.as_bytes());
    let restored = "{\n  \"n\": 0\n}\n";
    assert_eq!(
        out.stdout,
        format!(
            "rollback: {addr} restored to 0 (epoch 3, {} -> {})\n",
            short(&h_after_two),
            short(&hex(restored.as_bytes()))
        )
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), restored);

    // Default -n 1, --json shape: op rollback, status committed.
    let out = env.run(&["rollback", &addr, "--json"]);
    assert_eq!(out.status, Some(0), "{}", out.stderr);
    let json: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(json["status"], "committed");
    assert_eq!(json["op"], "rollback");
    assert_eq!(json["epoch"], 4);
    assert_eq!(json["cell"], addr);
    assert_eq!(json["warnings"], serde_json::json!([]));
    assert_eq!(fs::read_to_string(&path).unwrap(), after_two);

    // Steps past the history: E_NOT_FOUND, stdout empty, exit 1.
    let out = env.run(&["rollback", &addr, "-n", "9"]);
    assert_eq!(out.status, Some(1));
    assert_eq!(out.stdout, "");
    assert!(out.stderr.starts_with("E_NOT_FOUND: "), "{}", out.stderr);
    assert!(out.stderr.contains("no previous value"), "{}", out.stderr);
}

#[test]
fn rollback_of_nothing_is_not_found() {
    let env = Env::new();
    let path = env.write(&env.fish_config(), GOLDEN);
    let addr = addr_for(&path, "PATH");
    let out = env.run(&["rollback", &addr]);
    assert_eq!(out.status, Some(1));
    assert_eq!(out.stdout, "");
    assert!(out.stderr.starts_with("E_NOT_FOUND: "), "{}", out.stderr);
    assert!(out.stderr.contains("hint: "), "{}", out.stderr);
    assert_eq!(fs::read_to_string(&path).unwrap(), GOLDEN);
}

#[test]
fn rollback_cell_dry_run_golden_writes_nothing() {
    let env = Env::new();
    let path = env.write(&env.fish_config(), GOLDEN);
    let addr = addr_for(&path, "PATH");
    let out = env.run(&["set", &addr, "=", "[\"/usr/bin\", \"/bin\"]"]);
    assert_eq!(out.status, Some(0), "{}", out.stderr);
    let after_set = fs::read_to_string(&path).unwrap();
    let stamp = set_mtime_past(&path);
    let dry = env.run(&["rollback", &addr, "--dry-run"]);
    assert_eq!(dry.status, Some(0), "{}", dry.stderr);
    let expected = format!(
        "dry-run (rollback): {addr}\ndry-run: set root.PATH on {path} (fish)\n  anchor: fish_set_values at line 9, col 1\n  - set -gx PATH /usr/bin /bin\n  + set -gx PATH /usr/local/bin /usr/bin /bin\n  warnings:\n    - multi-writer: PATH is also written at line 8, col 1\n  base blake3: {base}  result blake3: {result}  bytes {old_len} -> {new_len}\n  nothing written (dry-run)\n",
        path = path.display(),
        base = short(&hex(after_set.as_bytes())),
        result = short(&hex(GOLDEN.as_bytes())),
        old_len = after_set.len(),
        new_len = GOLDEN.len(),
    );
    assert_eq!(dry.stdout, expected);
    assert_eq!(fs::read_to_string(&path).unwrap(), after_set);
    assert_eq!(mtime(&path), stamp);
    // --json dry-run reuses T104's WritePlan::to_json() shape.
    let dry_json = env.run(&["rollback", &addr, "--dry-run", "--json"]);
    assert_eq!(dry_json.status, Some(0), "{}", dry_json.stderr);
    let json: serde_json::Value = serde_json::from_str(&dry_json.stdout).unwrap();
    assert_eq!(json["status"], "dry-run");
    assert_eq!(json["cell"], "root.PATH");
    assert_eq!(json["adapter"], "fish");
    assert_eq!(json["result_hash"], hex(GOLDEN.as_bytes()));
    // The real rollback still runs after the dry-runs (epoch 2).
    let real = env.run(&["rollback", &addr, "--json"]);
    let json: serde_json::Value = serde_json::from_str(&real.stdout).unwrap();
    assert_eq!(json["epoch"], 2);
    assert_eq!(fs::read_to_string(&path).unwrap(), GOLDEN);
}

// ---------------------------------------------------------------------------
// rollback: --file path@hash
// ---------------------------------------------------------------------------

fn commit_path_change(env: &Env) -> (String, String) {
    // Commit a PATH change through the view; return (old_hash_full, new_hash_full).
    let out = env.run(&[
        "set",
        "shell.fish.config.paths",
        "+=",
        "\"/opt/homebrew/bin\"",
        "--json",
    ]);
    assert_eq!(out.status, Some(0), "{}", out.stderr);
    let json: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    (
        json["old_hash"].as_str().unwrap().to_string(),
        json["new_hash"].as_str().unwrap().to_string(),
    )
}

#[test]
fn rollback_file_keeps_the_third_party_hunk() {
    let env = Env::new();
    let path = env.write(&env.fish_config(), GOLDEN);
    let (old_hash, _new_hash) = commit_path_change(&env);
    let committed = fs::read_to_string(&path).unwrap();
    // Third party edits a different line.
    let theirs = committed.replace("set -gx EDITOR vim", "set -gx EDITOR emacs");
    fs::write(&path, &theirs).unwrap();
    let expected = GOLDEN.replace("set -gx EDITOR vim", "set -gx EDITOR emacs");

    let out = env.run(&[
        "rollback",
        "--file",
        &format!("{}@{old_hash}", path.display()),
    ]);
    assert_eq!(out.status, Some(0), "{}", out.stderr);
    assert_eq!(
        out.stdout,
        format!(
            "rollback: {} restored (epoch 2, {} -> {})\n",
            path.display(),
            short(&hex(theirs.as_bytes())),
            short(&hex(expected.as_bytes()))
        )
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), expected);

    // Again: nothing to revert (E_UNCHANGED outcome), exit 0.
    let out = env.run(&[
        "rollback",
        "--file",
        &format!("{}@{old_hash}", path.display()),
    ]);
    assert_eq!(out.status, Some(0), "{}", out.stderr);
    assert_eq!(
        out.stdout,
        format!("nothing to revert: {}\n", path.display())
    );
    let out = env.run(&[
        "rollback",
        "--file",
        &format!("{}@{old_hash}", path.display()),
        "--json",
    ]);
    let json: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(json["status"], "unchanged");
    assert_eq!(json["file_restore"], true);
    assert_eq!(json["cell"], serde_json::Value::Null);
}

#[test]
fn rollback_file_json_and_dry_run() {
    let env = Env::new();
    let path = env.write(&env.fish_config(), GOLDEN);
    let (old_hash, _) = commit_path_change(&env);
    let committed = fs::read_to_string(&path).unwrap();
    let theirs = committed.replace("set -gx EDITOR vim", "set -gx EDITOR emacs");
    fs::write(&path, &theirs).unwrap();
    let stamp = set_mtime_past(&path);
    let spec = format!("{}@{}", path.display(), &old_hash[..64]);

    let dry = env.run(&["rollback", "--file", &spec, "--dry-run"]);
    assert_eq!(dry.status, Some(0), "{}", dry.stderr);
    let expected_merged = GOLDEN.replace("set -gx EDITOR vim", "set -gx EDITOR emacs");
    assert_eq!(
        dry.stdout,
        format!(
            "dry-run (rollback --file): {path}\n  merged: {old} -> {new} bytes ({old16} -> {new16})\n  nothing written (dry-run)\n",
            path = path.display(),
            old = theirs.len(),
            new = expected_merged.len(),
            old16 = short(&hex(theirs.as_bytes())),
            new16 = short(&hex(expected_merged.as_bytes())),
        )
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), theirs);
    assert_eq!(mtime(&path), stamp);

    let dry_json = env.run(&["rollback", "--file", &spec, "--dry-run", "--json"]);
    assert_eq!(dry_json.status, Some(0), "{}", dry_json.stderr);
    let json: serde_json::Value = serde_json::from_str(&dry_json.stdout).unwrap();
    assert_eq!(json["status"], "dry-run");
    assert_eq!(json["file_restore"], true);
    assert_eq!(json["old_bytes"], theirs.len() as u64);
    assert_eq!(json["merged_bytes"], expected_merged.len() as u64);
    assert_eq!(json["base_hash"], hex(theirs.as_bytes()));
    assert_eq!(json["result_hash"], hex(expected_merged.as_bytes()));

    let real = env.run(&["rollback", "--file", &spec, "--json"]);
    assert_eq!(real.status, Some(0), "{}", real.stderr);
    let json: serde_json::Value = serde_json::from_str(&real.stdout).unwrap();
    assert_eq!(json["status"], "committed");
    assert_eq!(json["op"], "rollback");
    assert_eq!(json["file_restore"], true);
    assert_eq!(json["epoch"], 2);
    assert_eq!(json["cell"], serde_json::Value::Null);
    assert_eq!(fs::read_to_string(&path).unwrap(), expected_merged);
}

#[test]
fn rollback_file_conflict_and_ambiguous() {
    let env = Env::new();
    let path = env.write(&env.fish_config(), GOLDEN);
    let (old_hash, new_hash) = commit_path_change(&env);
    let committed = fs::read_to_string(&path).unwrap();
    // Third party edits the same PATH line.
    let theirs = committed.replace(
        "set -gx PATH /usr/local/bin /usr/bin /bin /opt/homebrew/bin",
        "set -gx PATH /usr/local/bin",
    );
    assert_ne!(theirs, committed);
    fs::write(&path, &theirs).unwrap();
    let out = env.run(&[
        "rollback",
        "--file",
        &format!("{}@{old_hash}", path.display()),
    ]);
    assert_eq!(out.status, Some(1));
    assert_eq!(out.stdout, "");
    assert!(out.stderr.starts_with("E_CONFLICT: "), "{}", out.stderr);
    assert!(out.stderr.contains("<<<<<<<"), "{}", out.stderr);
    assert!(out.stderr.contains("======="), "{}", out.stderr);
    assert!(out.stderr.contains(">>>>>>>"), "{}", out.stderr);
    assert!(
        out.stderr.contains("hint: conflicting hunk"),
        "{}",
        out.stderr
    );
    // Both sides appear (ours = the pre-commit line, theirs = the third party's line).
    assert!(
        out.stderr
            .contains("set -gx PATH /usr/local/bin /usr/bin /bin"),
        "{}",
        out.stderr
    );
    assert!(
        out.stderr.contains("set -gx PATH /usr/local/bin"),
        "{}",
        out.stderr
    );
    // File untouched, nothing committed.
    assert_eq!(fs::read_to_string(&path).unwrap(), theirs);

    // A 16-hex prefix that sits between two commits (the new_hash of epoch 1 = the old_hash of
    // epoch 2) matches both entries: E_AMBIGUOUS with candidates, exit 1.
    let env2 = Env::new();
    let path2 = env2.write(&env2.fish_config(), GOLDEN);
    let first = env2.run(&["set", "shell.fish.config.paths", "=", "[\"/a\"]", "--json"]);
    assert_eq!(first.status, Some(0), "{}", first.stderr);
    let first_json: serde_json::Value = serde_json::from_str(&first.stdout).unwrap();
    let boundary = first_json["new_hash"].as_str().unwrap().to_string();
    let second = env2.run(&["set", "shell.fish.config.paths", "=", "[\"/b\"]", "--json"]);
    assert_eq!(second.status, Some(0), "{}", second.stderr);
    let second_json: serde_json::Value = serde_json::from_str(&second.stdout).unwrap();
    assert_eq!(second_json["old_hash"].as_str().unwrap(), boundary);
    let out = env2.run(&[
        "rollback",
        "--file",
        &format!("{}@{}", path2.display(), &boundary[..16]),
    ]);
    assert_eq!(out.status, Some(1));
    assert_eq!(out.stdout, "");
    assert!(out.stderr.starts_with("E_AMBIGUOUS: "), "{}", out.stderr);
    assert!(out.stderr.contains("candidates:"), "{}", out.stderr);
    let _ = new_hash;
}

// ---------------------------------------------------------------------------
// errors and help
// ---------------------------------------------------------------------------

#[test]
fn error_surface() {
    let env = Env::new();
    let fish = env.write(&env.fish_config(), GOLDEN);
    let toml = env.write(&env.home.join("x.toml"), "a = 1\n");
    let env_file = env.write(&env.home.join("x.env"), "KEY=1\n");
    let addr = addr_for(&fish, "PATH");

    let cases: Vec<(Vec<String>, &str)> = vec![
        // bad address
        (
            vec!["set".into(), "env.PATH".into(), "=".into(), "1".into()],
            "E_PARSE",
        ),
        // bad value (bare word)
        (
            vec!["set".into(), addr.clone(), "=".into(), "word".into()],
            "E_PARSE",
        ),
        // bad operator
        (
            vec!["set".into(), addr.clone(), "~=".into(), "1".into()],
            "E_PARSE",
        ),
        // unsupported format
        (
            vec![
                "set".into(),
                addr_for(&env_file, "KEY"),
                "=".into(),
                "\"2\"".into(),
            ],
            "E_UNSUPPORTED_FORMAT",
        ),
        // managed (a /nix/store-shaped path; no real file)
        (
            vec![
                "set".into(),
                "config.\"/nix/store/0123456789abcdef-source/etc/tool.toml\".a.k".into(),
                "=".into(),
                "1".into(),
            ],
            "E_MANAGED",
        ),
        // missing file
        (
            vec![
                "set".into(),
                addr_for(&env.home.join("missing.toml"), "a"),
                "=".into(),
                "1".into(),
            ],
            "E_NOT_FOUND",
        ),
        // missing cell: a path under a scalar is E_NOT_FOUND (no such cell)
        // in this document; the gate never invents structure under a scalar)
        (
            vec!["set".into(), addr_for(&toml, "a.b"), "=".into(), "1".into()],
            "E_NOT_FOUND",
        ),
    ];
    for (args, code) in cases {
        let argv: Vec<&str> = args.iter().map(String::as_str).collect();
        let out = env.run(&argv);
        assert_eq!(out.status, Some(1), "{args:?}: {}", out.stderr);
        assert_eq!(out.stdout, "", "{args:?}: stdout must be empty");
        assert!(
            out.stderr.starts_with(&format!("{code}: ")),
            "{args:?}: stderr was {}",
            out.stderr
        );
    }

    // Bad --file spec.
    let out = env.run(&["rollback", "--file", "nohash"]);
    assert_eq!(out.status, Some(1));
    assert!(out.stderr.starts_with("E_PARSE: "), "{}", out.stderr);
    // Neither address nor --file.
    let out = env.run(&["rollback"]);
    assert_eq!(out.status, Some(1));
    assert!(out.stderr.starts_with("E_PARSE: "), "{}", out.stderr);
    // rollback --file with an unknown hash.
    let out = env.run(&[
        "rollback",
        "--file",
        &format!("{}@{}", fish.display(), "0".repeat(64)),
    ]);
    assert_eq!(out.status, Some(1));
    assert_eq!(out.stdout, "");
    assert!(out.stderr.starts_with("E_NOT_FOUND: "), "{}", out.stderr);
    // Clap usage errors stay exit 2.
    let out = env.run(&["set"]);
    assert_eq!(out.status, Some(2));
    // Validation error (json int cell with a string).
    let json_path = env.write(&env.home.join("n.json"), "{\n  \"n\": 1\n}\n");
    let out = env.run(&["set", &addr_for(&json_path, "n"), "=", "\"x\""]);
    assert_eq!(out.status, Some(1));
    assert!(out.stderr.starts_with("E_VALIDATION: "), "{}", out.stderr);
}

#[test]
fn help_states_rollback_does_not_undo_side_effects() {
    let env = Env::new();
    let sentence = "rollback re-applies the previous value; it does not undo side effects (a package install, a command run)";
    for verb in ["set", "rollback"] {
        let out = env.run(&[verb, "--help"]);
        assert_eq!(out.status, Some(0), "{}", out.stderr);
        // clap wraps long help text; collapse whitespace before matching.
        let collapsed: String = out.stdout.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(
            collapsed.contains(sentence),
            "{verb} --help missing the sentence:\n{}",
            out.stdout
        );
    }
}

// ---------------------------------------------------------------------------
// ORD-108 Part A: the T107 smoke — rollback of a delta append / remove via inverse ops
// ---------------------------------------------------------------------------

#[test]
fn smoke_fish_add_path_append_rollback_is_byte_identical() {
    // The effective writer is the append-only `fish_add_path` line: `rollback` must undo the
    // appended word with a removal, not re-apply the old list with `Op::Set`.
    let env = Env::new();
    let path = env.write(
        &env.fish_config(),
        "# path only\nfish_add_path ~/.local/bin\n",
    );
    let original = fs::read_to_string(&path).unwrap();
    let out = env.run(&[
        "set",
        "shell.fish.config.paths",
        "+=",
        "\"/opt/homebrew/bin\"",
    ]);
    assert_eq!(out.status, Some(0), "{}", out.stderr);
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "# path only\nfish_add_path ~/.local/bin /opt/homebrew/bin\n"
    );
    let out = env.run(&["rollback", "shell.fish.config.paths"]);
    assert_eq!(out.status, Some(0), "{}", out.stderr);
    assert_eq!(
        out.stdout,
        format!(
            "rollback: shell.fish.config.paths restored to [\"~/.local/bin\"] (epoch 2, {} -> {})\n",
            short(&hex(
                "# path only\nfish_add_path ~/.local/bin /opt/homebrew/bin\n".as_bytes()
            )),
            short(&hex(original.as_bytes())),
        )
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), original, "byte golden");

    // `-=` then rollback re-adds the word.
    let env2 = Env::new();
    let path2 = env2.write(&env2.fish_config(), GOLDEN);
    let out = env2.run(&["set", "shell.fish.config.paths", "-=", "\"/bin\""]);
    assert_eq!(out.status, Some(0), "{}", out.stderr);
    let removed = GOLDEN.replace(
        "set -gx PATH /usr/local/bin /usr/bin /bin",
        "set -gx PATH /usr/local/bin /usr/bin",
    );
    assert_eq!(fs::read_to_string(&path2).unwrap(), removed);
    let out = env2.run(&["rollback", "shell.fish.config.paths", "--json"]);
    assert_eq!(out.status, Some(0), "{}", out.stderr);
    let json: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(json["op"], "rollback");
    assert_eq!(json["epoch"], 2);
    assert_eq!(fs::read_to_string(&path2).unwrap(), GOLDEN);
}

#[test]
fn delta_rollback_steps_two_commits_once_per_element() {
    let env = Env::new();
    let path = env.write(&env.home.join("app.json"), "{\n  \"l\": [1]\n}\n");
    let addr = addr_for(&path, "l");
    for value in ["2", "3"] {
        let out = env.run(&["set", &addr, "+=", value]);
        assert_eq!(out.status, Some(0), "{}", out.stderr);
    }
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "{\n  \"l\": [1,2,3]\n}\n"
    );
    let out = env.run(&["rollback", &addr, "-n", "2"]);
    assert_eq!(out.status, Some(0), "{}", out.stderr);
    assert!(out.stdout.starts_with("rollback: "), "{}", out.stdout);
    assert!(out.stdout.contains("restored to [1]"), "{}", out.stdout);
    assert!(out.stdout.contains("(epoch 4,"), "{}", out.stdout);
    assert_eq!(fs::read_to_string(&path).unwrap(), "{\n  \"l\": [1]\n}\n");
}
