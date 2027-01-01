//! T199 (ORD-195) — the engine split, CLI side: `codex daemon run` execs `codexd`; a missing
//! engine binary is the typed `E_DAEMON_DOWN` with the hint; an engine that answers the protocol
//! handshake with another version is the typed `E_PROTOCOL_MISMATCH` naming both versions.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixListener;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::thread;

use tempfile::TempDir;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_codex")
}

struct Fixture {
    dir: TempDir,
    state: PathBuf,
    socket: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let state = dir.path().join("state");
        let socket = dir.path().join("daemon.sock");
        std::fs::create_dir_all(&state).expect("state dir");
        Self { dir, state, socket }
    }

    fn run_with_env(&self, args: &[&str], extra: &[(&str, &str)]) -> Output {
        let mut command = Command::new(bin());
        command
            .args(args)
            .env("HOME", self.dir.path())
            .env("CODEX_STATE_DIR", &self.state)
            .env("CODEX_SOCKET", &self.socket)
            .env("XDG_STATE_HOME", self.dir.path().join("xdg-state"))
            .env("XDG_CONFIG_HOME", self.dir.path().join("xdg-config"))
            .env("XDG_CACHE_HOME", self.dir.path().join("xdg-cache"))
            .env("XDG_RUNTIME_DIR", self.dir.path().join("xdg-run"));
        for (key, value) in extra {
            command.env(key, value);
        }
        command.output().expect("run codex")
    }

    fn run(&self, args: &[&str]) -> Output {
        self.run_with_env(args, &[])
    }
}

#[test]
fn daemon_run_without_the_engine_binary_is_daemon_down_with_the_hint() {
    let fixture = Fixture::new();
    let output = fixture.run_with_env(
        &[
            "daemon",
            "run",
            "--socket",
            &fixture.socket.display().to_string(),
        ],
        &[("CODEXD", "/nonexistent/codexd-missing")],
    );
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("E_DAEMON_DOWN"), "{stderr}");
    assert!(stderr.contains("codexd"), "{stderr}");
    assert!(stderr.contains("hint:"), "{stderr}");
    assert!(stderr.contains("cargo build -p codex-daemon"), "{stderr}");
}

#[test]
fn daemon_run_execs_the_engine_and_the_socket_answers() {
    let fixture = Fixture::new();
    let mut child = Command::new(bin())
        .args([
            "daemon",
            "run",
            "--socket",
            &fixture.socket.display().to_string(),
            "--state-dir",
            &fixture.state.display().to_string(),
        ])
        .env("HOME", fixture.dir.path())
        .env("CODEX_STATE_DIR", &fixture.state)
        .env("CODEX_SOCKET", &fixture.socket)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .expect("spawn codex daemon run");
    for _ in 0..200 {
        if fixture.socket.exists() {
            break;
        }
        thread::sleep(std::time::Duration::from_millis(25));
    }
    assert!(
        fixture.socket.exists(),
        "the engine did not bind the socket"
    );
    // the process is the engine itself (exec): its pid is the daemon's pid
    let status = fixture.run(&["daemon", "status", "--json"]);
    assert!(
        status.status.success(),
        "{}",
        String::from_utf8_lossy(&status.stderr)
    );
    let value: serde_json::Value =
        serde_json::from_slice(&status.stdout).expect("service status JSON");
    assert_eq!(value["live"], true);
    assert_eq!(value["running"], true);
    assert_eq!(value["pid"].as_u64(), Some(u64::from(child.id())));
    let _ = child.kill();
    let _ = child.wait();
}

#[test]
fn a_mismatched_engine_is_a_typed_protocol_error_naming_both_versions() {
    let fixture = Fixture::new();
    // a fake pre-handshake engine: it answers E_NOT_FOUND to `hello` (an engine older than the
    // protocol) and a plain status to everything else
    let listener = UnixListener::bind(&fixture.socket).expect("bind fake engine");
    thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            thread::spawn(move || {
                let reader_stream = stream.try_clone().expect("clone");
                let mut reader = BufReader::new(reader_stream);
                let mut line = String::new();
                while reader.read_line(&mut line).unwrap_or(0) > 0 {
                    let reply = if line.contains("\"hello\"") {
                        "{\"ok\":false,\"error\":\"E_NOT_FOUND\"}"
                    } else {
                        "{\"ok\":true,\"pid\":1}"
                    };
                    let _ = stream.write_all(format!("{reply}\n").as_bytes());
                    let _ = stream.flush();
                    line.clear();
                }
            });
        }
    });
    let output = fixture.run(&[
        "daemon",
        "lease",
        "--key",
        "write:/tmp/never",
        "--ttl",
        "5",
        "--",
        "true",
    ]);
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("E_PROTOCOL_MISMATCH"), "{stderr}");
    assert!(
        stderr.contains("client speaks engine protocol 1"),
        "{stderr}"
    );
    assert!(stderr.contains("engine protocol unknown"), "{stderr}");
    assert!(stderr.contains("hint:"), "{stderr}");
    assert!(stderr.contains("codex daemon upgrade"), "{stderr}");
}
