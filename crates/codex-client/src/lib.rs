//! `codex-client` — the crate between the engine (`codex-daemon`, the `codexd` binary) and its
//! fronts (ORD-195 / T199; 2-R101 §3.1, §3.6). It owns the control-socket contract: the protocol
//! version handshake (`protocol`), the RPC client (`client`) and the state-file types and paths
//! both sides share (`state`).

#![allow(clippy::module_name_repetitions)]

pub mod client;
pub mod protocol;
pub mod state;

pub use client::Client;
pub use protocol::{
    ClientError, Hello, OP_HELLO, OP_PING, OP_STATUS, PROTOCOL_MAX, PROTOCOL_MIN, PROTOCOL_VERSION,
    hello_request,
};
