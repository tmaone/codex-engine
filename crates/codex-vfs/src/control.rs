//! The `codex-mountd` control protocol and its runtime paths (ORD-191 / T195).
//!
//! The daemon owns the volume set: it opens a volume per `mount` / `home attach`, serves one RPC
//! endpoint per volume ([`crate::rpc`]), and closes it on `unmount` / `detach`. This module holds
//! what the daemon and the CLI both need: where the sockets live (a short private directory under
//! `/tmp`, derived from the state directory — Unix socket paths are capped at 104 bytes on macOS
//! and a test's state directory is long) and the control request/response types.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::rpc::{Response, RpcError, read_frame, write_frame};

/// The control protocol version.
pub const CONTROL_VERSION: u32 = 1;

/// FNV-1a (64-bit) over the state directory, 16 hex digits: a stable, short, collision-safe
/// runtime directory name per state directory.
pub fn state_hash(state_dir: &Path) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in state_dir.to_string_lossy().as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}")
}

/// The runtime directory of the mount daemon for one state directory
/// (`/tmp/codex-mountd-<16 hex>`), 0700, removed when the daemon stops.
pub fn runtime_dir(state_dir: &Path) -> PathBuf {
    PathBuf::from("/tmp").join(format!("codex-mountd-{}", state_hash(state_dir)))
}

/// The control socket of the daemon.
pub fn control_socket(state_dir: &Path) -> PathBuf {
    runtime_dir(state_dir).join("control.sock")
}

/// The RPC endpoint of one volume (`<runtime>/<id>.sock`).
pub fn volume_socket(state_dir: &Path, volume: &str) -> PathBuf {
    runtime_dir(state_dir).join(format!("{volume}.sock"))
}

/// The daemon's persisted volume set (`<state>/mountd/volumes.json`).
pub fn state_file(state_dir: &Path) -> PathBuf {
    state_dir.join("mountd").join("volumes.json")
}

/// What a volume serves: a netnode share, or a workspace set (the `home` source).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Source {
    /// A share on a peer (`codex mount <alias>[:<prefix>] [--share <name>] [--ro]`).
    Share {
        /// The local alias of the peer.
        alias: String,
        /// The share name on the peer.
        share: String,
        /// The subpath of the share the volume shows (empty = the share root).
        #[serde(default)]
        prefix: String,
        /// Mount read-only.
        #[serde(default)]
        read_only: bool,
    },
    /// A workspace set (`codex home attach <set> --from <alias>`).
    Home {
        /// The local alias of the peer holding the set.
        alias: String,
        /// The workspace set's name.
        set: String,
    },
    /// The control filesystem — the machine graph as a tree (ORD-192).
    Graph {
        /// The domain the volume is rooted at (`None` = the whole graph).
        #[serde(default)]
        domain: Option<String>,
        /// Read-only (the default: `--rw` opens the gate-written path).
        #[serde(default = "default_true")]
        read_only: bool,
        /// The audit tag recorded on every write the mount performs.
        #[serde(default = "default_audit_tag")]
        audit_tag: String,
    },
    /// The session journals, one file per session (ORD-192; read-only).
    Sessions {
        /// The session root (`$CODEX_SESSION_DIR` or `<state>/sessions` when absent).
        #[serde(default)]
        root: Option<String>,
    },
    /// The seed pack: types, rules, version (ORD-192; read-only).
    Seed,
    /// The model store with a provenance JSON beside each weight (ORD-192; read-only).
    Models {
        /// The store directory (`$CODEX_MODEL_DIR` when absent).
        #[serde(default)]
        root: Option<String>,
    },
    /// The claim ledger: the JSONL shards (ORD-192; read-only).
    Claims {
        /// The ledger directory (`$CODEX_CLAIMS_DIR` when absent).
        #[serde(default)]
        root: Option<String>,
    },
}

fn default_true() -> bool {
    true
}

fn default_audit_tag() -> String {
    "mount:graph".to_string()
}

impl Source {
    /// The source's own name (`share`, `home`, `graph`, `sessions`, `seed`, `models`, `claims`).
    pub fn source_name(&self) -> &'static str {
        match self {
            Source::Share { .. } => "share",
            Source::Home { .. } => "home",
            Source::Graph { .. } => "graph",
            Source::Sessions { .. } => "sessions",
            Source::Seed => "seed",
            Source::Models { .. } => "models",
            Source::Claims { .. } => "claims",
        }
    }
    /// A short human label.
    pub fn label(&self) -> String {
        match self {
            Source::Share {
                alias,
                share,
                prefix,
                ..
            } => {
                if prefix.is_empty() {
                    format!("{alias}:{share}")
                } else {
                    format!("{alias}:{share}/{prefix}")
                }
            }
            Source::Home { alias, set } => format!("{alias}:home/{set}"),
            Source::Graph {
                domain, read_only, ..
            } => match (domain, read_only) {
                (Some(domain), true) => format!("graph:{domain} (ro)"),
                (Some(domain), false) => format!("graph:{domain}"),
                (None, true) => "graph (ro)".to_string(),
                (None, false) => "graph".to_string(),
            },
            Source::Sessions { root } => match root {
                Some(root) => format!("sessions:{}", root.trim_end_matches('/')),
                None => "sessions".to_string(),
            },
            Source::Seed => "seed".to_string(),
            Source::Models { root } => match root {
                Some(root) => format!("models:{}", root.trim_end_matches('/')),
                None => "models".to_string(),
            },
            Source::Claims { root } => match root {
                Some(root) => format!("claims:{}", root.trim_end_matches('/')),
                None => "claims".to_string(),
            },
        }
    }
}

/// One control request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum ControlRequest {
    /// Version handshake + pid.
    Ping {
        /// The client's control protocol version.
        version: u32,
    },
    /// Open a volume; answers `{volume, socket, name, kind, read_only, capabilities}`.
    Mount {
        /// What to serve.
        source: Source,
    },
    /// Close a volume (by id).
    Unmount {
        /// The volume id.
        volume: String,
    },
    /// The volume set: `{daemon: {pid, version}, volumes: [{volume, socket, source, name, kind,
    /// read_only, capabilities, state}]}`.
    List,
    /// Ask the daemon to stop (sockets removed, the set persisted for a restore on start).
    Stop,
}

/// One control response (the `rpc::Response` envelope: `ok` + `value` | `error`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ControlResponse {
    /// Whether the request succeeded.
    pub ok: bool,
    /// The value when it did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<Value>,
    /// The error when it did not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<RpcError>,
}

impl ControlResponse {
    /// A successful response.
    pub fn ok(value: Value) -> Self {
        Self {
            ok: true,
            value: Some(value),
            error: None,
        }
    }

    /// A failed response.
    pub fn fail(code: &str, message: impl Into<String>) -> Self {
        Self {
            ok: false,
            value: None,
            error: Some(RpcError {
                code: code.to_string(),
                errno: 5,
                message: message.into(),
            }),
        }
    }
}

/// Send one control request on a connected stream and read the answer.
pub fn exchange(
    mut stream: impl std::io::Read + std::io::Write,
    request: &ControlRequest,
) -> Result<ControlResponse, String> {
    let frame = serde_json::to_value(request).map_err(|error| error.to_string())?;
    write_frame(&mut stream, &frame).map_err(|error| error.to_string())?;
    let answer = read_frame(&mut stream)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "the mount daemon closed the control connection".to_string())?;
    serde_json::from_value(answer).map_err(|error| error.to_string())
}

/// Whether a control socket answers a `ping` (the daemon is up).
pub fn daemon_running(state_dir: &Path) -> bool {
    control_call(
        state_dir,
        &ControlRequest::Ping {
            version: CONTROL_VERSION,
        },
    )
    .is_ok()
}

/// Send one control request to the daemon of `state_dir`; `Err` when the socket is unreachable or
/// the daemon refused.
pub fn control_call(state_dir: &Path, request: &ControlRequest) -> Result<Value, String> {
    let socket = control_socket(state_dir);
    let stream = std::os::unix::net::UnixStream::connect(&socket).map_err(|error| {
        format!(
            "the mount daemon is not running (no control socket at {}: {error})",
            socket.display()
        )
    })?;
    let response = exchange(stream, request)?;
    if response.ok {
        Ok(response.value.unwrap_or(Value::Null))
    } else {
        let error = response.error.unwrap_or(RpcError {
            code: "E_IO".to_string(),
            errno: 5,
            message: "empty error".to_string(),
        });
        Err(format!("{}: {}", error.code, error.message))
    }
}

/// Re-export of the volume RPC envelope so callers only need one import.
pub type Envelope = Response;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runtime_paths_are_short_stable_and_per_state_dir() {
        let a = Path::new("/Users/x/.hermes/cache/scratch/t194-live/bob/state");
        let b = Path::new("/Users/x/.hermes/cache/scratch/t194-live/alice/state");
        let socket = volume_socket(a, "v1");
        assert!(socket.to_string_lossy().len() < 80, "{}", socket.display());
        assert_eq!(runtime_dir(a), runtime_dir(a));
        assert_ne!(runtime_dir(a), runtime_dir(b));
        assert!(control_socket(a).ends_with("control.sock"));
        assert!(state_file(a).ends_with("mountd/volumes.json"));
        assert_eq!(state_hash(a).len(), 16);
    }

    #[test]
    fn sources_and_requests_round_trip_through_json() {
        let source = Source::Share {
            alias: "a".to_string(),
            share: "proj".to_string(),
            prefix: "etc".to_string(),
            read_only: true,
        };
        let json = serde_json::to_value(&source).expect("json");
        assert_eq!(json["kind"], "share");
        let back: Source = serde_json::from_value(json).expect("back");
        assert_eq!(back, source);
        assert_eq!(source.label(), "a:proj/etc");
        let home = Source::Home {
            alias: "a".to_string(),
            set: "work".to_string(),
        };
        let json = serde_json::to_value(ControlRequest::Mount {
            source: home.clone(),
        })
        .expect("json");
        assert_eq!(json["op"], "mount");
        let back: ControlRequest = serde_json::from_value(json).expect("back");
        assert_eq!(back, ControlRequest::Mount { source: home });
    }
}
