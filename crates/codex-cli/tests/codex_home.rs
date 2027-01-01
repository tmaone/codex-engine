//! T203 (ORD-199) — the codex home: one self-contained root (`~/.codex`, `CODEX_HOME`) with the
//! §6.3 subtrees; `codex home path|size|prune|migrate`; the legacy XDG trees read only by
//! `migrate`; `CODEX_STATE_DIR` an alias for the deprecation window. Hermetic: temp `HOME`s only.

use std::path::{Path, PathBuf};
use std::process::Command;

struct Home {
    temp: tempfile::TempDir,
}

const LEGACY_ENV: [&str; 9] = [
    "CODEX_HOME",
    "CODEX_STATE_DIR",
    "CODEX_CONFIG_HOME",
    "CODEX_CACHE_DIR",
    "XDG_CONFIG_HOME",
    "XDG_STATE_HOME",
    "XDG_CACHE_HOME",
    "XDG_DATA_HOME",
    "XDG_RUNTIME_DIR",
];

impl Home {
    fn new() -> Home {
        Home {
            temp: tempfile::tempdir().expect("tempdir"),
        }
    }

    fn root(&self) -> &Path {
        self.temp.path()
    }

    fn codex(&self) -> PathBuf {
        self.root().join(".codex")
    }

    fn command(&self, args: &[&str], envs: &[(&str, &str)]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_codex"));
        command.arg("home").args(args);
        command
            .env("HOME", self.root())
            .env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin");
        command.env("NO_COLOR", "1");
        for name in LEGACY_ENV {
            command.env_remove(name);
        }
        command.env_remove("CODEX_SOCKET");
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

    fn json(&self, args: &[&str], envs: &[(&str, &str)]) -> serde_json::Value {
        let (ok, code, out, err) = self.run(args, envs);
        assert!(
            ok,
            "`codex home {}` failed ({code}): {out}\n{err}",
            args.join(" ")
        );
        serde_json::from_str(&out).unwrap_or_else(|error| panic!("bad json ({error}): {out}"))
    }
}

fn write(path: &Path, bytes: &[u8]) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("mkdir");
    }
    std::fs::write(path, bytes).expect("write");
}

#[test]
fn a_fresh_home_gives_dot_codex_as_the_root() {
    let home = Home::new();
    let value = home.json(&["path", "--json"], &[]);
    assert_eq!(
        value["root"].as_str().unwrap(),
        home.codex().display().to_string()
    );
    assert_eq!(value["source"].as_str().unwrap(), "default");
    assert_eq!(value["mode"].as_str().unwrap(), "0700");
    // the root was created 0700
    use std::os::unix::fs::PermissionsExt;
    let mode = std::fs::metadata(home.codex())
        .expect("root exists")
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(mode, 0o700);
    // no legacy directory was created
    assert!(!home.root().join(".config/codex").exists());
    assert!(!home.root().join(".local/state/codex").exists());
    assert!(!home.root().join(".local/share/codex").exists());
    assert!(!home.root().join(".cache/codex").exists());
    // the plain form prints the root only
    let (ok, _, out, _) = home.run(&["path"], &[]);
    assert!(ok);
    assert_eq!(out.trim(), home.codex().display().to_string());
}

#[test]
fn codex_home_moves_the_root_and_the_config_write_lands_there() {
    let home = Home::new();
    let moved = home.root().join("moved");
    let moved_text = moved.display().to_string();
    let value = home.json(&["path", "--json"], &[("CODEX_HOME", moved_text.as_str())]);
    assert_eq!(value["root"].as_str().unwrap(), moved_text);
    assert_eq!(value["source"].as_str().unwrap(), "CODEX_HOME");
    assert_eq!(value["config_root"].as_str().unwrap(), moved_text);
    assert_eq!(value["config_root_source"].as_str().unwrap(), "home");
    assert_eq!(
        value["state_root"].as_str().unwrap(),
        moved.join("state").display().to_string()
    );
    assert_eq!(value["state_root_source"].as_str().unwrap(), "home");

    // a config write lands at <CODEX_HOME>/config.toml, not under ~/.config/codex
    let output = Command::new(env!("CARGO_BIN_EXE_codex"))
        .args(["config", "set", "models.dir", "/nonexistent-models"])
        .env("HOME", home.root())
        .env("CODEX_HOME", &moved)
        .env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin")
        .env("NO_COLOR", "1")
        .output()
        .expect("run codex config set");
    assert!(
        output.status.success(),
        "config set failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(moved.join("config.toml").is_file());
    assert!(!home.root().join(".config/codex/config.toml").exists());
}

#[test]
fn codex_state_dir_still_works_as_an_alias_and_warns_once() {
    let home = Home::new();
    let state = home.root().join("legacy-state");
    let state_text = state.display().to_string();
    let value = home.json(
        &["path", "--json"],
        &[("CODEX_STATE_DIR", state_text.as_str())],
    );
    // the root stays the home; the state root is the alias
    assert_eq!(
        value["root"].as_str().unwrap(),
        home.codex().display().to_string()
    );
    assert_eq!(value["state_root"].as_str().unwrap(), state_text);
    assert_eq!(
        value["state_root_source"].as_str().unwrap(),
        "env:CODEX_STATE_DIR"
    );
    assert_eq!(value["config_root_source"].as_str().unwrap(), "home");

    // the warning is printed once per process (a single command emits it once)
    let (ok, _, _, err) = home.run(
        &["path", "--json"],
        &[("CODEX_STATE_DIR", state_text.as_str())],
    );
    assert!(ok);
    assert!(
        err.contains("CODEX_STATE_DIR is deprecated"),
        "stderr: {err}"
    );
    assert!(err.contains("codex home migrate"));
    assert_eq!(err.matches("CODEX_STATE_DIR is deprecated").count(), 1);
}

#[test]
fn size_reports_each_subtree_with_its_retention() {
    let home = Home::new();
    write(&home.codex().join("config.toml"), b"x = 1\n");
    write(&home.codex().join("cache/a.bin"), b"0123456789");
    write(&home.codex().join("models/m.gguf"), b"01234");
    write(&home.codex().join("state/sessions/s.jsonl"), b"{}");
    let value = home.json(&["size", "--json"], &[]);
    assert_eq!(
        value["root"].as_str().unwrap(),
        home.codex().display().to_string()
    );
    let subtrees = value["subtrees"].as_array().unwrap();
    let by_name = |name: &str| {
        subtrees
            .iter()
            .find(|row| row["name"] == name)
            .unwrap_or_else(|| panic!("missing subtree {name}"))
    };
    assert_eq!(by_name("cache")["bytes"], 10);
    assert_eq!(by_name("cache")["retention"], "prunable");
    assert_eq!(by_name("models")["bytes"], 5);
    assert_eq!(by_name("models")["retention"], "expensive");
    assert_eq!(by_name("index")["exists"], false);
    assert_eq!(by_name("state")["retention"], "irreplaceable");
    assert_eq!(value["total_bytes"], 10 + 5 + 2 + 6);
    let files = value["files"].as_array().unwrap();
    let config = files
        .iter()
        .find(|row| row["name"] == "config.toml")
        .unwrap();
    assert_eq!(config["bytes"], 6);
}

#[test]
fn prune_removes_cache_and_logs_and_deep_adds_index_never_models() {
    let home = Home::new();
    write(&home.codex().join("cache/a.bin"), b"cache");
    write(&home.codex().join("logs/daemon.log"), b"log");
    write(&home.codex().join("index/meta.json"), b"{}");
    write(&home.codex().join("models/model.onnx"), b"weights");
    write(&home.codex().join("graph/g.db"), b"graph");

    // dry run removes nothing
    let dry = home.json(&["prune", "--json", "--dry-run"], &[]);
    assert_eq!(dry["dry_run"], true);
    assert_eq!(dry["freed_bytes"], 0);
    assert!(home.codex().join("cache/a.bin").exists());

    // shallow prune: cache + logs only
    let value = home.json(&["prune", "--json"], &[]);
    assert!(
        value["pruned"]
            .as_array()
            .unwrap()
            .iter()
            .any(|row| row["name"] == "cache" && row["removed"] == true)
    );
    assert!(!home.codex().join("cache").exists());
    assert!(!home.codex().join("logs").exists());
    assert!(
        home.codex().join("index/meta.json").exists(),
        "index stays without --deep"
    );
    assert!(home.codex().join("models/model.onnx").exists());
    assert!(home.codex().join("graph/g.db").exists());

    // deep prune: index goes too; models and the irreplaceable trees stay
    let deep = home.json(&["prune", "--deep", "--json"], &[]);
    assert!(
        deep["pruned"]
            .as_array()
            .unwrap()
            .iter()
            .any(|row| row["name"] == "index" && row["removed"] == true)
    );
    assert!(!home.codex().join("index").exists());
    assert!(
        home.codex().join("models/model.onnx").exists(),
        "models is never pruned"
    );
    assert!(
        home.codex().join("graph/g.db").exists(),
        "graph is never pruned"
    );
}

#[test]
fn migrate_copies_verifies_and_leaves_the_legacy_tree_until_prune() {
    let home = Home::new();
    let legacy_config = home.root().join(".config/codex");
    let legacy_state = home.root().join(".local/state/codex");
    let legacy_cache = home.root().join(".cache/codex");
    write(&legacy_config.join("config.toml"), b"theme = \"dark\"\n");
    write(&legacy_config.join("agents/a.toml"), b"id = \"a\"\n");
    write(&legacy_state.join("sessions/s.jsonl"), b"{\"seq\":1}\n");
    write(&legacy_cache.join("index/tantivy.dat"), b"index-bytes");

    let value = home.json(&["migrate", "--json"], &[]);
    assert_eq!(value["ok"], true);
    assert_eq!(value["copied_files"], 4);
    assert_eq!(value["verified"], 4);
    assert_eq!(value["pruned"].as_array().unwrap().len(), 0);
    // copied to the §6.3 subtrees
    assert_eq!(
        std::fs::read_to_string(home.codex().join("config.toml")).unwrap(),
        "theme = \"dark\"\n"
    );
    assert!(home.codex().join("agents/a.toml").is_file());
    assert!(home.codex().join("state/sessions/s.jsonl").is_file());
    assert!(home.codex().join("index/tantivy.dat").is_file());
    // the old tree is left in place
    assert!(legacy_config.join("config.toml").is_file());
    assert!(legacy_state.join("sessions/s.jsonl").is_file());

    // a second run finds everything already present; --prune removes the legacy trees
    let again = home.json(&["migrate", "--prune", "--json"], &[]);
    assert_eq!(again["ok"], true);
    assert_eq!(again["copied_files"], 0);
    assert_eq!(again["already_present"], 4);
    let pruned = again["pruned"].as_array().unwrap();
    assert_eq!(pruned.len(), 3);
    assert!(!legacy_config.exists());
    assert!(!legacy_state.exists());
    assert!(!legacy_cache.exists());
    // the home copy survives the prune
    assert!(home.codex().join("config.toml").is_file());
    assert!(home.codex().join("state/sessions/s.jsonl").is_file());
}

#[test]
fn migrate_refuses_to_overwrite_a_conflict_and_prunes_nothing() {
    let home = Home::new();
    let legacy_config = home.root().join(".config/codex");
    write(&legacy_config.join("config.toml"), b"legacy = true\n");
    write(&home.codex().join("config.toml"), b"home = true\n");

    let (ok, code, out, err) = home.run(&["migrate", "--prune"], &[]);
    assert!(!ok, "a conflict must fail the migration");
    assert_ne!(code, 0);
    let text = format!("{out}{err}");
    assert!(text.contains("conflict"), "{text}");
    // the home file was not overwritten and the legacy tree is untouched
    assert_eq!(
        std::fs::read_to_string(home.codex().join("config.toml")).unwrap(),
        "home = true\n"
    );
    assert!(legacy_config.join("config.toml").is_file());
}
