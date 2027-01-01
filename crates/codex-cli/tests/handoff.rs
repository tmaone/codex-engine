//! ORD-208 / T212 — capability handoff: a peer holding a grant on a node hands a scoped,
//! revocable, lease-bound handle to a third peer. Three nodes on loopback: alice (the srv node),
//! bob (holds the grant), carol (the delegate).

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
            .env("CODEX_NET_KEYSTORE", "file")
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
        let args = [
            "net",
            "serve",
            "--addr",
            "127.0.0.1:0",
            "--port-file",
            &port_file.to_string_lossy(),
        ];
        self.command(&args)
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
    panic!("no address in {}", port_file.display());
}

struct Net {
    alice: Node,
    bob: Node,
    carol: Node,
    bob_id: String,
    carol_id: String,
    children: Vec<Child>,
}

impl Net {
    fn form(root: &Path) -> Self {
        let alice = Node::new(root, "alice");
        let bob = Node::new(root, "bob");
        let carol = Node::new(root, "carol");
        alice.json(&["net", "init", "netb", "--node", "alice", "--json"]);
        let mut children = Vec::new();
        children.push(alice.spawn_daemon(&root.join("a.port")));
        let addr_a = wait_addr(&root.join("a.port"));
        let join = |node: &Node, name: &str| -> String {
            let invite = alice.json(&["net", "invite", "--roles", "member", "--json"]);
            let code = invite["code"].as_str().expect("code").to_string();
            let joined = node.json(&[
                "net", "join", &code, "--peer", &addr_a, "--alias", "a", "--name", name, "--json",
            ]);
            joined["node"].as_str().expect("node id").to_string()
        };
        let bob_id = join(&bob, "bob");
        let carol_id = join(&carol, "carol");
        children.push(bob.spawn_daemon(&root.join("b.port")));
        children.push(carol.spawn_daemon(&root.join("c.port")));
        let addr_b = wait_addr(&root.join("b.port"));
        let addr_c = wait_addr(&root.join("c.port"));
        let bind = |node: &Node, alias: &str, id: &str, addr: &str| {
            node.json(&[
                "net", "peer", "bind", "--alias", alias, "--node", id, "--addr", addr, "--json",
            ]);
        };
        bind(&alice, "bob", &bob_id, &addr_b);
        bind(&alice, "carol", &carol_id, &addr_c);
        bind(&bob, "carol", &carol_id, &addr_c);
        bind(&carol, "bob", &bob_id, &addr_b);
        Self {
            alice,
            bob,
            carol,

            bob_id,
            carol_id,
            children,
        }
    }

    fn cleanup(mut self) {
        for child in &mut self.children {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

fn node_id(node: &Node) -> String {
    node.json(&["net", "status", "--json"])["meta"]["node_id"]
        .as_str()
        .expect("node id")
        .to_string()
}

/// alice grants bob `cpu.run` confined to `work`, plus `srv.read`.
fn grant_bob(net: &Net, work: &Path) {
    net.alice.json(&[
        "net",
        "grant",
        &net.bob_id,
        "--capability",
        "cpu.run",
        "--root",
        &work.to_string_lossy(),
        "--json",
    ]);
    net.alice.json(&[
        "net",
        "grant",
        &net.bob_id,
        "--capability",
        "srv.read",
        "--json",
    ]);
}

#[test]
fn a_handed_off_handle_works_while_the_lease_holds_and_revocation_ends_it() {
    let temp = TempDir::new().expect("tempdir");
    let root = temp.path().to_path_buf();
    let net = Net::form(&root);
    let work = root.join("work");
    std::fs::create_dir_all(&work).expect("work");
    grant_bob(&net, &work);
    assert_eq!(node_id(&net.bob), net.bob_id, "bob id is stable");

    // before any delegation carol holds nothing on alice
    let refused = net.carol.failed(&[
        "cpu",
        "a",
        "--cwd",
        &work.to_string_lossy(),
        "--",
        "/bin/echo",
        "nope",
    ]);
    assert!(refused.contains("E_GRANT_DENIED"), "{refused}");

    // bob hands carol a scoped handle of srv/cpu
    let delegation = net.bob.json(&[
        "srv",
        "share",
        "cpu",
        "--node",
        "a",
        "--to",
        "carol",
        "--scope",
        "cpu.run",
        "--root",
        &work.to_string_lossy(),
        "--ttl",
        "60",
        "--json",
    ]);
    let id = delegation["id"].as_str().expect("id").to_string();
    assert!(id.starts_with("d-"), "{delegation}");
    assert_eq!(delegation["srv"], "cpu", "{delegation}");
    assert_eq!(delegation["capability"], "cpu.run", "{delegation}");
    assert_eq!(delegation["from"], net.bob_id.as_str(), "{delegation}");
    assert_eq!(delegation["to"], net.carol_id.as_str(), "{delegation}");
    assert_eq!(
        delegation["chain"],
        serde_json::json!([net.bob_id]),
        "{delegation}"
    );
    assert_eq!(delegation["state"], "active", "{delegation}");
    assert_eq!(
        delegation["roots"],
        serde_json::json!([work.to_string_lossy()]),
        "{delegation}"
    );

    // carol calls alice through the delegate: the session runs
    let ran = net.carol.json(&[
        "cpu",
        "a",
        "--cwd",
        &work.to_string_lossy(),
        "--json",
        "--",
        "/bin/echo",
        "through the delegate",
    ]);
    assert_eq!(ran["exit"], 0, "{ran}");
    let transcript = ran["transcript"].as_str().expect("transcript");
    assert!(transcript.contains("through the delegate"), "{transcript}");
    // the handed root confines her: outside it the same call is refused
    let outside = net
        .carol
        .failed(&["cpu", "a", "--cwd", "/", "--", "/bin/echo", "no"]);
    assert!(outside.contains("E_GRANT_DENIED"), "{outside}");

    // alice's audit records the chain of the delegated call
    let audit = net.alice.json(&["net", "audit", "--json"]);
    assert_eq!(audit["verified"], true, "{audit}");
    let records = audit["records"].as_array().expect("records");
    let delegated = records
        .iter()
        .find(|record| {
            record["principal"] == net.carol_id.as_str()
                && record["op"] == "SESSION_OPEN"
                && record["decision"] == "allow"
        })
        .unwrap_or_else(|| panic!("no allowed SESSION_OPEN record for carol: {audit}"));
    assert_eq!(delegated["decision"], "allow", "{delegated}");
    assert_eq!(
        delegated["chain"],
        net.bob_id.as_str(),
        "the chain is audited: {delegated}"
    );
    // a direct grant's record carries no chain
    let direct = records
        .iter()
        .find(|record| record["principal"] == net.bob_id.as_str() && record["op"] == "DELEGATE")
        .unwrap_or_else(|| panic!("no DELEGATE record: {audit}"));
    assert_eq!(
        direct["chain"],
        net.bob_id.as_str(),
        "the delegator's own hop: {direct}"
    );

    // the chains are listed on the node that holds them
    let chains = net.bob.json(&["srv", "grants", "--node", "a", "--json"]);
    assert_eq!(chains["count"], 1, "{chains}");
    assert_eq!(chains["delegations"][0]["id"], id.as_str());
    assert_eq!(chains["delegations"][0]["state"], "active");
    let text = net.bob.run(&["srv", "grants", "--node", "a"]);
    assert!(
        String::from_utf8_lossy(&text.stdout).contains(&id),
        "{text:?}"
    );

    // decode revocation: the handle is gone at once
    let revoked = net
        .bob
        .json(&["srv", "revoke", &id, "--node", "a", "--json"]);
    assert_eq!(revoked["revoked"], 1, "{revoked}");
    let refused = net.carol.failed(&[
        "cpu",
        "a",
        "--cwd",
        &work.to_string_lossy(),
        "--",
        "/bin/echo",
        "after revoke",
    ]);
    assert!(refused.contains("E_GRANT_DENIED"), "{refused}");
    let chains = net.bob.json(&["srv", "grants", "--node", "a", "--json"]);
    assert_eq!(chains["delegations"][0]["state"], "revoked", "{chains}");
    // revoking again is a no-op, not an error: 0 revoked
    let again = net
        .bob
        .json(&["srv", "revoke", &id, "--node", "a", "--json"]);
    assert_eq!(again["revoked"], 0, "{again}");

    net.cleanup();
}

#[test]
fn scope_widening_is_refused_and_a_narrower_scope_only_grants_that() {
    let temp = TempDir::new().expect("tempdir");
    let root = temp.path().to_path_buf();
    let net = Net::form(&root);
    let work = root.join("work");
    std::fs::create_dir_all(&work).expect("work");
    grant_bob(&net, &work);

    // bob cannot hand a root wider than his own grant
    let widened = net.bob.failed(&[
        "srv", "share", "cpu", "--node", "a", "--to", "carol", "--scope", "cpu.run", "--root", "/",
        "--ttl", "60",
    ]);
    assert!(widened.contains("E_GRANT_DENIED"), "{widened}");
    assert!(widened.contains("widen"), "{widened}");
    // bob cannot hand a capability he does not hold
    let not_held = net.bob.failed(&[
        "srv",
        "share",
        "cpu",
        "--node",
        "a",
        "--to",
        "carol",
        "--scope",
        "share.write",
        "--ttl",
        "60",
    ]);
    assert!(not_held.contains("E_GRANT_DENIED"), "{not_held}");
    assert!(not_held.contains("holds no grant"), "{not_held}");

    // a narrower scope is accepted: only srv.read, no cpu.run
    let narrow = net.bob.json(&[
        "srv", "share", "cpu", "--node", "a", "--to", "carol", "--scope", "srv.read", "--ttl",
        "60", "--json",
    ]);
    assert_eq!(narrow["capability"], "srv.read", "{narrow}");
    // carol can read the chains (srv.read) but cannot run a session
    let chains = net.carol.json(&["srv", "grants", "--node", "a", "--json"]);
    assert_eq!(chains["count"], 1, "{chains}");
    let refused = net.carol.failed(&[
        "cpu",
        "a",
        "--cwd",
        &work.to_string_lossy(),
        "--",
        "/bin/echo",
        "nope",
    ]);
    assert!(refused.contains("E_GRANT_DENIED"), "{refused}");

    net.cleanup();
}

#[test]
fn the_lease_expiry_revokes_the_chain() {
    let temp = TempDir::new().expect("tempdir");
    let root = temp.path().to_path_buf();
    let net = Net::form(&root);
    let work = root.join("work");
    std::fs::create_dir_all(&work).expect("work");
    grant_bob(&net, &work);

    let delegation = net.bob.json(&[
        "srv",
        "share",
        "cpu",
        "--node",
        "a",
        "--to",
        "carol",
        "--scope",
        "cpu.run",
        "--root",
        &work.to_string_lossy(),
        "--ttl",
        "1",
        "--json",
    ]);
    assert_eq!(delegation["state"], "active", "{delegation}");
    let ran = net.carol.json(&[
        "cpu",
        "a",
        "--cwd",
        &work.to_string_lossy(),
        "--json",
        "--",
        "/bin/echo",
        "before the lease ends",
    ]);
    assert_eq!(ran["exit"], 0, "{ran}");
    std::thread::sleep(Duration::from_millis(2300));
    let refused = net.carol.failed(&[
        "cpu",
        "a",
        "--cwd",
        &work.to_string_lossy(),
        "--",
        "/bin/echo",
        "after the lease",
    ]);
    assert!(refused.contains("E_GRANT_DENIED"), "{refused}");
    let chains = net.bob.json(&["srv", "grants", "--node", "a", "--json"]);
    assert_eq!(chains["delegations"][0]["state"], "expired", "{chains}");

    net.cleanup();
}
