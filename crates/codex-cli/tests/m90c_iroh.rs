//! ORD-159b (T163b): M9.0-C acceptance row 1 — two daemons exchange `CAPS` and `GET` over
//! `IrohTransport` (QUIC/TLS, dial-by-key). Local-only mode: no relay, no discovery, direct
//! 127.0.0.1 addresses (the test never depends on a public relay).
//!
//! Path taken: two separate `codex net serve --transport iroh --no-relay` processes on this host,
//! each with its own state dir + node key (stored through the `CODEX_KEYCHAIN_FILE` seam).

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
            .env("CODEX_IROH_LOCAL", "1")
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

    fn spawn_iroh_daemon(&self, ticket_file: &Path) -> Child {
        self.command(&[
            "net",
            "serve",
            "--transport",
            "iroh",
            "--no-relay",
            "--port-file",
            ticket_file.to_str().unwrap_or(""),
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn iroh daemon")
    }
}

fn wait_ticket(ticket_file: &Path) -> String {
    for _ in 0..400 {
        if let Ok(text) = std::fs::read_to_string(ticket_file) {
            let trimmed = text.trim().to_string();
            if !trimmed.is_empty() {
                return trimmed;
            }
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!(
        "daemon did not write its ticket to {}",
        ticket_file.display()
    );
}

#[test]
fn two_daemons_exchange_caps_and_get_over_iroh() {
    let temp = TempDir::new().expect("tempdir");
    let root = temp.path().to_path_buf();
    let alice = Node::new(&root, "alice");
    let bob = Node::new(&root, "bob");

    // alice founds the network; the node key is her iroh endpoint key
    let init = alice.json(&["net", "init", "irohnet", "--node", "alice", "--json"]);
    let alice_id = init["node"].as_str().expect("alice node id").to_string();
    alice.json(&["net", "config", "set", "greeting", "hello", "--json"]);

    // serve over iroh (local-only: relay disabled, no discovery, 127.0.0.1 only)
    let ticket_file = root.join("alice.ticket");
    let mut daemon = alice.spawn_iroh_daemon(&ticket_file);
    let ticket = wait_ticket(&ticket_file);
    assert!(ticket.starts_with("iroh:"), "{ticket}");
    // the ticket names the codex node id: the endpoint id IS the node id (no second identity)
    assert!(
        ticket.contains(&alice_id),
        "the ticket must carry the node id: {ticket}"
    );
    let status = alice.json(&["net", "status", "--json"]);
    assert_eq!(status["transport"], "iroh");
    assert_eq!(status["ticket"].as_str(), Some(ticket.as_str()));

    // bob joins by short code over the iroh ticket
    let code = alice.json(&["net", "invite", "--roles", "member", "--json"])["code"]
        .as_str()
        .expect("invite")
        .to_string();
    let joined = bob.json(&[
        "net", "join", &code, "--peer", &ticket, "--alias", "a", "--name", "bob", "--json",
    ]);
    assert_eq!(joined["members"], 2);
    let bob_id = joined["node"].as_str().expect("bob node id").to_string();
    // dial-by-key: the peer that answered the HELLO is alice's node id
    assert_eq!(joined["peer"], alice_id.as_str());
    assert_eq!(bob.json(&["net", "status", "--json"])["transport"], "iroh");

    // CAPS over iroh
    let caps = bob.json(&["net", "caps", "a", "--json"]);
    assert!(
        caps["digest"].as_str().unwrap_or("").starts_with("codex:"),
        "{caps}"
    );
    assert_eq!(
        caps["descriptors"].as_array().map(|items| items.len()),
        Some(21)
    );

    // GET over iroh through the gate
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

    // a malformed ticket is a typed error, never a panic
    let bad = bob.failed(&["net", "join", &code, "--peer", "iroh:not-a-ticket"]);
    assert!(
        bad.contains("iroh ticket") || bad.contains("E_VALIDATION"),
        "{bad}"
    );

    // the ticket carries the codex node id beside the endpoint address
    let mut doc: Value =
        serde_json::from_str(ticket.strip_prefix("iroh:").unwrap_or(&ticket)).expect("ticket json");
    assert_eq!(doc["node"], alice_id.as_str());
    // dial-by-key refuses the wrong key: alice's addresses under another endpoint id
    let id = doc["endpoint"]["id"]
        .as_str()
        .expect("endpoint id")
        .to_string();
    let mut wrong_id = id.clone();
    let last = wrong_id.pop().expect("id char");
    wrong_id.push(if last == '0' { '1' } else { '0' });
    doc["endpoint"]["id"] = json!(wrong_id);
    let wrong_ticket = format!(
        "iroh:{}",
        serde_json::to_string(&doc).expect("wrong ticket")
    );
    let wrong = bob.failed(&["net", "join", &code, "--peer", &wrong_ticket]);
    assert!(
        wrong.contains("iroh"),
        "a ticket with another endpoint id must fail with a typed iroh error: {wrong}"
    );

    let _ = daemon.kill();
    let _ = daemon.wait();
}
