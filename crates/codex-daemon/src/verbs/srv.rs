//! `codexd srv list [--json]` and `codexd srv describe <name> [--json]` — the `srv` registry
//! (ORD-204 / T208): the node capability context, one record `{ name, endpoint, idl, grants,
//! status }` per entry with its Varlink-shaped IDL document (`codex_netnode::srv`).

use codex_client::cli::SrvCommand;
use codex_netnode::srv;
use codex_proto::{CodexError, ErrorCode, ErrorPayload};

/// `codex srv …` (the args after the verb, already parsed).
pub(crate) fn run(command: SrvCommand) -> Result<String, CodexError> {
    match command {
        SrvCommand::List { json } => list(json),
        SrvCommand::Describe { name, json } => describe(&name, json),
    }
}

fn list(json: bool) -> Result<String, CodexError> {
    if json {
        let entries: Vec<serde_json::Value> = srv::entries().iter().map(srv::entry_json).collect();
        let object = serde_json::json!({ "count": entries.len(), "entries": entries });
        return Ok(serde_json::to_string(&object).unwrap_or_default() + "\n");
    }
    let name_width = srv::entries()
        .iter()
        .map(|entry| entry.name.len())
        .max()
        .unwrap_or(4)
        .max(4);
    let status_width = srv::entries()
        .iter()
        .map(|entry| entry.status.len())
        .max()
        .unwrap_or(6)
        .max(6);
    let endpoint_width = srv::entries()
        .iter()
        .map(|entry| entry.endpoint.len())
        .max()
        .unwrap_or(8)
        .max(8);
    let mut out = format!(
        "{:<name_width$}  {:<status_width$}  {:<endpoint_width$}  GRANTS\n",
        "NAME", "STATUS", "ENDPOINT"
    );
    for entry in srv::entries() {
        out.push_str(&format!(
            "{:<name_width$}  {:<status_width$}  {:<endpoint_width$}  {}\n",
            entry.name,
            entry.status,
            entry.endpoint,
            entry.grants.join(", ")
        ));
    }
    Ok(out)
}

fn describe(name: &str, json: bool) -> Result<String, CodexError> {
    let Some(entry) = srv::find(name) else {
        return Err(CodexError::Coded(ErrorPayload::new(
            ErrorCode::NotFound,
            format!(
                "no srv entry `{name}` (entries: {})",
                srv::names().join(", ")
            ),
        )));
    };
    if json {
        return Ok(serde_json::to_string(&srv::entry_json(entry)).unwrap_or_default() + "\n");
    }
    Ok(srv::describe_text(entry))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_prints_every_entry_and_describe_prints_the_idl_and_status() {
        let text = list(false).expect("list");
        assert!(text.starts_with("NAME"), "{text}");
        for entry in srv::entries() {
            assert!(text.contains(entry.name), "{text}");
            assert!(text.contains(entry.endpoint), "{text}");
        }
        let json = list(true).expect("list --json");
        let value: serde_json::Value = serde_json::from_str(&json).expect("json");
        assert_eq!(value["count"], 7);
        assert_eq!(value["entries"][0]["name"], "cpu");
        assert_eq!(value["entries"][0]["status"], "placeholder");
        assert!(
            value["entries"][1]["idl"]
                .as_str()
                .expect("idl")
                .contains("interface srv.models")
        );

        let text = describe("models", false).expect("describe");
        assert!(text.contains("srv/models — live"), "{text}");
        assert!(text.contains("interface srv.models"), "{text}");
        let json = describe("models", true).expect("describe --json");
        let value: serde_json::Value = serde_json::from_str(&json).expect("json");
        assert_eq!(value["name"], "models");
        assert_eq!(value["endpoint"], "local:codexd/models");
        assert!(describe("nope", false).is_err());
    }
}
