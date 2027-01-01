//! T187 (ORD-183) M9.1 part A — what this order landed and can evidence: the node key in the
//! credential store with a one-step migration from the 0600 file and the typed `E_KEYRING_LOCKED`;
//! the libp2p traversal components with non-local addresses accepted; `net remove`/`net reauth`
//! verified through the existing suite (m90c). The iroh relayed path, roster gossip without sync
//! and remote `node.<alias>.graph.*` are carried (D330) and recorded in `tests/M9.1-A-EXIT.md`.

use std::path::Path;
use std::process::Command;

use serde_json::Value;

fn codex(home: &Path, args: &[&str], envs: &[(&str, &str)]) -> (bool, String, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_codex"));
    command
        .args(args)
        .env("HOME", home)
        .env("XDG_CONFIG_HOME", home.join(".config"))
        .env("CODEX_CONFIG_HOME", home.join(".config/codex"))
        .env("CODEX_STATE_DIR", home.join("state"))
        .env("PATH", "/usr/bin:/bin")
        .env_remove("CODEX_NET_KEYSTORE")
        .env_remove("CODEX_KEYCHAIN_FILE")
        .env_remove("CODEX_IROH_LOCAL")
        .env_remove("CODEX_LIBP2P_LOCAL")
        .env_remove("CODEX_NET_PUBLIC_PROBE");
    for (key, value) in envs {
        command.env(key, value);
    }
    let output = command.output().expect("run codex");
    (
        output.status.success(),
        String::from_utf8_lossy(&output.stdout).to_string(),
        String::from_utf8_lossy(&output.stderr).to_string(),
    )
}

fn json(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or_else(|error| panic!("bad json: {error}\n{text}"))
}

#[test]
fn an_existing_file_key_migrates_to_the_credential_store_in_one_recorded_step() {
    let dir = tempfile::tempdir().expect("tempdir");
    let home = std::fs::canonicalize(dir.path()).expect("canonical");
    let state = home.join("state");
    let keychain = home.join("keychain.json");
    let keychain_str = keychain.display().to_string();
    // 1) a node whose key lives in the 0600 file (CODEX_NET_KEYSTORE=file)
    let (ok, out, err) = codex(
        &home,
        &["net", "init", "alpha", "--json"],
        &[
            ("CODEX_NET_KEYSTORE", "file"),
            ("CODEX_KEYCHAIN_FILE", &keychain_str),
        ],
    );
    assert!(ok, "init file-mode: {out}\n{err}");
    let file_key = state.join("net/node.key");
    assert!(file_key.is_file(), "the 0600 file holds the key");
    let node_before = json(&out)["node"].as_str().unwrap_or("").to_string();
    assert!(!node_before.is_empty(), "{out}");

    // 2) the platform store now answers (the file seam stands in): the next read migrates the key
    let (ok, out, err) = codex(
        &home,
        &["net", "status", "--json"],
        &[("CODEX_KEYCHAIN_FILE", &keychain_str)],
    );
    assert!(ok, "status after migration: {out}\n{err}");
    let status = json(&out);
    assert_eq!(status["keystore"].as_str(), Some("keychain"), "{status}");
    assert_eq!(
        status["meta"]["node_id"].as_str(),
        Some(node_before.as_str()),
        "the migrated key is the same node"
    );
    assert!(!file_key.exists(), "the file key is removed after the move");
    let marker = state.join("net/node.key.migrated.json");
    let record: Value =
        serde_json::from_str(&std::fs::read_to_string(&marker).expect("marker")).expect("json");
    assert_eq!(record["migrated"].as_bool(), Some(true), "{record}");
    assert_eq!(record["node"].as_str(), Some(node_before.as_str()));
    assert_eq!(record["from"].as_str(), Some("file (0600 net/node.key)"));
    assert_eq!(record["to"].as_str(), Some("keychain"));
    assert!(keychain.is_file(), "the store holds the key");
    // the key is loaded from the store afterwards (no file needed)
    let (ok, out, _) = codex(
        &home,
        &["net", "status", "--json"],
        &[("CODEX_KEYCHAIN_FILE", &keychain_str)],
    );
    assert!(ok);
    assert_eq!(json(&out)["keystore"].as_str(), Some("keychain"));
}

#[test]
fn a_locked_credential_store_is_the_typed_keyring_locked_error() {
    let dir = tempfile::tempdir().expect("tempdir");
    let home = std::fs::canonicalize(dir.path()).expect("canonical");
    let keychain = home.join("keychain.json");
    let keychain_str = keychain.display().to_string();
    // the file seam's `.locked` marker simulates a locked platform store
    std::fs::write(home.join("keychain.locked"), "").expect("locked marker");
    let (ok, _out, err) = codex(
        &home,
        &["net", "init", "beta", "--json"],
        &[("CODEX_KEYCHAIN_FILE", &keychain_str)],
    );
    assert!(!ok, "a locked store refuses a new key with the typed error");
    assert!(err.contains("E_KEYRING_LOCKED"), "{err}");
    // the file fallback still works when the store is explicitly out of the picture
    let (ok, out, err) = codex(
        &home,
        &["net", "init", "beta", "--json"],
        &[
            ("CODEX_NET_KEYSTORE", "file"),
            ("CODEX_KEYCHAIN_FILE", &keychain_str),
        ],
    );
    assert!(ok, "file fallback: {out}\n{err}");
    assert!(home.join("state/net/node.key").is_file());
}

// ── item 3 (continued): the roster rides the HELLO reply (T187 anti-entropy, no `net sync`) ──

struct Node {
    home: std::path::PathBuf,
    state: std::path::PathBuf,
}

impl Node {
    fn new(root: &Path, name: &str) -> Self {
        let home = root.join(name);
        let state = home.join("state");
        std::fs::create_dir_all(&home).expect("home");
        std::fs::create_dir_all(&state).expect("state");
        Self { home, state }
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_codex"));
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

    fn run(&self, args: &[&str]) -> std::process::Output {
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

    fn spawn_daemon(&self, port_file: &Path) -> std::process::Child {
        self.command(&[
            "net",
            "serve",
            "--addr",
            "127.0.0.1:0",
            "--port-file",
            port_file.to_str().unwrap_or(""),
        ])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .expect("spawn daemon")
    }

    fn port_file(&self) -> std::path::PathBuf {
        self.home.join("port")
    }
}

fn wait_port(port_file: &Path) -> String {
    for _ in 0..200 {
        if let Ok(text) = std::fs::read_to_string(port_file) {
            let trimmed = text.trim().to_string();
            if !trimmed.is_empty() {
                return trimmed;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    panic!(
        "daemon did not write its address to {}",
        port_file.display()
    );
}

fn member_ids(node: &Node) -> Vec<String> {
    let status = node.json(&["net", "status", "--json"]);
    status["roster"]["members"]
        .as_array()
        .expect("members")
        .iter()
        .filter_map(|member| member["node"].as_str().map(str::to_string))
        .collect()
}

#[test]
fn a_roster_change_reaches_a_peer_on_its_next_request_without_net_sync() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = std::fs::canonicalize(dir.path()).expect("canonical");
    let alice = Node::new(&root, "alice");
    let bob = Node::new(&root, "bob");
    let carol = Node::new(&root, "carol");

    let init = alice.json(&["net", "init", "home", "--node", "alice", "--json"]);
    assert!((init["node"].as_str().unwrap_or("")).len() > 8);
    alice.json(&["net", "config", "set", "greeting", "hello", "--json"]);
    let mut daemon = alice.spawn_daemon(&alice.port_file());
    let addr_a = wait_port(&alice.port_file());

    // bob joins through alice's invite: both logs hold alice + bob
    let code_a = alice.json(&["net", "invite", "--roles", "member", "--json"]);
    let code_a = code_a["code"].as_str().expect("code").to_string();
    let joined = bob.json(&[
        "net", "join", &code_a, "--peer", &addr_a, "--alias", "a", "--name", "bob", "--json",
    ]);
    let bob_id = joined["node"].as_str().expect("bob id").to_string();
    alice.json(&[
        "net",
        "grant",
        &bob_id,
        "--capability",
        "config.read",
        "--json",
    ]);
    assert_eq!(member_ids(&bob).len(), 2, "bob knows alice and bob");

    // alice changes the roster: carol joins — bob is not asked and runs no `net sync`
    let code_b = alice.json(&["net", "invite", "--roles", "member", "--json"]);
    let code_b = code_b["code"].as_str().expect("code").to_string();
    let carol_joined = carol.json(&[
        "net", "join", &code_b, "--peer", &addr_a, "--alias", "a", "--name", "carol", "--json",
    ]);
    let carol_id = carol_joined["node"].as_str().expect("carol id").to_string();
    assert!(
        member_ids(&alice).contains(&carol_id),
        "alice's roster has carol"
    );
    assert_eq!(
        member_ids(&bob).len(),
        2,
        "bob has not contacted alice yet: no push channel, only anti-entropy"
    );

    // bob's next request to alice carries the roster (HELLO) and converges without `net sync`
    let greeting = bob.json(&["net", "get", "a", "config.greeting", "--json"]);
    assert_eq!(greeting, serde_json::json!("hello"));
    let members = member_ids(&bob);
    assert_eq!(
        members.len(),
        3,
        "bob learned carol on the next request: {members:?}"
    );
    assert!(members.contains(&carol_id), "{members:?}");
    let bob_events = bob.json(&["net", "status", "--json"])["events"]
        .as_u64()
        .expect("events");
    assert_eq!(
        bob_events, 3,
        "bob's log grew with the merged events: {bob_events}"
    );

    let _ = daemon.kill();
    let _ = daemon.wait();
}

#[test]
fn a_remote_node_serves_its_host_graph_under_a_grant_and_denies_an_ungranted_domain() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = std::fs::canonicalize(dir.path()).expect("canonical");
    let alice = Node::new(&root, "alice");
    let bob = Node::new(&root, "bob");
    let init = alice.json(&["net", "init", "home", "--node", "alice", "--json"]);
    let _ = init;
    alice.json(&["net", "config", "set", "greeting", "hello", "--json"]);
    let mut daemon = alice.spawn_daemon(&alice.port_file());
    let addr_a = wait_port(&alice.port_file());
    let code_a = alice.json(&["net", "invite", "--roles", "member", "--json"]);
    let code_a = code_a["code"].as_str().expect("code").to_string();
    let joined = bob.json(&[
        "net", "join", &code_a, "--peer", &addr_a, "--alias", "a", "--name", "bob", "--json",
    ]);
    let bob_id = joined["node"].as_str().expect("bob id").to_string();

    // no graph.read grant: the graph domain is denied (default deny), config still readable
    alice.json(&[
        "net",
        "grant",
        &bob_id,
        "--capability",
        "config.read",
        "--json",
    ]);
    let denied = bob.run(&["graph", "get", "node.a.graph.get.env.PATH", "--json"]);
    let denied_text = format!(
        "{}{}",
        String::from_utf8_lossy(&denied.stdout),
        String::from_utf8_lossy(&denied.stderr)
    );
    assert!(
        !denied.status.success(),
        "ungranted graph.read must be denied: {denied_text}"
    );
    assert!(
        denied_text.contains("E_GRANT_DENIED") || denied_text.contains("denied"),
        "{denied_text}"
    );

    // grant graph.read: node.<alias>.graph.get resolves a cell of alice's host graph
    alice.json(&[
        "net",
        "grant",
        &bob_id,
        "--capability",
        "graph.read",
        "--json",
    ]);
    let path = bob.json(&["graph", "get", "node.a.graph.get.env.PATH", "--json"]);
    let path_text = path.to_string();
    assert!(
        path_text.contains("/usr/bin") && path_text.contains("/bin"),
        "alice's PATH arrives: {path}"
    );
    let home = bob.json(&["graph", "get", "node.a.graph.get.env.HOME", "--json"]);
    let home_text = home.to_string();
    assert!(
        home_text.contains("/alice"),
        "alice's HOME arrives, not bob's: {home}"
    );

    // node.<alias>.graph.tree lists the children of a prefix
    let tree = bob.json(&["graph", "get", "node.a.graph.tree.env", "--json"]);
    let keys: Vec<String> = tree["value"]
        .as_array()
        .expect("keys")
        .iter()
        .filter_map(|v| v.as_str().map(str::to_string))
        .collect();
    assert!(keys.iter().any(|k| k == "env.PATH"), "{keys:?}");
    assert!(keys.iter().any(|k| k == "env.HOME"), "{keys:?}");

    // a remote error maps to the local envelope: an unknown cell is E_NOT_FOUND
    let missing = bob.run(&["graph", "get", "node.a.graph.get.zzz.nope", "--json"]);
    let missing_text = format!(
        "{}{}",
        String::from_utf8_lossy(&missing.stdout),
        String::from_utf8_lossy(&missing.stderr)
    );
    assert!(!missing.status.success(), "{missing_text}");
    assert!(
        missing_text.contains("E_NOT_FOUND") || missing_text.to_lowercase().contains("not found"),
        "{missing_text}"
    );

    // the outbound audit recorded the graph.read reads
    let audit = std::fs::read_to_string(bob.state.join("net/audit.jsonl")).unwrap_or_default();
    assert!(audit.contains("graph.read"), "audit: {audit}");

    let _ = daemon.kill();
    let _ = daemon.wait();
}

#[test]
fn a_remote_node_serves_its_srv_registry_under_a_grant() {
    // T208 (ORD-204): `node.<alias>.srv.<name>` resolves the peer's srv entry (SRV_DESCRIBE) and
    // `node.<alias>.srv` its registry (SRV_LIST), both under the `srv.read` grant, default deny.
    let dir = tempfile::tempdir().expect("tempdir");
    let root = std::fs::canonicalize(dir.path()).expect("canonical");
    let alice = Node::new(&root, "alice");
    let bob = Node::new(&root, "bob");
    alice.json(&["net", "init", "home", "--node", "alice", "--json"]);
    let mut daemon = alice.spawn_daemon(&alice.port_file());
    let addr_a = wait_port(&alice.port_file());
    let code_a = alice.json(&["net", "invite", "--roles", "member", "--json"]);
    let code_a = code_a["code"].as_str().expect("code").to_string();
    let joined = bob.json(&[
        "net", "join", &code_a, "--peer", &addr_a, "--alias", "a", "--name", "bob", "--json",
    ]);
    let bob_id = joined["node"].as_str().expect("bob id").to_string();

    // no srv.read grant: the srv domain is denied (default deny)
    alice.json(&[
        "net",
        "grant",
        &bob_id,
        "--capability",
        "config.read",
        "--json",
    ]);
    let denied = bob.run(&["graph", "get", "node.a.srv.models", "--json"]);
    let denied_text = format!(
        "{}{}",
        String::from_utf8_lossy(&denied.stdout),
        String::from_utf8_lossy(&denied.stderr)
    );
    assert!(
        !denied.status.success(),
        "ungranted srv.read must be denied: {denied_text}"
    );
    assert!(
        denied_text.contains("E_GRANT_DENIED") || denied_text.contains("denied"),
        "{denied_text}"
    );

    // grant srv.read: node.<alias>.srv.<name> resolves the entry, node.<alias>.srv the registry
    alice.json(&[
        "net",
        "grant",
        &bob_id,
        "--capability",
        "srv.read",
        "--json",
    ]);
    let entry = bob.json(&["graph", "get", "node.a.srv.models", "--json"]);
    let entry_text = entry.to_string();
    assert!(
        entry_text.contains("interface srv.models"),
        "alice's srv/models entry arrives with its IDL: {entry}"
    );
    assert!(entry_text.contains("local:codexd/models"), "{entry}");
    let listed = bob.json(&["graph", "get", "node.a.srv", "--json"]);
    let names: Vec<String> = listed["value"]
        .as_array()
        .expect("entries")
        .iter()
        .filter_map(|entry| entry["name"].as_str().map(str::to_string))
        .collect();
    assert_eq!(
        names,
        [
            "cpu", "models", "jobs", "graph", "recall", "audit", "shares"
        ]
    );

    // an unknown entry is the remote's E_NOT_FOUND
    let missing = bob.run(&["graph", "get", "node.a.srv.nope", "--json"]);
    let missing_text = format!(
        "{}{}",
        String::from_utf8_lossy(&missing.stdout),
        String::from_utf8_lossy(&missing.stderr)
    );
    assert!(!missing.status.success(), "{missing_text}");
    assert!(missing_text.contains("E_NOT_FOUND"), "{missing_text}");

    // the outbound audit recorded the srv.read reads
    let audit = std::fs::read_to_string(bob.state.join("net/audit.jsonl")).unwrap_or_default();
    assert!(audit.contains("srv.read"), "audit: {audit}");

    let _ = daemon.kill();
    let _ = daemon.wait();
}
