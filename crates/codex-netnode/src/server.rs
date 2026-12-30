//! The node daemon: listens on loopback, speaks the DRISL op protocol, gates every request through
//! the peer's grants (default deny) and audits both the request and its outcome.

use std::collections::BTreeMap;
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value as JsonValue, json};

use crate::catalog::Catalog;
use crate::drisl::Value;
use crate::error::{NetError, Result};
use crate::grants::{self, AuditLog, Decision};
use crate::identity::{NodeKey, verify_signature};
use crate::invite::by_code;
use crate::protocol::{self, Message};
use crate::roster::{Event, Log, Op, SignedEvent};
use crate::state::{self, NodeMeta};
use crate::transport::check_loopback;

/// The mutable state of a running daemon.
#[derive(Debug)]
pub struct Inner {
    state_dir: PathBuf,
    key: NodeKey,
    meta: NodeMeta,
    log: Log,
    config: BTreeMap<String, JsonValue>,
    audit: AuditLog,
    catalog: Catalog,
}

/// Unix seconds now.
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Serve until the process is stopped: bind `addr` (loopback only), optionally write the bound
/// address to `port_file`, and handle each connection on its own thread.
pub fn serve(state_dir: &Path, addr: &str, port_file: Option<&Path>) -> Result<String> {
    check_loopback(addr)?;
    let Some(meta) = state::load_meta(state_dir)? else {
        return Err(NetError::State(
            "no node meta: run `codex net init --name <network>` first".to_string(),
        ));
    };
    let Some(key) = state::load_key(state_dir, false)? else {
        return Err(NetError::State(
            "no node key: run `codex net init --name <network>` first".to_string(),
        ));
    };
    let log = state::load_log(state_dir)?;
    let config = state::load_config_store(state_dir)?;
    let audit = AuditLog::open(&state::audit_path(state_dir))?;
    let catalog = Catalog::build(&key, &meta.network_id);
    let listener = TcpListener::bind(addr)
        .map_err(|error| NetError::Transport(format!("bind {addr}: {error}")))?;
    let bound = listener
        .local_addr()
        .map_err(|error| NetError::Transport(error.to_string()))?
        .to_string();
    if let Some(path) = port_file {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(path, format!("{bound}\n"))
            .map_err(|error| NetError::State(error.to_string()))?;
    }
    eprintln!("codex net serve listening on {bound}");
    let inner = Arc::new(Mutex::new(Inner {
        state_dir: state_dir.to_path_buf(),
        key,
        meta,
        log,
        config,
        audit,
        catalog,
    }));
    for stream in listener.incoming() {
        let Ok(stream) = stream else { continue };
        let inner = Arc::clone(&inner);
        std::thread::spawn(move || {
            let mut stream = stream;
            let _ = serve_connection(&mut stream, &inner);
        });
    }
    Ok(bound)
}

fn serve_connection(stream: &mut TcpStream, inner: &Arc<Mutex<Inner>>) -> Result<()> {
    let hello = protocol::read_frame(stream)?;
    if hello.op != "HELLO" {
        protocol::write_frame(
            stream,
            &Message::error(protocol::E_INVALID, "HELLO must come first"),
        )?;
        return Ok(());
    }
    let principal = hello.text("node").unwrap_or("").to_string();
    let reply = {
        let guard = inner
            .lock()
            .map_err(|_| NetError::State("daemon lock poisoned".to_string()))?;
        Message::new("HELLO")
            .with("version", Value::Uint(protocol::VERSION as u64))
            .with_text("node", guard.key.node_id())
            .with_text("network", guard.meta.network_id.clone())
            .with("epoch", Value::Uint(guard.log.state().epoch))
            .with_text("catalog", guard.catalog.digest.clone())
    };
    protocol::write_frame(stream, &reply)?;
    loop {
        let message = match protocol::read_frame(stream) {
            Ok(message) => message,
            Err(_) => return Ok(()),
        };
        let reply = {
            let mut guard = inner
                .lock()
                .map_err(|_| NetError::State("daemon lock poisoned".to_string()))?;
            dispatch(&mut guard, &principal, &message, now())
        };
        protocol::write_frame(stream, &reply)?;
        if reply.op == "ERROR" && reply.text("code") == Some(protocol::E_INVALID) {
            return Ok(());
        }
    }
}

fn deny(code: &str, decision: &Decision) -> Message {
    let message = match decision {
        Decision::Deny(reason) => reason.clone(),
        Decision::NeedsConfirm(reason) => reason.clone(),
        Decision::Allow => String::new(),
    };
    let code = match decision {
        Decision::NeedsConfirm(_) => protocol::E_NEEDS_CONFIRM,
        _ => code,
    };
    Message::error(code, &message)
}

/// Evaluate the principal's grants for a capability and path, auditing the decision with the
/// roster epoch.
fn gate(
    inner: &mut Inner,
    principal: &str,
    capability: &str,
    op: &str,
    path: &str,
    now: u64,
) -> Decision {
    let grants = grants::load_peer_grants(&inner.state_dir, principal).unwrap_or_default();
    let decision = grants::evaluate(&grants, capability, path, "agent", now);
    let epoch = inner.log.state().epoch;
    let _ = inner
        .audit
        .append("in", epoch, principal, capability, op, path, &decision, now);
    decision
}

fn dispatch(inner: &mut Inner, principal: &str, message: &Message, now: u64) -> Message {
    match message.op.as_str() {
        "HELLO" => Message::new("HELLO")
            .with("version", Value::Uint(protocol::VERSION as u64))
            .with_text("node", inner.key.node_id())
            .with_text("network", inner.meta.network_id.clone())
            .with_text("catalog", inner.catalog.digest.clone()),
        "CAPS" => Message::new("CAPS").with("catalog", inner.catalog.to_value()),
        "ATTACH" => {
            let prefix = message.text("prefix").unwrap_or("").to_string();
            let capability = message.text("capability").unwrap_or("").to_string();
            let handle = format!(
                "attach:{}:{}",
                crate::drisl::base32_encode(prefix.as_bytes()),
                crate::drisl::base32_encode(capability.as_bytes())
            );
            Message::new("OK")
                .with_text("handle", handle)
                .with_text("prefix", prefix)
        }
        "GET" => {
            let path = message.text("path").unwrap_or("").to_string();
            let decision = gate(inner, principal, "config.read", "GET", &path, now);
            if decision != Decision::Allow {
                return deny(protocol::E_GRANT_DENIED, &decision);
            }
            match inner.config.get(&path) {
                Some(value) => Message::new("VALUE")
                    .with_text("path", path.clone())
                    .with("value", Value::from_json(value)),
                None => Message::error(
                    protocol::E_NOT_FOUND,
                    &format!("no config value at `{path}`"),
                ),
            }
        }
        "SET" => {
            let path = message.text("path").unwrap_or("").to_string();
            let decision = gate(inner, principal, "config.write", "SET", &path, now);
            if decision != Decision::Allow {
                return deny(protocol::E_GRANT_DENIED, &decision);
            }
            let Some(value) = message.get("value") else {
                return Message::error(protocol::E_INVALID, "SET needs a value");
            };
            inner.config.insert(path.clone(), value.to_json());
            if let Err(error) = state::save_config_store(&inner.state_dir, &inner.config) {
                return Message::error(protocol::E_INVALID, &error.to_string());
            }
            Message::new("OK").with_text("path", path)
        }
        "TREE" => {
            let prefix = message.text("prefix").unwrap_or("").to_string();
            let decision = gate(inner, principal, "config.read", "TREE", &prefix, now);
            if decision != Decision::Allow {
                return deny(protocol::E_GRANT_DENIED, &decision);
            }
            let keys: Vec<Value> = inner
                .config
                .keys()
                .filter(|key| prefix.is_empty() || key.starts_with(prefix.as_str()))
                .map(|key| Value::text(key.clone()))
                .collect();
            Message::new("VALUE").with("keys", Value::Array(keys))
        }
        "STAT" => {
            let path = message.text("path").unwrap_or("").to_string();
            let decision = gate(inner, principal, "config.read", "STAT", &path, now);
            if decision != Decision::Allow {
                return deny(protocol::E_GRANT_DENIED, &decision);
            }
            Message::new("VALUE").with(
                "value",
                Value::map(vec![
                    ("path", Value::text(path.clone())),
                    ("exists", Value::Bool(inner.config.contains_key(&path))),
                ]),
            )
        }
        "ROSTER_GET" => {
            Message::new("ROSTER_GET").with("events", Value::Array(inner.log.to_values()))
        }
        "ROSTER_PUT" => {
            let Some(Value::Array(events)) = message.get("events").cloned() else {
                return Message::error(protocol::E_INVALID, "ROSTER_PUT needs events");
            };
            let mut incoming = Log::new();
            for value in &events {
                match SignedEvent::from_value(value) {
                    Ok(signed) => {
                        if let Err(error) = incoming.insert(signed) {
                            return Message::error(protocol::E_INVALID, &error.to_string());
                        }
                    }
                    Err(error) => return Message::error(protocol::E_INVALID, &error.to_string()),
                }
            }
            let merged = inner.log.merge(&incoming).unwrap_or(0);
            let epoch = inner.log.state().epoch;
            let _ = inner.audit.append(
                "in",
                epoch,
                principal,
                "network.roster",
                "ROSTER_PUT",
                "roster",
                &Decision::Allow,
                now,
            );
            let _ = state::save_log(&inner.state_dir, &inner.log);
            let _ = merged;
            Message::new("ROSTER_PUT").with("events", Value::Array(inner.log.to_values()))
        }
        "JOIN" => handle_join(inner, message, now),
        other => {
            if protocol::OPS.contains(&other) {
                Message::error(
                    protocol::E_NOT_IMPLEMENTED,
                    &format!("op `{other}` lands in parts B/C of M9.0"),
                )
            } else {
                Message::error(protocol::E_INVALID, &format!("unknown op `{other}`"))
            }
        }
    }
}

fn handle_join(inner: &mut Inner, message: &Message, now: u64) -> Message {
    let code = message.text("code").unwrap_or("").to_string();
    let node = message.text("node").unwrap_or("").to_string();
    let signature = message
        .get("signature")
        .and_then(Value::as_bytes)
        .unwrap_or(&[])
        .to_vec();
    let invites = state::load_invites(&inner.state_dir).unwrap_or_default();
    let Some(signed_invite) = by_code(&invites, &code).cloned() else {
        return Message::error(protocol::E_NOT_FOUND, "no pending invite matches that code");
    };
    if let Err(error) = signed_invite.verify() {
        return Message::error(protocol::E_INVALID, &error.to_string());
    }
    if signed_invite.invite.network != inner.meta.network_id {
        return Message::error(protocol::E_INVALID, "the invite is for another network");
    }
    if !signed_invite.invite.is_live(now) {
        return Message::error(protocol::E_NOT_FOUND, "the invite has expired");
    }
    let state = inner.log.state();
    if !state.is_member(&signed_invite.invite.inviter)
        || !state.may_invite(&signed_invite.invite.inviter)
    {
        return Message::error(
            protocol::E_GRANT_DENIED,
            "the inviter is not a member allowed to invite under the roster policy",
        );
    }
    if let Err(error) = verify_signature(&node, code.as_bytes(), &signature) {
        return Message::error(protocol::E_INVALID, &format!("join signature: {error}"));
    }
    if state.is_member(&node) {
        return Message::new("JOINED")
            .with("events", Value::Array(inner.log.to_values()))
            .with("epoch", Value::Uint(state.epoch));
    }
    if state.removed.contains_key(&node) {
        return Message::error(
            protocol::E_GRANT_DENIED,
            "reauth required: a removed node must re-join with a fresh key",
        );
    }
    let epoch = inner.log.next_epoch();
    let seq = inner.log.next_seq(&inner.key.node_id());
    let event = Event {
        network: inner.meta.network_id.clone(),
        epoch,
        author: inner.key.node_id(),
        seq,
        op: Op::Add {
            node: node.clone(),
            invite: signed_invite.invite.id.clone(),
            roles: signed_invite.invite.roles.clone(),
        },
    };
    let signed_event = match SignedEvent::sign(&inner.key, event) {
        Ok(signed) => signed,
        Err(error) => return Message::error(protocol::E_INVALID, &error.to_string()),
    };
    if let Err(error) = inner.log.insert(signed_event.clone()) {
        return Message::error(protocol::E_INVALID, &error.to_string());
    }
    let remaining: Vec<_> = invites
        .into_iter()
        .filter(|invite| invite.invite.id != signed_invite.invite.id)
        .collect();
    let _ = state::save_invites(&inner.state_dir, &remaining);
    let _ = state::save_log(&inner.state_dir, &inner.log);
    let _ = inner.audit.append(
        "in",
        epoch,
        &node,
        "network.join",
        "JOIN",
        &code,
        &Decision::Allow,
        now,
    );
    Message::new("JOINED")
        .with("event", signed_event.to_value())
        .with("events", Value::Array(inner.log.to_values()))
        .with("epoch", Value::Uint(epoch))
}

/// The join payload as JSON (for the CLI).
pub fn joined_json(message: &Message) -> JsonValue {
    json!({
        "epoch": message.get("epoch").and_then(|v| v.as_i64()).unwrap_or(0),
        "event": message.get("event").map(Value::to_json),
        "events": message.get("events").map(Value::to_json),
    })
}
