//! The rmcp 3.17.1 handler and the stdio entry point (MCP 2026-07-28, no handshake/session).

use std::borrow::Cow;

use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, Implementation,
    ListToolsResult, PaginatedRequestParams, ProtocolVersion, RequestMetaObject,
    ServerCapabilities, ServerConfig, Tool,
};
use rmcp::service::{RequestContext, serve_directly};
use rmcp::{ErrorData, RoleServer, ServerHandler};
use serde_json::{Map, Value};

use crate::agents::META_AGENT_TOKEN;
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
                "Codex Engine MCP bridge (2026-07-28). T128 enforces agent grants from `_meta` token `codex/agent_token`; default deny, reads inside roots or fn.*, writes/exec per agent config and --read-only.",
            )
    }

    fn supported_protocol_versions(&self) -> Cow<'static, [ProtocolVersion]> {
        Cow::Owned(vec![ProtocolVersion::V_2026_07_28])
    }

    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        let token = request_token(Some(&context.meta));
        let identity = self
            .server
            .identity_for_token(token.as_deref())
            .map_err(|error| ErrorData::invalid_params(error.to_payload().message, None))?;
        Ok(ListToolsResult::with_all_items(
            self.server.tools_for(&identity),
        ))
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
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let token = request_token(Some(&context.meta));
        let arguments = request
            .arguments
            .map(Value::Object)
            .unwrap_or_else(|| Value::Object(Map::new()));
        let result = self
            .server
            .call_as(&request.name, &arguments, token.as_deref());
        Ok(to_call_tool_result(result).into())
    }
}

/// Read the agent token only from the request `_meta` map (never `clientInfo.name`).
fn request_token(meta: Option<&RequestMetaObject>) -> Option<String> {
    meta.and_then(|meta| meta.0.0.get(META_AGENT_TOKEN))
        .and_then(Value::as_str)
        .filter(|token| !token.is_empty())
        .map(str::to_string)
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
