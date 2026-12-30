//! The rmcp 3.17.1 handler and the stdio entry point (MCP 2026-07-28, no handshake/session).

use std::borrow::Cow;

use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, Implementation,
    ListToolsResult, PaginatedRequestParams, ProtocolVersion, ServerCapabilities, ServerConfig,
    Tool,
};
use rmcp::service::{RequestContext, serve_directly};
use rmcp::{ErrorData, RoleServer, ServerHandler};
use serde_json::{Map, Value};

use crate::server::{Server, ToolResult};

#[derive(Debug)]
struct McpHandler {
    server: Server,
}

impl ServerHandler for McpHandler {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_protocol_version(ProtocolVersion::V_2026_07_28)
            .with_server_info(Implementation::new("codex", env!("CARGO_PKG_VERSION")))
            .with_instructions(
                "Codex Engine MCP bridge (2026-07-28). T126 enables resolve, children and status; recall, mutate, exec and jobs are listed and return E_UNSUPPORTED until their tasks.",
            )
    }

    fn supported_protocol_versions(&self) -> Cow<'static, [ProtocolVersion]> {
        Cow::Owned(vec![ProtocolVersion::V_2026_07_28])
    }

    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        Ok(ListToolsResult::with_all_items(self.server.tools()))
    }

    fn get_tool(&self, name: &str) -> Option<Tool> {
        self.server
            .tools()
            .into_iter()
            .find(|tool| tool.name == name)
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let arguments = request
            .arguments
            .map(Value::Object)
            .unwrap_or_else(|| Value::Object(Map::new()));
        let result = self.server.call(&request.name, &arguments);
        Ok(to_call_tool_result(result).into())
    }
}

fn to_call_tool_result(result: ToolResult) -> CallToolResult {
    let mut call_result = if result.is_error {
        CallToolResult::structured_error(result.structured)
    } else {
        CallToolResult::structured(result.structured)
    };
    call_result.content = vec![ContentBlock::text(result.text)];
    call_result
}

/// Run the bridge on stdin/stdout until stdin closes (MCP 2026-07-28, stateless).
///
/// rmcp owns the async runtime and the newline-delimited JSON-RPC transport; a malformed line
/// is answered by the SDK's error path and a client disconnect ends the loop cleanly.
pub fn run_stdio(server: Server) -> Result<(), String> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|error| format!("cannot start the MCP runtime: {error}"))?;
    runtime.block_on(async move {
        let (stdin, stdout) = rmcp::transport::stdio();
        let running =
            serve_directly::<RoleServer, _, _, _, _>(McpHandler { server }, (stdin, stdout), None);
        running
            .waiting()
            .await
            .map(|_| ())
            .map_err(|error| format!("MCP stdio server stopped: {error}"))
    })
}
