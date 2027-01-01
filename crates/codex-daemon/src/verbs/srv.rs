//! `codexd srv list [--json]` and `codexd srv describe <name> [--json]` — the `srv` registry
//! (ORD-204 / T208): the node capability context, one record `{ name, endpoint, idl, grants,
//! status }` per entry with its Varlink-shaped IDL document (`codex_netnode::srv`).

use codex_client::cli::SrvCommand;
use codex_netnode::client::Reply;
use codex_netnode::srv;
use codex_proto::{CodexError, ErrorCode, ErrorPayload};
use serde_json::Value;

use super::net::connect_to;

/// `codex srv …` (the args after the verb, already parsed).
pub(crate) fn run(command: SrvCommand) -> Result<String, CodexError> {
    match command {
        SrvCommand::List { json } => list(json),
        SrvCommand::Describe { name, json } => describe(&name, json),
        SrvCommand::Share {
            name,
            to,
            node,
            scope,
            roots,
            ttl,
            json,
        } => share(&name, &to, &node, scope.as_deref(), &roots, ttl, json),
        SrvCommand::Revoke { id, node, json } => revoke(&id, &node, json),
        SrvCommand::Grants { node, json } => grants(&node, json),
    }
}

fn invalid(message: String) -> CodexError {
    CodexError::Coded(ErrorPayload::new(ErrorCode::Validation, message))
}

/// The JSON value of a VALUE reply, or the typed refusal of an ERROR reply.
fn value_of(reply: Reply) -> Result<Value, CodexError> {
    match reply {
        Reply::Value(message) => Ok(message
            .get("value")
            .map(|value| value.to_json())
            .unwrap_or(Value::Null)),
        Reply::Error { code, message } => Err(invalid(format!("{code}: {message}"))),
    }
}

fn render_delegation(value: &Value, json: bool) -> String {
    if json {
        return serde_json::to_string(value).unwrap_or_default() + "\n";
    }
    let chain = value["chain"]
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str())
                .collect::<Vec<_>>()
                .join(" → ")
        })
        .unwrap_or_default();
    format!(
        "delegation {} — {}\ncapability: {}\nfrom: {} → to: {}\nchain: {}\nroots: {}\nlease: until {} ({})\n",
        value["id"].as_str().unwrap_or("-"),
        value["srv"].as_str().unwrap_or("-"),
        value["capability"].as_str().unwrap_or("-"),
        value["from"].as_str().unwrap_or("-"),
        value["to"].as_str().unwrap_or("-"),
        if chain.is_empty() {
            "-".to_string()
        } else {
            chain
        },
        value["roots"]
            .as_array()
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default(),
        value["expires"].as_i64().unwrap_or(0),
        value["state"].as_str().unwrap_or("-"),
    )
}

/// `codex srv share <name> --to <peer> --node <node> [--scope <capability>] [--root <dir>…] [--ttl <s>]`
fn share(
    name: &str,
    to: &str,
    node: &str,
    scope: Option<&str>,
    roots: &[String],
    ttl: u64,
    json: bool,
) -> Result<String, CodexError> {
    let Some(entry) = srv::find(name) else {
        return Err(CodexError::Coded(ErrorPayload::new(
            ErrorCode::NotFound,
            format!(
                "no srv entry `{name}` (entries: {})",
                srv::names().join(", ")
            ),
        )));
    };
    let capability = scope
        .map(|scope| scope.to_string())
        .unwrap_or_else(|| entry.grants.first().copied().unwrap_or("").to_string());
    let state_dir = codex_netnode::state::default_state_dir();
    let (_, target) = connect_to(&state_dir, to)?;
    let (mut client, _) = connect_to(&state_dir, node)?;
    let reply = client
        .delegate(name, &target.node, &capability, roots, ttl)
        .map_err(|error| invalid(format!("E_UNAVAILABLE: {error}")))?;
    let value = value_of(reply)?;
    Ok(render_delegation(&value, json))
}

/// `codex srv revoke <id> --node <node>`
fn revoke(id: &str, node: &str, json: bool) -> Result<String, CodexError> {
    let state_dir = codex_netnode::state::default_state_dir();
    let (mut client, _) = connect_to(&state_dir, node)?;
    let reply = client
        .revoke(id)
        .map_err(|error| invalid(format!("E_UNAVAILABLE: {error}")))?;
    let value = value_of(reply)?;
    if json {
        return Ok(serde_json::to_string(&value).unwrap_or_default() + "\n");
    }
    let delegations = value["delegations"].as_array().cloned().unwrap_or_default();
    let mut out = String::from("REVOKED  ID  FROM → TO  CAPABILITY\n");
    for delegation in &delegations {
        out.push_str(&format!(
            "yes  {}  {} → {}  {}\n",
            delegation["id"].as_str().unwrap_or("-"),
            delegation["from"].as_str().unwrap_or("-"),
            delegation["to"].as_str().unwrap_or("-"),
            delegation["capability"].as_str().unwrap_or("-"),
        ));
    }
    out.push_str(&format!("{} revoked\n", delegations.len()));
    Ok(out)
}

/// `codex srv grants --node <node>`
fn grants(node: &str, json: bool) -> Result<String, CodexError> {
    let state_dir = codex_netnode::state::default_state_dir();
    let (mut client, _) = connect_to(&state_dir, node)?;
    let reply = client
        .delegations()
        .map_err(|error| invalid(format!("E_UNAVAILABLE: {error}")))?;
    let value = value_of(reply)?;
    if json {
        return Ok(serde_json::to_string(&value).unwrap_or_default() + "\n");
    }
    let delegations = value["delegations"].as_array().cloned().unwrap_or_default();
    if delegations.is_empty() {
        return Ok("no delegations\n".to_string());
    }
    let mut out = String::from("ID  STATE  FROM → TO  CAPABILITY  CHAIN  EXPIRES\n");
    for delegation in &delegations {
        let chain = delegation["chain"]
            .as_array()
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.as_str())
                    .collect::<Vec<_>>()
                    .join(" → ")
            })
            .unwrap_or_default();
        out.push_str(&format!(
            "{}  {}  {} → {}  {}  {}  {}\n",
            delegation["id"].as_str().unwrap_or("-"),
            delegation["state"].as_str().unwrap_or("-"),
            delegation["from"].as_str().unwrap_or("-"),
            delegation["to"].as_str().unwrap_or("-"),
            delegation["capability"].as_str().unwrap_or("-"),
            if chain.is_empty() { "-" } else { &chain },
            delegation["expires"].as_i64().unwrap_or(0),
        ));
    }
    out.push_str(&format!("{} delegations\n", delegations.len()));
    Ok(out)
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
        assert_eq!(value["entries"][0]["status"], "live");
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
