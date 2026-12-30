//! `codex provider …` — the provider table (§7.7, R26; M5).

use codex_graph::ProviderResolver;
use codex_proto::{CodexError, ErrorCode, ErrorPayload};
use serde_json::{Value as JsonValue, json};

fn json_string(value: &JsonValue) -> Result<String, CodexError> {
    serde_json::to_string_pretty(value).map_err(|error| {
        CodexError::Coded(ErrorPayload::new(ErrorCode::Validation, error.to_string()))
    })
}

pub(crate) fn run_provider(cmd: crate::cli::ProviderCommand) -> Result<String, CodexError> {
    use crate::cli::ProviderCommand;
    let resolver = ProviderResolver::from_env();
    match cmd {
        ProviderCommand::List { json } => {
            let mut rows: Vec<JsonValue> = Vec::new();
            for op in resolver.table().ops() {
                if let Some(resolved) = resolver.resolve_op(&op) {
                    rows.push(json!({
                        "op": resolved.op,
                        "tool": resolved.tool,
                        "source": resolved.source,
                        "args": resolved.args,
                        "available": resolved.available,
                    }));
                }
            }
            if json {
                json_string(&json!({"ops": rows}))
            } else {
                let mut out = String::new();
                for row in rows {
                    out.push_str(&format!(
                        "{} → {} ({}){}\n",
                        row["op"].as_str().unwrap_or(""),
                        row["tool"].as_str().unwrap_or(""),
                        row["source"].as_str().unwrap_or(""),
                        if row["available"].as_bool().unwrap_or(false) {
                            ""
                        } else {
                            " [not on PATH]"
                        },
                    ));
                }
                Ok(out)
            }
        }
        ProviderCommand::Which { op, json } => {
            let Some(resolved) = resolver.resolve_op(&op) else {
                return Err(CodexError::NotFound {
                    path: format!("provider.{op}"),
                    candidates: resolver.table().ops(),
                });
            };
            let value = serde_json::to_value(&resolved).unwrap_or(JsonValue::Null);
            if json {
                json_string(&value)
            } else {
                Ok(format!(
                    "{op} → {} ({}) argv: {}\n",
                    resolved.tool,
                    resolved.source,
                    resolved.argv.join(" "),
                ))
            }
        }
    }
}
