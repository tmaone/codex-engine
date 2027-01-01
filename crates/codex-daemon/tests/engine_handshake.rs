//! T199 (ORD-195): the `codexd` binary on a temporary socket — `codexd run --socket --state-dir`
//! starts the engine, the protocol handshake (`hello`) answers through `codex-client`, the
//! existing control ops answer (ping, status, the lease arbiter), `codexd status --json` reports
//! the engine, and a client speaking another protocol gets the typed mismatch.

use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::Duration;

use codex_client::Client;
use codex_client::protocol::PROTOCOL_VERSION;
use serde_json::json;
use tempfile::TempDir;

struct Engine {
    _dir: TempDir,
    socket: PathBuf,
    state: PathBuf,
    child: Child,
}

impl Drop for Engine {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn codexd() -> &'static str {
    env!("CARGO_BIN_EXE_codexd")
}

/// `codexd run --socket <s> --state-dir <d>` with the fixture's environment.
fn start_engine() -> Engine {
    let dir = TempDir::new().expect("tempdir");
    let state = dir.path().join("state");
    let socket = dir.path().join("daemon.sock");
    std::fs::create_dir_all(&state).expect("state dir");
    let child = Command::new(codexd())
        .args([
            "run",
            "--socket",
            &socket.display().to_string(),
            "--state-dir",
            &state.display().to_string(),
        ])
        .env("CODEX_STATE_DIR", &state)
        .env("CODEX_SOCKET", &socket)
        .env("HOME", dir.path())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn codexd");
    for _ in 0..200 {
        if socket.exists() {
            break;
        }
        thread::sleep(Duration::from_millis(25));
    }
    assert!(socket.exists(), "codexd did not bind {}", socket.display());
    Engine {
        _dir: dir,
        socket,
        state,
        child,
    }
}

#[test]
fn the_engine_answers_the_handshake_and_the_control_ops() {
    let engine = start_engine();
    let mut client = Client::connect(&engine.socket).expect("connect + handshake");
    let hello = client.hello().expect("hello");
    assert_eq!(hello.protocol, PROTOCOL_VERSION);
    assert_eq!(hello.engine, "codexd");
    assert_eq!(hello.min, PROTOCOL_VERSION);
    assert_eq!(hello.max, PROTOCOL_VERSION);

    let ping = client.call(&json!({"op": "ping"})).expect("ping");
    assert_eq!(ping["ok"], true);
    let pid = ping["pid"].as_u64().expect("pid");
    assert_eq!(pid, u64::from(engine.child.id()));

    let status = client.call(&json!({"op": "status"})).expect("status");
    assert_eq!(status["pid"].as_u64(), Some(pid));
    assert_eq!(status["running"], true);
    assert!(
        status["socket"]
            .as_str()
            .is_some_and(|s| s.ends_with("daemon.sock"))
    );

    // the arbiter grants a lease over the handshake connection
    let lease = client
        .call(&json!({
            "op": "lease.acquire",
            "keys": ["write:/tmp/t199"],
            "holder": "test-holder",
            "ttl_secs": 30
        }))
        .expect("lease.acquire");
    assert_eq!(lease["ok"], true, "{lease}");
    let token = lease["lease"]["token"].as_u64().expect("token");
    let released = client
        .call(&json!({"op": "lease.release", "token": token}))
        .expect("lease.release");
    assert_eq!(released["released"], true);

    // a second client meets the same arbiter
    let mut other = Client::connect(&engine.socket).expect("second client");
    let leases = other
        .call(&json!({"op": "lease.list"}))
        .expect("lease.list");
    assert!(leases["leases"].is_array());

    // `codexd status --json` reports the same engine
    let output = Command::new(codexd())
        .args([
            "status",
            "--socket",
            &engine.socket.display().to_string(),
            "--state-dir",
            &engine.state.display().to_string(),
            "--json",
        ])
        .env("CODEX_STATE_DIR", &engine.state)
        .env("CODEX_SOCKET", &engine.socket)
        .output()
        .expect("codexd status");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let parsed: serde_json::Value = serde_json::from_slice(&output.stdout).expect("status json");
    assert_eq!(parsed["pid"].as_u64(), Some(pid));
}

#[test]
fn a_client_from_another_protocol_is_refused_typed() {
    let engine = start_engine();
    // a raw connection that speaks protocol 99
    let mut stream = std::os::unix::net::UnixStream::connect(&engine.socket).expect("connect");
    stream
        .write_all(b"{\"op\":\"hello\",\"protocol\":99,\"client\":\"codex-future\"}\n")
        .expect("write");
    let mut line = String::new();
    let mut reader = BufReader::new(stream);
    reader.read_line(&mut line).expect("read");
    let reply: serde_json::Value = serde_json::from_str(line.trim()).expect("json");
    assert_eq!(reply["ok"], false);
    assert_eq!(reply["error"], "E_PROTOCOL_MISMATCH");
    assert_eq!(reply["client"], 99);
    assert_eq!(reply["engine"], PROTOCOL_VERSION);
    assert_eq!(reply["min"], PROTOCOL_VERSION);
    assert_eq!(reply["max"], PROTOCOL_VERSION);
}
