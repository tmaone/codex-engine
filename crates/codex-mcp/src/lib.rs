//! `codex-mcp` — the stdio MCP bridge (M4 T126; MCP 2026-07-28, §17.1–§17.5).
//!
//! The protocol layer uses the official Rust SDK, `rmcp` 3.17.1. That release ships the
//! 2026-07-28 stateless revision (`ProtocolVersion::V_2026_07_28`, no initialize handshake, no
//! session, `_meta` request metadata, `resultType`, cache hints). The bridge runs
//! `serve_directly` over rmcp's JSON-RPC stdio transport, so it provides the framing, request
//! parsing, unknown-method and malformed-request handling; this crate provides the tool
//! registry, the session and the `resolve` / `children` / `status` implementations, plus the
//! seven-tool surface with `E_UNSUPPORTED` stubs for `recall`, `mutate`, `exec` and `jobs`.

#![deny(missing_docs)]

mod config;
mod pagination;
mod protocol;
mod server;
mod session;
mod tools;

pub use protocol::run_stdio;
pub use server::{
    CHILDREN_KINDS, CHILDREN_LIMIT_DEFAULT, CHILDREN_LIMIT_MAX, RECALL_LIMIT_DEFAULT,
    RECALL_LIMIT_MAX, RECALL_TTL_MS, RESOLVE_CHILDREN_CAP, RESOLVE_DEPTH_MAX, RESOLVE_FACETS,
    Server, ServerOptions, ToolResult,
};
pub use session::Session;
