//! The MCP tool server seam: tool registry access and the in-process `call(name, args)` API.

use std::time::Instant;

use codex_index::{
    Card, IndexMeta, RecallOptions, RecallRoute, RouteTaken, recall as index_recall,
    recall_filtered as index_recall_filtered,
};
use codex_proto::{Cell, CellKind, CodexError, DataValue, ErrorCode, Facet};
use rmcp::model::Tool;
use serde_json::{Map, Value, json};

use crate::agents::{Identity, resolve_identity};
use crate::audit::append_call_full;
use crate::mutate;
use crate::pagination::{CURSOR_VERSION, CursorPayload};
use crate::resources;
use crate::session::Session;
use crate::tools::tool_definitions;

/// Accepted `resolve` facets in T126.
pub const RESOLVE_FACETS: [&str; 7] = [
    "@value",
    "@type",
    "@value_type",
    "@meta",
    "@origin",
    "@prev",
    "@history",
];

/// Default `recall` limit when the caller omits `limit`.
pub const RECALL_LIMIT_DEFAULT: u64 = 8;

/// Maximum `recall` limit; larger values are clamped to this cap and noted in the text mirror.
pub const RECALL_LIMIT_MAX: u64 = 50;

/// `ttlMs` carried by `recall` results (§17.5: search results 5000).
pub const RECALL_TTL_MS: u64 = 5000;

/// Accepted `children` kind filter vocabulary (raw cell-kind names are also accepted).
pub const CHILDREN_KINDS: [&str; 9] = [
    "dir",
    "directory",
    "file",
    "cell",
    "env",
    "binary",
    "configuration",
    "block",
    "routine",
];

/// Default `children` page size.
pub const CHILDREN_LIMIT_DEFAULT: u64 = 200;

/// Maximum `children` page size (larger requests are capped to this value).
pub const CHILDREN_LIMIT_MAX: u64 = 1000;

/// Maximum `resolve` expansion depth.
pub const RESOLVE_DEPTH_MAX: u64 = 8;

/// Maximum children expanded by a `resolve` depth walk at one level.
pub const RESOLVE_CHILDREN_CAP: usize = 256;

/// Bridge flags accepted by `codex mcp`; both are enforced by the T128 grant layer.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ServerOptions {
    /// `--read-only` removes `mutate` and `exec` and refuses their calls.
    pub read_only: bool,
    /// `--agent <id>` pins the expected agent identity.
    pub agent: Option<String>,
}

/// The result of one tool call: structured content, the text mirror, and the error flag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolResult {
    /// Structured content: an object, or `{code, message, hint?}` when `is_error`.
    pub structured: Value,
    /// Compact human rendering of the same value (the text mirror).
    pub text: String,
    /// Whether the tool call failed (`isError: true`).
    pub is_error: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct ToolError {
    pub(crate) code: ErrorCode,
    pub(crate) message: String,
    pub(crate) hint: Option<String>,
    pub(crate) extra: Box<Map<String, Value>>,
}

impl ToolError {
    pub(crate) fn coded(code: ErrorCode, message: impl Into<String>, hint: Option<String>) -> Self {
        Self {
            code,
            message: message.into(),
            hint,
            extra: Box::new(Map::new()),
        }
    }

    pub(crate) fn validation(message: impl Into<String>) -> Self {
        Self::coded(ErrorCode::Validation, message, None)
    }

    pub(crate) fn unsupported(message: impl Into<String>) -> Self {
        Self::coded(
            ErrorCode::Unsupported,
            message,
            Some("not enabled in this milestone".to_string()),
        )
    }

    pub(crate) fn grant_denied(message: impl Into<String>, hint: Option<String>) -> Self {
        Self::coded(ErrorCode::GrantDenied, message, hint)
    }

    pub(crate) fn with_extra(mut self, key: impl Into<String>, value: Value) -> Self {
        self.extra.insert(key.into(), value);
        self
    }

    pub(crate) fn stale_cursor() -> Self {
        Self::coded(
            ErrorCode::StaleCursor,
            "stale cursor: the directory changed since this page was issued",
            Some("restart children without the cursor".to_string()),
        )
    }

    pub(crate) fn from_codex(error: CodexError) -> Self {
        let payload = error.to_payload();
        let hint = payload.hint.clone().or_else(|| {
            if payload.candidates.is_empty() {
                None
            } else {
                Some(format!("candidates: {}", payload.candidates.join(", ")))
            }
        });
        Self::coded(payload.code, payload.message, hint)
    }

    pub(crate) fn into_result(self) -> ToolResult {
        let mut object = Map::new();
        object.insert(
            "code".to_string(),
            Value::String(self.code.as_str().to_string()),
        );
        object.insert("message".to_string(), Value::String(self.message.clone()));
        if let Some(hint) = &self.hint {
            object.insert("hint".to_string(), Value::String(hint.clone()));
        }
        for (key, value) in self.extra.iter() {
            if !matches!(key.as_str(), "code" | "message" | "hint") {
                object.insert(key.clone(), value.clone());
            }
        }
        let mut text = format!("{}: {}", self.code.as_str(), self.message);
        if let Some(hint) = &self.hint {
            text.push_str(&format!("\nhint: {hint}"));
        }
        for (key, value) in self.extra.iter() {
            if !matches!(key.as_str(), "code" | "message" | "hint") {
                let rendered = match value {
                    Value::String(s) => s.clone(),
                    other => other.to_string(),
                };
                text.push_str(&format!("\n{key}: {rendered}"));
            }
        }
        ToolResult {
            structured: Value::Object(object),
            text,
            is_error: true,
        }
    }
}

impl ToolResult {
    pub(crate) fn ok(structured: Value, text: String) -> Self {
        Self {
            structured,
            text,
            is_error: false,
        }
    }
}

/// The MCP bridge server. It holds a [`Session`] and the T126 CLI flags.
#[derive(Debug)]
pub struct Server {
    session: Session,
    options: ServerOptions,
    clock_unix: Option<i64>,
    subscriptions: std::sync::Arc<resources::SubscriptionRegistry>,
    subscription_ttl_ms: u64,
    subscription_poll_ms: u64,
}

impl Server {
    /// Build a server over an existing session.
    pub fn new(session: Session, options: ServerOptions) -> Self {
        let subscription_ttl_ms = env_u64(
            "CODEX_MCP_SUBSCRIPTION_TTL_MS",
            resources::SUBSCRIPTION_TTL_MS,
        )
        .max(1);
        let subscription_poll_ms = env_u64(
            "CODEX_MCP_SUBSCRIPTION_POLL_MS",
            resources::SUBSCRIPTION_POLL_MS,
        )
        .clamp(10, 5_000);
        Self {
            session,
            options,
            clock_unix: None,
            subscriptions: std::sync::Arc::new(resources::SubscriptionRegistry::default()),
            subscription_ttl_ms,
            subscription_poll_ms,
        }
    }

    /// Override the subscription stream TTL in milliseconds (default 30 000, §17.4).
    pub fn with_subscription_ttl_ms(mut self, ttl_ms: u64) -> Self {
        self.subscription_ttl_ms = ttl_ms.max(1);
        self
    }

    /// Override the compare-on-poll interval in milliseconds (default 250).
    pub fn with_subscription_poll_ms(mut self, poll_ms: u64) -> Self {
        self.subscription_poll_ms = poll_ms.clamp(10, 5_000);
        self
    }

    /// Fix the clock (Unix seconds) for deterministic confirm-token expiry tests.
    pub fn with_now_unix(mut self, now_unix: i64) -> Self {
        self.clock_unix = Some(now_unix);
        self
    }

    pub(crate) fn now_unix(&self) -> i64 {
        self.clock_unix.unwrap_or_else(|| {
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| i64::try_from(duration.as_secs()).unwrap_or(i64::MAX))
                .unwrap_or(0)
        })
    }

    /// Build a server from the process environment (`codex mcp`).
    pub fn from_env(read_only: bool, agent: Option<String>) -> Self {
        Self::new(Session::from_env(), ServerOptions { read_only, agent })
    }

    /// The session owned by this server.
    pub fn session(&self) -> &Session {
        &self.session
    }

    /// The recorded `--read-only` flag.
    pub fn read_only(&self) -> bool {
        self.options.read_only
    }

    /// The recorded `--agent` value.
    pub fn agent(&self) -> Option<&str> {
        self.options.agent.as_deref()
    }

    /// The seven tool definitions with §17.2 annotations and output schemas.
    ///
    /// This is the local/operator registry (kept as the full seven-tool surface). The MCP
    /// protocol filters it per request identity with [`Server::tools_for`].
    pub fn tools(&self) -> Vec<Tool> {
        tool_definitions()
    }

    /// Filter the tool registry for an identity: `write = false` removes `mutate` and `exec`,
    /// `exec` is absent unless granted, and `--read-only` removes both regardless of config.
    pub fn tools_for(&self, identity: &Identity) -> Vec<Tool> {
        let read_only = self.options.read_only;
        let write_ok = identity.write_granted();
        let exec_ok = write_ok && identity.exec_granted();
        tool_definitions()
            .into_iter()
            .filter(|tool| {
                let name = tool.name.as_ref();
                if read_only && (name == "mutate" || name == "exec" || name == "intent.run") {
                    return false;
                }
                if name == "mutate" && !write_ok {
                    return false;
                }
                if name == "intent.run" && !write_ok {
                    return false;
                }
                if name == "exec" && !exec_ok {
                    return false;
                }
                true
            })
            .collect()
    }

    /// Read a `codex://node/...` resource as the identity resolved from `_meta` token.
    ///
    /// The result is the MCP read-result shape (`{contents, ttlMs, cacheScope}`) for direct
    /// in-process use; the protocol handler uses the same audited path. Every attempt is audited
    /// with `op = "resources/read"`.
    pub fn read_resource_as(&self, uri: &str, token: Option<&str>) -> ToolResult {
        let identity = match self.identity_for_token(token) {
            Ok(identity) => identity,
            Err(error) => return ToolError::from_codex(error).into_result(),
        };
        match self.read_resource_identity(uri, &identity) {
            Ok(read) => resource_read_tool_result(&read),
            Err(error) => error.into_result(),
        }
    }

    pub(crate) fn read_resource_identity(
        &self,
        uri: &str,
        identity: &Identity,
    ) -> Result<resources::ResourceRead, ToolError> {
        let start = Instant::now();
        let audit_path = resources::parse_resource_uri(uri)
            .ok()
            .and_then(|parsed| parsed.decoded_path);
        let result = (|| -> Result<resources::ResourceRead, ToolError> {
            let parsed = resources::parse_resource_uri(uri)?;
            match parsed.decoded_path {
                None => {
                    let body = resources::root_listing(identity);
                    let text = serde_json::to_string(&body).map_err(|error| {
                        ToolError::validation(format!("cannot serialize root listing: {error}"))
                    })?;
                    Ok(resources::ResourceRead {
                        uri: uri.to_string(),
                        text,
                        ttl_ms: Session::LISTING_TTL_MS,
                        cache_scope: "private".to_string(),
                    })
                }
                Some(decoded) => {
                    let path = self
                        .session
                        .resolve_input_path(&decoded)
                        .map_err(ToolError::from_codex)?;
                    self.ensure_read(identity, &path)?;
                    let cell = self
                        .session
                        .graph()
                        .resolve(&path)
                        .map_err(ToolError::from_codex)?;
                    let facet = parsed.facet.unwrap_or_else(|| "@value".to_string());
                    let value = self.cell_value(&cell, &[facet], 0)?;
                    let text = serde_json::to_string(&value).map_err(|error| {
                        ToolError::validation(format!("cannot serialize node: {error}"))
                    })?;
                    let ttl_ms = value["ttlMs"].as_u64().unwrap_or(Session::LISTING_TTL_MS);
                    let cache_scope = value["cacheScope"]
                        .as_str()
                        .unwrap_or("private")
                        .to_string();
                    Ok(resources::ResourceRead {
                        uri: uri.to_string(),
                        text,
                        ttl_ms,
                        cache_scope,
                    })
                }
            }
        })();
        let (outcome, code) = match &result {
            Ok(_) => ("ok", None),
            Err(error) => ("error", Some(error.code.as_str().to_string())),
        };
        let duration_ms = u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX);
        let _ = append_call_full(
            &self.session.state_root(),
            &identity.id,
            "resources/read",
            audit_path,
            None,
            None,
            outcome,
            code,
            duration_ms,
            Vec::new(),
        );
        result
    }

    pub(crate) fn stash_subscription_baselines(&self, uris: &[String]) {
        let baselines: Vec<String> = uris
            .iter()
            .map(|uri| resources::baseline_for_uri(&self.session, uri))
            .collect();
        self.subscriptions.stash_pending(uris, baselines);
    }

    pub(crate) fn begin_subscription(
        &self,
        identity: &Identity,
        uris: &[String],
    ) -> Result<resources::ActiveSubscription, ToolError> {
        if uris.is_empty() {
            return Err(ToolError::validation(
                "subscriptions/listen requires a non-empty `resourceSubscriptions` array",
            ));
        }
        if uris.len() > resources::MAX_SUBSCRIPTION_HANDLES {
            return Err(ToolError::validation(format!(
                "subscription handle cap is {} per client; requested {}",
                resources::MAX_SUBSCRIPTION_HANDLES,
                uris.len()
            )));
        }
        let cached = self.subscriptions.take_pending(uris);
        let mut entries = Vec::with_capacity(uris.len());
        for (index, uri) in uris.iter().enumerate() {
            let parsed = resources::parse_resource_uri(uri)?;
            match parsed.decoded_path {
                None => entries.push(resources::SubscriptionEntry {
                    uri: uri.clone(),
                    path: None,
                    signature: "root".to_string(),
                }),
                Some(decoded) => {
                    let path = self
                        .session
                        .resolve_input_path(&decoded)
                        .map_err(ToolError::from_codex)?;
                    self.ensure_read(identity, &path)?;
                    let signature = cached
                        .as_ref()
                        .and_then(|baselines| baselines.get(index).cloned())
                        .unwrap_or_else(|| resources::signature_for_path(&self.session, &path));
                    entries.push(resources::SubscriptionEntry {
                        uri: uri.clone(),
                        path: Some(path),
                        signature,
                    });
                }
            }
        }
        let guard = resources::acquire_handles(&self.subscriptions, entries.len())?;
        Ok(resources::ActiveSubscription::new(
            guard,
            entries,
            self.subscription_ttl_ms,
            self.subscription_poll_ms,
        ))
    }

    /// Resolve the request identity from an optional `_meta` token (`codex/agent_token`).
    pub fn identity_for_token(&self, token: Option<&str>) -> Result<Identity, CodexError> {
        resolve_identity(
            self.session.config_root(),
            self.session.home(),
            token,
            self.options.agent.as_deref(),
        )
    }

    /// Call one tool as the local operator seam (direct in-process use; not audited).
    pub fn call(&self, name: &str, arguments: &Value) -> ToolResult {
        let identity = Identity::operator();
        match self.call_inner_identity(name, arguments, &identity) {
            Ok(result) => result,
            Err(error) => error.into_result(),
        }
    }

    /// Call one tool as the identity resolved from an optional `_meta` token; one audit record
    /// is appended for every graph/fs tool attempt (allowed or refused).
    pub fn call_as(&self, name: &str, arguments: &Value, token: Option<&str>) -> ToolResult {
        let start = Instant::now();
        let identity = match self.identity_for_token(token) {
            Ok(identity) => identity,
            Err(error) => {
                let result = ToolError::from_codex(error).into_result();
                self.audit_attempt(name, arguments, "unknown", &result, start);
                return result;
            }
        };
        self.finish_call(name, arguments, &identity, start)
    }

    /// Call one tool as an explicit identity (audited).
    pub fn call_with_identity(
        &self,
        name: &str,
        arguments: &Value,
        identity: &Identity,
    ) -> ToolResult {
        let start = Instant::now();
        self.finish_call(name, arguments, identity, start)
    }

    fn finish_call(
        &self,
        name: &str,
        arguments: &Value,
        identity: &Identity,
        start: Instant,
    ) -> ToolResult {
        let result = match self.call_inner_identity(name, arguments, identity) {
            Ok(result) => result,
            Err(error) => error.into_result(),
        };
        self.audit_attempt(name, arguments, &identity.id, &result, start);
        result
    }

    fn audit_attempt(
        &self,
        name: &str,
        arguments: &Value,
        agent: &str,
        result: &ToolResult,
        start: Instant,
    ) {
        if !matches!(name, "resolve" | "children" | "recall" | "mutate" | "exec") {
            return;
        }
        let path = audit_path(name, arguments);
        let (outcome, code) = if result.is_error {
            (
                "error",
                result
                    .structured
                    .get("code")
                    .and_then(Value::as_str)
                    .map(str::to_string),
            )
        } else if result
            .structured
            .get("dry_run")
            .and_then(Value::as_bool)
            .unwrap_or(false)
        {
            ("dry_run", None)
        } else {
            ("ok", None)
        };
        let base_hash = result
            .structured
            .get("base_hash")
            .and_then(Value::as_str)
            .map(str::to_string);
        let new_hash = result
            .structured
            .get("new_hash")
            .and_then(Value::as_str)
            .map(str::to_string);
        let warnings: Vec<String> = result
            .structured
            .get("warnings")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        let duration_ms = u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX);
        let _ = append_call_full(
            &self.session.state_root(),
            agent,
            name,
            path,
            base_hash,
            new_hash,
            outcome,
            code,
            duration_ms,
            warnings,
        );
    }

    fn call_inner_identity(
        &self,
        name: &str,
        arguments: &Value,
        identity: &Identity,
    ) -> Result<ToolResult, ToolError> {
        if name == "status" && arguments.is_null() {
            return self.call_status();
        }
        if name == "mutate" {
            if self.options.read_only {
                return Err(self.read_only_error(identity, "mutate"));
            }
            if !identity.write_granted() {
                return Err(self.denied(identity, "write access is not granted"));
            }
        }
        if name == "intent.run" {
            if self.options.read_only {
                return Err(self.read_only_error(identity, "intent.run"));
            }
            if !identity.write_granted() {
                return Err(self.denied(identity, "write access is not granted"));
            }
        }
        if name == "exec" {
            let binary = arguments
                .get("binary")
                .and_then(Value::as_str)
                .unwrap_or("<missing>");
            let file = identity.config_hint.display();
            if self.options.read_only {
                return Err(self.read_only_error(identity, "exec"));
            }
            if !identity.write_granted() {
                return Err(self.denied(
                    identity,
                    &format!(
                        "exec access is not granted (write = false) for binary `{binary}`; grant file `{file}`"
                    ),
                ));
            }
            if !identity.exec_granted() {
                return Err(self.denied(
                    identity,
                    &format!("binary `{binary}` is not in exec.allow in `{file}`"),
                ));
            }
        }
        let args = arguments
            .as_object()
            .ok_or_else(|| ToolError::validation("arguments must be a JSON object"))?;
        match name {
            "resolve" => self.call_resolve(args, identity),
            "children" => self.call_children(args, identity),
            "recall" => self.call_recall(args, identity),
            "status" => self.call_status(),
            "mutate" => self.call_mutate(args, identity),
            "exec" => self.call_exec(args, identity),
            "jobs" => self.call_jobs(args),
            "intent.plan" => self.call_intent_plan(args),
            "intent.run" => self.call_intent_run(args),
            "intent.verify" => self.call_intent_verify(args),
            "intent.report" => self.call_intent_report(args),
            other => Err(ToolError::unsupported(format!("unknown tool `{other}`"))),
        }
    }

    fn read_only_error(&self, identity: &Identity, tool: &str) -> ToolError {
        ToolError::grant_denied(
            format!("read-only bridge: {tool} is disabled"),
            self.grant_hint(identity),
        )
    }

    fn grant_hint(&self, identity: &Identity) -> Option<String> {
        if identity.config_hint.as_os_str().is_empty() {
            return None;
        }
        let verb = if identity.is_unknown() {
            "create"
        } else {
            "update"
        };
        Some(format!("{verb} {}", identity.config_hint.display()))
    }

    fn denied(&self, identity: &Identity, detail: &str) -> ToolError {
        let hint = self.grant_hint(identity);
        if identity.is_unknown() {
            let path = identity.config_hint.display();
            ToolError::grant_denied(format!("unknown agent: {detail}; create `{path}`"), hint)
        } else {
            ToolError::grant_denied(format!("agent `{}`: {detail}", identity.id), hint)
        }
    }

    fn ensure_read(
        &self,
        identity: &Identity,
        path: &codex_proto::CellPath,
    ) -> Result<(), ToolError> {
        if identity.operator || path.root == "fn" {
            return Ok(());
        }
        if identity.cell_path_allowed(&path.to_string(), self.session.home()) {
            return Ok(());
        }
        Err(self.denied(identity, &format!("read access to `{path}` is not granted")))
    }

    fn call_resolve(
        &self,
        args: &Map<String, Value>,
        identity: &Identity,
    ) -> Result<ToolResult, ToolError> {
        let path_text = required_str(args, "path")?;
        let facets = parse_facets(args)?;
        let depth = optional_u64(args, "depth")?.unwrap_or(0);
        if depth > RESOLVE_DEPTH_MAX {
            return Err(ToolError::validation(format!(
                "depth must be at most {RESOLVE_DEPTH_MAX}"
            )));
        }
        let path = self
            .session
            .resolve_input_path(path_text)
            .map_err(ToolError::from_codex)?;
        self.ensure_read(identity, &path)?;
        let cell = self
            .session
            .graph()
            .resolve(&path)
            .map_err(ToolError::from_codex)?;
        let value = self.cell_value(&cell, &facets, depth as u32)?;
        let text = render_cell_text(&value);
        Ok(ToolResult::ok(value, text))
    }

    fn call_mutate(
        &self,
        args: &Map<String, Value>,
        identity: &Identity,
    ) -> Result<ToolResult, ToolError> {
        mutate::execute(&self.session, identity, args, self.now_unix())
    }

    fn call_exec(
        &self,
        args: &Map<String, Value>,
        identity: &Identity,
    ) -> Result<ToolResult, ToolError> {
        crate::exec::execute(&self.session, identity, args)
    }

    fn call_jobs(&self, args: &Map<String, Value>) -> Result<ToolResult, ToolError> {
        let op = match args.get("op") {
            None | Some(Value::Null) => "list",
            Some(Value::String(text)) => text.as_str(),
            Some(_) => return Err(ToolError::validation("argument `op` must be a string")),
        };
        match op {
            "list" => {
                if let Some(value) = args.get("name")
                    && !value.is_null()
                    && !value.is_string()
                {
                    return Err(ToolError::validation("argument `name` must be a string"));
                }
                let path = codex_proto::CellPath {
                    root: "jobs".to_string(),
                    segments: Vec::new(),
                };
                let children = match self.session.graph().children(&path) {
                    Ok(children) => children,
                    Err(error)
                        if matches!(
                            error.code(),
                            ErrorCode::UnknownDomain | ErrorCode::NotMounted
                        ) =>
                    {
                        Vec::new()
                    }
                    Err(error) => return Err(ToolError::from_codex(error)),
                };
                let jobs: Vec<Value> = children
                    .iter()
                    .map(|child| {
                        let name = child
                            .path
                            .segments
                            .last()
                            .map(|segment| match &segment.kind {
                                codex_proto::SegmentKind::Key(key) => key.clone(),
                                _ => child.path.to_string(),
                            })
                            .unwrap_or_else(|| child.path.to_string());
                        json!({
                            "name": name,
                            "schedule": Value::Null,
                            "last_run": Value::Null,
                        })
                    })
                    .collect();
                let structured = json!({"jobs": jobs});
                let mut text = format!("jobs: {}\n", children.len());
                for child in &children {
                    text.push_str(&format!("- {}\n", child.path));
                }
                Ok(ToolResult::ok(structured, text))
            }
            "run" => Err(ToolError::unsupported("jobs run arrives in M6")),
            other => Err(ToolError::validation(format!(
                "unknown jobs op `{other}`: expected list or run"
            ))),
        }
    }

    fn cell_value(&self, cell: &Cell, facets: &[String], depth: u32) -> Result<Value, ToolError> {
        let mut object = Map::new();
        object.insert("cell".to_string(), Value::String(cell.path.to_string()));
        object.insert(
            "epoch".to_string(),
            Value::from(self.session.graph().epoch().get()),
        );
        object.insert(
            "kind".to_string(),
            cell.kind
                .map(|kind| Value::String(kind.as_str().to_string()))
                .unwrap_or(Value::Null),
        );
        object.insert("type".to_string(), Value::String(cell.type_label()));
        object.insert("value".to_string(), value_json(&cell.value));
        let mut facets_object = Map::new();
        for facet in facets {
            facets_object.insert(
                facet.trim_start_matches('@').to_string(),
                facet_value(cell, facet),
            );
        }
        object.insert("facets".to_string(), Value::Object(facets_object));
        object.insert(
            "ttlMs".to_string(),
            Value::from(Session::ttl_ms_for_root(&cell.path.root)),
        );
        object.insert(
            "cacheScope".to_string(),
            Value::String(self.session.cache_scope_for_cell(cell).to_string()),
        );
        if depth > 0 {
            let children = self
                .session
                .graph()
                .children(&cell.path)
                .map_err(ToolError::from_codex)?;
            let truncated = children.len() > RESOLVE_CHILDREN_CAP;
            let mut expanded = Vec::new();
            for child in children.iter().take(RESOLVE_CHILDREN_CAP) {
                expanded.push(self.cell_value(child, facets, depth - 1)?);
            }
            object.insert("children".to_string(), Value::Array(expanded));
            if truncated {
                object.insert("truncated".to_string(), Value::Bool(true));
            }
        }
        Ok(Value::Object(object))
    }

    fn call_children(
        &self,
        args: &Map<String, Value>,
        identity: &Identity,
    ) -> Result<ToolResult, ToolError> {
        let path_text = required_str(args, "path")?;
        let kinds = parse_kinds(args)?;
        let limit = optional_u64(args, "limit")?.unwrap_or(CHILDREN_LIMIT_DEFAULT);
        if limit == 0 {
            return Err(ToolError::validation("limit must be at least 1"));
        }
        let limit = limit.min(CHILDREN_LIMIT_MAX) as usize;
        let path = self
            .session
            .resolve_input_path(path_text)
            .map_err(ToolError::from_codex)?;
        self.ensure_read(identity, &path)?;
        let cell = self
            .session
            .graph()
            .resolve(&path)
            .map_err(ToolError::from_codex)?;
        let all_children = self
            .session
            .graph()
            .children(&path)
            .map_err(ToolError::from_codex)?;
        let signature = self.session.directory_signature(&cell, &all_children);
        let path_string = path.to_string();

        let mut after: Option<String> = None;
        if let Some(cursor_text) = optional_str(args, "cursor")? {
            let cursor = CursorPayload::decode(cursor_text)
                .ok_or_else(|| ToolError::validation("malformed cursor"))?;
            if cursor.path != path_string {
                return Err(ToolError::validation("cursor belongs to a different path"));
            }
            if cursor.dev != signature.dev
                || cursor.ino != signature.ino
                || cursor.mtime_ns != signature.mtime_ns
                || cursor.listing_hash != signature.listing_hash
            {
                return Err(ToolError::stale_cursor());
            }
            after = Some(cursor.last_key);
        }

        let filtered: Vec<&Cell> = all_children
            .iter()
            .filter(|child| {
                kinds.is_empty() || kinds.iter().any(|requested| matches_kind(child, requested))
            })
            .collect();
        let total = filtered.len();
        let mut remaining: Vec<&Cell> = filtered
            .into_iter()
            .filter(|child| {
                after
                    .as_ref()
                    .is_none_or(|last| child.path.to_string().as_str() > last.as_str())
            })
            .collect();
        let truncated = remaining.len() > limit;
        remaining.truncate(limit);
        let next_cursor = if truncated {
            remaining.last().map(|last| {
                CursorPayload {
                    version: CURSOR_VERSION,
                    path: path_string.clone(),
                    last_key: last.path.to_string(),
                    dev: signature.dev,
                    ino: signature.ino,
                    mtime_ns: signature.mtime_ns,
                    listing_hash: signature.listing_hash.clone(),
                }
                .encode()
            })
        } else {
            None
        };
        let items: Vec<Value> = remaining.iter().map(|child| item_json(child)).collect();
        let mut object = Map::new();
        object.insert("items".to_string(), Value::Array(items.clone()));
        object.insert("truncated".to_string(), Value::Bool(truncated));
        object.insert("total".to_string(), Value::from(total));
        if let Some(cursor) = next_cursor {
            object.insert("next_cursor".to_string(), Value::String(cursor));
        }
        object.insert("ttlMs".to_string(), Value::from(Session::LISTING_TTL_MS));
        object.insert(
            "cacheScope".to_string(),
            Value::String(self.session.cache_scope_for_cell(&cell).to_string()),
        );
        let structured = Value::Object(object);
        let text = render_children_text(&structured);
        Ok(ToolResult::ok(structured, text))
    }

    fn call_status(&self) -> Result<ToolResult, ToolError> {
        let structured = self.session.status_object();
        let text = render_status_text(&structured);
        Ok(ToolResult::ok(structured, text))
    }

    fn call_recall(
        &self,
        args: &Map<String, Value>,
        identity: &Identity,
    ) -> Result<ToolResult, ToolError> {
        let intent = required_str(args, "intent")?;
        if intent.trim().is_empty() {
            return Err(ToolError::validation("argument `intent` must not be empty"));
        }
        let scope = optional_str(args, "scope")?;
        if scope.is_some_and(|value| value.is_empty()) {
            return Err(ToolError::validation("argument `scope` must not be empty"));
        }
        let requested_limit = optional_u64(args, "limit")?.unwrap_or(RECALL_LIMIT_DEFAULT);
        if requested_limit == 0 {
            return Err(ToolError::validation("argument `limit` must be at least 1"));
        }
        let limit_capped = requested_limit > RECALL_LIMIT_MAX;
        let limit = requested_limit.min(RECALL_LIMIT_MAX) as usize;
        let mode = optional_str(args, "mode")?.unwrap_or("auto");
        let route = match mode {
            "auto" => RecallRoute::Auto,
            "fuzzy" => RecallRoute::Fuzzy,
            "lexical" => RecallRoute::Lexical,
            "semantic" => {
                return Err(ToolError::validation(
                    "semantic route is not enabled until M3",
                ));
            }
            other => {
                return Err(ToolError::validation(format!("unsupported mode `{other}`")));
            }
        };
        let layout = self.session.current_layout();
        let meta = layout.load_meta_checked().map_err(ToolError::from_codex)?;
        let home = self.session.home();
        let allowed = |cell_path: &str| {
            scope.is_none_or(|scope| scope_matches(scope, cell_path))
                && (identity.operator || identity.cell_path_allowed(cell_path, home))
        };
        let filter_needed = scope.is_some() || !identity.operator;
        let result = if filter_needed {
            index_recall_filtered(&layout, intent, RecallOptions { limit, route }, &allowed)
        } else {
            index_recall(&layout, intent, RecallOptions { limit, route })
        }
        .map_err(ToolError::from_codex)?;
        let cards = result.cards;
        if !identity.operator && cards.is_empty() {
            // Deny only when the index has a matching card somewhere but none inside the
            // agent roots (or the requested scope); a genuinely empty index stays an empty
            // result. The probe uses the same intent/route with the unfiltered engine.
            let unfiltered = index_recall(&layout, intent, RecallOptions { limit: 1, route })
                .map_err(ToolError::from_codex)?;
            if !unfiltered.cards.is_empty() {
                return Err(self.denied(
                    identity,
                    &format!("no recall result for `{intent}` is inside the agent roots"),
                ));
            }
        }
        let structured = recall_structured(&cards, &result.route_used, result.total, &meta);
        let text = render_recall_text(&cards, &result.route_used, limit_capped);
        Ok(ToolResult::ok(structured, text))
    }

    // ---- intent surface (§15.8, R116): structured and bounded (<= 20 items per call) ----

    fn call_intent_plan(&self, args: &Map<String, Value>) -> Result<ToolResult, ToolError> {
        let text = args
            .get("text")
            .and_then(Value::as_str)
            .ok_or_else(|| ToolError::validation("argument `text` must be a string"))?;
        let engine = codex_intent::Engine::from_env();
        let epoch = self.session.graph().epoch().get();
        let record = engine
            .plan(text, "agent:mcp", epoch)
            .map_err(ToolError::from_codex)?;
        let view = intent_view(&record);
        let line = format!(
            "plan {} for `{}`: {} steps, {} enumerated set(s), evidence {} item(s){}",
            record.state.name(),
            record.text,
            view["steps"].as_array().map(|a| a.len()).unwrap_or(0),
            view["enumerated"].as_array().map(|a| a.len()).unwrap_or(0),
            view["evidence"]["items"]
                .as_array()
                .map(|a| a.len())
                .unwrap_or(0),
            if view["evidence"]["truncated"].as_bool().unwrap_or(false) {
                " (truncated)"
            } else {
                ""
            }
        );
        Ok(ToolResult::ok(view, line))
    }

    fn call_intent_run(&self, args: &Map<String, Value>) -> Result<ToolResult, ToolError> {
        let id = args
            .get("intent_id")
            .and_then(Value::as_str)
            .ok_or_else(|| ToolError::validation("argument `intent_id` must be a string"))?;
        let confirm = args
            .get("confirm")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let engine = codex_intent::Engine::from_env();
        if !confirm {
            let record = engine.load(id).map_err(ToolError::from_codex)?;
            let mut view = intent_view(&record);
            view["needs_confirm"] = json!(true);
            view["next"] = json!("call intent.run with {intent_id, confirm: true}");
            return Ok(ToolResult::ok(
                view,
                format!("intent `{id}` needs confirmation before it runs"),
            ));
        }
        let record = engine
            .run(id, self.session.graph())
            .map_err(ToolError::from_codex)?;
        let verification = record.verification.clone();
        let ok = record
            .outcome
            .as_ref()
            .map(|outcome| outcome.ok)
            .unwrap_or(false);
        let summary = record
            .outcome
            .as_ref()
            .map(|outcome| outcome.summary.clone())
            .unwrap_or_default();
        let value = json!({
            "intent_id": record.id,
            "state": record.state.name(),
            "ok": ok,
            "summary": summary,
            "verification": verification,
        });
        Ok(ToolResult::ok(
            value,
            format!("intent `{id}` {}: {summary}", record.state.name()),
        ))
    }

    fn call_intent_verify(&self, args: &Map<String, Value>) -> Result<ToolResult, ToolError> {
        let id = args
            .get("intent_id")
            .and_then(Value::as_str)
            .ok_or_else(|| ToolError::validation("argument `intent_id` must be a string"))?;
        let engine = codex_intent::Engine::from_env();
        let record = engine.verify(id).map_err(ToolError::from_codex)?;
        let verification = record
            .verification
            .clone()
            .unwrap_or(codex_intent::Verification {
                checks: Vec::new(),
                ok: false,
            });
        let value = json!({
            "intent_id": record.id,
            "ok": verification.ok,
            "checks": verification.checks,
        });
        Ok(ToolResult::ok(
            value,
            format!(
                "verification {}: {} check(s)",
                if verification.ok { "passed" } else { "failed" },
                verification.checks.len()
            ),
        ))
    }

    fn call_intent_report(&self, args: &Map<String, Value>) -> Result<ToolResult, ToolError> {
        let id = args
            .get("intent_id")
            .and_then(Value::as_str)
            .ok_or_else(|| ToolError::validation("argument `intent_id` must be a string"))?;
        let engine = codex_intent::Engine::from_env();
        let record = engine.load(id).map_err(ToolError::from_codex)?;
        let value = json!({
            "intent_id": record.id,
            "state": record.state.name(),
            "report": record.report_line(),
            "txn": record.txn,
        });
        let line = record.report_line();
        Ok(ToolResult::ok(value, line))
    }
}

fn audit_path(name: &str, arguments: &Value) -> Option<String> {
    let args = arguments.as_object()?;
    match name {
        "resolve" | "children" | "mutate" => {
            args.get("path").and_then(Value::as_str).map(str::to_string)
        }
        "recall" => args
            .get("scope")
            .and_then(Value::as_str)
            .or_else(|| args.get("intent").and_then(Value::as_str))
            .map(str::to_string),
        "exec" => args
            .get("binary")
            .and_then(Value::as_str)
            .map(str::to_string),
        _ => None,
    }
}

fn scope_matches(scope: &str, cell_path: &str) -> bool {
    if !cell_path.starts_with(scope) {
        return false;
    }
    if cell_path.len() == scope.len() {
        return true;
    }
    if scope.ends_with('.') || scope.ends_with('"') {
        return true;
    }
    matches!(
        cell_path[scope.len()..].chars().next(),
        Some('.') | Some('"')
    )
}

fn recall_structured(
    cards: &[Card],
    route_used: &[RouteTaken],
    total: usize,
    meta: &IndexMeta,
) -> Value {
    let cards_json = serde_json::to_value(cards).unwrap_or_else(|_| Value::Array(Vec::new()));
    let routes: Vec<Value> = route_used
        .iter()
        .map(|route| Value::String(route.as_str().to_string()))
        .collect();
    json!({
        "cards": cards_json,
        "route_used": routes,
        "total": total,
        "index": {
            "schema_version": meta.schema_version,
            "built_at": meta.built_at,
        },
        "ttlMs": RECALL_TTL_MS,
        "cacheScope": "private",
    })
}

fn render_recall_text(cards: &[Card], route_used: &[RouteTaken], limit_capped: bool) -> String {
    let headers = ["#", "match", "cell_path", "value", "source"];
    let rows: Vec<[String; 5]> = cards
        .iter()
        .map(|card| {
            [
                card.rank.to_string(),
                card.match_kind.as_str().to_string(),
                card.cell_path.clone(),
                card.value_preview.clone(),
                card.source.clone(),
            ]
        })
        .collect();
    let mut widths = [0usize; 5];
    for (index, header) in headers.iter().enumerate() {
        widths[index] = header.chars().count();
    }
    for row in &rows {
        for (index, cell) in row.iter().enumerate() {
            widths[index] = widths[index].max(cell.chars().count());
        }
    }
    let mut out = String::new();
    let mut push_row = |cells: [&str; 5]| {
        let mut line = String::new();
        for (index, cell) in cells.iter().enumerate() {
            if index > 0 {
                line.push_str("  ");
            }
            line.push_str(cell);
            if index + 1 < 5 {
                let pad = widths[index].saturating_sub(cell.chars().count());
                line.extend(std::iter::repeat_n(' ', pad));
            }
        }
        out.push_str(line.trim_end());
        out.push('\n');
    };
    push_row(headers);
    for row in &rows {
        push_row([&row[0], &row[1], &row[2], &row[3], &row[4]]);
    }
    let route = if route_used.is_empty() {
        "none".to_string()
    } else {
        route_used
            .iter()
            .map(|item| item.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    };
    out.push_str(&format!(
        "{} result(s), route: {route}, ttlMs {RECALL_TTL_MS}, scope private\n",
        cards.len()
    ));
    if limit_capped {
        out.push_str(&format!("note: limit clamped to {RECALL_LIMIT_MAX}\n"));
    }
    out
}

fn required_str<'a>(args: &'a Map<String, Value>, key: &str) -> Result<&'a str, ToolError> {
    match args.get(key) {
        Some(Value::String(text)) => Ok(text.as_str()),
        Some(_) => Err(ToolError::validation(format!(
            "argument `{key}` must be a string"
        ))),
        None => Err(ToolError::validation(format!(
            "missing required argument `{key}`"
        ))),
    }
}

fn optional_str<'a>(args: &'a Map<String, Value>, key: &str) -> Result<Option<&'a str>, ToolError> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(text)) => Ok(Some(text.as_str())),
        Some(_) => Err(ToolError::validation(format!(
            "argument `{key}` must be a string"
        ))),
    }
}

fn optional_u64(args: &Map<String, Value>, key: &str) -> Result<Option<u64>, ToolError> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(number)) => number.as_u64().map(Some).ok_or_else(|| {
            ToolError::validation(format!("argument `{key}` must be a non-negative integer"))
        }),
        Some(_) => Err(ToolError::validation(format!(
            "argument `{key}` must be a non-negative integer"
        ))),
    }
}

fn env_u64(name: &str, default: u64) -> u64 {
    std::env::var(name)
        .ok()
        .and_then(|value| value.trim().parse::<u64>().ok())
        .unwrap_or(default)
}

fn resource_read_tool_result(read: &resources::ResourceRead) -> ToolResult {
    let structured = json!({
        "contents": [{
            "uri": read.uri,
            "mimeType": "application/json",
            "text": read.text,
        }],
        "ttlMs": read.ttl_ms,
        "cacheScope": read.cache_scope,
    });
    ToolResult::ok(structured, read.text.clone())
}

fn parse_facets(args: &Map<String, Value>) -> Result<Vec<String>, ToolError> {
    let Some(value) = args.get("facets") else {
        return Ok(vec!["@value".to_string()]);
    };
    if value.is_null() {
        return Ok(vec!["@value".to_string()]);
    }
    let array = value
        .as_array()
        .ok_or_else(|| ToolError::validation("argument `facets` must be an array of strings"))?;
    let mut facets = Vec::new();
    for entry in array {
        let Some(facet) = entry.as_str() else {
            return Err(ToolError::validation(
                "argument `facets` must be an array of strings",
            ));
        };
        if !RESOLVE_FACETS.contains(&facet) {
            return Err(ToolError::validation(format!(
                "unsupported facet `{facet}`"
            )));
        }
        facets.push(facet.to_string());
    }
    Ok(facets)
}

fn parse_kinds(args: &Map<String, Value>) -> Result<Vec<String>, ToolError> {
    let Some(value) = args.get("kinds") else {
        return Ok(Vec::new());
    };
    if value.is_null() {
        return Ok(Vec::new());
    }
    let array = value
        .as_array()
        .ok_or_else(|| ToolError::validation("argument `kinds` must be an array of strings"))?;
    let mut kinds = Vec::new();
    for entry in array {
        let Some(kind) = entry.as_str() else {
            return Err(ToolError::validation(
                "argument `kinds` must be an array of strings",
            ));
        };
        if !CHILDREN_KINDS.contains(&kind) {
            return Err(ToolError::validation(format!("unsupported kind `{kind}`")));
        }
        kinds.push(kind.to_string());
    }
    Ok(kinds)
}

fn value_json(value: &DataValue) -> Value {
    serde_json::to_value(value).unwrap_or(Value::Null)
}

fn facet_value(cell: &Cell, facet: &str) -> Value {
    match facet {
        "@value" => value_json(&cell.value),
        "@type" | "@value_type" => Value::String(cell.type_label()),
        "@meta" => meta_object(cell),
        "@origin" => cell
            .facets
            .value(Facet::DescOrigin)
            .map(value_json)
            .or_else(|| cell.facets.value(Facet::Source).map(value_json))
            .unwrap_or(Value::Null),
        "@prev" => cell
            .facets
            .value(Facet::Prev)
            .map(value_json)
            .unwrap_or(Value::Null),
        "@history" => cell
            .facets
            .value(Facet::History)
            .map(value_json)
            .unwrap_or_else(|| Value::Array(Vec::new())),
        _ => Value::Null,
    }
}

fn meta_object(cell: &Cell) -> Value {
    let entries: [(&str, Facet); 9] = [
        ("kind", Facet::Kind),
        ("epoch", Facet::Epoch),
        ("source", Facet::Source),
        ("tier", Facet::Tier),
        ("hash", Facet::Hash),
        ("desc", Facet::Desc),
        ("desc_origin", Facet::DescOrigin),
        ("ops", Facet::Ops),
        ("secret", Facet::Secret),
    ];
    let mut object = Map::new();
    for (name, facet) in entries {
        if let Some(value) = cell.facets.value(facet) {
            object.insert(name.to_string(), value_json(value));
        }
    }
    Value::Object(object)
}

fn kind_vocab(cell: &Cell) -> &'static str {
    match cell.kind {
        Some(CellKind::Directory) => "dir",
        Some(CellKind::File) => "file",
        _ => "cell",
    }
}

fn matches_kind(cell: &Cell, requested: &str) -> bool {
    let raw = cell.kind.map(CellKind::as_str).unwrap_or("cell");
    requested == raw || requested == kind_vocab(cell)
}

fn preview_value(value: &DataValue) -> String {
    let rendered = match value {
        DataValue::Str(text) => text.clone(),
        DataValue::Path(path) => path.display().to_string(),
        DataValue::Null => "null".to_string(),
        DataValue::Bool(flag) => flag.to_string(),
        DataValue::Int(number) => number.to_string(),
        DataValue::Float(number) => number.to_string(),
        DataValue::List(items) => format!(
            "[{}]",
            items
                .iter()
                .map(preview_value)
                .collect::<Vec<String>>()
                .join(", ")
        ),
        other => serde_json::to_string(&value_json(other)).unwrap_or_default(),
    };
    cap_text(&rendered, 80)
}

fn cap_text(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max_chars - 1).collect();
    out.push('…');
    out
}

fn item_json(cell: &Cell) -> Value {
    json!({
        "cell": cell.path.to_string(),
        "kind": kind_vocab(cell),
        "type": cell.type_label(),
        "value_preview": preview_value(&cell.value),
    })
}

fn render_compact(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Null => "null".to_string(),
        Value::Bool(flag) => flag.to_string(),
        Value::Number(number) => number.to_string(),
        Value::Array(items) => format!(
            "[{}]",
            items
                .iter()
                .map(render_compact)
                .collect::<Vec<String>>()
                .join(", ")
        ),
        Value::Object(_) => serde_json::to_string(value).unwrap_or_default(),
    }
}

fn render_cell_text(value: &Value) -> String {
    let mut out = String::new();
    render_cell_into(&mut out, value, 0);
    out
}

fn render_cell_into(out: &mut String, value: &Value, indent: usize) {
    let pad = " ".repeat(indent);
    let cell = value
        .get("cell")
        .and_then(Value::as_str)
        .unwrap_or("<unknown>");
    let kind = value.get("kind").and_then(Value::as_str).unwrap_or("none");
    let kind_type = value
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or("Unknown");
    out.push_str(&format!("{pad}{cell} ({kind}, {kind_type})\n"));
    if let Some(cell_value) = value.get("value") {
        out.push_str(&format!("{pad}  value: {}\n", render_compact(cell_value)));
    }
    if let Some(Value::Object(facets)) = value.get("facets") {
        let rendered: Vec<String> = facets
            .iter()
            .map(|(name, facet)| format!("@{name}={}", render_compact(facet)))
            .collect();
        if !rendered.is_empty() {
            out.push_str(&format!("{pad}  facets: {}\n", rendered.join(" ")));
        }
    }
    if let (Some(ttl), Some(scope)) = (
        value.get("ttlMs").and_then(Value::as_u64),
        value.get("cacheScope").and_then(Value::as_str),
    ) {
        out.push_str(&format!("{pad}  ttlMs={ttl} cacheScope={scope}\n"));
    }
    if let Some(Value::Array(children)) = value.get("children") {
        out.push_str(&format!("{pad}  children: {}\n", children.len()));
        for child in children {
            render_cell_into(out, child, indent + 4);
        }
    }
    if value.get("truncated").and_then(Value::as_bool) == Some(true) {
        out.push_str(&format!("{pad}  truncated: true\n"));
    }
}

fn render_children_text(value: &Value) -> String {
    let mut out = String::new();
    if let Some(Value::Array(items)) = value.get("items") {
        for item in items {
            let cell = item
                .get("cell")
                .and_then(Value::as_str)
                .unwrap_or("<unknown>");
            let kind = item.get("kind").and_then(Value::as_str).unwrap_or("cell");
            let preview = item
                .get("value_preview")
                .and_then(Value::as_str)
                .unwrap_or("");
            out.push_str(&format!("{cell} [{kind}] {preview}\n"));
        }
    }
    let truncated = value
        .get("truncated")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let total = value.get("total").and_then(Value::as_u64).unwrap_or(0);
    out.push_str(&format!(
        "items={} total={total} truncated={truncated}",
        value
            .get("items")
            .and_then(Value::as_array)
            .map(Vec::len)
            .unwrap_or(0)
    ));
    if let Some(cursor) = value.get("next_cursor").and_then(Value::as_str) {
        out.push_str(&format!(" next_cursor={cursor}"));
    }
    if let (Some(ttl), Some(scope)) = (
        value.get("ttlMs").and_then(Value::as_u64),
        value.get("cacheScope").and_then(Value::as_str),
    ) {
        out.push_str(&format!(" ttlMs={ttl} cacheScope={scope}"));
    }
    out.push('\n');
    out
}

fn render_status_text(value: &Value) -> String {
    let epoch = value.get("epoch").and_then(Value::as_u64).unwrap_or(0);
    let uptime = value.get("uptime_s").and_then(Value::as_u64).unwrap_or(0);
    let mut out = format!("epoch={epoch} uptime_s={uptime} queue_depth=0\n");
    if let Some(index) = value.get("index") {
        let present = index
            .get("present")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let schema = index
            .get("schema_version")
            .map(render_compact)
            .unwrap_or_else(|| "null".to_string());
        let built_at = index
            .get("built_at")
            .map(render_compact)
            .unwrap_or_else(|| "null".to_string());
        let lag_s = index
            .get("lag_s")
            .map(render_compact)
            .unwrap_or_else(|| "null".to_string());
        out.push_str(&format!(
            "index present={present} schema_version={schema} built_at={built_at} lag_s={lag_s}\n"
        ));
    }
    out.push_str("semantic=null model=null\n");
    if let (Some(ttl), Some(scope)) = (
        value.get("ttlMs").and_then(Value::as_u64),
        value.get("cacheScope").and_then(Value::as_str),
    ) {
        out.push_str(&format!("ttlMs={ttl} cacheScope={scope}\n"));
    }
    out
}

/// The bounded structured view of one intent (<= 20 evidence items per call).
pub fn intent_view(record: &codex_intent::Record) -> Value {
    let dry = record.dry_run.as_ref();
    let steps: Vec<Value> = dry
        .map(|dry| {
            dry.steps
                .iter()
                .map(|step| {
                    json!({
                        "id": step.id,
                        "op": step.op,
                        "tool": step.tool,
                        "argv": step.argv,
                        "risk": step.risk.name(),
                        "compensable": step.compensable,
                        "undo": step.undo,
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let enumerated: Vec<Value> = dry
        .map(|dry| {
            dry.enumerated
                .iter()
                .map(|set| {
                    json!({
                        "selector": set.selector,
                        "count": set.count,
                        "bytes": set.bytes,
                        "root": set.root,
                        "provenance": set.provenance,
                        "sample": set.sample,
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let capabilities: Vec<Value> = dry
        .map(|dry| {
            dry.capabilities
                .iter()
                .map(|capability| {
                    json!({
                        "capability": capability.capability,
                        "state": capability.state,
                        "candidates": capability.candidates.iter().map(|candidate| json!({
                            "tool": candidate.tool,
                            "licence": candidate.licence,
                            "present": candidate.present,
                        })).collect::<Vec<_>>(),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let mut items: Vec<Value> = Vec::new();
    let mut total = 0usize;
    let mut truncated = false;
    if let Some(dry) = dry {
        for set in &dry.enumerated {
            total += set.count;
            for item in &set.items {
                if items.len() < 20 {
                    items.push(json!({
                        "path": item.path,
                        "size": item.size,
                        "date": item.date,
                        "signals": item.signals,
                    }));
                } else {
                    truncated = true;
                }
            }
        }
    }
    json!({
        "intent_id": record.id,
        "state": record.state.name(),
        "confidence": record.confidence,
        "text": record.text,
        "goal": record.parsed.fields.goal.name(),
        "destination": record.plan.as_ref().and_then(|plan| plan.destination.clone()),
        "steps": steps,
        "enumerated": enumerated,
        "capabilities": capabilities,
        "questions": record.parsed.questions,
        "assumptions": record.parsed.assumptions,
        "evidence": {"items": items, "total": total, "truncated": truncated},
    })
}
