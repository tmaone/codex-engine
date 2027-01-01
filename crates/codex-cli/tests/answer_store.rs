//! T210 (ORD-206) — the answer store: `codex answers get|pin|unpin|list|prune|share|judge`.
//! A repeated identical request does not recompute; pin/unpin; the LFU promotion and the pinned
//! ledger survive a restart (each CLI call is a fresh process); a capability judgment is stored
//! with provenance; the reuse policy; the share round-trip.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

struct Home {
    _dir: tempfile::TempDir,
    root: PathBuf,
}

impl Home {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = std::fs::canonicalize(dir.path()).expect("canonical");
        Self { _dir: dir, root }
    }

    fn answers_root(&self) -> PathBuf {
        self.root.join(".codex/answers")
    }

    fn run(&self, args: &[&str]) -> (bool, String, String) {
        let mut command = Command::new(env!("CARGO_BIN_EXE_codex"));
        command
            .args(args)
            .env("HOME", &self.root)
            .env("XDG_CONFIG_HOME", self.root.join(".config"))
            .env("CODEX_CONFIG_HOME", self.root.join(".config/codex"))
            .env("CODEX_STATE_DIR", self.root.join("state"))
            .env("PATH", "/usr/bin:/bin")
            .env("CODEX_NET_KEYSTORE", "file")
            .env("CODEX_KEYCHAIN_FILE", self.root.join("keychain.json"));
        let output = command.output().expect("run codex");
        (
            output.status.success(),
            String::from_utf8_lossy(&output.stdout).to_string(),
            String::from_utf8_lossy(&output.stderr).to_string(),
        )
    }

    fn json(&self, args: &[&str]) -> Value {
        let (ok, out, err) = self.run(args);
        assert!(ok, "codex {args:?} failed:\n{err}\n{out}");
        serde_json::from_str(&out).unwrap_or_else(|error| panic!("bad json: {error}\n{out}"))
    }

    /// A fake binary whose `--version` prints `text`.
    fn fake_binary(&self, name: &str, version_line: &str) -> String {
        let path = self.root.join(name);
        std::fs::write(&path, format!("#!/bin/sh\necho \"{version_line}\"\n")).expect("write");
        let mut permissions = std::fs::metadata(&path).expect("metadata").permissions();
        {
            use std::os::unix::fs::PermissionsExt;
            permissions.set_mode(0o755);
        }
        std::fs::set_permissions(&path, permissions).expect("chmod");
        path.to_string_lossy().to_string()
    }

    fn config(&self, name: &str, body: &Value) -> String {
        let path = self.root.join(name);
        std::fs::write(&path, serde_json::to_string_pretty(body).expect("json")).expect("write");
        path.to_string_lossy().to_string()
    }

    fn judge(&self, binary: &str, config: &str) -> Value {
        self.json(&["answers", "judge", binary, "--config", config, "--json"])
    }
}

fn simple_config() -> Value {
    serde_json::json!({"min_version": "0.1.0", "requires": ["codex.jobs", "codex.model.infer"]})
}

#[test]
fn a_repeated_request_is_reused_and_the_judgment_is_stored_with_provenance() {
    let home = Home::new();
    let binary = home.fake_binary("fake-tool", "fake-tool 1.2.3");
    let config = home.config("caps.json", &simple_config());

    let first = home.judge(&binary, &config);
    assert_eq!(first["reused"], false, "{first}");
    assert_eq!(first["answer"]["satisfied"], true, "{first}");
    assert_eq!(first["answer"]["version"], "fake-tool 1.2.3");
    let key = first["key"].as_str().expect("key").to_string();
    assert!(key.starts_with("judgment.capability:"), "{key}");
    assert_eq!(first["hits"], 1);

    // the same question again: the stored answer, not a recompute
    let second = home.judge(&binary, &config);
    assert_eq!(second["reused"], true, "{second}");
    assert_eq!(second["key"], key.as_str());
    assert_eq!(second["answer"], first["answer"]);

    // the stored entry carries the provenance
    let listed = home.json(&["answers", "list", "--json"]);
    assert_eq!(listed["count"], 1, "{listed}");
    assert_eq!(listed["pinned"], 0);
    let entry = &listed["entries"][0];
    assert_eq!(entry["key"], key.as_str());
    assert_eq!(entry["kind"], "judgment.capability");
    assert_eq!(entry["state"], "computed");
    assert_eq!(entry["determinism"], "deterministic");
    assert_eq!(entry["hits"], 2);
    assert_eq!(entry["provenance"]["node"], "local");
    assert_eq!(
        entry["provenance"]["capability_class"],
        "judgment.capability"
    );
    assert_eq!(entry["provenance"]["runtime"], "fake-tool 1.2.3");
    assert_eq!(entry["provenance"]["model_hash"], "-");
    let clock = entry["provenance"]["clock"].as_str().expect("clock");
    assert!(clock.ends_with('Z') && clock.contains('T'), "{clock}");
    assert_eq!(entry["answer"]["satisfied"], true);

    // `answers get` is a use: it bumps the hits and shows the provenance
    let got = home.json(&["answers", "get", &key, "--json"]);
    assert_eq!(got["key"], key.as_str());
    assert_eq!(got["hits"], 3);
    let (ok, out, err) = home.run(&["answers", "get", &key]);
    assert!(ok, "{out}\n{err}");
    assert!(
        out.contains("provenance: node=local capability=judgment.capability"),
        "{out}"
    );
    assert!(out.contains("runtime=fake-tool 1.2.3"), "{out}");

    // an unknown key is E_NOT_FOUND
    let (ok, out, err) = home.run(&["answers", "get", "judgment.capability:0000000000000000"]);
    assert!(!ok, "{out}");
    assert!(format!("{out}{err}").contains("E_NOT_FOUND"), "{out}{err}");
}

#[test]
fn pin_unpin_and_prune_keep_the_pinned_ledger() {
    let home = Home::new();
    let binary = home.fake_binary("fake-tool", "fake-tool 1.2.3");
    let config = home.config("caps.json", &simple_config());
    let key = home.judge(&binary, &config)["key"]
        .as_str()
        .expect("key")
        .to_string();

    // pin: the entry moves to the pinned ledger
    let pinned = home.json(&["answers", "pin", &key, "--json"]);
    assert_eq!(pinned["state"], "pinned", "{pinned}");
    let listed = home.json(&["answers", "list", "--json"]);
    assert_eq!(listed["pinned"], 1, "{listed}");
    let ledger = home.answers_root().join("pinned/ledger.json");
    let snapshot: Value =
        serde_json::from_str(&std::fs::read_to_string(&ledger).expect("the ledger snapshot"))
            .expect("json");
    assert_eq!(snapshot["count"], 1, "{snapshot}");
    assert_eq!(snapshot["entries"][0]["key"], key.as_str());

    // prune drops the cache tier only: the pinned entry stays
    let pruned = home.json(&["answers", "prune", "--json"]);
    assert_eq!(pruned["pruned"], 0, "{pruned}");
    let listed = home.json(&["answers", "list", "--json"]);
    assert_eq!(listed["count"], 1);
    assert_eq!(listed["entries"][0]["state"], "pinned");

    // unpin: back to the prunable cache tier, then prune removes it
    let unpinned = home.json(&["answers", "unpin", &key, "--json"]);
    assert_eq!(unpinned["state"], "computed", "{unpinned}");
    let listed = home.json(&["answers", "list", "--json"]);
    assert_eq!(listed["pinned"], 0, "{listed}");
    let pruned = home.json(&["answers", "prune", "--json"]);
    assert_eq!(pruned["pruned"], 1, "{pruned}");
    let listed = home.json(&["answers", "list", "--json"]);
    assert_eq!(listed["count"], 0, "{listed}");

    // pin/unpin errors
    let (ok, out, err) = home.run(&["answers", "pin", "judgment.capability:0000000000000000"]);
    assert!(!ok, "{out}");
    assert!(format!("{out}{err}").contains("E_NOT_FOUND"), "{out}{err}");
    // unpinning a missing key is E_NOT_FOUND (the entry was pruned)
    let (ok, out, err) = home.run(&["answers", "unpin", &key]);
    assert!(!ok, "{out}");
    assert!(format!("{out}{err}").contains("E_NOT_FOUND"), "{out}{err}");
}

#[test]
fn the_lfu_promotion_and_the_pinned_ledger_survive_a_restart() {
    let home = Home::new();
    let binary = home.fake_binary("fake-tool", "fake-tool 1.2.3");
    let config = home.config("caps.json", &simple_config());
    let key = home.judge(&binary, &config)["key"]
        .as_str()
        .expect("key")
        .to_string();

    // two more uses (the first compute counted one): the third use promotes to the pinned ledger
    let second = home.json(&["answers", "get", &key, "--json"]);
    assert_eq!(second["state"], "computed", "{second}");
    assert_eq!(second["hits"], 2);
    let third = home.json(&["answers", "get", &key, "--json"]);
    assert_eq!(third["state"], "pinned", "{third}");
    assert_eq!(third["hits"], 3);

    // a fresh process (the CLI) sees the pinned entry and its ledger; prune keeps it
    let listed = home.json(&["answers", "list", "--json"]);
    assert_eq!(listed["pinned"], 1, "{listed}");
    assert_eq!(listed["entries"][0]["state"], "pinned");
    let ledger = home.answers_root().join("pinned/ledger.json");
    let snapshot: Value =
        serde_json::from_str(&std::fs::read_to_string(&ledger).expect("ledger")).expect("json");
    assert_eq!(snapshot["count"], 1, "{snapshot}");
    assert_eq!(snapshot["entries"][0]["hits"], 3);
    let pruned = home.json(&["answers", "prune", "--json"]);
    assert_eq!(pruned["pruned"], 0, "{pruned}");
    // the next request still reuses the pinned answer (hits keep counting)
    let fourth = home.judge(&binary, &config);
    assert_eq!(fourth["reused"], true, "{fourth}");
    assert_eq!(fourth["hits"], 4);
}

#[test]
fn the_reuse_policy_is_respected() {
    let home = Home::new();
    // the same binary path with a new version: the same request, different revision pins
    let binary = home.fake_binary("fake-tool", "fake-tool 1.0.0");
    let config = home.config("caps.json", &simple_config());

    let first = home.judge(&binary, &config);
    let key_old = first["key"].as_str().expect("key").to_string();
    assert_eq!(first["reused"], false);
    // the binary is upgraded: the same path, a new version. The pins changed, so the answer of
    // the old revision is reused under the default `class` policy and reported `stale`.
    let _ = home.fake_binary("fake-tool", "fake-tool 2.0.0");
    let second = home.judge(&binary, &config);
    assert_eq!(second["reused"], true, "{second}");
    assert_eq!(second["state"], "stale", "{second}");
    assert_eq!(
        second["key"],
        key_old.as_str(),
        "the key text is the stored entry's"
    );
    assert_eq!(
        second["answer"]["version"], "fake-tool 1.0.0",
        "the stale answer is the old one"
    );
    assert_eq!(second["hits"], 2);

    // exact: the full key text only
    let exact = home.json(&["answers", "get", &key_old, "--reuse", "exact", "--json"]);
    assert_eq!(exact["key"], key_old.as_str());
    let digest = key_old
        .trim_start_matches("judgment.capability:")
        .split('@')
        .next()
        .expect("digest prefix");
    let class_key = format!("judgment.capability:{digest}");
    let (ok, out, err) = home.run(&["answers", "get", &class_key, "--reuse", "exact"]);
    assert!(!ok, "exact needs the full key text: {out}");
    assert!(format!("{out}{err}").contains("E_NOT_FOUND"), "{out}{err}");
    // class: the same kind and digest, any pins
    let class = home.json(&["answers", "get", &class_key, "--reuse", "class", "--json"]);
    assert_eq!(class["kind"], "judgment.capability");
    assert!(
        class["key"].as_str().expect("key").starts_with(&class_key),
        "{class}"
    );
    // any: the kind alone
    let any = home.json(&[
        "answers",
        "get",
        "judgment.capability",
        "--reuse",
        "any",
        "--json",
    ]);
    assert_eq!(any["kind"], "judgment.capability");
    // a kind with no entries misses under any
    let (ok, out, err) = home.run(&["answers", "get", "model.infer", "--reuse", "any"]);
    assert!(!ok, "{out}");
    assert!(format!("{out}{err}").contains("E_NOT_FOUND"), "{out}{err}");
    // a bad policy is a validation error
    let (ok, out, err) = home.run(&["answers", "get", &key_old, "--reuse", "sometimes"]);
    assert!(!ok, "{out}");
    assert!(format!("{out}{err}").contains("E_VALIDATION"), "{out}{err}");
}

#[test]
fn the_share_round_trips_into_another_home() {
    let alice = Home::new();
    let bob = Home::new();
    // the same binary and the same config on both hosts: the same request, the same key
    let shared = tempfile::tempdir().expect("shared tempdir");
    let binary_path = shared.path().join("fake-tool");
    std::fs::write(&binary_path, "#!/bin/sh\necho \"fake-tool 1.2.3\"\n").expect("write");
    {
        use std::os::unix::fs::PermissionsExt;
        let mut permissions = std::fs::metadata(&binary_path)
            .expect("metadata")
            .permissions();
        permissions.set_mode(0o755);
        std::fs::set_permissions(&binary_path, permissions).expect("chmod");
    }
    let binary = binary_path.to_string_lossy().to_string();
    let config_path = shared.path().join("caps.json");
    std::fs::write(
        &config_path,
        serde_json::to_string_pretty(&simple_config()).expect("json"),
    )
    .expect("write");
    let config = config_path.to_string_lossy().to_string();
    let key = alice.judge(&binary, &config)["key"]
        .as_str()
        .expect("key")
        .to_string();
    alice.json(&["answers", "pin", &key, "--json"]);

    // publish: the pinned set as the `answers` share snapshot
    let published = alice.json(&["answers", "share", "--json"]);
    assert_eq!(published["action"], "published", "{published}");
    assert_eq!(published["count"], 1, "{published}");
    let digest = published["digest"].as_str().expect("digest");
    assert!(digest.starts_with("s1:"), "{digest}");
    let snapshot_path = PathBuf::from(published["path"].as_str().expect("path"));
    assert!(snapshot_path.exists(), "{}", snapshot_path.display());
    assert_eq!(
        snapshot_path,
        alice.answers_root().join("share/answers.json")
    );

    // import into bob's store: the pinned answer arrives, and bob's store answers without a
    // recompute
    let imported = bob.json(&[
        "answers",
        "share",
        "--import",
        snapshot_path.to_str().expect("path"),
        "--json",
    ]);
    assert_eq!(imported["action"], "imported", "{imported}");
    assert_eq!(imported["count"], 1, "{imported}");
    let listed = bob.json(&["answers", "list", "--json"]);
    assert_eq!(listed["count"], 1, "{listed}");
    assert_eq!(listed["pinned"], 1);
    assert_eq!(listed["entries"][0]["key"], key.as_str());
    assert_eq!(listed["entries"][0]["state"], "pinned");
    assert_eq!(listed["entries"][0]["answer"]["satisfied"], true);
    // bob's judgment of the same binary and config is the shared answer (no recompute)
    let reused = bob.judge(&binary, &config);
    assert_eq!(reused["reused"], true, "{reused}");
    assert_eq!(reused["key"], key.as_str());
    // a bad snapshot file is a validation error
    let bad = bob.root.join("bad.json");
    std::fs::write(&bad, "{\"entries\": \"not-an-array\"}").expect("write");
    let (ok, out, err) = bob.run(&["answers", "share", "--import", bad.to_str().expect("path")]);
    assert!(!ok, "{out}");
    assert!(format!("{out}{err}").contains("E_VALIDATION"), "{out}{err}");
    // a missing snapshot file is E_NOT_FOUND
    let (ok, out, err) = bob.run(&["answers", "share", "--import", "/no/such/snapshot.json"]);
    assert!(!ok, "{out}");
    assert!(format!("{out}{err}").contains("E_NOT_FOUND"), "{out}{err}");
}

#[test]
fn the_listing_and_the_prune_show_the_store_shape() {
    let home = Home::new();
    let (ok, out, _) = home.run(&["answers", "list"]);
    assert!(ok, "{out}");
    assert!(out.contains("empty"), "{out}");
    let binary = home.fake_binary("fake-tool", "fake-tool 1.2.3");
    let config = home.config("caps.json", &simple_config());
    home.judge(&binary, &config);
    let (ok, out, err) = home.run(&["answers", "list"]);
    assert!(ok, "{out}\n{err}");
    assert!(out.contains("judgment.capability:"), "{out}");
    assert!(out.contains("1 entries, 0 pinned"), "{out}");
    let (ok, out, err) = home.run(&["answers", "prune"]);
    assert!(ok, "{out}\n{err}");
    assert!(out.contains("pruned 1"), "{out}");
    assert!(
        !Path::new(&home.answers_root().join("cache")).exists()
            || home.json(&["answers", "list", "--json"])["count"] == 0
    );
}
