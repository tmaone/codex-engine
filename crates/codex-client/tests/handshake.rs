//! T199 (ORD-195): the protocol handshake — a matching engine answers `hello` and the client
//! proceeds; an engine outside the client's range, one that refuses, and one too old to know
//! `hello` are typed `E_PROTOCOL_MISMATCH` errors naming both versions; a missing socket is
//! `E_DAEMON_DOWN` with the hint.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixListener;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use codex_client::protocol::{ClientError, PROTOCOL_VERSION};
use codex_client::{Client, hello_request};
use serde_json::{Value, json};
use tempfile::TempDir;

/// Start a fake engine that answers `hello` with `hello_reply` and every other op with `ok`.
fn fake_engine(hello_reply: Value) -> (TempDir, PathBuf) {
    let dir = TempDir::new().expect("tempdir");
    let path = dir.path().join("engine.sock");
    let listener = UnixListener::bind(&path).expect("bind");
    let hello_reply = Arc::new(hello_reply);
    thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else {
                continue;
            };
            let hello_reply = Arc::clone(&hello_reply);
            thread::spawn(move || {
                let reader_stream = stream.try_clone().expect("clone");
                let mut reader = BufReader::new(reader_stream);
                let mut line = String::new();
                while reader.read_line(&mut line).unwrap_or(0) > 0 {
                    let request: Value = serde_json::from_str(line.trim()).unwrap_or(Value::Null);
                    let reply = if request.get("op").and_then(Value::as_str) == Some("hello") {
                        (*hello_reply).clone()
                    } else {
                        json!({"ok": true, "echo": request.get("op").cloned().unwrap_or(Value::Null)})
                    };
                    let _ = stream.write_all(format!("{reply}\n").as_bytes());
                    let _ = stream.flush();
                    line.clear();
                }
            });
        }
    });
    (dir, path)
}

#[test]
fn a_matching_handshake_lets_calls_through() {
    let hello = json!({"ok": true, "protocol": 1, "engine": "codexd", "min": 1, "max": 1, "version": "0.1.0-rc.1"});
    let (_dir, path) = fake_engine(hello);
    let mut client = Client::connect(&path).expect("connect");
    let answer = client.hello().expect("hello");
    assert_eq!(answer.protocol, PROTOCOL_VERSION);
    assert_eq!(answer.engine, "codexd");
    assert_eq!(answer.min, 1);
    let reply = client.call(&json!({"op": "status"})).expect("status");
    assert_eq!(reply["ok"], true);
    assert_eq!(reply["echo"], "status");
}

#[test]
fn an_engine_outside_the_clients_range_is_a_typed_protocol_error() {
    let hello = json!({"ok": true, "protocol": 2, "engine": "codexd", "min": 2, "max": 3});
    let (_dir, path) = fake_engine(hello);
    let error = Client::connect(&path).expect_err("mismatch");
    match &error {
        ClientError::Protocol {
            client,
            engine,
            min,
            max,
            ..
        } => {
            assert_eq!(*client, PROTOCOL_VERSION);
            assert_eq!(*engine, Some(2));
            assert_eq!(*min, Some(2));
            assert_eq!(*max, Some(3));
        }
        other => panic!("expected a protocol error, got {other:?}"),
    }
    let payload = error.to_codex_error().to_payload();
    assert!(
        payload.message.starts_with("E_PROTOCOL_MISMATCH: "),
        "{}",
        payload.message
    );
    // names both versions
    assert!(
        payload.message.contains("client speaks engine protocol 1"),
        "{}",
        payload.message
    );
    assert!(
        payload.message.contains("engine protocol 2"),
        "{}",
        payload.message
    );
    let hint = payload.hint.expect("hint");
    assert!(hint.contains("codex daemon upgrade"), "{hint}");
}

#[test]
fn an_engine_too_old_to_know_hello_is_a_typed_protocol_error() {
    // the pre-handshake engine answers an unknown op with E_NOT_FOUND
    let hello = json!({"ok": false, "error": "E_NOT_FOUND"});
    let (_dir, path) = fake_engine(hello);
    let error = Client::connect(&path).expect_err("old engine");
    let payload = error.to_codex_error().to_payload();
    assert!(
        payload.message.starts_with("E_PROTOCOL_MISMATCH: "),
        "{}",
        payload.message
    );
    assert!(
        payload.message.contains("client speaks engine protocol 1"),
        "{}",
        payload.message
    );
    assert!(
        payload.message.contains("engine protocol unknown"),
        "{}",
        payload.message
    );
    assert!(
        payload.message.contains("older than protocol 1"),
        "{}",
        payload.message
    );
}

#[test]
fn an_engine_that_refuses_the_handshake_names_the_version_it_reports() {
    let hello = json!({"ok": false, "error": "E_PROTOCOL_MISMATCH", "client": 1, "engine": 3, "min": 3, "max": 4});
    let (_dir, path) = fake_engine(hello);
    let error = Client::connect(&path).expect_err("refused");
    match &error {
        ClientError::Protocol {
            client,
            engine,
            max,
            ..
        } => {
            assert_eq!(*client, 1);
            assert_eq!(*engine, Some(3));
            assert_eq!(*max, Some(4));
        }
        other => panic!("expected a protocol error, got {other:?}"),
    }
    let payload = error.to_codex_error().to_payload();
    assert!(
        payload.message.contains("engine protocol 3"),
        "{}",
        payload.message
    );
}

#[test]
fn a_missing_socket_is_daemon_down_with_the_hint() {
    let dir = TempDir::new().expect("tempdir");
    let missing = dir.path().join("nothing.sock");
    let error = Client::connect(&missing).expect_err("down");
    assert!(matches!(error, ClientError::Down { .. }), "{error:?}");
    let payload = error.to_codex_error().to_payload();
    assert!(
        payload.message.starts_with("E_DAEMON_DOWN: "),
        "{}",
        payload.message
    );
    assert!(
        payload.message.contains("the engine is not running"),
        "{}",
        payload.message
    );
    let hint = payload.hint.expect("hint");
    assert!(hint.contains("codex daemon run"), "{hint}");
}

#[test]
fn hello_is_sent_by_the_handshake_only() {
    let hello = json!({"ok": true, "protocol": 1, "engine": "codexd", "min": 1, "max": 1});
    let (_dir, path) = fake_engine(hello);
    let mut client = Client::connect(&path).expect("connect");
    assert!(matches!(
        client.call(&hello_request()),
        Err(ClientError::Io { .. })
    ));
    // the connection still works for real ops
    let reply = client.call(&json!({"op": "ping"})).expect("ping");
    assert_eq!(reply["echo"], "ping");
}

#[test]
fn pings_answer_the_engines_pid() {
    let hello = json!({"ok": true, "protocol": 1, "engine": "codexd", "min": 1, "max": 1});
    let dir = TempDir::new().expect("tempdir");
    let path = dir.path().join("engine.sock");
    let listener = UnixListener::bind(&path).expect("bind");
    let seen = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&seen);
    let hello = Arc::new(hello);
    thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let counter = Arc::clone(&counter);
            let hello = Arc::clone(&hello);
            thread::spawn(move || {
                let reader_stream = stream.try_clone().expect("clone");
                let mut reader = BufReader::new(reader_stream);
                let mut line = String::new();
                while reader.read_line(&mut line).unwrap_or(0) > 0 {
                    counter.fetch_add(1, Ordering::SeqCst);
                    let reply = if line.contains("\"hello\"") {
                        hello.to_string()
                    } else {
                        json!({"ok": true, "pid": 4242}).to_string()
                    };
                    let _ = stream.write_all(format!("{reply}\n").as_bytes());
                    let _ = stream.flush();
                    line.clear();
                }
            });
        }
    });
    let mut client = Client::connect(&path).expect("connect");
    assert_eq!(client.ping().expect("ping"), 4242);
    assert!(seen.load(Ordering::SeqCst) >= 2);
}
