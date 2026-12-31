//! ORD-160 (T164) acceptance row 2: the same federation flow **over the libp2p backend**
//! (libp2p 0.57: TCP + Noise + yamux, the `/codex/1` stream protocol, direct loopback multiaddr).
//! Two networks (2 + 2 nodes); one signed peering record; one capability exchanged over libp2p;
//! an unpeered capability refused (E_GRANT_DENIED); audit on both sides with the peering record id.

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
            "--transport",
            "libp2p",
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
    for _ in 0..600 {
        if let Ok(text) = std::fs::read_to_string(port_file) {
            let trimmed = text.trim().to_string();
            if trimmed.starts_with("libp2p:") {
                return trimmed;
            }
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!(
        "daemon did not write its libp2p ticket to {}",
        port_file.display()
    );
}

fn invite_code(node: &Node) -> String {
    node.json(&["net", "invite", "--roles", "member", "--json"])["code"]
        .as_str()
        .expect("invite code")
        .to_string()
}

fn audit_records(state: &Path) -> Vec<Value> {
    let path = state.join("net").join("audit.jsonl");
    std::fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str::<Value>(line).expect("audit line"))
        .collect()
}

#[test]
fn federated_networks_exchange_one_capability_over_libp2p() {
    let temp = TempDir::new().expect("tempdir");
    let root = temp.path().to_path_buf();
    let a1 = Node::new(&root, "a1");
    let a2 = Node::new(&root, "a2");
    let b1 = Node::new(&root, "b1");
    let b2 = Node::new(&root, "b2");

    // ── network A: a1 founds, a2 joins ──
    let init_a = a1.json(&["net", "init", "alpha", "--node", "a1", "--json"]);
    let a1_id = init_a["node"].as_str().expect("a1 id").to_string();
    let a_net = init_a["network_id"]
        .as_str()
        .expect("A network id")
        .to_string();
    a1.json(&[
        "net",
        "config",
        "set",
        "greeting",
        "hello-from-alpha",
        "--json",
    ]);
    let port_a = root.join("a1.port");
    let mut daemon_a = a1.spawn_daemon(&port_a);
    let addr_a = wait_addr(&port_a);
    assert_eq!(a1.json(&["net", "status", "--json"])["transport"], "libp2p");
    let code_a = invite_code(&a1);
    let joined_a2 = a2.json(&[
        "net", "join", &code_a, "--peer", &addr_a, "--alias", "a1", "--name", "a2", "--json",
    ]);
    assert_eq!(joined_a2["members"], 2);

    // ── network B: b1 founds, b2 joins ──
    let init_b = b1.json(&["net", "init", "beta", "--node", "b1", "--json"]);
    let b1_id = init_b["node"].as_str().expect("b1 id").to_string();
    let b_net = init_b["network_id"]
        .as_str()
        .expect("B network id")
        .to_string();
    let port_b = root.join("b1.port");
    let mut daemon_b = b1.spawn_daemon(&port_b);
    let addr_b = wait_addr(&port_b);
    assert_eq!(b1.json(&["net", "status", "--json"])["transport"], "libp2p");
    let code_b = invite_code(&b1);
    let joined_b2 = b2.json(&[
        "net", "join", &code_b, "--peer", &addr_b, "--alias", "b1", "--name", "b2", "--json",
    ]);
    assert_eq!(joined_b2["members"], 2);
    assert_ne!(a_net, b_net);

    // b1 addresses a1 as a plain remote
    b1.json(&[
        "net", "peer", "bind", "--alias", "a", "--node", &a1_id, "--addr", &addr_a, "--json",
    ]);

    // ── unpeered: refused on the asking side, before any op leaves B ──
    let unpeered = b1.failed(&["net", "get", "a", "config.greeting", "--json"]);
    assert!(
        unpeered.contains("no peering with network") && unpeered.contains(&a_net),
        "{unpeered}"
    );

    // ── the peering: A exposes config.read to B; B may ask config.read + config.write ──
    let record_a = a1.json(&[
        "net",
        "peer",
        "add",
        &b_net,
        &b1_id,
        "--grant",
        "config.read",
        "--ask",
        "config.read",
        "--json",
    ]);
    let record_a_cid = record_a["record"].as_str().expect("record cid").to_string();
    assert!(record_a_cid.starts_with("codex:"), "{record_a}");
    assert_eq!(record_a["expose"], json!(["config.read"]));
    let record_b = b1.json(&[
        "net",
        "peer",
        "add",
        &a_net,
        &a1_id,
        "--grant",
        "config.read",
        "--ask",
        "config.read",
        "--ask",
        "config.write",
        "--json",
    ]);
    let record_b_cid = record_b["record"].as_str().expect("record cid").to_string();
    assert!(record_b_cid.starts_with("codex:"));

    // only a coordinator signs a peering record
    let not_coordinator = a2.failed(&[
        "net",
        "peer",
        "add",
        &b_net,
        &b1_id,
        "--grant",
        "config.read",
        "--json",
    ]);
    assert!(not_coordinator.contains("coordinator"), "{not_coordinator}");

    let listed = a1.json(&["net", "peer", "list", "--json"]);
    let peerings = listed["peerings"].as_array().expect("peerings");
    assert_eq!(peerings.len(), 1);
    assert_eq!(peerings[0]["network"], b_net.as_str());
    assert_eq!(peerings[0]["record"], record_a_cid.as_str());

    // ── the exchange: one capability over the peering ──
    assert_eq!(
        b1.json(&["net", "get", "a", "config.greeting", "--json"]),
        json!("hello-from-alpha")
    );

    // a capability B may ask but A does not expose is refused by A (E_GRANT_DENIED)
    let not_exposed = b1.failed(&["net", "set", "a", "config.greeting", "overwrite", "--json"]);
    assert!(not_exposed.contains("not exposed"), "{not_exposed}");
    // the value is unchanged
    assert_eq!(
        b1.json(&["net", "get", "a", "config.greeting", "--json"]),
        json!("hello-from-alpha")
    );

    // the peering is per network, signed by the coordinator: b2 syncs B's roster (to learn the
    // peering record b1 signed) and reads the same capability
    b2.json(&[
        "net", "peer", "bind", "--alias", "a", "--node", &a1_id, "--addr", &addr_a, "--json",
    ]);
    b2.json(&["net", "sync", &addr_b, "--json"]);
    assert_eq!(
        b2.json(&["net", "get", "a", "config.greeting", "--json"]),
        json!("hello-from-alpha")
    );

    // ── both sides audited with the peering record id and the roster epoch ──
    let audit_a = audit_records(&a1.state);
    let allowed_in = audit_a
        .iter()
        .find(|record| {
            record["direction"] == "in"
                && record["decision"] == "allow"
                && record["capability"] == "config.read"
                && record["peering"] == record_a_cid.as_str()
        })
        .unwrap_or_else(|| panic!("A must audit the federated read: {audit_a:?}"));
    assert!(allowed_in["epoch"].as_u64().unwrap_or(0) >= 1);
    let denied_in = audit_a
        .iter()
        .find(|record| {
            record["direction"] == "in"
                && record["decision"] == "deny"
                && record["peering"] == record_a_cid.as_str()
        })
        .unwrap_or_else(|| panic!("A must audit the refusal: {audit_a:?}"));
    assert_eq!(denied_in["capability"], "config.write");

    let audit_b = audit_records(&b1.state);
    let allowed_out = audit_b
        .iter()
        .find(|record| {
            record["direction"] == "out"
                && record["decision"] == "allow"
                && record["peering"] == record_b_cid.as_str()
        })
        .unwrap_or_else(|| panic!("B must audit the federated read: {audit_b:?}"));
    assert_eq!(allowed_out["principal"], a1_id.as_str());
    assert!(
        audit_b
            .iter()
            .any(|record| record["direction"] == "out" && record["decision"] == "deny"),
        "B must audit the refusal: {audit_b:?}"
    );

    // ── revoke closes the peering again ──
    let revoked = a1.json(&["net", "peer", "revoke", &b_net, "--json"]);
    assert_eq!(revoked["revoked"], b_net.as_str());
    assert_eq!(
        a1.json(&["net", "peer", "list", "--json"])["peerings"],
        json!([])
    );
    let after_revoke = b1.failed(&["net", "get", "a", "config.greeting", "--json"]);
    assert!(
        after_revoke.contains("no peering with network") || after_revoke.contains("E_GRANT_DENIED"),
        "{after_revoke}"
    );

    let _ = daemon_a.kill();
    let _ = daemon_a.wait();
    let _ = daemon_b.kill();
    let _ = daemon_b.wait();
}
