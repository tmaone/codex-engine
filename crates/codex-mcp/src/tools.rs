//! The seven §17.2 MCP tool definitions: descriptions, JSON input/output schemas and annotations.

use std::sync::Arc;

use rmcp::model::{JsonObject, Tool, ToolAnnotations};
use serde_json::{Value, json};

fn schema(value: Value) -> Arc<JsonObject> {
    Arc::new(value.as_object().cloned().unwrap_or_default())
}

fn object_schema(properties: Value, required: &[&str]) -> Arc<JsonObject> {
    let mut root = serde_json::Map::new();
    root.insert("type".to_string(), Value::String("object".to_string()));
    root.insert("properties".to_string(), properties);
    root.insert(
        "required".to_string(),
        Value::Array(
            required
                .iter()
                .map(|name| Value::String((*name).to_string()))
                .collect(),
        ),
    );
    Arc::new(root)
}

fn props<const N: usize>(entries: [(&str, Value); N]) -> Value {
    let mut map = serde_json::Map::new();
    for (key, value) in entries {
        map.insert(key.to_string(), value);
    }
    Value::Object(map)
}

fn read_annotations(title: &str) -> ToolAnnotations {
    ToolAnnotations::from_raw(
        Some(title.to_string()),
        Some(true),
        Some(false),
        Some(true),
        Some(false),
    )
}

fn write_annotations(title: &str, open_world: bool) -> ToolAnnotations {
    ToolAnnotations::from_raw(
        Some(title.to_string()),
        Some(false),
        Some(true),
        Some(false),
        Some(open_world),
    )
}

/// The T126 tool registry: `resolve`, `children`, `recall`, `mutate`, `exec`, `status`, `jobs`.
pub(crate) fn tool_definitions() -> Vec<Tool> {
    vec![
        Tool::new(
            "resolve",
            "Resolve one cell path to its §25.1 card facets; depth > 0 expands children.",
            schema(json!({
                "type": "object",
                "properties": {
                    "path": {"type": "string", "description": "Cell path"},
                    "facets": {
                        "type": "array",
                        "items": {"type": "string", "enum": ["@value", "@type", "@value_type", "@meta", "@origin", "@prev", "@history"]},
                        "default": ["@value"]
                    },
                    "depth": {"type": "integer", "minimum": 0, "maximum": 8, "default": 0}
                },
                "required": ["path"]
            })),
        )
        .with_title("Resolve a cell")
        .with_raw_output_schema(object_schema(
            props([
                ("cell", json!({"type": "string"})),
                ("epoch", json!({"type": "integer"})),
                ("kind", json!({"type": ["string", "null"]})),
                ("type", json!({"type": "string"})),
                ("value", json!({})),
                ("facets", json!({"type": "object"})),
                ("ttlMs", json!({"type": "integer"})),
                ("cacheScope", json!({"type": "string", "enum": ["private", "public"]})),
                ("children", json!({"type": "array"})),
                ("truncated", json!({"type": "boolean"})),
            ]),
            &["cell", "epoch", "kind", "type", "value", "facets", "ttlMs", "cacheScope"],
        ))
        .with_annotations(read_annotations("Resolve a cell")),
        Tool::new(
            "children",
            "List children of a cell, with cursor pagination and directory staleness checks.",
            schema(json!({
                "type": "object",
                "properties": {
                    "path": {"type": "string", "description": "Container cell path"},
                    "kinds": {
                        "type": "array",
                        "items": {"type": "string", "enum": ["dir", "directory", "file", "cell", "env", "binary", "configuration", "block", "routine"]}
                    },
                    "cursor": {"type": "string", "description": "Opaque cursor from the previous page"},
                    "limit": {"type": "integer", "minimum": 1, "maximum": 1000, "default": 200}
                },
                "required": ["path"]
            })),
        )
        .with_title("List children")
        .with_raw_output_schema(object_schema(
            props([
                ("items", json!({"type": "array", "items": {"type": "object"}})),
                ("next_cursor", json!({"type": "string"})),
                ("truncated", json!({"type": "boolean"})),
                ("total", json!({"type": "integer"})),
                ("ttlMs", json!({"type": "integer"})),
                ("cacheScope", json!({"type": "string", "enum": ["private", "public"]})),
            ]),
            &["items", "truncated", "ttlMs", "cacheScope"],
        ))
        .with_annotations(read_annotations("List children")),
        Tool::new(
            "recall",
            "Search the discovery index over the cache index and return §25.1 cards (semantic is not enabled until M3).",
            schema(json!({
                "type": "object",
                "properties": {
                    "intent": {"type": "string", "minLength": 1},
                    "scope": {"type": "string"},
                    "limit": {"type": "integer", "minimum": 1, "default": 8},
                    "mode": {"type": "string", "enum": ["auto", "fuzzy", "lexical", "semantic"], "default": "auto"}
                },
                "required": ["intent"]
            })),
        )
        .with_title("Recall")
        .with_raw_output_schema(object_schema(
            props([
                ("cards", json!({"type": "array", "items": {"type": "object"}})),
                ("route_used", json!({"type": "array", "items": {"type": "string"}})),
                ("total", json!({"type": "integer"})),
                ("index", json!({"type": "object"})),
                ("ttlMs", json!({"type": "integer"})),
                ("cacheScope", json!({"type": "string", "enum": ["private", "public"]})),
            ]),
            &["cards", "route_used", "total", "index", "ttlMs", "cacheScope"],
        ))
        .with_annotations(read_annotations("Recall")),
        Tool::new(
            "mutate",
            "Plan or apply a config mutation through the write gate: dry_run returns the diff and, when confirmation is required, a one-shot confirm_token; expect_hash gives optimistic concurrency.",
            schema(json!({
                "type": "object",
                "properties": {
                    "path": {"type": "string"},
                    "op": {"type": "string", "enum": ["set", "append", "remove", "rollback"]},
                    "value": {},
                    "expect_hash": {"type": "string"},
                    "dry_run": {"type": "boolean", "default": false},
                    "confirm_token": {"type": "string"}
                },
                "required": ["path", "op"]
            })),
        )
        .with_title("Mutate a cell")
        .with_raw_output_schema(object_schema(
            props([
                ("ok", json!({"type": "boolean"})),
                ("path", json!({"type": "string"})),
                ("op", json!({"type": "string"})),
                ("base_hash", json!({"type": "string"})),
                ("new_hash", json!({"type": "string"})),
                ("patch_hash", json!({"type": "string"})),
                ("plan", json!({"type": "array", "items": {"type": "string"}})),
                ("confirm_token", json!({"type": "string"})),
                ("expires_in_s", json!({"type": "integer"})),
                ("committed", json!({"type": "boolean"})),
                ("dry_run", json!({"type": "boolean"})),
                ("needs_confirm", json!({"type": "boolean"})),
                ("warnings", json!({"type": "array", "items": {"type": "string"}})),
                ("ttlMs", json!({"type": "integer"})),
                ("cacheScope", json!({"type": "string"})),
            ]),
            &[
                "ok",
                "path",
                "op",
                "base_hash",
                "committed",
                "ttlMs",
                "cacheScope",
            ],
        ))
        .with_annotations(write_annotations("Mutate a cell", false)),
        Tool::new(
            "exec",
            "Run an argv-only allowlisted binary (never a shell); returns captured stdout, stderr tail, status and timing.",
            schema(json!({
                "type": "object",
                "properties": {
                    "binary": {"type": "string"},
                    "argv": {"type": "array", "items": {"type": "string"}, "default": []},
                    "stdin_path": {"type": "string"},
                    "timeout_ms": {"type": "integer", "minimum": 1, "default": 10000}
                },
                "required": ["binary"]
            })),
        )
        .with_title("Run a granted binary")
        .with_raw_output_schema(object_schema(
            props([
                ("status", json!({"type": ["integer", "null"]})),
                ("stdout", json!({"type": "string"})),
                ("stderr_tail", json!({"type": "string"})),
                ("binary", json!({"type": "string"})),
                ("argv", json!({"type": "array", "items": {"type": "string"}})),
                ("duration_ms", json!({"type": "integer"})),
                ("ttlMs", json!({"type": "integer"})),
                ("cacheScope", json!({"type": "string"})),
            ]),
            &[
                "status",
                "stdout",
                "stderr_tail",
                "binary",
                "argv",
                "duration_ms",
                "ttlMs",
                "cacheScope",
            ],
        ))
        .with_annotations(write_annotations("Run a granted binary", true)),
        Tool::new(
            "status",
            "Return bridge status: graph epoch, uptime, index metadata, null semantic/model state and queue depth.",
            schema(json!({"type": "object", "properties": {}})),
        )
        .with_title("Bridge status")
        .with_raw_output_schema(object_schema(
            props([
                ("epoch", json!({"type": "integer"})),
                ("uptime_s", json!({"type": "integer"})),
                ("index", json!({"type": "object"})),
                ("semantic", json!({"type": ["object", "null"]})),
                ("model", json!({"type": ["object", "null"]})),
                ("queue_depth", json!({"type": "integer"})),
                ("ttlMs", json!({"type": "integer"})),
                ("cacheScope", json!({"type": "string"})),
            ]),
            &["epoch", "uptime_s", "index", "semantic", "model", "queue_depth", "ttlMs", "cacheScope"],
        ))
        .with_annotations(read_annotations("Bridge status")),
        Tool::new(
            "jobs",
            "List job nodes (op=list) or request a job run (op=run; E_UNSUPPORTED until M6).",
            schema(json!({
                "type": "object",
                "properties": {
                    "op": {"type": "string", "enum": ["list", "run"], "default": "list"},
                    "name": {"type": "string"}
                }
            })),
        )
        .with_title("Background jobs")
        .with_raw_output_schema(object_schema(
            props([("jobs", json!({"type": "array"}))]),
            &["jobs"],
        ))
        .with_annotations(read_annotations("Background jobs")),
        Tool::new(
            "intent.plan",
            "Compile a sentence to a typed plan: the enumerated evidence (bounded to 20 items), the steps, the capabilities with their licences and the questions. Never enumerates anything on the caller side.",
            schema(json!({
                "type": "object",
                "properties": {
                    "text": {"type": "string", "description": "The sentence"},
                    "constraints": {"type": "object", "description": "Optional constraint overrides"},
                    "dry_run": {"type": "boolean", "default": true}
                },
                "required": ["text"]
            })),
        )
        .with_title("Plan an intent")
        .with_raw_output_schema(object_schema(
            props([
                ("intent_id", json!({"type": "string"})),
                ("state", json!({"type": "string"})),
                ("steps", json!({"type": "array", "items": {"type": "object"}})),
                ("enumerated", json!({"type": "array", "items": {"type": "object"}})),
                ("capabilities", json!({"type": "array", "items": {"type": "object"}})),
                ("evidence", json!({"type": "object"})),
                ("questions", json!({"type": "array"})),
            ]),
            &["intent_id", "state", "steps", "enumerated", "capabilities", "evidence"],
        ))
        .with_annotations(read_annotations("Plan an intent")),
        Tool::new(
            "intent.run",
            "Run a planned intent (needs write access): call without confirm to get the plan back, with confirm=true to execute through the contract executor and verify.",
            schema(json!({
                "type": "object",
                "properties": {
                    "intent_id": {"type": "string"},
                    "confirm": {"type": "boolean", "default": false}
                },
                "required": ["intent_id"]
            })),
        )
        .with_title("Run an intent")
        .with_raw_output_schema(object_schema(
            props([
                ("intent_id", json!({"type": "string"})),
                ("state", json!({"type": "string"})),
                ("ok", json!({"type": "boolean"})),
                ("summary", json!({"type": "string"})),
                ("verification", json!({"type": "object"})),
            ]),
            &["intent_id", "state"],
        ))
        .with_annotations(write_annotations("Run an intent", false)),
        Tool::new(
            "intent.verify",
            "Re-evaluate the postconditions of an intent against the host.",
            schema(json!({
                "type": "object",
                "properties": {"intent_id": {"type": "string"}},
                "required": ["intent_id"]
            })),
        )
        .with_title("Verify an intent")
        .with_raw_output_schema(object_schema(
            props([
                ("intent_id", json!({"type": "string"})),
                ("ok", json!({"type": "boolean"})),
                ("checks", json!({"type": "array", "items": {"type": "object"}})),
            ]),
            &["intent_id", "ok", "checks"],
        ))
        .with_annotations(read_annotations("Verify an intent")),
        Tool::new(
            "intent.report",
            "Return the report of an intent: per-step outcomes, counts, verification and the transaction.",
            schema(json!({
                "type": "object",
                "properties": {"intent_id": {"type": "string"}},
                "required": ["intent_id"]
            })),
        )
        .with_title("Report an intent")
        .with_raw_output_schema(object_schema(
            props([
                ("intent_id", json!({"type": "string"})),
                ("state", json!({"type": "string"})),
                ("report", json!({"type": "string"})),
                ("txn", json!({"type": "object"})),
            ]),
            &["intent_id", "state", "report"],
        ))
        .with_annotations(read_annotations("Report an intent")),
    ]
}

/// The output-schema helper is tested for non-empty schema objects.
pub(crate) fn _schema_is_object(value: &Value) -> bool {
    value.as_object().is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_has_eleven_tools() {
        let tools = tool_definitions();
        let names: Vec<&str> = tools.iter().map(|tool| tool.name.as_ref()).collect();
        assert_eq!(
            names,
            vec![
                "resolve",
                "children",
                "recall",
                "mutate",
                "exec",
                "status",
                "jobs",
                "intent.plan",
                "intent.run",
                "intent.verify",
                "intent.report"
            ]
        );
        assert!(tools.iter().all(|tool| tool.output_schema.is_some()));
    }

    #[test]
    fn schema_helper_rejects_scalars() {
        assert!(!_schema_is_object(&json!(1)));
    }
}
