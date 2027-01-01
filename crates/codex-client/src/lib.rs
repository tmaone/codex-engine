//! `codex-client` — the crate between the engine (`codex-daemon`, the `codexd` binary) and its
//! fronts (ORD-195 / T199; 2-R101 §3.1, §3.6).
//!
//! It owns two halves of the front contract (T200 / ORD-196):
//!
//! - **The engine RPC**: the protocol version handshake ([`protocol`]), the RPC client
//!   ([`client`]) and the state-file types and paths both sides share ([`state`]);
//! - **The local read and the view model**: the local graph reader — the M0 read path ([`graph`],
//!   [`display`]) — and the shared display layer every surface renders through ([`theme`],
//!   [`palette`], [`themes_data`], [`fonts`], [`session`], [`planes`], [`jobs`], [`views`]).
//!
//! No surface re-implements either: the CLI, the REPL, the script surface, `codex mcp` and the
//! `codex-workspace` front all read here. The engine and the terminal UI stay out of this crate
//! (no `ratatui`, no `codex-daemon`).

#![allow(clippy::module_name_repetitions)]

pub mod cli;
pub mod cli_write;
pub mod client;
pub mod display;
pub mod exit;
pub mod fonts;
pub mod graph;
pub mod host_graph;
pub mod jobs;
pub mod palette;
pub mod planes;
pub mod protocol;
pub mod script;
pub mod session;
pub mod state;
pub mod theme;
pub mod themes_data;
pub mod views;

pub use client::Client;
pub use protocol::{
    ClientError, Hello, OP_HELLO, OP_PING, OP_STATUS, PROTOCOL_MAX, PROTOCOL_MIN, PROTOCOL_VERSION,
    hello_request,
};
