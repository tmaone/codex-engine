//! ORD-184 M9.1 part B acceptance through the CLI and real daemons on loopback:
//! a workspace share with a ciphertext-only mirror and block-delta sync; `codex home attach`,
//! `codex home status`, `codex home detach` with the mount capability gap typed; `codex models
//! serve` with a `models.serve` grant, the schema gate, streaming, the quota, embed/rerank, a
//! `node.<alias>.models.<class>` binding resolved through `models.effective` and the local
//! fallback when the node is offline.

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

    fn spawn(&self, args: &[&str], port_file: &Path) -> Child {
        let mut full: Vec<String> = args.iter().map(|arg| (*arg).to_string()).collect();
        full.push("--port-file".to_string());
        full.push(port_file.to_string_lossy().to_string());
        self.command(&full.iter().map(String::as_str).collect::<Vec<&str>>())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn daemon")
    }

    fn spawn_daemon(&self, port_file: &Path) -> Child {
        self.spawn(&["net", "serve", "--addr", "127.0.0.1:0"], port_file)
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

fn write(dir: &Path, name: &str, content: &[u8]) {
    let path = dir.join(name);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("parent");
    }
    std::fs::write(path, content).expect("write");
}

fn read(dir: &Path, name: &str) -> Vec<u8> {
    std::fs::read(dir.join(name)).expect("read")
}

fn stop(child: Child) {
    let mut child = child;
    let _ = child.kill();
    let _ = child.wait();
}

/// One invented network: alice founds; `members` join with their own daemons on loopback.
fn form_network(root: &Path) -> (Node, Node, Node, Vec<Child>) {
    let alice = Node::new(root, "alice");
    let bob = Node::new(root, "bob");
    let carol = Node::new(root, "carol");
    let init = alice.json(&["net", "init", "netb", "--node", "alice", "--json"]);
    let alice_id = init["node"].as_str().expect("alice id").to_string();
    let mut children = Vec::new();
    let daemon_a = alice.spawn_daemon(&root.join("a.port"));
    let addr_a = wait_addr(&root.join("a.port"));
    children.push(daemon_a);
    let mut ids = vec![alice_id.clone()];
    for (node, name) in [(&bob, "bob"), (&carol, "carol")] {
        let invite = alice.json(&["net", "invite", "--roles", "member", "--json"]);
        let code = invite["code"].as_str().expect("code").to_string();
        let joined = node.json(&[
            "net", "join", &code, "--peer", &addr_a, "--alias", "a", "--name", name, "--json",
        ]);
        ids.push(joined["node"].as_str().expect("node id").to_string());
    }
    let daemon_b = bob.spawn_daemon(&root.join("b.port"));
    let daemon_c = carol.spawn_daemon(&root.join("c.port"));
    let addr_b = wait_addr(&root.join("b.port"));
    let addr_c = wait_addr(&root.join("c.port"));
    children.push(daemon_b);
    children.push(daemon_c);
    let bind = |node: &Node, alias: &str, id: &str, addr: &str| {
        node.json(&[
            "net", "peer", "bind", "--alias", alias, "--node", id, "--addr", addr, "--json",
        ]);
    };
    bind(&alice, "bob", &ids[1], &addr_b);
    bind(&alice, "carol", &ids[2], &addr_c);
    bind(&bob, "alice", &ids[0], &addr_a);
    bind(&bob, "carol", &ids[2], &addr_c);
    bind(&carol, "alice", &ids[0], &addr_a);
    bind(&carol, "bob", &ids[1], &addr_b);
    (alice, bob, carol, children)
}

#[test]
fn a_mirror_holds_ciphertext_serves_read_only_and_syncs_only_changed_blocks() {
    let temp = TempDir::new().expect("tempdir");
    let root = temp.path().to_path_buf();
    let (alice, bob, carol, children) = form_network(&root);
    let alice_id = alice.json(&["net", "status", "--json"])["meta"]["node_id"]
        .as_str()
        .expect("alice id")
        .to_string();
    let bob_id = bob.json(&["net", "status", "--json"])["meta"]["node_id"]
        .as_str()
        .expect("bob id")
        .to_string();
    let carol_id = carol.json(&["net", "status", "--json"])["meta"]["node_id"]
        .as_str()
        .expect("carol id")
        .to_string();

    // a 3-block file (128 KiB blocks) plus a small one
    let block_a = vec![b'A'; 131_072];
    let block_b = vec![b'B'; 131_072];
    let block_c = vec![b'C'; 1_000];
    let mut big = Vec::new();
    big.extend_from_slice(&block_a);
    big.extend_from_slice(&block_b);
    big.extend_from_slice(&block_c);
    let a_root = root.join("a-proj");
    std::fs::create_dir_all(&a_root).expect("share dir");
    write(&a_root, "big.bin", &big);
    write(
        &a_root,
        "notes.txt",
        b"secret note: TOKEN=alpha-secret-value\n",
    );

    alice.json(&[
        "net",
        "share",
        "create",
        "proj",
        "--path",
        &a_root.to_string_lossy(),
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
    assert!(
        alice
            .run(&["net", "share", "add-mirror", "proj", &carol_id])
            .status
            .success()
    );
    // grants: bob is a member (read + write); carol gets the mirror capability only
    alice.json(&["net", "grant", &bob_id, "--capability", "share.*", "--json"]);
    alice.json(&["net", "grant", &bob_id, "--capability", "blob.*", "--json"]);
    alice.json(&[
        "net",
        "grant",
        &carol_id,
        "--capability",
        "share.mirror",
        "--json",
    ]);
    // the mirror accepts replication from alice and serves bob read-only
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
    carol.json(&[
        "net",
        "grant",
        &bob_id,
        "--capability",
        "share.mirror",
        "--json",
    ]);

    // 1. the mirror attaches: manifest + every block, ciphertext only, no key
    let carol_root = root.join("carol-proj");
    let attached = carol.json(&[
        "net",
        "mirror",
        "attach",
        "proj",
        "--from",
        "a",
        "--path",
        &carol_root.to_string_lossy(),
        "--json",
    ]);
    assert_eq!(attached["role"], "mirror", "{attached}");
    assert_eq!(attached["ciphertext_only"], true, "{attached}");
    assert_eq!(attached["key_received"], false, "{attached}");
    assert_eq!(attached["files"], 2, "{attached}");
    assert_eq!(attached["blocks"], 4, "3 blocks + 1 = {attached}");
    let mirrors = carol.json(&["net", "mirror", "list", "--json"]);
    let rows = mirrors["mirrors"].as_array().expect("mirrors");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["name"], "proj");
    assert_eq!(rows[0]["role"], "mirror");
    // no plaintext anywhere at the mirror: blob store and share object are ciphertext/metadata
    let blob_dir = carol.state.join("net").join("blobs");
    let mut blobs = 0;
    for item in std::fs::read_dir(&blob_dir).expect("blob dir").flatten() {
        let bytes = std::fs::read(item.path()).expect("blob");
        blobs += 1;
        assert!(
            !bytes.windows(8).any(|window| window == b"AAAAAAAA"),
            "a mirror's blob store must hold ciphertext only"
        );
        assert!(!bytes.windows(6).any(|window| window == b"TOKEN="));
    }
    assert_eq!(blobs, 4, "the mirror holds every block");
    let share_file =
        std::fs::read_to_string(carol.state.join("net").join("shares").join("proj.json"))
            .expect("share object");
    assert!(!share_file.contains("TOKEN="));
    assert!(share_file.contains("\"mirror\": true"));
    // the mirror originates no write: its push is refused typed
    let refused_push = carol.failed(&["net", "share", "push", "proj", "--to", "a", "--json"]);
    assert!(
        refused_push.contains("mirror") && refused_push.contains("read-only"),
        "{refused_push}"
    );

    // 2. the mirror serves a member: bob joins from alice first (he receives the key as a member)
    let b_root = root.join("b-proj");
    let bob_join = bob.json(&[
        "net",
        "share",
        "join",
        "proj",
        "--from",
        "a",
        "--path",
        &b_root.to_string_lossy(),
        "--json",
    ]);
    assert_eq!(bob_join["files"], 2);
    assert_eq!(read(&b_root, "big.bin"), big);

    // 3. a changed block: alice edits the middle block only; the push asks for one block
    let mut edited = Vec::new();
    edited.extend_from_slice(&block_a);
    edited.extend_from_slice(&vec![b'B'; 131_072]); // same block -> deduped
    edited[131_072 + 10] = b'X'; // one byte differs in the middle block
    edited.extend_from_slice(&block_c);
    write(&a_root, "big.bin", &edited);
    let pushed = alice.json(&["net", "share", "push", "proj", "--to", "carol", "--json"]);
    assert_eq!(
        pushed["wanted"], 1,
        "only the changed block is wanted: {pushed}"
    );
    assert_eq!(pushed["blocks_sent"], 1, "{pushed}");
    let total_blocks = 3u64;
    let delta_ratio = pushed["blocks_sent"].as_u64().unwrap_or(0) as f64 / total_blocks as f64;
    assert!(
        (delta_ratio - 1.0 / 3.0).abs() < 1e-9,
        "block-delta ratio {delta_ratio} (1 of {total_blocks} blocks of big.bin)"
    );
    println!("block-delta ratio: {delta_ratio:.4} (1 of {total_blocks} blocks sent)");

    // 4. the mirror serves: bob pulls the changed block from carol, not from alice
    let pulled = bob.json(&["net", "share", "pull", "proj", "--from", "carol", "--json"]);
    assert_eq!(
        pulled["applied"],
        json!(["big.bin"]),
        "the mirror served the changed file: {pulled}"
    );
    assert!(
        pulled["blocks"].as_u64().unwrap_or(0) >= 1,
        "blocks come from the mirror: {pulled}"
    );
    assert_eq!(read(&b_root, "big.bin"), edited);
    let carol_audit = carol.json(&["net", "audit", "--json"]);
    assert_eq!(carol_audit["verified"], true);
    let records = carol_audit["records"].as_array().expect("records");
    assert!(
        records.iter().any(|r| r["direction"] == "in"
            && r["op"] == "BLOB_GET"
            && r["principal"] == json!(bob_id)),
        "the mirror served blocks to bob: {records:?}"
    );
    assert!(records.iter().any(|r| r["direction"] == "in"
        && r["op"] == "SHARE_GET"
        && r["principal"] == json!(bob_id)));

    for child in children {
        stop(child);
    }
}

#[test]
fn home_attach_status_detach_over_a_workspace_set_with_the_mount_gap_typed() {
    let temp = TempDir::new().expect("tempdir");
    let root = temp.path().to_path_buf();
    let (alice, bob, carol, children) = form_network(&root);
    let alice_id = alice.json(&["net", "status", "--json"])["meta"]["node_id"]
        .as_str()
        .expect("alice id")
        .to_string();
    let bob_id = bob.json(&["net", "status", "--json"])["meta"]["node_id"]
        .as_str()
        .expect("bob id")
        .to_string();
    let carol_id = carol.json(&["net", "status", "--json"])["meta"]["node_id"]
        .as_str()
        .expect("carol id")
        .to_string();

    // a workspace set over two home paths, with one mirror (require_replicas 1)
    let a_root = root.join("a-home");
    std::fs::create_dir_all(a_root.join(".config").join("fish")).expect("fish dir");
    write(
        &a_root,
        ".config/fish/config.fish",
        b"set -gx EDITOR nvim\n",
    );
    write(&a_root, "notes/todo.md", b"- ship the network\n");
    write(&a_root, "outside.txt", b"not part of the set\n");
    let created = alice.json(&[
        "net",
        "share",
        "create",
        "work",
        "--kind",
        "workspace",
        "--path",
        &a_root.to_string_lossy(),
        "--home-path",
        ".config/fish",
        "--home-path",
        "notes",
        "--require-replicas",
        "1",
        "--visibility",
        "shared-with",
        "--json",
    ]);
    assert_eq!(created["kind"], "workspace", "{created}");
    assert_eq!(created["paths"], json!([".config/fish", "notes"]));
    assert_eq!(created["require_replicas"], 1);
    assert!(
        alice
            .run(&["net", "share", "add-member", "work", &bob_id])
            .status
            .success()
    );
    assert!(
        alice
            .run(&["net", "share", "add-mirror", "work", &carol_id])
            .status
            .success()
    );
    alice.json(&["net", "grant", &bob_id, "--capability", "share.*", "--json"]);
    alice.json(&["net", "grant", &bob_id, "--capability", "blob.*", "--json"]);
    alice.json(&[
        "net",
        "grant",
        &carol_id,
        "--capability",
        "share.mirror",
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
    carol.json(&[
        "net",
        "grant",
        &bob_id,
        "--capability",
        "share.mirror",
        "--json",
    ]);

    // the mirror holds the set (its replica satisfies require_replicas)
    let carol_root = root.join("carol-home");
    let mirrored = carol.json(&[
        "net",
        "mirror",
        "attach",
        "work",
        "--from",
        "a",
        "--path",
        &carol_root.to_string_lossy(),
        "--json",
    ]);
    assert_eq!(mirrored["role"], "mirror", "{mirrored}");
    assert_eq!(mirrored["key_received"], false, "{mirrored}");

    // a fresh host attaches: the two declared paths are restored and BLAKE3-verified under $HOME
    let attached = bob.json(&["home", "attach", "work", "--from", "a", "--json"]);
    assert_eq!(attached["set"], "work", "{attached}");
    assert_eq!(attached["files"], 2, "{attached}");
    assert_eq!(attached["verified"], 2, "{attached}");
    assert_eq!(attached["restored"], 2, "{attached}");
    assert_eq!(
        read(&bob.home, ".config/fish/config.fish"),
        b"set -gx EDITOR nvim\n"
    );
    assert_eq!(read(&bob.home, "notes/todo.md"), b"- ship the network\n");
    assert!(
        !bob.home.join("outside.txt").exists(),
        "a path outside the set is never restored"
    );
    // the mount view: with a driver installed (FUSE-T on this host) the view is a real mount at
    // the host's mountpoint; without one (CI) the typed capability gap is recorded, never a
    // silent no-op
    let mount = &attached["mount"];
    let state = mount["state"].as_str().unwrap_or("");
    assert!(
        !mount["message"].as_str().unwrap_or("").is_empty(),
        "{mount}"
    );
    if state == "mounted" {
        assert!(mount["driver"].is_string(), "{mount}");
        let mountpoint = mount["mountpoint"].as_str().expect("mountpoint");
        assert!(
            std::path::Path::new(mountpoint).is_dir(),
            "the mountpoint exists: {mount}"
        );
    } else {
        assert_ne!(state, "mounted");
        if state == "driver-absent" {
            assert_eq!(mount["typed"], "E_MOUNT_NO_DRIVER", "{mount}");
            assert!(
                mount["candidates"]
                    .as_array()
                    .map(|items| !items.is_empty())
                    .unwrap_or(false),
                "the gap names the driver candidates: {mount}"
            );
            assert!(
                mount["message"]
                    .as_str()
                    .unwrap_or("")
                    .contains("address layer"),
                "the gap names the address layer that still works: {mount}"
            );
        }
    }

    // status: the mount state, the replicas, the policy verdict
    let status = bob.json(&["home", "status", "--json"]);
    let sets = status["sets"].as_array().expect("sets");
    assert_eq!(sets.len(), 1, "{status}");
    assert_eq!(sets[0]["set"], "work");
    assert_eq!(sets[0]["verified"], 2);
    assert_eq!(sets[0]["replicas"], 1, "{status}");
    assert_eq!(sets[0]["require_replicas"], 1);
    assert_eq!(sets[0]["policy"], "ok", "{status}");
    assert_eq!(sets[0]["mount"]["state"], attached["mount"]["state"]);
    assert!(status["driver"].is_null() || status["driver"].is_string());
    let text = bob.json(&["home", "status", "work", "--json"]);
    assert_eq!(text["sets"][0]["set"], "work");
    let missing = bob.failed(&["home", "status", "nope", "--json"]);
    assert!(missing.contains("no attached workspace set"), "{missing}");

    // `--no-mount` records the skipped view
    let skipped = bob.json(&[
        "home",
        "attach",
        "work",
        "--from",
        "a",
        "--no-mount",
        "--json",
    ]);
    assert_eq!(skipped["mount"]["state"], "skipped", "{skipped}");

    // detach, then re-attach from the MIRROR: the key stays local, the blocks come from carol
    let detached = bob.json(&["home", "detach", "work", "--json"]);
    assert_eq!(detached["detached"], true, "{detached}");
    assert_eq!(detached["files_kept"], 2);
    if let Some(mountpoint) = mount["mountpoint"].as_str() {
        let text = String::from_utf8_lossy(
            &std::process::Command::new("/sbin/mount")
                .output()
                .map(|output| output.stdout)
                .unwrap_or_default(),
        )
        .to_string();
        assert!(
            !text.contains(&format!(" on {mountpoint} ")),
            "detach unmounted the view at {mountpoint}"
        );
    }
    assert!(
        read(&bob.home, "notes/todo.md") == b"- ship the network\n",
        "detach keeps the restored files"
    );
    let none = bob.json(&["home", "status", "--json"]);
    assert_eq!(none["sets"].as_array().map(|s| s.len()), Some(0));
    let again = bob.json(&["home", "attach", "work", "--from", "carol", "--json"]);
    assert_eq!(again["from"], "carol", "{again}");
    assert_eq!(again["verified"], 2, "{again}");
    let carol_audit = carol.json(&["net", "audit", "--json"]);
    assert!(
        carol_audit["records"]
            .as_array()
            .expect("records")
            .iter()
            .any(|r| r["direction"] == "in"
                && r["op"] == "BLOB_GET"
                && r["principal"] == json!(bob_id)),
        "the attach fetched blocks from the mirror"
    );

    // zero replicas is a policy violation surfaced by `home status`, never silent (§37.9)
    let share_path = bob.state.join("net").join("shares").join("work.json");
    let mut share_object: Value =
        serde_json::from_str(&std::fs::read_to_string(&share_path).expect("share object"))
            .expect("json");
    share_object["mirrors"] = json!([]);
    std::fs::write(
        &share_path,
        serde_json::to_string_pretty(&share_object).unwrap(),
    )
    .expect("rewrite share object");
    let violated = bob.json(&["home", "status", "--json"]);
    assert_eq!(violated["sets"][0]["policy"], "violation", "{violated}");
    assert!(
        violated["sets"][0]["policy_message"]
            .as_str()
            .unwrap_or("")
            .contains("policy violation"),
        "{violated}"
    );

    // end the attached view (a real mount when a driver is installed) before the temp tree goes
    let _ = bob.run(&["home", "detach", "work", "--json"]);

    for child in children {
        stop(child);
    }
}

#[test]
fn models_serve_grant_schema_stream_quota_and_the_effective_binding() {
    let temp = TempDir::new().expect("tempdir");
    let root = temp.path().to_path_buf();
    let alice = Node::new(&root, "alice");
    let bob = Node::new(&root, "bob");
    let init = alice.json(&["net", "init", "netb", "--node", "alice", "--json"]);
    let alice_id = init["node"].as_str().expect("alice id").to_string();
    // alice serves a model: `codex models serve <id>@<variant> --class coding` runs her daemon
    let serving = alice.spawn(
        &[
            "models",
            "serve",
            "qwen3.5-4b@Q4_K_M",
            "--class",
            "coding",
            "--addr",
            "127.0.0.1:0",
        ],
        &root.join("a.port"),
    );
    let addr_a = wait_addr(&root.join("a.port"));
    let invite = alice.json(&["net", "invite", "--roles", "member", "--json"]);
    let code = invite["code"].as_str().expect("code").to_string();
    let joined = bob.json(&[
        "net", "join", &code, "--peer", &addr_a, "--alias", "a", "--name", "bob", "--json",
    ]);
    let bob_id = joined["node"].as_str().expect("bob id").to_string();
    let daemon_b = bob.spawn_daemon(&root.join("b.port"));
    let addr_b = wait_addr(&root.join("b.port"));
    alice.json(&[
        "net", "peer", "bind", "--alias", "bob", "--node", &bob_id, "--addr", &addr_b, "--json",
    ]);
    bob.json(&[
        "net", "peer", "bind", "--alias", "alice", "--node", &alice_id, "--addr", &addr_a, "--json",
    ]);

    // default deny: no grant, no model op
    let denied = bob.failed(&["net", "model", "caps", "a", "--json"]);
    assert!(denied.contains("E_GRANT_DENIED"), "{denied}");
    let infer_denied = bob.failed(&["net", "model", "infer", "hi", "--alias", "a", "--json"]);
    assert!(infer_denied.contains("E_GRANT_DENIED"), "{infer_denied}");

    alice.json(&[
        "net",
        "grant",
        &bob_id,
        "--capability",
        "models.serve",
        "--class",
        "coding",
        "--class",
        "embed",
        "--class",
        "rerank",
        "--ctx-max",
        "4096",
        "--max-requests",
        "4",
        "--window-secs",
        "3600",
        "--json",
    ]);

    // caps carry the serving declaration and the live queue depth
    let caps = bob.json(&["net", "model", "caps", "a", "--json"]);
    assert_eq!(caps["stub"], true);
    assert_eq!(caps["weights_travel"], false);
    assert_eq!(caps["serving"]["id"], "qwen3.5-4b", "{caps}");
    assert_eq!(caps["serving"]["variant"], "Q4_K_M");
    assert_eq!(caps["serving"]["class"], "coding");
    assert_eq!(caps["serving_class"], "coding");
    assert!(caps["models"][0]["queue_depth"].is_u64());

    // the binding resolves through models.effective: node.a.models.coding (coverage degraded)
    let bound = bob.json(&[
        "models",
        "bind",
        "coding.default",
        "node.a.models.coding",
        "--yes",
        "--json",
    ]);
    assert_eq!(bound["resolved"]["kind"], "node", "{bound}");
    let status = bob.json(&["models", "status", "--json"]);
    let coding = status["effective"]
        .as_array()
        .expect("effective")
        .iter()
        .find(|row| row["class"] == "coding" && row["function"] == "code")
        .expect("coding.code row");
    assert_eq!(coding["kind"], "node", "{coding}");
    assert_eq!(coding["target"], "node.a.models.coding");
    assert_eq!(coding["coverage"], "degraded", "{coding}");

    // 1st coding request: plain inference through the binding
    let answer = bob.json(&["net", "model", "infer", "write a hashmap", "--json"]);
    assert_eq!(answer["via"], "node", "{answer}");
    assert_eq!(answer["stub"], true);
    assert_eq!(answer["model"], "coding");
    assert_eq!(answer["resolution"]["kind"], "node");
    assert_eq!(answer["resolution"]["cell"], "coding.default");
    assert!(
        answer["text"]
            .as_str()
            .unwrap_or("")
            .contains("coding:stub")
    );

    // 2nd coding request: streamed — STREAM pieces, then the final value with streamed: true
    let streamed = bob.json(&["net", "model", "infer", "stream it", "--stream", "--json"]);
    assert_eq!(streamed["streamed"], true, "{streamed}");
    assert_eq!(streamed["stub"], true);
    assert!(
        streamed["pieces"].as_u64().unwrap_or(0) > 3,
        "the answer was streamed in pieces: {streamed}"
    );
    assert!(
        streamed["text"]
            .as_str()
            .unwrap_or("")
            .contains("coding:stub"),
        "{streamed}"
    );

    // 3rd coding request: a schema the gate cannot satisfy is a typed E_GRAMMAR refusal (the
    // request is counted against the quota, a refusal is still a request)
    let unsatisfiable = r#"{"type":"array","minItems":3,"items":{"type":"string"}}"#;
    let grammar = bob.failed(&[
        "net",
        "model",
        "infer",
        "x",
        "--schema",
        unsatisfiable,
        "--json",
    ]);
    assert!(grammar.contains("E_GRAMMAR"), "{grammar}");
    assert!(grammar.contains("minItems 3"), "{grammar}");

    // 4th coding request: the schema/grammar gate passes a conforming value
    let schema = r#"{"type":"object","required":["answer","score"],"additionalProperties":false,"properties":{"answer":{"type":"string","minLength":1},"score":{"type":"number","minimum":0}}}"#;
    let gated = bob.json(&[
        "net", "model", "infer", "rank it", "--schema", schema, "--json",
    ]);
    assert_eq!(gated["schema_gate"], true, "{gated}");
    assert!(gated["value"]["answer"].is_string(), "{gated}");
    assert!(gated["value"]["score"].is_number(), "{gated}");

    // 5th coding request: over quota — the grant's max_requests 4 in the window is spent
    let over = bob.failed(&["net", "model", "infer", "one more", "--json"]);
    assert!(over.contains("E_QUOTA"), "{over}");
    assert!(over.contains("max_requests 4"), "{over}");

    // embed and rerank over the op protocol (their own class quotas)
    let embedded = bob.json(&[
        "net",
        "model",
        "embed",
        "hello world",
        "--alias",
        "a",
        "--json",
    ]);
    assert_eq!(embedded["via"], "node", "{embedded}");
    assert_eq!(embedded["dim"], 8, "{embedded}");
    assert_eq!(embedded["stub"], true, "{embedded}");
    // a JSON float crosses DRISL as a restricted float (T192, D335): the vector arrives as
    // numbers, not as their text
    assert_eq!(
        embedded["vector"].as_array().map(|items| items.len()),
        Some(8),
        "{embedded}"
    );
    assert!(
        embedded["vector"]
            .as_array()
            .expect("vector")
            .iter()
            .all(serde_json::Value::is_number),
        "the embed vector is JSON numbers: {embedded}"
    );
    let reranked = bob.json(&[
        "net",
        "model",
        "rerank",
        "hash map",
        "--doc",
        "a hashmap",
        "--doc",
        "unrelated",
        "--alias",
        "a",
        "--json",
    ]);
    assert_eq!(reranked["via"], "node", "{reranked}");
    assert_eq!(reranked["scores"][0]["index"], 0, "{reranked}");

    // audit both sides names the spec's op (`model.infer`), capability models.infer
    let alice_audit = alice.json(&["net", "audit", "--json"]);
    assert_eq!(alice_audit["verified"], true);
    let rows = alice_audit["records"].as_array().expect("records");
    assert!(
        rows.iter().any(|r| r["direction"] == "in"
            && r["op"] == "model.infer"
            && r["capability"] == "models.infer"
            && r["decision"] == "allow"),
        "{rows:?}"
    );
    assert!(
        rows.iter()
            .any(|r| r["direction"] == "in" && r["op"] == "model.infer" && r["decision"] == "deny")
    );
    let bob_audit = bob.json(&["net", "audit", "--json"]);
    assert!(
        bob_audit["records"]
            .as_array()
            .expect("records")
            .iter()
            .any(|r| r["direction"] == "out" && r["op"] == "model.infer")
    );

    // the node goes offline: the binding falls back to the local default, coverage degraded
    stop(serving);
    let fallback = bob.json(&["net", "model", "infer", "offline now", "--json"]);
    assert_eq!(fallback["fallback"], true, "{fallback}");
    assert_eq!(fallback["via"], "local", "{fallback}");
    assert_eq!(fallback["coverage"], "degraded", "{fallback}");
    assert_eq!(fallback["value"]["stub"], true);

    stop(daemon_b);
}
