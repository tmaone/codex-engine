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

mod agents;
pub mod audit;
mod config;
mod exec;
mod fn_resolver;
mod mutate;
mod pagination;
mod protocol;
mod resources;
mod server;
mod session;
mod tools;

pub use agents::{
    AgentConfig, ConfirmPolicy, ExecGrant, Identity, InitOutcome, META_AGENT_TOKEN,
    agent_list_json, agents_dir, config_root_from_env, init_agent, list_agents, load_agent_file,
    resolve_identity,
};
pub use audit::{
    AUDIT_FILE, AUDIT_KEEP, AUDIT_ROTATE_BYTES, AuditBreak, AuditLine, AuditRecord, AuditVerify,
    append_call, append_record, canonical_json, parse_rfc3339_utc, read_lines, record_hash,
    verify_chain,
};
pub use protocol::run_stdio;
pub use server::{
    CHILDREN_KINDS, CHILDREN_LIMIT_DEFAULT, CHILDREN_LIMIT_MAX, RECALL_LIMIT_DEFAULT,
    RECALL_LIMIT_MAX, RECALL_TTL_MS, RESOLVE_CHILDREN_CAP, RESOLVE_DEPTH_MAX, RESOLVE_FACETS,
    Server, ServerOptions, ToolResult, intent_view,
};
pub use session::Session;
