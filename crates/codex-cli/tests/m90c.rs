//! ORD-159 M9.0-C acceptance: node keys in the OS credential store (file seam), roster verbs
//! (`remove`, `reauth` with a fresh key, `leave`), workspace sets + `codex home attach` (verified
//! restore on a fresh host), and the mount surface (plan / absent driver error / address layer).

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::Duration;

use serde_json::{Value, json};
use tempfile::TempDir;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_codex")
}

struct Node {
    home: PathBuf,
    state: PathBuf,
}

impl Node {
    fn new(root: &Path, name: &str) -> Self {
        let home = root.join(name).join("home");
        let state = root.join(name).join("state");
        std::fs::create_dir_all(&home).expect("home");
        std::fs::create_dir_all(&state).expect("state");
        Self { home, state }
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(bin());
        command
            .args(args)
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("HOME", &self.home)
            .env("CODEX_STATE_DIR", &self.state)
            .env("CODEX_KEYCHAIN_FILE", self.state.join("keychain.json"))
            .env("USER", "tester")
            .current_dir(&self.home);
        command
    }

    fn run(&self, args: &[&str]) -> Output {
        self.command(args).output().expect("run codex")
    }

    fn run_env(&self, args: &[&str], env: &[(&str, &str)]) -> Output {
        let mut command = self.command(args);
        for (name, value) in env {
            command.env(name, value);
        }
        command.output().expect("run codex")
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

    fn failed(&self, args: &[&str]) -> String {
        let output = self.run(args);
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(
            !output.status.success(),
            "codex {args:?} should have failed: {text}"
        );
        text
    }

    fn spawn_daemon(&self, port_file: &Path) -> Child {
        self.command(&[
            "net",
            "serve",
            "--addr",
            "127.0.0.1:0",
            "--port-file",
            port_file.to_str().unwrap_or(""),
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn daemon")
    }
}

fn wait_addr(port_file: &Path) -> String {
    for _ in 0..200 {
        if let Ok(text) = std::fs::read_to_string(port_file) {
            let trimmed = text.trim().to_string();
            if !trimmed.is_empty() {
                return trimmed;
            }
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!(
        "daemon did not write its address to {}",
        port_file.display()
    );
}

fn invite_code(node: &Node) -> String {
    node.json(&["net", "invite", "--roles", "member", "--json"])["code"]
        .as_str()
        .expect("invite code")
        .to_string()
}

#[test]
fn keychain_keys_roster_verbs_workspace_home_and_mounts() {
    let temp = TempDir::new().expect("tempdir");
    let root = temp.path().to_path_buf();
    let alice = Node::new(&root, "alice");
    let bob = Node::new(&root, "bob");
    let carol = Node::new(&root, "carol");

    // ── 1. the node key lives in the credential store, not in a 0600 file ──
    let init = alice.json(&["net", "init", "home", "--node", "alice", "--json"]);
    let alice_id = init["node"].as_str().expect("alice node id").to_string();
    let keychain = std::fs::read_to_string(alice.state.join("keychain.json")).expect("keychain");
    assert!(
        keychain.contains("dev.codex.engine.net.pointer"),
        "{keychain}"
    );
    assert!(
        keychain.contains(&format!("dev.codex.engine.net.{alice_id}")),
        "{keychain}"
    );
    assert!(
        !alice.state.join("net").join("node.key").exists(),
        "the node key must not also sit in the 0600 file"
    );
    assert_eq!(
        alice.json(&["net", "status", "--json"])["keystore"],
        "keychain"
    );

    // the 0600 file fallback, when pinned (CODEX_NET_KEYSTORE=file)
    let fallback = Node::new(&root, "fallback");
    let out = fallback.run_env(
        &["net", "init", "fbst", "--node", "fb", "--json"],
        &[("CODEX_NET_KEYSTORE", "file")],
    );
    assert!(out.status.success());
    assert!(fallback.state.join("net").join("node.key").is_file());
    let fb_status: Value = serde_json::from_slice(
        &fallback
            .run_env(
                &["net", "status", "--json"],
                &[("CODEX_NET_KEYSTORE", "file")],
            )
            .stdout,
    )
    .expect("json");
    assert_eq!(fb_status["keystore"], "file");

    // ── 2. two daemons on loopback: alice founds, bob joins ──
    alice.json(&["net", "config", "set", "greeting", "hello", "--json"]);
    let port_a = root.join("alice.port");
    let mut daemon_a = alice.spawn_daemon(&port_a);
    let addr_a = wait_addr(&port_a);

    let code = invite_code(&alice);
    let joined = bob.json(&[
        "net", "join", &code, "--peer", &addr_a, "--alias", "a", "--name", "bob", "--json",
    ]);
    let bob_id = joined["node"].as_str().expect("bob node id").to_string();
    assert_eq!(joined["members"], 2);
    let bob_keychain =
        std::fs::read_to_string(bob.state.join("keychain.json")).expect("bob keychain");
    assert!(
        bob_keychain.contains(&format!("dev.codex.engine.net.{bob_id}")),
        "{bob_keychain}"
    );
    alice.json(&[
        "net",
        "grant",
        &bob_id,
        "--capability",
        "config.read",
        "--json",
    ]);
    assert_eq!(
        bob.json(&["net", "get", "a", "config.greeting", "--json"]),
        json!("hello")
    );

    // ── 3. roster verbs: remove refuses the node; re-add needs a fresh invite AND fresh key ──
    let removed = alice.json(&["net", "remove", &bob_id, "--json"]);
    assert_eq!(removed["removed"], bob_id.as_str());
    assert_eq!(removed["members"], 1);
    let refused = bob.failed(&["net", "get", "a", "config.greeting", "--json"]);
    assert!(
        refused.contains("not a member"),
        "the removed node is refused: {refused}"
    );
    // a fresh invite does not readmit the removed key: the removal wins
    let stale_code = invite_code(&alice);
    let old_key = bob.failed(&["net", "join", &stale_code, "--peer", &addr_a]);
    assert!(old_key.contains("reauth"), "{old_key}");

    let reauth = alice.json(&["net", "reauth", &bob_id, "--json"]);
    assert_eq!(reauth["removed"], false);
    let fresh_code = reauth["invite"]
        .as_str()
        .expect("reauth invite")
        .to_string();
    assert_ne!(fresh_code, code);
    let rejoined = bob.json(&[
        "net",
        "join",
        &fresh_code,
        "--peer",
        &addr_a,
        "--alias",
        "a",
        "--name",
        "bob",
        "--fresh-key",
        "--json",
    ]);
    let bob2_id = rejoined["node"].as_str().expect("bob2 node id").to_string();
    assert_ne!(bob2_id, bob_id, "reauth must install a fresh key");
    assert_eq!(rejoined["members"], 2);
    let bob_status = bob.json(&["net", "status", "--json"]);
    assert_eq!(bob_status["keystore"], "keychain");
    assert_eq!(bob_status["members"], 2);
    assert!(
        std::fs::read_to_string(bob.state.join("keychain.json"))
            .expect("bob keychain")
            .contains(&format!("dev.codex.engine.net.{bob2_id}"))
    );

    // leave: a self-signed remove; the node is no longer a member
    let left = bob.json(&["net", "leave", "--json"]);
    assert_eq!(left["member"], false);
    assert_eq!(left["node"], bob2_id.as_str());
    assert_eq!(
        bob.json(&["net", "status", "--json"])["roster"]["members"]
            .as_array()
            .map(|members| members.len())
            .unwrap_or(0),
        1
    );

    // ── 4. workspace set + `codex home attach` with per-file hash verification ──
    std::fs::create_dir_all(alice.home.join("work/proj/sub")).expect("dirs");
    std::fs::create_dir_all(alice.home.join(".config/codex")).expect("dirs");
    std::fs::create_dir_all(alice.home.join("other")).expect("dirs");
    std::fs::write(alice.home.join("work/proj/a.txt"), "alpha-content").expect("write");
    std::fs::write(alice.home.join("work/proj/sub/b.txt"), "beta-content").expect("write");
    std::fs::write(
        alice.home.join(".config/codex/prefs.toml"),
        "theme = \"dark\"\n",
    )
    .expect("write");
    std::fs::write(alice.home.join("other/skip.txt"), "not-in-the-set").expect("write");

    let home = alice.home.to_string_lossy().to_string();
    let ws = alice.json(&[
        "net",
        "share",
        "create",
        "homeset",
        "--path",
        &home,
        "--kind",
        "workspace",
        "--home-path",
        "work/proj",
        "--home-path",
        ".config/codex",
        "--require-replicas",
        "1",
        "--json",
    ]);
    assert_eq!(ws["kind"], "workspace");
    assert_eq!(ws["require_replicas"], 1);
    assert_eq!(ws["paths"], json!(["work/proj", ".config/codex"]));
    let ws_files = ws["files"].as_array().expect("files");
    assert_eq!(ws_files.len(), 3, "{ws}");
    assert!(
        ws_files
            .iter()
            .all(|file| !file["path"].as_str().unwrap_or("").starts_with("other/")),
        "paths outside the workspace set are not in it"
    );

    // a workspace set is never public; it needs paths and at least one replica
    let common = alice.failed(&[
        "net",
        "share",
        "create",
        "pubset",
        "--path",
        &home,
        "--kind",
        "workspace",
        "--home-path",
        "work/proj",
        "--visibility",
        "common",
        "--json",
    ]);
    assert!(common.contains("never public"), "{common}");
    let nopath = alice.failed(&[
        "net",
        "share",
        "create",
        "emptyset",
        "--path",
        &home,
        "--kind",
        "workspace",
        "--json",
    ]);
    assert!(nopath.contains("at least one home path"), "{nopath}");
    let zero = alice.failed(&[
        "net",
        "share",
        "create",
        "zeroset",
        "--path",
        &home,
        "--kind",
        "workspace",
        "--home-path",
        "work/proj",
        "--require-replicas",
        "0",
        "--json",
    ]);
    assert!(zero.contains("at least one replica"), "{zero}");

    // a plain files share for the negative attach test
    let plain_dir = root.join("plain");
    std::fs::create_dir_all(&plain_dir).expect("plain");
    std::fs::write(plain_dir.join("x.txt"), "x").expect("write");
    alice.json(&[
        "net",
        "share",
        "create",
        "plain",
        "--path",
        &plain_dir.to_string_lossy(),
        "--json",
    ]);

    // carol joins the network and attaches
    let code2 = invite_code(&alice);
    let carol_joined = carol.json(&[
        "net", "join", &code2, "--peer", &addr_a, "--alias", "a", "--name", "carol", "--json",
    ]);
    let carol_id = carol_joined["node"].as_str().expect("carol id").to_string();
    alice.json(&[
        "net",
        "grant",
        &carol_id,
        "--capability",
        "share.*",
        "--json",
    ]);
    alice.json(&[
        "net",
        "grant",
        &carol_id,
        "--capability",
        "blob.*",
        "--json",
    ]);
    let norep = carol.failed(&["net", "home", "attach", "homeset", "--from", "a", "--json"]);
    assert!(norep.contains("requires 1 replica"), "{norep}");

    // a mirror satisfies the replica requirement
    let mirrored = alice.run(&["net", "share", "add-mirror", "homeset", &bob2_id]);
    assert!(
        mirrored.status.success(),
        "{}",
        String::from_utf8_lossy(&mirrored.stderr)
    );

    let attach = carol.json(&["net", "home", "attach", "homeset", "--from", "a", "--json"]);
    assert_eq!(attach["files"], 3, "{attach}");
    assert_eq!(attach["verified"], 3, "{attach}");
    assert_eq!(attach["restored"], 3, "{attach}");
    assert_eq!(attach["mismatches"], json!([]), "{attach}");
    assert_eq!(attach["paths"], json!(["work/proj", ".config/codex"]));
    assert_eq!(attach["mirrors"], 1);
    assert_eq!(
        std::fs::read_to_string(carol.home.join("work/proj/a.txt")).expect("a"),
        "alpha-content"
    );
    assert_eq!(
        std::fs::read_to_string(carol.home.join("work/proj/sub/b.txt")).expect("b"),
        "beta-content"
    );
    assert_eq!(
        std::fs::read_to_string(carol.home.join(".config/codex/prefs.toml")).expect("prefs"),
        "theme = \"dark\"\n"
    );
    assert!(!carol.home.join("other/skip.txt").exists());
    let record = std::fs::read_to_string(carol.state.join("home/attach-homeset.json"))
        .expect("attach record");
    let record: Value = serde_json::from_str(&record).expect("record json");
    assert_eq!(record["verified"], 3);
    assert_eq!(record["mismatches"], json!([]));

    // a subset path restores only that subtree on a second fresh host
    let erin = Node::new(&root, "erin");
    let code3 = invite_code(&alice);
    let erin_joined = erin.json(&[
        "net", "join", &code3, "--peer", &addr_a, "--alias", "a", "--name", "erin", "--json",
    ]);
    let erin_id = erin_joined["node"].as_str().expect("erin id").to_string();
    alice.json(&[
        "net",
        "grant",
        &erin_id,
        "--capability",
        "share.*",
        "--json",
    ]);
    alice.json(&["net", "grant", &erin_id, "--capability", "blob.*", "--json"]);
    let subset = erin.json(&[
        "net",
        "home",
        "attach",
        "homeset",
        "--from",
        "a",
        "--path",
        "work/proj",
        "--json",
    ]);
    assert_eq!(subset["files"], 2, "{subset}");
    assert_eq!(subset["verified"], 2);
    assert!(erin.home.join("work/proj/a.txt").exists());
    assert!(!erin.home.join(".config/codex/prefs.toml").exists());
    let uncovered = erin.failed(&[
        "net", "home", "attach", "homeset", "--from", "a", "--path", "other", "--json",
    ]);
    assert!(uncovered.contains("not covered"), "{uncovered}");
    let not_workspace = erin.failed(&["net", "home", "attach", "plain", "--from", "a", "--json"]);
    assert!(
        not_workspace.contains("not a workspace set"),
        "{not_workspace}"
    );

    // ── 5. mounts: plan per platform, the absent-driver error, the address layer still works ──
    alice.json(&[
        "net",
        "grant",
        &carol_id,
        "--capability",
        "config.read",
        "--json",
    ]);
    let plan = carol.json(&["mount", "a", "--plan", "--json"]);
    if cfg!(target_os = "macos") {
        assert_eq!(plan["platform"], "macos");
        assert_eq!(
            plan["candidates"],
            json!(["nfs", "macfuse", "fuse-t-fskit", "fuse-t"])
        );
    } else {
        assert_eq!(plan["platform"], "linux");
        assert_eq!(plan["candidates"], json!(["nfs", "fuse3"]));
    }
    assert_eq!(plan["alias"], "a");
    assert_eq!(plan["address_layer"], "node.a.*");
    if plan["driver"].is_null() {
        assert_eq!(plan["available"], false, "{plan}");
        let err = carol.failed(&["mount", "a"]);
        assert!(err.contains("no mount driver is installed"), "{err}");
        assert!(err.contains("address layer still works"), "{err}");
        // the mount is an optimisation: the address layer reads still work
        assert_eq!(
            carol.json(&["net", "get", "a", "config.greeting", "--json"]),
            json!("hello")
        );
    }
    assert_eq!(
        carol.json(&["mount", "--list", "--json"])["mounts"],
        json!([])
    );
    let unknown = carol.failed(&["mount", "zzz", "--plan", "--json"]);
    assert!(unknown.contains("no remote alias"), "{unknown}");

    let _ = daemon_a.kill();
    let _ = daemon_a.wait();
}
