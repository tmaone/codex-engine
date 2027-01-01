//! The engine protocol: the version handshake, the op names, and the typed client errors.

use serde_json::{Value, json};

/// The protocol version this crate speaks (the control socket's JSON request/reply protocol).
pub const PROTOCOL_VERSION: u64 = 1;
/// The oldest engine protocol this client can talk to.
pub const PROTOCOL_MIN: u64 = 1;
/// The newest engine protocol this client can talk to.
pub const PROTOCOL_MAX: u64 = 1;

/// The handshake op: `{"op":"hello","protocol":N,"client":"codex"}`.
pub const OP_HELLO: &str = "hello";
/// Liveness.
pub const OP_PING: &str = "ping";
/// The daemon state document, the vault slot and the live leases.
pub const OP_STATUS: &str = "status";

/// The `hello` request a client sends first on every connection.
pub fn hello_request() -> Value {
    json!({"op": OP_HELLO, "protocol": PROTOCOL_VERSION, "client": "codex"})
}

/// The engine's answer to `hello`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hello {
    /// The engine's protocol version.
    pub protocol: u64,
    /// The engine's name (`codexd`).
    pub engine: String,
    /// The oldest protocol the engine serves.
    pub min: u64,
    /// The newest protocol the engine serves.
    pub max: u64,
    /// The engine's own version string.
    pub version: String,
}

/// What went wrong talking to the engine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClientError {
    /// Nothing is listening on the socket — the engine is not running.
    Down {
        /// The socket path we tried.
        socket: String,
    },
    /// The client and the engine do not speak a common protocol.
    Protocol {
        /// The protocol this client speaks.
        client: u64,
        /// The protocol the engine speaks (`None`: it did not answer the handshake).
        engine: Option<u64>,
        /// The oldest protocol the engine serves, when it said.
        min: Option<u64>,
        /// The newest protocol the engine serves, when it said.
        max: Option<u64>,
        /// What happened, in words.
        detail: String,
    },
    /// The socket answered something that is not a JSON reply.
    Io {
        /// What happened.
        message: String,
    },
}

impl ClientError {
    /// The stable wire code of this error.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Down { .. } => "E_DAEMON_DOWN",
            Self::Protocol { .. } => "E_PROTOCOL_MISMATCH",
            Self::Io { .. } => "E_DAEMON_IO",
        }
    }

    /// The one-line message, prefixed with the code the CLI renders.
    pub fn message(&self) -> String {
        match self {
            Self::Down { socket } => {
                format!("E_DAEMON_DOWN: the engine is not running (no socket at {socket})")
            }
            Self::Protocol {
                client,
                engine,
                min,
                max,
                detail,
            } => {
                let engine_text = match engine {
                    Some(version) => format!("engine protocol {version}"),
                    None => "engine protocol unknown".to_string(),
                };
                let range = match (min, max) {
                    (Some(min), Some(max)) => format!(" (supported {min}..={max})"),
                    _ => String::new(),
                };
                format!(
                    "E_PROTOCOL_MISMATCH: the client speaks engine protocol {client}, the {engine_text}{range}: {detail}"
                )
            }
            Self::Io { message } => format!("E_DAEMON_IO: {message}"),
        }
    }

    /// The hint shown under the message.
    pub fn hint(&self) -> Option<String> {
        match self {
            Self::Down { .. } => {
                Some("start the engine: `codex daemon run` (or install the unit: `codex service install`)".to_string())
            }
            Self::Protocol { .. } => Some(
                "align the engine and the CLI: `codex daemon upgrade` (or rebuild: `cargo build --workspace`)"
                    .to_string(),
            ),
            Self::Io { .. } => None,
        }
    }

    /// The typed `CodexError` the CLI reports: a validation payload whose message carries the
    /// code (`E_DAEMON_DOWN` / `E_PROTOCOL_MISMATCH`) and with the hint attached.
    pub fn to_codex_error(&self) -> codex_proto::CodexError {
        let mut payload =
            codex_proto::ErrorPayload::new(codex_proto::ErrorCode::Validation, self.message());
        if let Some(hint) = self.hint() {
            payload = payload.with_hint(hint);
        }
        codex_proto::CodexError::Coded(payload)
    }
}

impl std::fmt::Display for ClientError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message())
    }
}

impl std::error::Error for ClientError {}
