//! ORD-157 M9.0-B acceptance through the CLI and four real daemons on loopback:
//! dispatch (remote config write, audited both sides), bundle reaching a remote and running
//! there, a share syncing two nodes with a conflict copy and a masked secret, a bound remote
//! model answering over the network, and a mirror serving another member.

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

fn write(dir: &Path, name: &str, content: &str) {
    let path = dir.join(name);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("parent");
    }
    std::fs::write(path, content).expect("write");
}

fn read(dir: &Path, name: &str) -> String {
    std::fs::read_to_string(dir.join(name)).expect("read")
}

fn stop(child: Child) {
    let mut child = child;
    let _ = child.kill();
    let _ = child.wait();
}

#[test]
fn dispatch_models_and_shares_work_across_the_network() {
    let temp = TempDir::new().expect("tempdir");
    let root = temp.path().to_path_buf();
    let alice = Node::new(&root, "alice");
    let bob = Node::new(&root, "bob");
    let carol = Node::new(&root, "carol");
    let cnode = Node::new(&root, "cnode");

    // ---- the network: alice founds; bob, carol (mirror member) and cnode (blob-only) join ----
    let init = alice.json(&["net", "init", "netb", "--node", "alice", "--json"]);
    let alice_id = init["node"].as_str().expect("alice id").to_string();
    alice.json(&["net", "config", "set", "greeting", "hello", "--json"]);
    let daemon_a = alice.spawn_daemon(&root.join("a.port"));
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
    let cnode_id = join(&cnode, "cnode");
    let bob_short = bob_id[..8].to_string();
    let alice_short = alice_id[..8].to_string();

    let daemon_b = bob.spawn_daemon(&root.join("b.port"));
    let daemon_carol = carol.spawn_daemon(&root.join("carol.port"));
    let daemon_cnode = cnode.spawn_daemon(&root.join("cnode.port"));
    let addr_b = wait_addr(&root.join("b.port"));
    let addr_carol = wait_addr(&root.join("carol.port"));
    let addr_cnode = wait_addr(&root.join("cnode.port"));
    let _ = bob_id;
    assert!(!bob_short.is_empty() && !alice_short.is_empty() && bob_id != alice_id);
    assert_ne!(carol_id, bob_id);
    assert_ne!(cnode_id, carol_id);

    bob.json(&[
        "net",
        "peer",
        "bind",
        "--alias",
        "carol",
        "--node",
        &carol_id,
        "--addr",
        &addr_carol,
        "--json",
    ]);
    bob.json(&[
        "net",
        "peer",
        "bind",
        "--alias",
        "cnode",
        "--node",
        &cnode_id,
        "--addr",
        &addr_cnode,
        "--json",
    ]);
    alice.json(&[
        "net", "peer", "bind", "--alias", "bob", "--node", &bob_id, "--addr", &addr_b, "--json",
    ]);
    alice.json(&[
        "net",
        "peer",
        "bind",
        "--alias",
        "carol",
        "--node",
        &carol_id,
        "--addr",
        &addr_carol,
        "--json",
    ]);
    alice.json(&[
        "net",
        "peer",
        "bind",
        "--alias",
        "cnode",
        "--node",
        &cnode_id,
        "--addr",
        &addr_cnode,
        "--json",
    ]);

    // ---- 1. dispatch edits the remote fish PATH (remote config write, audited both sides) ----
    let denied = bob.failed(&["dispatch", "a", "append fish.path /opt/nope", "--json"]);
    assert!(denied.contains("E_GRANT_DENIED"), "{denied}");
    alice.json(&[
        "net",
        "grant",
        &bob_id,
        "--capability",
        "config.read",
        "--json",
    ]);
    alice.json(&[
        "net",
        "grant",
        &bob_id,
        "--capability",
        "config.write",
        "--json",
    ]);
    let out = bob.json(&[
        "dispatch",
        "a",
        "append fish.path /opt/new/bin\nget fish.path",
        "--json",
    ]);
    assert_eq!(out["error"], Value::Null, "{out}");
    assert_eq!(out["value"], json!(["/opt/new/bin"]));
    // the write landed on alice's store
    let fish = alice.json(&["net", "config", "get", "fish.path", "--json"]);
    assert_eq!(fish, json!(["/opt/new/bin"]));
    // the overlay is readable read-only and `run` needs the host.exec grant with an argv root
    let overlay_only = bob.json(&[
        "dispatch",
        "a",
        "get overlay.region",
        "--overlay",
        "region=eu",
        "--json",
    ]);
    assert_eq!(overlay_only["value"], "eu");
    assert_eq!(overlay_only["overlay"], json!(["region"]));
    let run_denied = bob.failed(&["dispatch", "a", "run echo hi", "--json"]);
    assert!(run_denied.contains("E_GRANT_DENIED"), "{run_denied}");
    alice.json(&[
        "net",
        "grant",
        &bob_id,
        "--capability",
        "host.exec",
        "--root",
        "echo",
        "--json",
    ]);
    let ran = bob.json(&["dispatch", "a", "run echo hi", "--json"]);
    assert_eq!(ran["error"], Value::Null, "{ran}");
    assert_eq!(ran["artifacts"][0]["stdout"], "hi");
    let not_allowlisted = bob.failed(&["dispatch", "a", "run ls", "--json"]);
    assert!(
        not_allowlisted.contains("E_GRANT_DENIED"),
        "{not_allowlisted}"
    );
    // local forwarding: the local evaluator sends `node.<alias>.*` writes through the remote gate
    let forwarded = bob.json(&[
        "dispatch",
        "local",
        "set node.a.config.forwarded yes\nget node.a.config.greeting",
        "--json",
    ]);
    assert_eq!(forwarded["value"], "hello");
    assert_eq!(
        alice.json(&["net", "config", "get", "forwarded", "--json"]),
        "yes"
    );
    // audit on both sides for the dispatch
    let alice_audit = alice.json(&["net", "audit", "--json"]);
    assert_eq!(alice_audit["verified"], true);
    let records_a = alice_audit["records"].as_array().expect("records");
    assert!(records_a.iter().any(|r| r["direction"] == "in"
        && r["capability"] == "config.write"
        && r["op"] == "DISPATCH"
        && r["decision"] == "allow"));
    let bob_audit = bob.json(&["net", "audit", "--json"]);
    assert_eq!(bob_audit["verified"], true);
    let records_b = bob_audit["records"].as_array().expect("records");
    assert!(
        records_b
            .iter()
            .any(|r| r["direction"] == "out" && r["op"] == "DISPATCH" && r["decision"] == "allow")
    );
    // jobs run a dispatch script on the peer and can be polled
    let job = bob.json(&[
        "net",
        "job",
        "start",
        "--peer",
        "a",
        "set job.one 1",
        "--json",
    ]);
    assert_eq!(job["state"], "done");
    let job_id = job["job"].as_str().expect("job id").to_string();
    let status = bob.json(&["net", "job", "status", "--peer", "a", &job_id, "--json"]);
    assert_eq!(status["state"], "done");
    assert_eq!(
        alice.json(&["net", "config", "get", "job.one", "--json"]),
        1
    );

    // ---- 2. a bundle (dataset/tree) reaches a remote and runs there ----
    alice.json(&[
        "net",
        "grant",
        &bob_id,
        "--capability",
        "bundle.*",
        "--json",
    ]);
    let dataset = root.join("dataset");
    std::fs::create_dir_all(&dataset).expect("dataset dir");
    write(&dataset, "data/dataset.csv", "alpha\nbeta\ngamma\n");
    write(&dataset, "run.sh", "wc -l < data/dataset.csv | tr -d ' '\n");
    let bundle_out = bob.json(&[
        "net",
        "bundle",
        "put",
        "--to",
        "a",
        &dataset.to_string_lossy(),
        "--entry",
        "run.sh",
        "--run",
        "--json",
    ]);
    assert_eq!(bundle_out["ran"], true);
    assert_eq!(bundle_out["run"]["error"], Value::Null, "{bundle_out}");
    assert_eq!(
        bundle_out["run"]["value"].as_str().map(str::trim),
        Some("3")
    );

    // ---- 4. a bound remote model answers over the network, audited both sides ----
    let caps_denied = bob.failed(&["net", "model", "caps", "a", "--json"]);
    assert!(caps_denied.contains("E_GRANT_DENIED"), "{caps_denied}");
    let model_denied = bob.failed(&[
        "net", "model", "infer", "--slot", "coding", "--alias", "a", "hi", "--json",
    ]);
    assert!(model_denied.contains("E_GRANT_DENIED"), "{model_denied}");
    alice.json(&[
        "net",
        "grant",
        &bob_id,
        "--capability",
        "models.serve",
        "--class",
        "coding",
        "--ctx-max",
        "4096",
        "--json",
    ]);
    let caps = bob.json(&["net", "model", "caps", "a", "--json"]);
    assert_eq!(caps["stub"], true);
    assert_eq!(caps["weights_travel"], false);
    assert_eq!(caps["models"].as_array().map(|m| m.len()), Some(4));
    // the binding lives in the models domain: `models.coding.default = node.a.models.coding`
    bob.json(&[
        "models",
        "bind",
        "coding.default",
        "node.a.models.coding",
        "--yes",
        "--json",
    ]);
    let answer = bob.json(&[
        "net",
        "model",
        "infer",
        "write a hashmap",
        "--slot",
        "coding",
        "--json",
    ]);
    assert_eq!(answer["stub"], true, "{answer}");
    assert_eq!(answer["model"], "coding");
    assert_eq!(answer["via"], "node", "{answer}");
    assert_eq!(answer["resolution"]["kind"], "node", "{answer}");
    assert_eq!(answer["resolution"]["cell"], "coding.default", "{answer}");
    assert!(
        answer["text"]
            .as_str()
            .unwrap_or("")
            .contains("coding:stub")
    );
    // the class bound is enforced by the grant
    let wrong_class = bob.failed(&[
        "net", "model", "infer", "hi", "--slot", "general", "--alias", "a", "--json",
    ]);
    assert!(wrong_class.contains("E_GRANT_DENIED"), "{wrong_class}");
    let audit_a_models = alice.json(&["net", "audit", "--json"]);
    assert!(
        audit_a_models["records"]
            .as_array()
            .expect("records")
            .iter()
            .any(|r| r["direction"] == "in"
                && r["op"] == "model.infer"
                && r["capability"] == "models.infer")
    );
    let audit_b_models = bob.json(&["net", "audit", "--json"]);
    assert!(
        audit_b_models["records"]
            .as_array()
            .expect("records")
            .iter()
            .any(|r| r["direction"] == "out"
                && r["op"] == "model.infer"
                && r["decision"] == "allow")
    );

    // ---- 3. a share syncs two nodes with a conflict copy and a masked secret ----
    let a_share = root.join("a-proj");
    std::fs::create_dir_all(&a_share).expect("a share dir");
    write(&a_share, "notes.txt", "v1 notes\n");
    write(&a_share, "secret.env", "TOKEN=alpha-secret-value\n");
    alice.json(&[
        "net",
        "share",
        "create",
        "proj",
        "--path",
        &a_share.to_string_lossy(),
        "--mode",
        "sync",
        "--visibility",
        "private",
        "--json",
    ]);
    assert!(
        alice
            .run(&["net", "share", "add-member", "proj", &bob_id])
            .status
            .success()
    );
    alice.json(&["net", "grant", &bob_id, "--capability", "share.*", "--json"]);
    alice.json(&["net", "grant", &bob_id, "--capability", "blob.*", "--json"]);
    bob.json(&[
        "net",
        "grant",
        &alice_id,
        "--capability",
        "share.*",
        "--json",
    ]);
    bob.json(&[
        "net",
        "grant",
        &alice_id,
        "--capability",
        "blob.*",
        "--json",
    ]);
    // bob joins: the manifest and the blocks arrive, the per-share key reaches the member only
    let b_share = root.join("b-proj");
    let joined = bob.json(&[
        "net",
        "share",
        "join",
        "proj",
        "--from",
        "a",
        "--path",
        &b_share.to_string_lossy(),
        "--json",
    ]);
    assert_eq!(joined["files"], 2);
    assert_eq!(joined["confidential"], true);
    assert_eq!(joined["blocks"], 2);
    assert_eq!(read(&b_share, "secret.env"), "TOKEN=alpha-secret-value\n");
    // both sides edit notes.txt: bob pushes, alice keeps her version as a conflict copy
    write(&a_share, "notes.txt", "v2 from alice\n");
    write(&b_share, "notes.txt", "v2 from bob\n");
    let pushed = bob.json(&["net", "share", "push", "proj", "--to", "a", "--json"]);
    let conflicts = pushed["conflicts"].as_array().expect("conflicts");
    assert_eq!(conflicts.len(), 1, "{pushed}");
    let copy = conflicts[0]["copy"].as_str().expect("copy").to_string();
    assert!(copy.starts_with("notes.txt.conflict-"), "{copy}");
    assert!(copy.contains(&alice_short), "{copy} vs {alice_short}");
    assert_eq!(conflicts[0]["node"], alice_short);
    // the losing (local) copy is kept, the incoming version wins
    assert_eq!(read(&a_share, &copy), "v2 from alice\n");
    assert_eq!(read(&a_share, "notes.txt"), "v2 from bob\n");
    let info = alice.json(&["net", "share", "info", "proj", "--json"]);
    assert_eq!(info["conflicts"].as_array().map(|c| c.len()), Some(1));
    assert_eq!(info["path"], a_share.to_string_lossy().as_ref());
    let pulled = bob.json(&["net", "share", "pull", "proj", "--from", "a", "--json"]);
    assert_eq!(read(&b_share, "notes.txt"), "v2 from bob\n");
    assert!(
        pulled["conflicts"]
            .as_array()
            .map(|c| c.is_empty())
            .unwrap_or(false)
    );
    // the conflict copy travels as a normal file: bob's pull from alice brings it over
    assert!(
        pulled["applied"]
            .as_array()
            .map(|a| a.contains(&json!(copy)))
            .unwrap_or(false),
        "{pulled}"
    );
    assert_eq!(read(&b_share, &copy), "v2 from alice\n");

    // the masked secret: ciphertext stored on a node that is not a share member
    cnode.json(&[
        "net",
        "grant",
        &alice_id,
        "--capability",
        "blob.write",
        "--json",
    ]);
    let stash = alice.json(&[
        "net",
        "share",
        "stash",
        "proj",
        "secret.env",
        "--to",
        "cnode",
        "--json",
    ]);
    assert_eq!(stash["ciphertext"], true);
    let blobs = stash["blobs"].as_array().expect("blobs");
    assert_eq!(blobs.len(), 1);
    let blob_id = blobs[0].as_str().expect("blob id").to_string();
    let clean: String = blob_id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let stored =
        std::fs::read(cnode.state.join("net").join("blobs").join(&clean)).expect("stored blob");
    let plain = b"TOKEN=alpha-secret-value";
    assert!(
        !stored.windows(plain.len()).any(|window| window == plain),
        "the blob-only node must see ciphertext only"
    );
    assert!(!String::from_utf8_lossy(&stored).contains("TOKEN"));
    // XChaCha20-Poly1305: nonce(24) ‖ ciphertext ‖ tag(16) — 40 bytes of framing over the plaintext
    assert!(stored.len() >= plain.len() + 40);
    assert!(stored.len() < plain.len() + 64);
    // the blob-only node is not a share member: alice refuses its manifest request
    let cnode_join = cnode.failed(&[
        "net",
        "share",
        "join",
        "proj",
        "--from",
        "a",
        "--path",
        &root.join("c-proj").to_string_lossy(),
        "--json",
    ]);
    assert!(cnode_join.contains("E_GRANT_DENIED"), "{cnode_join}");

    // ---- 5. a mirror holds the full manifest and blobs and serves another member ----
    assert!(
        alice
            .run(&["net", "share", "add-mirror", "proj", &carol_id])
            .status
            .success()
    );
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
    carol.json(&[
        "net",
        "grant",
        &alice_id,
        "--capability",
        "share.*",
        "--json",
    ]);
    carol.json(&[
        "net",
        "grant",
        &alice_id,
        "--capability",
        "blob.*",
        "--json",
    ]);
    carol.json(&["net", "grant", &bob_id, "--capability", "share.*", "--json"]);
    carol.json(&["net", "grant", &bob_id, "--capability", "blob.*", "--json"]);
    let carol_share = root.join("carol-proj");
    let mirror_join = carol.json(&[
        "net",
        "share",
        "join",
        "proj",
        "--from",
        "a",
        "--path",
        &carol_share.to_string_lossy(),
        "--mirror",
        "--json",
    ]);
    assert_eq!(mirror_join["mirror"], true);
    assert_eq!(mirror_join["role"], "mirror");
    assert_eq!(mirror_join["ciphertext_only"], true, "{mirror_join}");
    assert_eq!(mirror_join["key_received"], false, "{mirror_join}");
    assert_eq!(
        mirror_join["files"], 3,
        "notes.txt, secret.env and the conflict copy"
    );
    let a_info = alice.json(&["net", "share", "info", "proj", "--json"]);
    let carol_info = carol.json(&["net", "share", "info", "proj", "--json"]);
    assert_eq!(
        carol_info["files"].as_array().map(|f| f.len()),
        a_info["files"].as_array().map(|f| f.len())
    );
    // a mirror holds ciphertext only: no plaintext at the replica and no per-share key
    assert!(
        carol_info["key"].is_null(),
        "the graph object never carries the key"
    );
    assert_eq!(carol_info["role"], "mirror");
    assert!(
        !carol_share.join("secret.env").is_file(),
        "the mirror keeps no plaintext tree"
    );
    let carol_on_disk =
        std::fs::read_to_string(carol.state.join("net").join("shares").join("proj.json"))
            .expect("carol share object");
    assert!(
        !carol_on_disk.contains("TOKEN="),
        "the mirror's share object holds no plaintext"
    );
    // alice pushes to the mirror (the mirror already has everything: nothing wanted, no conflicts)
    let mirror_push = alice.json(&["net", "share", "push", "proj", "--to", "carol", "--json"]);
    assert_eq!(
        mirror_push["conflicts"].as_array().map(|c| c.len()),
        Some(0)
    );
    // alice rotates the secret; the mirror takes it, then serves bob (manifest + blocks from carol)
    write(&a_share, "secret.env", "TOKEN=beta-rotated\n");
    let rotated_push = alice.json(&["net", "share", "push", "proj", "--to", "carol", "--json"]);
    assert_eq!(
        rotated_push["conflicts"].as_array().map(|c| c.len()),
        Some(0)
    );
    assert!(
        rotated_push["accepted"]
            .as_array()
            .map(|a| a.contains(&json!("secret.env")))
            .unwrap_or(false),
        "{rotated_push}"
    );
    let from_mirror = bob.json(&["net", "share", "pull", "proj", "--from", "carol", "--json"]);
    assert!(
        from_mirror["applied"]
            .as_array()
            .map(|a| a.contains(&json!("secret.env")))
            .unwrap_or(false),
        "{from_mirror}"
    );
    assert!(
        from_mirror["blocks"].as_u64().unwrap_or(0) >= 1,
        "blocks come from the mirror"
    );
    assert_eq!(read(&b_share, "secret.env"), "TOKEN=beta-rotated\n");
    assert_eq!(read(&b_share, "notes.txt"), "v2 from bob\n");
    // the mirror's audit shows it served bob's manifest request
    let carol_audit = carol.json(&["net", "audit", "--json"]);
    assert_eq!(carol_audit["verified"], true);
    assert!(
        carol_audit["records"]
            .as_array()
            .expect("records")
            .iter()
            .any(|r| r["direction"] == "in"
                && r["op"] == "SHARE_GET"
                && r["principal"] == json!(bob_id))
    );
    // the share path stays local: carol's share object names its own path only
    assert_eq!(carol_info["path"], carol_share.to_string_lossy().as_ref());
    assert!(!carol_info.to_string().contains(&*a_share.to_string_lossy()));
    assert!(!carol_info.to_string().contains(&*b_share.to_string_lossy()));

    stop(daemon_a);
    stop(daemon_b);
    stop(daemon_carol);
    stop(daemon_cnode);
}
