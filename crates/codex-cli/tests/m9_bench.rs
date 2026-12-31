//! ORD-184 M9 bench (`#[ignore]`): the network's numbers on this host — pair+join, remote
//! read/write RTT, DRISL encode/decode, dispatch and bundle latency, share sync throughput and
//! the block-delta ratio, replica hold/serve, and home attach recovery.
//!
//! Run: `cargo test -p codex-cli --test m9_bench -- --ignored --nocapture`
//! (add `--release` for optimised numbers; the results doc states the profile used).
//! CLI-driven steps include process start (~10–20 ms) and say so; the RTT and DRISL rows are
//! library-level and do not.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use codex_netnode::catalog::Catalog;
use codex_netnode::client::NodeClient;
use codex_netnode::drisl::{self, Value as Drisl};
use codex_netnode::state;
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

    fn json(&self, args: &[&str]) -> Value {
        let output = self.command(args).output().expect("run codex");
        assert!(
            output.status.success(),
            "codex {args:?} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice(&output.stdout).expect("json stdout")
    }

    fn run_ok(&self, args: &[&str]) {
        let output = self.command(args).output().expect("run codex");
        assert!(
            output.status.success(),
            "codex {args:?} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    fn spawn_daemon(&self, port_file: &Path) -> Child {
        let port_file = port_file.to_string_lossy().to_string();
        self.command(&[
            "net",
            "serve",
            "--addr",
            "127.0.0.1:0",
            "--port-file",
            &port_file,
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn daemon")
    }

    fn node_id(&self) -> String {
        self.json(&["net", "status", "--json"])["meta"]["node_id"]
            .as_str()
            .expect("node id")
            .to_string()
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

fn write(dir: &Path, name: &str, content: &[u8]) {
    let path = dir.join(name);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("parent");
    }
    std::fs::write(path, content).expect("write");
}

fn mean_ms(samples: &[Duration]) -> f64 {
    samples
        .iter()
        .map(|d| d.as_secs_f64() * 1000.0)
        .sum::<f64>()
        / samples.len() as f64
}

fn median_ms(samples: &[Duration]) -> f64 {
    let mut values: Vec<f64> = samples.iter().map(|d| d.as_secs_f64() * 1000.0).collect();
    values.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    values[values.len() / 2]
}

fn stop(child: Child) {
    let mut child = child;
    let _ = child.kill();
    let _ = child.wait();
}

#[test]
#[ignore = "the M9 bench: run explicitly with --ignored --nocapture and transcribe into benches/M9.md"]
fn m9_bench() {
    let temp = TempDir::new().expect("tempdir");
    let root = temp.path().to_path_buf();
    let alice = Node::new(&root, "alice");
    let bob = Node::new(&root, "bob");
    let carol = Node::new(&root, "carol");

    // ---- pair + join (CLI end-to-end, loopback daemons) ----
    alice.json(&["net", "init", "netb", "--node", "alice", "--json"]);
    let alice_id = alice.node_id();
    let daemon_a = alice.spawn_daemon(&root.join("a.port"));
    let addr_a = wait_addr(&root.join("a.port"));
    let mut join_times = Vec::new();
    let mut ids = vec![alice_id.clone()];
    for (node, name) in [(&bob, "bob"), (&carol, "carol")] {
        let started = Instant::now();
        let invite = alice.json(&["net", "invite", "--roles", "member", "--json"]);
        let code = invite["code"].as_str().expect("code").to_string();
        let joined = node.json(&[
            "net", "join", &code, "--peer", &addr_a, "--alias", "a", "--name", name, "--json",
        ]);
        join_times.push(started.elapsed());
        ids.push(joined["node"].as_str().expect("node id").to_string());
    }
    // two more pairings (invite + join only) to get a three-sample mean
    for extra in 0..2 {
        let node = Node::new(&root, &format!("peer{extra}"));
        let started = Instant::now();
        let invite = alice.json(&["net", "invite", "--roles", "member", "--json"]);
        let code = invite["code"].as_str().expect("code").to_string();
        node.json(&[
            "net", "join", &code, "--peer", &addr_a, "--alias", "a", "--name", "peer", "--json",
        ]);
        join_times.push(started.elapsed());
    }
    let daemon_b = bob.spawn_daemon(&root.join("b.port"));
    let daemon_c = carol.spawn_daemon(&root.join("c.port"));
    let addr_b = wait_addr(&root.join("b.port"));
    let addr_c = wait_addr(&root.join("c.port"));
    for (node, alias, id, addr) in [
        (&alice, "bob", &ids[1], &addr_b),
        (&alice, "carol", &ids[2], &addr_c),
        (&bob, "alice", &ids[0], &addr_a),
        (&bob, "carol", &ids[2], &addr_c),
        (&carol, "alice", &ids[0], &addr_a),
        (&carol, "bob", &ids[1], &addr_b),
    ] {
        node.json(&[
            "net", "peer", "bind", "--alias", alias, "--node", id, "--addr", addr, "--json",
        ]);
    }
    println!(
        "BENCH pair+join  mean {:.1} ms  median {:.1} ms  (n={}, CLI end-to-end incl. process start)",
        mean_ms(&join_times),
        median_ms(&join_times),
        join_times.len()
    );

    // ---- remote read/write RTT (library client, no process start) ----
    alice.json(&["net", "config", "set", "greeting", "hello", "--json"]);
    alice.json(&[
        "net",
        "grant",
        &ids[1],
        "--capability",
        "config.read",
        "--json",
    ]);
    alice.json(&[
        "net",
        "grant",
        &ids[1],
        "--capability",
        "config.write",
        "--json",
    ]);
    let bob_key = state::load_key(&bob.state, false)
        .expect("bob key")
        .expect("bob key present");
    let bob_meta = state::load_meta(&bob.state)
        .expect("bob meta")
        .expect("meta");
    let catalog = Catalog::build(&bob_key, &bob_meta.network_id);
    let mut client = NodeClient::connect(&addr_a, &bob_key, &catalog).expect("connect");
    for warm in 0..5 {
        client
            .set("greeting", Drisl::text(format!("hello-{warm}")))
            .expect("warm set");
    }
    let mut read_times = Vec::new();
    for _ in 0..200 {
        let started = Instant::now();
        let reply = client.get("greeting").expect("get");
        read_times.push(started.elapsed());
        assert!(matches!(reply, codex_netnode::client::Reply::Value(_)));
    }
    let mut write_times = Vec::new();
    for index in 0..200 {
        let started = Instant::now();
        let reply = client
            .set("greeting", Drisl::text(format!("v{index}")))
            .expect("set");
        write_times.push(started.elapsed());
        assert!(matches!(reply, codex_netnode::client::Reply::Value(_)));
    }
    println!(
        "BENCH remote read RTT   mean {:.3} ms  median {:.3} ms  (n=200, library client)",
        mean_ms(&read_times),
        median_ms(&read_times)
    );
    println!(
        "BENCH remote write RTT  mean {:.3} ms  median {:.3} ms  (n=200, library client)",
        mean_ms(&write_times),
        median_ms(&write_times)
    );

    // ---- DRISL encode / decode (library) ----
    let message = Drisl::map(vec![
        ("op", Drisl::text("MODEL_INFER")),
        ("model", Drisl::text("coding")),
        ("prompt", Drisl::text("write a hashmap in rust with tests")),
        ("max_tokens", Drisl::Uint(256)),
        ("stream", Drisl::Bool(true)),
        (
            "blocks",
            Drisl::Array((0..8).map(|i| Drisl::text(format!("b3:{i:064}"))).collect()),
        ),
    ]);
    let encoded = drisl::encode(&message);
    let encode_started = Instant::now();
    for _ in 0..20_000 {
        let _ = drisl::encode(&message);
    }
    let encode_per = encode_started.elapsed().as_secs_f64() * 1e6 / 20_000.0;
    let decode_started = Instant::now();
    for _ in 0..20_000 {
        let _ = drisl::decode(&encoded).expect("decode");
    }
    let decode_per = decode_started.elapsed().as_secs_f64() * 1e6 / 20_000.0;
    println!(
        "BENCH drisl encode {encode_per:.2} us/msg  decode {decode_per:.2} us/msg  ({} byte message, 20000 iterations)",
        encoded.len()
    );

    // ---- dispatch latency (library client) ----
    let overlay = Drisl::map(vec![]);
    for _ in 0..3 {
        let _ = client
            .dispatch("get config.greeting", &overlay)
            .expect("warm");
    }
    let mut dispatch_times = Vec::new();
    for _ in 0..100 {
        let started = Instant::now();
        let reply = client
            .dispatch("get config.greeting", &overlay)
            .expect("dispatch");
        dispatch_times.push(started.elapsed());
        assert!(matches!(reply, codex_netnode::client::Reply::Value(_)));
    }
    println!(
        "BENCH dispatch (client)  mean {:.3} ms  median {:.3} ms  (n=100, remote script eval)",
        mean_ms(&dispatch_times),
        median_ms(&dispatch_times)
    );

    // ---- bundle put + run (CLI end-to-end) ----
    alice.json(&[
        "net",
        "grant",
        &ids[1],
        "--capability",
        "bundle.*",
        "--json",
    ]);
    let dataset = root.join("dataset");
    for index in 0..8 {
        write(
            &dataset,
            &format!("data/part-{index}.csv"),
            &vec![b'd'; 8 * 1024],
        );
    }
    write(
        &dataset,
        "run.sh",
        b"cat data/part-*.csv | wc -c | tr -d ' '\n",
    );
    let mut bundle_times = Vec::new();
    for _ in 0..3 {
        let started = Instant::now();
        let out = bob.json(&[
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
        bundle_times.push(started.elapsed());
        assert_eq!(out["ran"], true, "{out}");
    }
    println!(
        "BENCH bundle put+run  mean {:.1} ms  (n=3, 64 KiB dataset, CLI end-to-end)",
        mean_ms(&bundle_times)
    );

    // ---- share sync throughput + block-delta ratio + replica hold/serve ----
    // 64 distinct 128 KiB blocks (8 MiB) so a one-block change is a real delta
    let mut big: Vec<u8> = Vec::with_capacity(8 * 1024 * 1024);
    for index in 0..64u8 {
        big.extend(std::iter::repeat_n(index, 131_072));
    }
    let a_root = root.join("a-bulk");
    std::fs::create_dir_all(&a_root).expect("bulk dir");
    write(&a_root, "bulk.bin", &big);
    alice.json(&[
        "net",
        "share",
        "create",
        "bulk",
        "--path",
        &a_root.to_string_lossy(),
        "--mode",
        "sync",
        "--visibility",
        "private",
        "--json",
    ]);
    alice.run_ok(&["net", "share", "add-member", "bulk", &ids[1]]);
    alice.json(&["net", "grant", &ids[1], "--capability", "share.*", "--json"]);
    alice.json(&["net", "grant", &ids[1], "--capability", "blob.*", "--json"]);
    let b_root = root.join("b-bulk");
    let started = Instant::now();
    let joined = bob.json(&[
        "net",
        "share",
        "join",
        "bulk",
        "--from",
        "a",
        "--path",
        &b_root.to_string_lossy(),
        "--json",
    ]);
    let sync_elapsed = started.elapsed();
    let bytes = joined["bytes"].as_u64().unwrap_or(0) as f64;
    let blocks = joined["blocks"].as_u64().unwrap_or(0);
    println!(
        "BENCH share sync  {:.1} ms  {:.1} MB/s  ({:.2} MiB in {} blocks, CLI join incl. process start)",
        sync_elapsed.as_secs_f64() * 1000.0,
        bytes / 1_048_576.0 / sync_elapsed.as_secs_f64(),
        bytes / 1_048_576.0,
        blocks,
    );

    // the mirror holds the ciphertext (it is the replica the delta is pushed to)
    alice.run_ok(&["net", "share", "add-mirror", "bulk", &ids[2]]);
    alice.json(&[
        "net",
        "grant",
        &ids[2],
        "--capability",
        "share.mirror",
        "--json",
    ]);
    carol.json(&["net", "grant", &ids[0], "--capability", "share.*", "--json"]);
    carol.json(&["net", "grant", &ids[0], "--capability", "blob.*", "--json"]);
    carol.json(&[
        "net",
        "grant",
        &ids[1],
        "--capability",
        "share.mirror",
        "--json",
    ]);
    let c_root = root.join("c-bulk");
    let started = Instant::now();
    let mirrored = carol.json(&[
        "net",
        "mirror",
        "attach",
        "bulk",
        "--from",
        "a",
        "--path",
        &c_root.to_string_lossy(),
        "--json",
    ]);
    let hold_elapsed = started.elapsed();
    let held_bytes = mirrored["bytes"].as_u64().unwrap_or(0) as f64;
    assert_eq!(mirrored["ciphertext_only"], true);
    println!(
        "BENCH replica hold  {:.1} ms  {:.1} MB/s  ({:.2} MiB ciphertext held by the mirror, CLI incl. process start)",
        hold_elapsed.as_secs_f64() * 1000.0,
        held_bytes / 1_048_576.0 / hold_elapsed.as_secs_f64(),
        held_bytes / 1_048_576.0,
    );

    // one changed block in the 8 MiB file: only that block is pushed (block-delta ratio)
    let mut edited = big.clone();
    edited[40 * 131_072 + 17] = 0xff;
    write(&a_root, "bulk.bin", &edited);
    let started = Instant::now();
    let pushed = alice.json(&["net", "share", "push", "bulk", "--to", "carol", "--json"]);
    let delta_elapsed = started.elapsed();
    let sent = pushed["blocks_sent"].as_u64().unwrap_or(0);
    assert_eq!(sent, 1, "{pushed}");
    println!(
        "BENCH block-delta  {sent} of {blocks} blocks sent  ratio {:.5}  {:.1} ms  (one changed 128 KiB block of 8 MiB)",
        sent as f64 / blocks as f64,
        delta_elapsed.as_secs_f64() * 1000.0
    );

    // the mirror serves the changed block to a member
    let started = Instant::now();
    let served = bob.json(&["net", "share", "pull", "bulk", "--from", "carol", "--json"]);
    let serve_elapsed = started.elapsed();
    let served_blocks = served["blocks"].as_u64().unwrap_or(0);
    assert!(served_blocks >= 1, "{served}");
    println!(
        "BENCH replica serve {:.1} ms  ({served_blocks} block(s) from the mirror, CLI incl. process start)",
        serve_elapsed.as_secs_f64() * 1000.0
    );

    // ---- home attach recovery (fresh host over a workspace set) ----
    let home_root = root.join("a-home");
    for index in 0..20 {
        write(
            &home_root,
            &format!("notes/note-{index}.md"),
            &vec![b'n'; 4 * 1024],
        );
    }
    alice.json(&[
        "net",
        "share",
        "create",
        "home",
        "--kind",
        "workspace",
        "--path",
        &home_root.to_string_lossy(),
        "--home-path",
        "notes",
        "--require-replicas",
        "1",
        "--visibility",
        "shared-with",
        "--json",
    ]);
    alice.run_ok(&["net", "share", "add-member", "home", &ids[1]]);
    alice.run_ok(&["net", "share", "add-mirror", "home", &ids[2]]);
    alice.json(&["net", "grant", &ids[1], "--capability", "share.*", "--json"]);
    alice.json(&["net", "grant", &ids[1], "--capability", "blob.*", "--json"]);
    carol.json(&["net", "grant", &ids[0], "--capability", "share.*", "--json"]);
    carol.json(&["net", "grant", &ids[0], "--capability", "blob.*", "--json"]);
    carol.json(&[
        "net",
        "mirror",
        "attach",
        "home",
        "--from",
        "a",
        "--path",
        &root.join("c-home").to_string_lossy(),
        "--json",
    ]);
    let started = Instant::now();
    let attached = bob.json(&["home", "attach", "home", "--from", "a", "--json"]);
    let attach_elapsed = started.elapsed();
    assert_eq!(attached["verified"], 20, "{attached}");
    println!(
        "BENCH home attach  {:.1} ms  ({} files, {} verified, mount {})",
        attach_elapsed.as_secs_f64() * 1000.0,
        attached["files"],
        attached["verified"],
        attached["mount"]["state"].as_str().unwrap_or("?")
    );

    stop(daemon_a);
    stop(daemon_b);
    stop(daemon_c);
}
