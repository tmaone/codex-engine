//! The op protocol (§37.2, SR-15): transport-agnostic, framed in DRISL, one connection multiplexed
//! by a versioned `HELLO`.
//!
//! A message is a DRISL map `{op: <name>, …fields}`. The framed wire form is a 4-byte big-endian
//! length followed by the DRISL bytes. Part A implements the shareless subset — `HELLO`, `CAPS`,
//! `ATTACH`, `GET`, `SET`, `TREE`, `STAT`, `ROSTER_GET`, `ROSTER_PUT`, `JOIN`, `VALUE`, `OK`,
//! `ERROR` — and answers the rest of the vocabulary with `E_NOT_IMPLEMENTED` until parts B and C
//! land them.

use std::io::{Read, Write};

use crate::drisl::{self, Value};
use crate::error::{NetError, Result};

/// The protocol version in `HELLO`.
pub const VERSION: u32 = 1;

/// The largest frame accepted (8 MiB).
pub const MAX_FRAME: usize = 8 * 1024 * 1024;

/// Every op name of the protocol vocabulary.
pub const OPS: &[&str] = &[
    "HELLO",
    "CAPS",
    "ATTACH",
    "GET",
    "SET",
    "TREE",
    "STAT",
    "ROSTER_GET",
    "ROSTER_PUT",
    "JOIN",
    "JOINED",
    "VALUE",
    "OK",
    "ERROR",
    // part B / C vocabulary: carried in the protocol, answered E_NOT_IMPLEMENTED in part A
    "PLAN",
    "COMMIT",
    "ROLLBACK",
    "EVAL",
    "DISPATCH",
    "RUN_EXTERNAL",
    "SUBSCRIBE",
    "BLOB_GET",
    "BLOB_PUT",
    "BUNDLE_PUT",
    "BUNDLE_GET",
    "JOB_START",
    "JOB_STATUS",
    "JOB_CANCEL",
    "CANCEL",
    "MODEL_CAPS",
    "MODEL_INFER",
    "MODEL_EMBED",
    "MODEL_RERANK",
    "STREAM",
    "SHARE_GET",
    "SHARE_PUT",
    // the srv registry (ORD-204 / T208)
    "SRV_LIST",
    "SRV_DESCRIBE",
    // the answers share (ORD-206 / T210)
    "ANSWER_SHARE",
    // the cpu sessions (ORD-207 / T211)
    "SESSION_OPEN",
    "SESSION_INPUT",
    "SESSION_POLL",
    "SESSION_CLOSE",
    "SESSION_LIST",
    // the capability handoff (ORD-208 / T212)
    "DELEGATE",
    "REVOKE",
    "DELEGATIONS",
];

/// The ops part A serves.
pub const IMPLEMENTED: &[&str] = &[
    "HELLO",
    "CAPS",
    "ATTACH",
    "GET",
    "SET",
    "TREE",
    "STAT",
    "ROSTER_GET",
    "ROSTER_PUT",
    "JOIN",
    "DISPATCH",
    "EVAL",
    "RUN_EXTERNAL",
    "PLAN",
    "COMMIT",
    "ROLLBACK",
    "SUBSCRIBE",
    "BLOB_GET",
    "BLOB_PUT",
    "BUNDLE_PUT",
    "BUNDLE_GET",
    "JOB_START",
    "JOB_STATUS",
    "JOB_CANCEL",
    "CANCEL",
    "MODEL_CAPS",
    "MODEL_INFER",
    "MODEL_EMBED",
    "MODEL_RERANK",
    "STREAM",
    "SHARE_GET",
    "SHARE_PUT",
    "SRV_LIST",
    "SRV_DESCRIBE",
    "ANSWER_SHARE",
    "SESSION_OPEN",
    "SESSION_INPUT",
    "SESSION_POLL",
    "SESSION_CLOSE",
    "SESSION_LIST",
    "DELEGATE",
    "REVOKE",
    "DELEGATIONS",
];

/// The capability of the answers share (T210): reading a peer's pinned answer set.
pub const ANSWER_READ: &str = "answers.read";

/// The capability of a cpu session (T211): `srv/cpu` — a leased PTY session on the node.
pub const CPU_RUN: &str = "cpu.run";

/// The capability of handing a srv handle to another peer (T212): `srv.share` — the delegator
/// must also hold the capability it hands over.
pub const SRV_SHARE: &str = "srv.share";

/// The error codes in the §17.3 envelope.
/// No such record.
pub const E_NOT_FOUND: &str = "E_NOT_FOUND";
/// The peer is offline or unreachable.
pub const E_UNAVAILABLE: &str = "E_UNAVAILABLE";
/// The request or dial did not complete in time.
pub const E_TIMEOUT: &str = "E_TIMEOUT";
/// No grant covers the request.
pub const E_GRANT_DENIED: &str = "E_GRANT_DENIED";
/// The grant needs a confirmation (`confirm = "outside_roots"`).
pub const E_NEEDS_CONFIRM: &str = "E_NEEDS_CONFIRM";
/// Malformed input.
pub const E_INVALID: &str = "E_INVALID";
/// A protocol op that this build does not implement.
pub const E_NOT_IMPLEMENTED: &str = "E_NOT_IMPLEMENTED";
/// An external command failed or is not allowed.
pub const E_EXEC: &str = "E_EXEC";
/// No such job.
pub const E_NO_JOB: &str = "E_NO_JOB";
/// The job was cancelled.
pub const E_CANCELLED: &str = "E_CANCELLED";
/// A model-serving quota is spent: over `max_concurrent` in flight or over `max_requests` in the
/// grant's window (§30.17, T188).
pub const E_QUOTA: &str = "E_QUOTA";
/// A model output does not satisfy the request's schema/grammar gate (§30.17, T188).
pub const E_GRAMMAR: &str = "E_GRAMMAR";

/// One protocol message: an op name and its DRISL fields.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    /// The op name.
    pub op: String,
    /// The fields (DRISL values).
    pub fields: Vec<(String, Value)>,
}

impl Message {
    /// A message with no fields.
    pub fn new(op: &str) -> Self {
        Self {
            op: op.to_string(),
            fields: Vec::new(),
        }
    }

    /// The empty message: the sentinel a streaming reply returns once it has written its own
    /// frames (`op == ""`), telling the connection loop the reply is already on the wire.
    pub fn empty() -> Self {
        Self {
            op: String::new(),
            fields: Vec::new(),
        }
    }

    /// Add a field.
    pub fn with(mut self, key: &str, value: Value) -> Self {
        self.fields.push((key.to_string(), value));
        self
    }

    /// Add a text field.
    pub fn with_text(self, key: &str, value: impl Into<String>) -> Self {
        self.with(key, Value::text(value))
    }

    /// A field value.
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.fields
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value)
    }

    /// A text field.
    pub fn text(&self, key: &str) -> Option<&str> {
        self.get(key).and_then(Value::as_str)
    }

    /// The DRISL value.
    pub fn to_value(&self) -> Value {
        let mut entries = vec![(Value::text("op"), Value::text(self.op.clone()))];
        for (key, value) in &self.fields {
            entries.push((Value::text(key.clone()), value.clone()));
        }
        Value::Map(entries)
    }

    /// Encode to DRISL bytes.
    pub fn encode(&self) -> Vec<u8> {
        drisl::encode(&self.to_value())
    }

    /// Decode from DRISL bytes.
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        let value = drisl::decode(bytes)?;
        let Value::Map(entries) = value else {
            return Err(NetError::Protocol("a message is a map".to_string()));
        };
        let mut op = None;
        let mut fields = Vec::new();
        for (key, value) in entries {
            let Some(name) = key.as_str() else {
                return Err(NetError::Protocol("message keys are text".to_string()));
            };
            if name == "op" {
                op = value.as_str().map(str::to_string);
            } else {
                fields.push((name.to_string(), value));
            }
        }
        let op = op.ok_or_else(|| NetError::Protocol("message has no op".to_string()))?;
        Ok(Self { op, fields })
    }

    /// An `ERROR` message.
    pub fn error(code: &str, message: &str) -> Self {
        Self::new("ERROR")
            .with_text("code", code)
            .with_text("message", message)
    }
}

/// Write a message as a length-prefixed DRISL frame.
pub fn write_frame(stream: &mut impl Write, message: &Message) -> Result<()> {
    let bytes = message.encode();
    if bytes.len() > MAX_FRAME {
        return Err(NetError::Protocol(format!(
            "frame of {} bytes exceeds the {} byte limit",
            bytes.len(),
            MAX_FRAME
        )));
    }
    let len = (bytes.len() as u32).to_be_bytes();
    stream
        .write_all(&len)
        .and_then(|_| stream.write_all(&bytes))
        .and_then(|_| stream.flush())
        .map_err(|error| NetError::Transport(error.to_string()))
}

/// Read a length-prefixed DRISL frame.
pub fn read_frame(stream: &mut impl Read) -> Result<Message> {
    let mut len_bytes = [0u8; 4];
    stream
        .read_exact(&mut len_bytes)
        .map_err(|error| NetError::Transport(format!("read length: {error}")))?;
    let len = u32::from_be_bytes(len_bytes) as usize;
    if len > MAX_FRAME {
        return Err(NetError::Protocol(format!(
            "frame of {len} bytes exceeds the {MAX_FRAME} byte limit"
        )));
    }
    let mut bytes = vec![0u8; len];
    stream
        .read_exact(&mut bytes)
        .map_err(|error| NetError::Transport(format!("read body: {error}")))?;
    Message::decode(&bytes)
}
