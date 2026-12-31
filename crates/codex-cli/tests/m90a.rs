//! ORD-156 M9.0-A acceptance through the CLI and two (three) real daemons on loopback:
//! a network formed by short code, roster CRDT replication, the founder offline, reads and writes
//! through the remote gate with audit on both sides, the catalog, aliases and unmount.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::Duration;

use serde_json::Value;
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

#[test]
fn two_daemons_form_a_network_and_keep_working_with_the_founder_offline() {
    let temp = TempDir::new().expect("tempdir");
    let root = temp.path().to_path_buf();
    let alice = Node::new(&root, "alice");
    let bob = Node::new(&root, "bob");
    let carol = Node::new(&root, "carol");

    // Alice founds the network; her key is the network id's founder fingerprint.
    let init = alice.json(&["net", "init", "mynet", "--node", "alice", "--json"]);
    let alice_id = init["node"].as_str().expect("node id").to_string();
    assert_eq!(init["roles"], serde_json::json!(["coordinator"]));
    assert!(
        init["network_id"]
            .as_str()
            .unwrap_or("")
            .starts_with("mynet:")
    );
    alice.json(&["net", "config", "set", "greeting", "hello", "--json"]);

    // the catalog digest is deterministic across processes (DRISL + CID)
    let caps_one = alice.json(&["net", "caps", "--json"]);
    let caps_two = alice.json(&["net", "caps", "--json"]);
    assert_eq!(caps_one["digest"], caps_two["digest"]);
    assert!(
        caps_one["digest"]
            .as_str()
            .unwrap_or("")
            .starts_with("codex:")
    );
    assert!(
        caps_one["descriptors"]
            .as_array()
            .map(|d| d.len())
            .unwrap_or(0)
            >= 20
    );

    // pairing by short code
    let invite = alice.json(&["net", "invite", "--roles", "member", "--json"]);
    let code = invite["code"].as_str().expect("code").to_string();
    assert_eq!(code.len(), 14);
    let daemon_a = alice.spawn_daemon(&root.join("a.port"));
    let addr_a = wait_addr(&root.join("a.port"));

    let joined = bob.json(&[
        "net", "join", &code, "--peer", &addr_a, "--alias", "a", "--name", "bob", "--json",
    ]);
    let bob_id = joined["node"].as_str().expect("bob id").to_string();
    assert_eq!(joined["members"], 2);
    assert_eq!(joined["epoch"], 2);
    assert_eq!(joined["alias"], "a");
    // the same code cannot be used twice (single-use invite)
    let second_use = bob.failed(&[
        "net", "join", &code, "--peer", &addr_a, "--alias", "a2", "--json",
    ]);
    assert!(second_use.contains("join refused"), "{second_use}");

    // node.<alias>.caps resolves (acceptance 3)
    let caps_cell = bob.json(&["get", "node.a.caps", "--json"]);
    assert_eq!(caps_cell["value"]["verified"], true);
    assert_eq!(caps_cell["value"]["node"], alice_id);
    let descriptors = caps_cell["value"]["descriptors"]
        .as_array()
        .expect("descriptors");
    assert!(descriptors.iter().any(|d| d["id"] == "config.read"));
    assert!(descriptors.iter().any(|d| d["id"] == "network.relay"));

    // default deny: no grant file, no read
    let denied = bob.failed(&["get", "node.a.config.greeting", "--json"]);
    assert!(denied.contains("E_GRANT_DENIED"), "{denied}");

    // grant config.read to Bob -> the read resolves through the remote gate
    alice.json(&[
        "net",
        "grant",
        &bob_id,
        "--capability",
        "config.read",
        "--json",
    ]);
    let read = bob.json(&["get", "node.a.config.greeting", "--json"]);
    assert_eq!(read["value"], "hello");

    // a write without the write grant is refused
    let write_denied = bob.failed(&["net", "set", "a", "greeting", "hi", "--json"]);
    assert!(write_denied.contains("E_GRANT_DENIED"), "{write_denied}");

    // grant config.write -> the write lands on Alice's store
    alice.json(&[
        "net",
        "grant",
        &bob_id,
        "--capability",
        "config.write",
        "--json",
    ]);
    let written = bob.json(&["net", "set", "a", "greeting", "hi", "--json"]);
    assert_eq!(written["value"]["path"], "greeting");
    let local = alice.json(&["net", "config", "get", "greeting", "--json"]);
    assert_eq!(local, "hi");

    // audit on both sides, the chain verified, the roster epoch on every record
    let audit_a = alice.json(&["net", "audit", "--json"]);
    assert_eq!(audit_a["verified"], true);
    let records_a = audit_a["records"].as_array().expect("records");
    assert!(records_a.iter().any(|r| r["direction"] == "in"
        && r["decision"] == "allow"
        && r["capability"] == "config.read"));
    assert!(
        records_a
            .iter()
            .any(|r| r["direction"] == "in" && r["decision"] == "deny")
    );
    assert!(
        records_a
            .iter()
            .all(|r| r["epoch"].as_u64().unwrap_or(0) >= 2)
    );
    let audit_b = bob.json(&["net", "audit", "--json"]);
    assert_eq!(audit_b["verified"], true);
    let records_b = audit_b["records"].as_array().expect("records");
    assert!(
        records_b
            .iter()
            .any(|r| r["direction"] == "out" && r["decision"] == "allow")
    );
    assert!(
        records_b
            .iter()
            .any(|r| r["direction"] == "out" && r["decision"] == "deny")
    );

    // ---- the founder goes offline ----
    let mut daemon_a = daemon_a;
    let _ = daemon_a.kill();
    let _ = daemon_a.wait();

    // Bob still has the whole roster (CRDT replicated) and keeps working
    let bob_status = bob.json(&["net", "status", "--json"]);
    assert_eq!(bob_status["members"], 2);
    assert_eq!(bob_status["epoch"], 2);
    assert_eq!(bob_status["invite_policy"], "member");

    // under the `member` invite policy Bob (a member, no coordinator) invites Carol
    let invite_b = bob.json(&["net", "invite", "--roles", "member", "--json"]);
    let code_b = invite_b["code"].as_str().expect("code").to_string();
    let daemon_b = bob.spawn_daemon(&root.join("b.port"));
    let addr_b = wait_addr(&root.join("b.port"));
    let joined_c = carol.json(&[
        "net", "join", &code_b, "--peer", &addr_b, "--alias", "b", "--name", "carol", "--json",
    ]);
    assert_eq!(joined_c["members"], 3);
    assert_eq!(joined_c["epoch"], 3);
    let bob_status = bob.json(&["net", "status", "--json"]);
    assert_eq!(bob_status["members"], 3, "Bob's log gained Carol's add");

    // Alice comes back and catches up by anti-entropy
    let daemon_a = alice.spawn_daemon(&root.join("a2.port"));
    let _addr_a2 = wait_addr(&root.join("a2.port"));
    let synced = alice.json(&["net", "sync", &addr_b, "--json"]);
    // T187: the roster rides the HELLO reply — the connect absorbs Carol's add before the
    // sync runs, so `added` is 0 and Alice's roster is already at 3 members
    assert_eq!(synced["added"], 0, "Carol's add arrived in the HELLO reply");
    assert_eq!(synced["members"], 3);
    assert_eq!(synced["epoch"], 3);
    let alice_status = alice.json(&["net", "status", "--json"]);
    assert_eq!(alice_status["members"], 3);

    // aliases: rename, then unmount hides the node locally
    let renamed = bob.json(&["net", "alias", "a", "alpha", "--json"]);
    assert_eq!(renamed["alias"], "alpha");
    let remotes = bob.json(&["net", "remotes", "--json"]);
    let aliases = remotes["aliases"].as_array().expect("aliases");
    assert!(
        aliases
            .iter()
            .any(|a| a["alias"] == "alpha" && a["mounted"] == true)
    );
    let unmount_out = bob.run(&["net", "unmount", "alpha"]);
    assert!(unmount_out.status.success());
    let remotes = bob.json(&["net", "remotes", "--json"]);
    let aliases = remotes["aliases"].as_array().expect("aliases");
    assert!(
        aliases
            .iter()
            .any(|a| a["alias"] == "alpha" && a["mounted"] == false)
    );
    let gone = bob.failed(&["get", "node.alpha.caps", "--json"]);
    assert!(
        gone.contains("E_NOT_FOUND") || gone.to_lowercase().contains("not found"),
        "{gone}"
    );
    // an unknown alias is E_NOT_FOUND
    let unknown = bob.failed(&["get", "node.zzz.caps", "--json"]);
    assert!(
        unknown.contains("E_NOT_FOUND") || unknown.to_lowercase().contains("not found"),
        "{unknown}"
    );

    let mut daemon_b = daemon_b;
    let mut daemon_a = daemon_a;
    let _ = daemon_b.kill();
    let _ = daemon_a.kill();
    let _ = daemon_b.wait();
    let _ = daemon_a.wait();
}
