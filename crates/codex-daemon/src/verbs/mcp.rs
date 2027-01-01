//! `codex mcp` — run the M4 stdio MCP bridge (MCP 2026-07-28) until stdin closes.

use codex_mcp::Server;
use codex_proto::{CodexError, ErrorCode, ErrorPayload};

/// Run `codex mcp [--read-only] [--agent <id>]`.
///
/// The protocol is written to stdout by the rmcp stdio transport; this function writes no extra
/// stdout text (returns an empty string so the CLI's normal print path is a no-op).
pub(crate) fn run(read_only: bool, agent: Option<String>) -> Result<String, CodexError> {
    let server = Server::from_env(read_only, agent);
    codex_mcp::run_stdio(server).map_err(|message| {
        CodexError::Coded(ErrorPayload::new(
            ErrorCode::Unavailable,
            format!("codex mcp failed: {message}"),
        ))
    })?;
    Ok(String::new())
}
