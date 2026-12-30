//! The rmcp 3.17.1 handler and the stdio entry point (MCP 2026-07-28, no handshake/session).

use std::borrow::Cow;
use std::time::Duration;

use rmcp::ErrorData;
use rmcp::model::{
    CacheScope, CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock,
    Implementation, ListResourceTemplatesResult, ListResourcesResult, ListToolsResult,
    PaginatedRequestParams, ProtocolVersion, ReadResourceRequestParams, ReadResourceResponse,
    ReadResourceResult, RequestMetaObject, ResourceContents, ServerCapabilities, ServerConfig,
    SubscriptionFilter, Tool,
};
use rmcp::service::{RequestContext, SubscriptionContext, SubscriptionSendError, serve_directly};
use rmcp::{RoleServer, ServerHandler};
use serde_json::{Map, Value};

use crate::agents::META_AGENT_TOKEN;
use crate::resources;
use crate::server::{Server, ToolError, ToolResult};

#[derive(Debug)]
struct McpHandler {
    server: Server,
}

impl ServerHandler for McpHandler {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(
            ServerCapabilities::builder()
                .enable_tools()
                .enable_resources()
                .enable_resources_subscribe()
                .build(),
        )
        .with_protocol_version(ProtocolVersion::V_2026_07_28)
        .with_server_info(Implementation::new("codex", env!("CARGO_PKG_VERSION")))
        .with_instructions(
            "Codex Engine MCP bridge (2026-07-28). T128 enforces agent grants from `_meta` token `codex/agent_token`; T131 exposes `codex://node/<percent-encoded cell path>[@facet]` resources and `subscriptions/listen` `resourceSubscriptions` change notifications.",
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

    async fn list_resources(
        &self,
        _request: Option<PaginatedRequestParams>,
        context: RequestContext<RoleServer>,
    ) -> Result<ListResourcesResult, ErrorData> {
        let token = request_token(Some(&context.meta));
        let identity = self
            .server
            .identity_for_token(token.as_deref())
            .map_err(|error| ErrorData::invalid_params(error.to_payload().message, None))?;
        Ok(
            ListResourcesResult::with_all_items(resources::list_resources(&identity))
                .with_ttl_ms(crate::session::Session::LISTING_TTL_MS)
                .with_cache_scope(CacheScope::Private),
        )
    }

    async fn list_resource_templates(
        &self,
        _request: Option<PaginatedRequestParams>,
        context: RequestContext<RoleServer>,
    ) -> Result<ListResourceTemplatesResult, ErrorData> {
        let token = request_token(Some(&context.meta));
        let _identity = self
            .server
            .identity_for_token(token.as_deref())
            .map_err(|error| ErrorData::invalid_params(error.to_payload().message, None))?;
        Ok(
            ListResourceTemplatesResult::with_all_items(resources::list_resource_templates())
                .with_ttl_ms(crate::session::Session::LISTING_TTL_MS)
                .with_cache_scope(CacheScope::Private),
        )
    }

    async fn read_resource(
        &self,
        request: ReadResourceRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<ReadResourceResponse, ErrorData> {
        let token = request_token(Some(&context.meta));
        let identity = self
            .server
            .identity_for_token(token.as_deref())
            .map_err(|error| resources::error_data(ToolError::from_codex(error)))?;
        let read = self
            .server
            .read_resource_identity(&request.uri, &identity)
            .map_err(resources::error_data)?;
        let ttl_ms = read.ttl_ms;
        let cache_scope = resources::cache_scope(&read.cache_scope);
        let result = ReadResourceResult::new(vec![
            ResourceContents::text(read.text, read.uri).with_mime_type("application/json"),
        ])
        .with_ttl_ms(ttl_ms)
        .with_cache_scope(cache_scope);
        Ok(result.into())
    }

    fn accepted_subscription_filter(
        &self,
        requested: &SubscriptionFilter,
    ) -> Option<SubscriptionFilter> {
        let uris = requested.resource_subscriptions.clone().unwrap_or_default();
        self.server.stash_subscription_baselines(&uris);
        let mut accepted = SubscriptionFilter::default();
        accepted.resource_subscriptions = requested.resource_subscriptions.clone();
        Some(accepted)
    }

    async fn listen(&self, context: SubscriptionContext) -> Result<(), ErrorData> {
        let token = request_token(Some(&context.request_context().meta));
        let identity = self
            .server
            .identity_for_token(token.as_deref())
            .map_err(|error| resources::error_data(ToolError::from_codex(error)))?;
        let uris = context
            .accepted()
            .resource_subscriptions
            .clone()
            .unwrap_or_default();
        let mut active = self
            .server
            .begin_subscription(&identity, &uris)
            .map_err(resources::error_data)?;
        let sink = context.sink().clone();
        let cancelled = context.cancelled();
        tokio::pin!(cancelled);
        let deadline = tokio::time::Instant::now() + Duration::from_millis(active.ttl_ms);
        let period = Duration::from_millis(active.poll_ms);
        let mut ticker = tokio::time::interval_at(tokio::time::Instant::now() + period, period);
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tokio::select! {
                _ = &mut cancelled => {
                    break;
                }
                _ = tokio::time::sleep_until(deadline) => {
                    break;
                }
                _ = ticker.tick() => {
                    let changed = active.poll(self.server.session());
                    for uri in changed {
                        match sink.notify_resource_updated(uri).await {
                            Ok(()) => {}
                            Err(SubscriptionSendError::SubscriptionClosed) => return Ok(()),
                            Err(error) => {
                                return Err(ErrorData::internal_error(
                                    format!("cannot send resource update: {error}"),
                                    None,
                                ));
                            }
                        }
                    }
                }
            }
        }
        Ok(())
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
