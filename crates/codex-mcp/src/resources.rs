//! T131 MCP resources: `codex://node/<percent-encoded cell path>[@facet]` and the
//! `subscriptions/listen` resource-subscription poller (compare-on-poll, no watcher dependency).

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use codex_proto::{CellPath, DataValue, ErrorCode, Facet};
use rmcp::ErrorData;
use rmcp::model::{CacheScope, ErrorCode as RpcErrorCode, Resource, ResourceTemplate};
use serde_json::{Value, json};

use crate::agents::Identity;
use crate::mutate::value_hash;
use crate::server::ToolError;
use crate::session::Session;

/// URI prefix for graph node resources.
pub(crate) const NODE_URI_PREFIX: &str = "codex://node/";
/// The virtual root resource URI.
pub(crate) const NODE_ROOT_URI: &str = "codex://node/";
/// Maximum concurrent subscription handles per client (§17.4).
pub(crate) const MAX_SUBSCRIPTION_HANDLES: usize = 16;
/// Default subscription stream TTL in milliseconds (§17.4: 30 s).
pub(crate) const SUBSCRIPTION_TTL_MS: u64 = 30_000;
/// Default compare-on-poll interval in milliseconds.
pub(crate) const SUBSCRIPTION_POLL_MS: u64 = 250;

/// A parsed `codex://node/...` URI. `cell_path == None` is the virtual root listing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ParsedResource {
    pub(crate) decoded_path: Option<String>,
    pub(crate) facet: Option<String>,
}

/// One resource read result (the same node JSON `resolve` produces).
#[derive(Debug, Clone)]
pub(crate) struct ResourceRead {
    pub(crate) uri: String,
    pub(crate) text: String,
    pub(crate) ttl_ms: u64,
    pub(crate) cache_scope: String,
}

fn percent_decode(text: &str) -> Result<String, ToolError> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0usize;
    while index < bytes.len() {
        let byte = bytes[index];
        if byte == b'%' {
            if index + 2 >= bytes.len() {
                return Err(ToolError::validation(
                    "invalid percent-encoding in resource URI: truncated `%` escape",
                ));
            }
            let high = hex_value(bytes[index + 1]).ok_or_else(|| {
                ToolError::validation("invalid percent-encoding in resource URI: bad hex digit")
            })?;
            let low = hex_value(bytes[index + 2]).ok_or_else(|| {
                ToolError::validation("invalid percent-encoding in resource URI: bad hex digit")
            })?;
            out.push((high << 4) | low);
            index += 3;
        } else {
            out.push(byte);
            index += 1;
        }
    }
    let decoded = String::from_utf8(out).map_err(|_| {
        ToolError::validation("invalid percent-encoding in resource URI: non-UTF-8 path bytes")
    })?;
    if decoded.contains('\0') {
        return Err(ToolError::validation(
            "invalid resource URI: path contains a NUL byte",
        ));
    }
    Ok(decoded)
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

/// Percent-encode a cell path into the URI path component.
pub(crate) fn encode_path(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.as_bytes() {
        let unreserved = byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~');
        if unreserved {
            out.push(*byte as char);
        } else {
            out.push('%');
            out.push_str(&format!("{byte:02X}"));
        }
    }
    out
}

/// Build a node resource URI from a cell path (the facet, when present, is appended as `@facet`).
pub(crate) fn node_uri(cell_path: &str, facet: Option<&str>) -> String {
    let mut uri = format!("{NODE_URI_PREFIX}{}", encode_path(cell_path));
    if let Some(facet) = facet {
        uri.push('@');
        uri.push_str(facet.trim_start_matches('@'));
    }
    uri
}

/// Parse `codex://node/<percent-encoded cell path>[@facet]`.
pub(crate) fn parse_resource_uri(uri: &str) -> Result<ParsedResource, ToolError> {
    let Some(rest) = uri.strip_prefix(NODE_URI_PREFIX) else {
        return Err(ToolError::validation(format!(
            "unsupported resource URI `{uri}`: expected `codex://node/<percent-encoded cell path>`"
        )));
    };
    if rest.is_empty() {
        return Ok(ParsedResource {
            decoded_path: None,
            facet: None,
        });
    }
    let (encoded_path, facet) = if let Some((path, suffix)) = rest.rsplit_once('@') {
        let facet = format!("@{suffix}");
        if !crate::server::RESOLVE_FACETS.contains(&facet.as_str()) {
            return Err(ToolError::validation(format!(
                "unsupported facet `{facet}`: expected one of {}",
                crate::server::RESOLVE_FACETS.join(", ")
            )));
        }
        (path, Some(facet))
    } else {
        (rest, None)
    };
    let decoded = percent_decode(encoded_path)?;
    if decoded.is_empty() {
        return Err(ToolError::validation(
            "invalid resource URI: the cell path is empty",
        ));
    }
    Ok(ParsedResource {
        decoded_path: Some(decoded),
        facet,
    })
}

/// The readable roots for an identity, as display strings.
fn readable_roots(identity: &Identity) -> Vec<String> {
    match &identity.agent {
        Some(agent) => agent
            .roots
            .iter()
            .map(|root| root.display().to_string())
            .collect(),
        None if identity.operator => vec!["/".to_string()],
        None => Vec::new(),
    }
}

/// The virtual root listing body (`codex://node/`).
pub(crate) fn root_listing(identity: &Identity) -> Value {
    let roots = readable_roots(identity);
    json!({
        "roots": roots,
        "fn": true,
        "ttlMs": Session::LISTING_TTL_MS,
        "cacheScope": "private",
    })
}

/// `resources/list`: the virtual root, each readable filesystem root, and `fn`.
pub(crate) fn list_resources(identity: &Identity) -> Vec<Resource> {
    let roots = readable_roots(identity);
    let root_names = if roots.is_empty() {
        "none".to_string()
    } else {
        roots.join(", ")
    };
    let mut resources = vec![
        Resource::new(NODE_ROOT_URI, "codex-root")
            .with_description(format!(
                "Codex graph root; readable roots: {root_names}; fn.* routines are always readable"
            ))
            .with_mime_type("application/json"),
    ];
    for root in roots {
        let cell_path = format!("fs.\"{root}\"");
        resources.push(
            Resource::new(node_uri(&cell_path, None), format!("fs:{root}"))
                .with_description(format!("Readable filesystem root `{root}`"))
                .with_mime_type("application/json"),
        );
    }
    resources.push(
        Resource::new(node_uri("fn", None), "fn")
            .with_description("User routines under `fn.*`")
            .with_mime_type("application/json"),
    );
    resources
}

/// `resources/templates/list`: the node template (`@facet` is appended to the path).
pub(crate) fn list_resource_templates() -> Vec<ResourceTemplate> {
    vec![
        ResourceTemplate::new("codex://node/{path}", "codex-node")
            .with_description(
                "Read a Codex graph node as JSON; append @value, @type, @value_type, @meta, @origin, @prev or @history for a facet",
            )
            .with_mime_type("application/json"),
    ]
}

/// The cache scope enum for a read result.
pub(crate) fn cache_scope(scope: &str) -> CacheScope {
    if scope == "public" {
        CacheScope::Public
    } else {
        CacheScope::Private
    }
}

/// Convert a codex error into an MCP JSON-RPC error carrying the §17.3 code in message and data.
pub(crate) fn error_data(error: ToolError) -> ErrorData {
    let code = error.code.as_str().to_string();
    let message = format!("{code}: {}", error.message);
    let data = json!({
        "code": code,
        "message": error.message,
        "hint": error.hint,
    });
    let rpc_code = match error.code {
        ErrorCode::NotFound => RpcErrorCode::RESOURCE_NOT_FOUND,
        ErrorCode::Validation | ErrorCode::GrantDenied => RpcErrorCode::INVALID_PARAMS,
        _ => RpcErrorCode::INTERNAL_ERROR,
    };
    ErrorData::new(rpc_code, message, Some(data))
}

/// Canonical change signature for a cell path: `@hash` when available, else the value hash;
/// `missing:<code>` when the cell cannot be resolved.
pub(crate) fn signature_for_path(session: &Session, path: &CellPath) -> String {
    let cell = match session.graph().resolve(path) {
        Ok(cell) => cell,
        Err(error) => return format!("missing:{}", error.code().as_str()),
    };
    if let Some(DataValue::Str(hash)) = cell.facets.value(Facet::Hash) {
        return format!("hash:{hash}");
    }
    if matches!(cell.kind, Some(codex_proto::CellKind::File))
        && let Ok(facets) = session.graph().facets(path, &[Facet::Hash])
        && let Some(DataValue::Str(hash)) = facets.value(Facet::Hash)
    {
        return format!("hash:{hash}");
    }
    format!("value:{}", value_hash(&cell.value))
}

/// Change signature for a resource URI's cell (root/parse failures get stable sentinel strings).
pub(crate) fn baseline_for_uri(session: &Session, uri: &str) -> String {
    let Ok(parsed) = parse_resource_uri(uri) else {
        return "invalid".to_string();
    };
    let Some(decoded) = parsed.decoded_path else {
        return "root".to_string();
    };
    match session.resolve_input_path(&decoded) {
        Ok(path) => signature_for_path(session, &path),
        Err(error) => format!("invalid:{}", error.code().as_str()),
    }
}

/// Per-server subscription registry: active handle accounting (16/client) and pending
/// pre-ack baselines captured in `accepted_subscription_filter`.
#[derive(Debug, Default)]
pub(crate) struct SubscriptionRegistry {
    active: Mutex<usize>,
    pending: Mutex<VecDeque<(Vec<String>, Vec<String>)>>,
}

impl SubscriptionRegistry {
    fn lock_active(&self) -> std::sync::MutexGuard<'_, usize> {
        self.active
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn lock_pending(&self) -> std::sync::MutexGuard<'_, VecDeque<(Vec<String>, Vec<String>)>> {
        self.pending
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub(crate) fn stash_pending(&self, uris: &[String], baselines: Vec<String>) {
        let mut pending = self.lock_pending();
        if pending.len() >= 32 {
            pending.pop_front();
        }
        pending.push_back((uris.to_vec(), baselines));
    }

    pub(crate) fn take_pending(&self, uris: &[String]) -> Option<Vec<String>> {
        let mut pending = self.lock_pending();
        let position = pending
            .iter()
            .position(|(cached, _)| cached.as_slice() == uris)?;
        pending.remove(position).map(|(_, baselines)| baselines)
    }
}

/// RAII guard for acquired subscription handles.
#[derive(Debug)]
pub(crate) struct HandleGuard {
    registry: Arc<SubscriptionRegistry>,
    count: usize,
}

impl Drop for HandleGuard {
    fn drop(&mut self) {
        let mut active = self.registry.lock_active();
        *active = active.saturating_sub(self.count);
    }
}

/// Acquire `count` subscription handles or refuse with `E_VALIDATION` past the 16 cap.
pub(crate) fn acquire_handles(
    registry: &Arc<SubscriptionRegistry>,
    count: usize,
) -> Result<HandleGuard, ToolError> {
    if count > MAX_SUBSCRIPTION_HANDLES {
        return Err(ToolError::validation(format!(
            "subscription handle cap is {MAX_SUBSCRIPTION_HANDLES} per client; requested {count}"
        )));
    }
    let mut active = registry.lock_active();
    let next = active.saturating_add(count);
    if next > MAX_SUBSCRIPTION_HANDLES {
        return Err(ToolError::validation(format!(
            "subscription handle cap is {MAX_SUBSCRIPTION_HANDLES} per client; {} active, requested {count}",
            *active
        )));
    }
    *active = next;
    drop(active);
    Ok(HandleGuard {
        registry: Arc::clone(registry),
        count,
    })
}

/// One watched resource and its last observed change signature.
#[derive(Debug, Clone)]
pub(crate) struct SubscriptionEntry {
    pub(crate) uri: String,
    pub(crate) path: Option<CellPath>,
    pub(crate) signature: String,
}

/// An active subscription stream: its handle guard, watched entries, TTL and poll interval.
#[derive(Debug)]
pub(crate) struct ActiveSubscription {
    _guard: HandleGuard,
    entries: Vec<SubscriptionEntry>,
    pub(crate) ttl_ms: u64,
    pub(crate) poll_ms: u64,
}

impl ActiveSubscription {
    pub(crate) fn new(
        guard: HandleGuard,
        entries: Vec<SubscriptionEntry>,
        ttl_ms: u64,
        poll_ms: u64,
    ) -> Self {
        Self {
            _guard: guard,
            entries,
            ttl_ms,
            poll_ms,
        }
    }

    /// Compare all watched cells; update signatures and return the URIs whose signature changed.
    pub(crate) fn poll(&mut self, session: &Session) -> Vec<String> {
        let mut changed = Vec::new();
        for entry in &mut self.entries {
            let next = match &entry.path {
                Some(path) => signature_for_path(session, path),
                None => "root".to_string(),
            };
            if next != entry.signature {
                entry.signature = next;
                changed.push(entry.uri.clone());
            }
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_encoding_round_trips_quoted_paths_and_facets() {
        let path = "config.\"/tmp/with space/@config.fish\".EDITOR";
        let uri = node_uri(path, Some("@meta"));
        assert!(uri.starts_with(NODE_URI_PREFIX));
        assert!(uri.ends_with("@meta"));
        assert!(!uri.contains(' '));
        assert!(uri.contains("%40"));
        let parsed = parse_resource_uri(&uri).expect("parse");
        assert_eq!(parsed.decoded_path.as_deref(), Some(path));
        assert_eq!(parsed.facet.as_deref(), Some("@meta"));
    }

    #[test]
    fn malformed_uris_are_validation_errors() {
        assert!(parse_resource_uri("file:///tmp/x").is_err());
        assert!(parse_resource_uri("codex://node/").is_ok());
        assert!(parse_resource_uri("codex://node/%ZZ").is_err());
        assert!(parse_resource_uri("codex://node/foo@bogus").is_err());
        assert!(parse_resource_uri("codex://node/foo@").is_err());
        assert!(parse_resource_uri("codex://node/%2").is_err());
    }
}
