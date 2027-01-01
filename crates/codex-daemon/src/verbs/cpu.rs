//! `codex cpu …` (ORD-207 / T211) — a remote session on a peer (`srv/cpu`): attach a leased PTY
//! session (`codex cpu <node> [--cwd <dir>] [-- <command…>]`) and list a node's sessions
//! (`codex cpu list <node>`). The session runs on the node, inside the grant's roots; its
//! transcript lands in the node's jobs ledger (`jobs.<id>.result`).

use std::io::{Read, Write};

use codex_client::cli::CpuCommand;
use codex_netnode::client::Reply;
use codex_proto::{CodexError, ErrorCode, ErrorPayload};
use serde_json::{Value, json};

use super::net::connect_to;

/// The poll interval while a session runs (milliseconds).
const POLL_MS: u64 = 30;

fn invalid(message: String) -> CodexError {
    CodexError::Coded(ErrorPayload::new(ErrorCode::Validation, message))
}

fn unavailable(message: String) -> CodexError {
    CodexError::Coded(ErrorPayload::new(ErrorCode::Unavailable, message))
}

/// `codex cpu …` (the args after the verb, already parsed).
pub(crate) fn run(
    command: Option<CpuCommand>,
    target: Option<String>,
    cwd: Option<String>,
    lease: u64,
    json: bool,
    command_line: Vec<String>,
) -> Result<String, CodexError> {
    if let Some(CpuCommand::List { node, json }) = command {
        return list(Some(node), json);
    }
    let Some(target) = target else {
        return Err(invalid(
            "E_VALIDATION: `codex cpu <node> [--cwd <dir>] [-- <command…>]` or `codex cpu list <node>`"
                .to_string(),
        ));
    };
    attach(&target, cwd, lease, json, &command_line)
}

/// The value of a VALUE reply, or the typed refusal of an ERROR reply.
fn value_of(reply: Reply) -> Result<Value, CodexError> {
    match reply {
        Reply::Value(message) => Ok(message
            .get("value")
            .map(|value| value.to_json())
            .unwrap_or(Value::Null)),
        Reply::Error { code, message } => Err(CodexError::Coded(ErrorPayload::new(
            ErrorCode::Validation,
            format!("{code}: {message}"),
        ))),
    }
}

fn list(node: Option<String>, json: bool) -> Result<String, CodexError> {
    let alias = node.ok_or_else(|| {
        invalid("E_VALIDATION: `codex cpu list <node>` needs the node".to_string())
    })?;
    let state_dir = codex_netnode::state::default_state_dir();
    let (mut client, _) = connect_to(&state_dir, &alias)?;
    let reply = client
        .session_list()
        .map_err(|error| unavailable(format!("E_UNAVAILABLE: {error}")))?;
    let value = value_of(reply)?;
    if json {
        return Ok(format!(
            "{}\n",
            serde_json::to_string(&json!({"node": alias, "value": value})).unwrap_or_default()
        ));
    }
    let sessions = value["sessions"].as_array().cloned().unwrap_or_default();
    if sessions.is_empty() {
        return Ok(format!("no sessions on {alias}\n"));
    }
    let mut out = String::from("SESSION  STATE  EXIT  LEASE  CWD  ARGV\n");
    for session in &sessions {
        let exit = session["exit"]
            .as_i64()
            .map(|code| code.to_string())
            .unwrap_or_else(|| "-".to_string());
        let argv = session["argv"]
            .as_array()
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.as_str())
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .unwrap_or_default();
        out.push_str(&format!(
            "{}  {}  {}  {}s  {}  {}\n",
            session["session"].as_str().unwrap_or("-"),
            session["state"].as_str().unwrap_or("-"),
            exit,
            session["lease_secs"].as_i64().unwrap_or(0),
            session["cwd"].as_str().unwrap_or("-"),
            argv,
        ));
    }
    out.push_str(&format!("{} sessions\n", sessions.len()));
    Ok(out)
}

/// Attach a session on the node: open it, stream its output to stdout, forward stdin, close it.
fn attach(
    alias: &str,
    cwd: Option<String>,
    lease: u64,
    json: bool,
    command: &[String],
) -> Result<String, CodexError> {
    let state_dir = codex_netnode::state::default_state_dir();
    let (mut client, _) = connect_to(&state_dir, alias)?;
    let opened = client
        .session_open(command, cwd.as_deref().unwrap_or(""), lease, &[])
        .map_err(|error| unavailable(format!("E_UNAVAILABLE: {error}")))?;
    let opened = value_of(opened)?;
    let session = opened["session"]
        .as_str()
        .ok_or_else(|| {
            invalid(format!(
                "E_VALIDATION: the node returned no session: {opened}"
            ))
        })?
        .to_string();

    // stdin is forwarded to the session's PTY from a reader thread; EOF ends the forwarding.
    let (input_tx, input_rx) = std::sync::mpsc::channel::<String>();
    std::thread::spawn(move || {
        let mut stdin = std::io::stdin();
        let mut buffer = [0u8; 1024];
        loop {
            match stdin.read(&mut buffer) {
                Ok(0) | Err(_) => break,
                Ok(count) => {
                    if input_tx
                        .send(String::from_utf8_lossy(&buffer[..count]).to_string())
                        .is_err()
                    {
                        break;
                    }
                }
            }
        }
    });

    let mut transcript = String::new();
    let mut outcome;
    let mut eof_sent = false;
    loop {
        loop {
            match input_rx.try_recv() {
                Ok(data) => {
                    let _ = client.session_input(&session, &data);
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    // local stdin reached EOF: the PTY gets Ctrl-D so the remote shell sees it
                    if !eof_sent {
                        let _ = client.session_input(&session, "\u{4}");
                        eof_sent = true;
                    }
                    break;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
            }
        }
        let polled = client
            .session_poll(&session, false)
            .map_err(|error| unavailable(format!("E_UNAVAILABLE: {error}")))?;
        let polled = value_of(polled)?;
        let chunk = polled["output"].as_str().unwrap_or("").to_string();
        if !chunk.is_empty() {
            transcript.push_str(&chunk);
            if !json {
                let _ = std::io::stdout().write_all(chunk.as_bytes());
                let _ = std::io::stdout().flush();
            }
        }
        outcome = (
            polled["state"].as_str().unwrap_or("running").to_string(),
            polled["exit"].as_i64(),
            polled["expired"].as_bool().unwrap_or(false),
        );
        if polled["done"].as_bool().unwrap_or(false) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(POLL_MS));
    }
    let (state, exit, expired) = outcome;
    // settle the session: the transcript cell is written on close
    let closed = client
        .session_close(&session)
        .map_err(|error| unavailable(format!("E_UNAVAILABLE: {error}")))?;
    let closed = value_of(closed).unwrap_or(Value::Null);
    let state = closed["state"].as_str().unwrap_or(&state).to_string();
    let exit = closed["exit"].as_i64().or(exit);
    let expired = closed["expired"].as_bool().unwrap_or(expired);
    let transcript = closed["transcript"]
        .as_str()
        .map(|text| text.to_string())
        .unwrap_or(transcript);
    if json {
        return Ok(format!(
            "{}\n",
            serde_json::to_string(&json!({
                "node": alias,
                "session": session,
                "job": session,
                "state": state,
                "exit": exit,
                "expired": expired,
                "transcript": transcript,
                "cwd": opened["cwd"],
                "lease_secs": opened["lease_secs"],
            }))
            .unwrap_or_default()
        ));
    }
    if state != "done" {
        let _ = writeln!(
            std::io::stderr(),
            "session {session} {state} (exit {exit:?})"
        );
    }
    Ok(String::new())
}
