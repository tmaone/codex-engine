//! ORD-207 / T211 — `srv/cpu`: a remote session on a peer. Two nodes on loopback: bob attaches a
//! leased PTY session on alice (`codex cpu a …`), its output streams to bob, the transcript lands
//! as a graph cell (`jobs.<id>.result` on alice), the lease ends the session, and a grant-denied
//! session (or a cwd outside the granted roots) is refused typed.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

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
            .env("PATH", "/usr/bin:/bin:/bin")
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

/// Two nodes: alice founds and serves; bob joins with his own daemon; both bind each other.
fn form_network(root: &Path) -> (Node, Node, Vec<Child>) {
    let alice = Node::new(root, "alice");
    let bob = Node::new(root, "bob");
    let init = alice.json(&["net", "init", "netb", "--node", "alice", "--json"]);
    let alice_id = init["node"].as_str().expect("alice id").to_string();
    let mut children = Vec::new();
    children.push(alice.spawn_daemon(&root.join("a.port")));
    let addr_a = wait_addr(&root.join("a.port"));
    let invite = alice.json(&["net", "invite", "--roles", "member", "--json"]);
    let code = invite["code"].as_str().expect("code").to_string();
    let joined = bob.json(&[
        "net", "join", &code, "--peer", &addr_a, "--alias", "a", "--name", "bob", "--json",
    ]);
    let bob_id = joined["node"].as_str().expect("bob id").to_string();
    children.push(bob.spawn_daemon(&root.join("b.port")));
    let addr_b = wait_addr(&root.join("b.port"));
    let bind = |node: &Node, alias: &str, id: &str, addr: &str| {
        node.json(&[
            "net", "peer", "bind", "--alias", alias, "--node", id, "--addr", addr, "--json",
        ]);
    };
    bind(&alice, "bob", &bob_id, &addr_b);
    bind(&bob, "alice", &alice_id, &addr_a);
    (alice, bob, children)
}

fn cleanup(mut children: Vec<Child>) {
    for child in &mut children {
        let _ = child.kill();
        let _ = child.wait();
    }
}

fn node_id(node: &Node) -> String {
    node.json(&["net", "status", "--json"])["meta"]["node_id"]
        .as_str()
        .expect("node id")
        .to_string()
}

/// `codex cpu …` with the given stdin, run to completion.
fn cpu_with_stdin(node: &Node, args: &[&str], input: &str) -> Output {
    let mut child = node
        .command(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn codex cpu");
    {
        let mut stdin = child.stdin.take().expect("stdin");
        let _ = stdin.write_all(input.as_bytes());
        let _ = stdin.flush();
    }
    child.wait_with_output().expect("wait codex cpu")
}

#[test]
fn a_command_runs_on_the_peer_streams_its_output_and_the_transcript_lands_in_the_graph() {
    let temp = TempDir::new().expect("tempdir");
    let root = temp.path().to_path_buf();
    let (alice, bob, children) = form_network(&root);
    let bob_id = node_id(&bob);
    // the granted root: a directory on alice
    let work = root.join("work");
    std::fs::create_dir_all(&work).expect("work");
    alice.json(&[
        "net",
        "grant",
        &bob_id,
        "--capability",
        "cpu.run",
        "--root",
        &work.to_string_lossy(),
        "--json",
    ]);

    // bob runs a command on alice: the output streams to bob's stdout
    let output = bob.run(&[
        "cpu",
        "a",
        "--cwd",
        &work.to_string_lossy(),
        "--",
        "/bin/echo",
        "hello from alice",
    ]);
    assert!(
        output.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&output.stderr),
        String::from_utf8_lossy(&output.stdout)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("hello from alice"), "{stdout}");

    // the JSON form carries the session id, the exit code and the transcript
    let summary = bob.json(&[
        "cpu",
        "a",
        "--cwd",
        &work.to_string_lossy(),
        "--json",
        "--",
        "/bin/echo",
        "hello again",
    ]);
    assert_eq!(summary["node"], "a", "{summary}");
    assert_eq!(summary["exit"], 0, "{summary}");
    assert_eq!(summary["state"], "done", "{summary}");
    assert_eq!(summary["expired"], false, "{summary}");
    let session = summary["session"].as_str().expect("session").to_string();
    assert!(session.starts_with("s-"), "{session}");
    assert_eq!(summary["job"], session.as_str());
    assert_eq!(summary["cwd"], work.to_string_lossy().as_ref());
    let transcript = summary["transcript"].as_str().expect("transcript");
    assert!(transcript.contains("hello again"), "{transcript}");

    // the transcript is a graph cell on the node that ran the session
    let cell = alice.json(&["get", &format!("jobs.{session}.result"), "--json"]);
    let text = cell.to_string();
    assert!(text.contains("hello again"), "{cell}");
    let listed = alice.json(&["jobs", "status", &session, "--json"]);
    assert_eq!(listed["state"], "done", "{listed}");
    assert_eq!(listed["capability_class"], "cpu.run", "{listed}");
    assert_eq!(listed["cached"], false, "a session is not cached: {listed}");
    assert_eq!(listed["provenance"]["node"], node_id(&alice), "{listed}");

    cleanup(children);
}

#[test]
fn the_working_directory_and_input_reach_the_session() {
    let temp = TempDir::new().expect("tempdir");
    let root = temp.path().to_path_buf();
    let (alice, bob, children) = form_network(&root);
    let bob_id = node_id(&bob);
    let work = root.join("work");
    std::fs::create_dir_all(&work).expect("work");
    alice.json(&[
        "net",
        "grant",
        &bob_id,
        "--capability",
        "cpu.run",
        "--root",
        &work.to_string_lossy(),
        "--json",
    ]);

    // the cwd of the session is the granted directory
    let pwd = bob.json(&[
        "cpu",
        "a",
        "--cwd",
        &work.to_string_lossy(),
        "--json",
        "--",
        "/bin/pwd",
    ]);
    let transcript = pwd["transcript"].as_str().expect("transcript");
    assert!(
        transcript.contains(work.file_name().expect("name").to_str().expect("utf8")),
        "the session runs in {work:?}: {transcript}"
    );
    assert_eq!(pwd["exit"], 0);

    // stdin reaches the PTY: a shell reads a command and `exit` closes it cleanly
    let output = cpu_with_stdin(
        &bob,
        &[
            "cpu",
            "a",
            "--cwd",
            &work.to_string_lossy(),
            "--json",
            "--",
            "/bin/sh",
        ],
        "echo from-the-shell\nexit\n",
    );
    assert!(
        output.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&output.stderr),
        String::from_utf8_lossy(&output.stdout)
    );
    let shell: Value = serde_json::from_slice(&output.stdout).expect("json");
    let transcript = shell["transcript"].as_str().expect("transcript");
    assert!(transcript.contains("from-the-shell"), "{transcript}");
    assert_eq!(shell["exit"], 0, "{shell}");
    assert_eq!(shell["state"], "done", "{shell}");

    cleanup(children);
}

#[test]
fn a_grant_denied_session_and_a_cwd_outside_the_roots_are_refused_typed() {
    let temp = TempDir::new().expect("tempdir");
    let root = temp.path().to_path_buf();
    let (alice, bob, children) = form_network(&root);
    let bob_id = node_id(&bob);
    let work = root.join("work");
    std::fs::create_dir_all(&work).expect("work");

    // no grant at all: the session is refused with the typed grant error
    let refused = bob.failed(&["cpu", "a", "--", "/bin/echo", "nope"]);
    assert!(
        refused.contains("E_GRANT_DENIED") || refused.contains("E_NEEDS_CONFIRM"),
        "{refused}"
    );

    // a grant confined to `work`: a cwd outside it is refused typed
    alice.json(&[
        "net",
        "grant",
        &bob_id,
        "--capability",
        "cpu.run",
        "--root",
        &work.to_string_lossy(),
        "--json",
    ]);
    let outside = bob.failed(&["cpu", "a", "--cwd", "/", "--", "/bin/echo", "nope"]);
    assert!(outside.contains("E_GRANT_DENIED"), "{outside}");
    assert!(
        outside.contains("cpu.run") && outside.contains("on `/`"),
        "{outside}"
    );

    // inside the root the same request runs
    let ok = bob.json(&[
        "cpu",
        "a",
        "--cwd",
        &work.to_string_lossy(),
        "--json",
        "--",
        "/bin/echo",
        "yes",
    ]);
    assert_eq!(ok["exit"], 0, "{ok}");

    cleanup(children);
}

#[test]
fn a_session_is_listed_while_it_runs_and_the_lease_ends_it() {
    let temp = TempDir::new().expect("tempdir");
    let root = temp.path().to_path_buf();
    let (alice, bob, children) = form_network(&root);
    let bob_id = node_id(&bob);
    let work = root.join("work");
    std::fs::create_dir_all(&work).expect("work");
    alice.json(&[
        "net",
        "grant",
        &bob_id,
        "--capability",
        "cpu.run",
        "--root",
        &work.to_string_lossy(),
        "--json",
    ]);

    // a long command under a 1s lease: the lease ends it
    let started = Instant::now();
    let ended = bob.json(&[
        "cpu",
        "a",
        "--cwd",
        &work.to_string_lossy(),
        "--lease",
        "1",
        "--json",
        "--",
        "/bin/sleep",
        "30",
    ]);
    let elapsed = started.elapsed();
    assert!(
        elapsed < Duration::from_secs(20),
        "the lease ended it: {elapsed:?}"
    );
    assert_eq!(ended["expired"], true, "{ended}");
    assert_eq!(ended["state"], "cancelled", "{ended}");
    let session = ended["session"].as_str().expect("session").to_string();
    // the ledger record of the expired session says so
    let listed = alice.json(&["jobs", "status", &session, "--json"]);
    assert_eq!(listed["state"], "cancelled", "{listed}");
    assert_eq!(listed["result"]["expired"], true, "{listed}");

    // a session is listed while it runs: spawn one, list, then let it end
    let mut running = bob
        .command(&[
            "cpu",
            "a",
            "--cwd",
            &work.to_string_lossy(),
            "--lease",
            "2",
            "--",
            "/bin/sleep",
            "30",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn codex cpu");
    let mut found = false;
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        let listing = bob.json(&["cpu", "list", "a", "--json"]);
        let sessions = listing["value"]["sessions"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        if sessions.iter().any(|row| row["state"] == "running") {
            found = true;
            let row = sessions
                .iter()
                .find(|row| row["state"] == "running")
                .expect("running row");
            assert_eq!(row["principal"], bob_id.as_str(), "{row}");
            assert_eq!(row["cwd"], work.to_string_lossy().as_ref(), "{row}");
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(found, "a running session is listed by `codex cpu list a`");
    let text = bob.run(&["cpu", "list", "a"]);
    let stdout = String::from_utf8_lossy(&text.stdout);
    assert!(stdout.contains("SESSION"), "{stdout}");
    let _ = running.kill();
    let _ = running.wait();

    cleanup(children);
}
