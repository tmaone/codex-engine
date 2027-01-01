//! The node's on-disk state under `<state dir>/net/`:
//! `node.key` (0600), `node.json` (name, network, network id, node id), `roster.json` (the signed
//! event log, DRISL per event), `aliases.json` (auto-mounted remote aliases), `invites.json`
//! (pending invites), `config.json` (the node's config store the gate serves), `peers/<node>.toml`
//! (grants), `audit.jsonl` (the hash-chained audit log).

use std::path::{Path, PathBuf};

use serde_json::{Value as JsonValue, json};

use crate::drisl::{self, Value, base32_encode};
use crate::error::{NetError, Result};
use crate::identity::{NodeKey, base32_decode};
use crate::invite::SignedInvite;
use crate::roster::Log;

/// The `net` directory under a state directory.
pub fn net_dir(state_dir: &Path) -> PathBuf {
    state_dir.join("net")
}

/// The state directory from the environment: the legacy `CODEX_STATE_DIR` alias when set, else
/// the codex home root (`CODEX_HOME`, or `~/.codex`; §6.3) — the netnode keeps its own `net/`
/// namespace (`net/node.json`, `net/roster.json`, `net/shares/`, …) inside it.
pub fn default_state_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("CODEX_STATE_DIR")
        && !dir.is_empty()
    {
        return PathBuf::from(dir);
    }
    codex_proto::home::resolve(&codex_proto::home::env_lookup)
        .map(|home| home.root)
        .unwrap_or_else(|| PathBuf::from(".codex"))
}

/// The node's identity and network names.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct NodeMeta {
    /// The node's display name.
    pub name: String,
    /// The network name.
    pub network: String,
    /// The network id (`<name>:<founder short id>`).
    pub network_id: String,
    /// The node id.
    pub node_id: String,
}

/// A remote alias (the local binding of a node).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Alias {
    /// The local alias (unique per host).
    pub alias: String,
    /// The remote node id.
    pub node: String,
    /// The remote's address (`127.0.0.1:port`).
    pub addr: String,
    /// Whether the alias is mounted (auto-mounted at join; unmount hides it locally).
    pub mounted: bool,
}

fn read_json(path: &Path) -> Result<Option<JsonValue>> {
    if !path.is_file() {
        return Ok(None);
    }
    let text = std::fs::read_to_string(path).map_err(|error| NetError::State(error.to_string()))?;
    serde_json::from_str(&text)
        .map(Some)
        .map_err(|error| NetError::State(format!("{}: {error}", path.display())))
}

fn write_json(path: &Path, value: &JsonValue) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| NetError::State(error.to_string()))?;
    }
    let text =
        serde_json::to_string_pretty(value).map_err(|error| NetError::State(error.to_string()))?;
    std::fs::write(path, text).map_err(|error| NetError::State(error.to_string()))
}

/// Load the node meta.
pub fn load_meta(state_dir: &Path) -> Result<Option<NodeMeta>> {
    match read_json(&net_dir(state_dir).join("node.json"))? {
        Some(value) => Ok(Some(
            serde_json::from_value(value).map_err(|error| NetError::State(error.to_string()))?,
        )),
        None => Ok(None),
    }
}

/// Save the node meta.
pub fn save_meta(state_dir: &Path, meta: &NodeMeta) -> Result<()> {
    let value = serde_json::to_value(meta).map_err(|error| NetError::State(error.to_string()))?;
    write_json(&net_dir(state_dir).join("node.json"), &value)
}

/// Load the node key (creating the key file when `create` is true).
pub fn load_key(state_dir: &Path, create: bool) -> Result<Option<NodeKey>> {
    Ok(crate::keystore::load_or_create(state_dir, create)?.map(|(key, _source)| key))
}

/// Load the roster log.
pub fn load_log(state_dir: &Path) -> Result<Log> {
    let path = net_dir(state_dir).join("roster.json");
    let Some(value) = read_json(&path)? else {
        return Ok(Log::new());
    };
    let mut log = Log::new();
    if let Some(events) = value["events"].as_array() {
        for entry in events {
            let encoded = entry["drisl"].as_str().unwrap_or("");
            let bytes = base32_decode(encoded)?;
            let drisl_value = drisl::decode(&bytes)?;
            log.insert(crate::roster::SignedEvent::from_value(&drisl_value)?)?;
        }
    }
    Ok(log)
}

/// Save the roster log (DRISL per event, plus a JSON summary for reading).
pub fn save_log(state_dir: &Path, log: &Log) -> Result<()> {
    let events: Vec<JsonValue> = log
        .events()
        .iter()
        .map(|signed| {
            let value = signed.to_value();
            let bytes = drisl::encode(&value);
            json!({"drisl": base32_encode(&bytes), "summary": signed.to_json()})
        })
        .collect();
    write_json(
        &net_dir(state_dir).join("roster.json"),
        &json!({"events": events}),
    )
}

/// Save the log as DRISL values for the wire.
pub fn log_to_wire(log: &Log) -> Vec<Value> {
    log.to_values()
}

/// The client-side (`out`) audit log: inbound decisions live in `audit_path`, outbound ones
/// here, so a daemon and a local CLI never interleave one hash chain.
pub fn audit_out_path(state_dir: &Path) -> PathBuf {
    net_dir(state_dir).join("audit-out.jsonl")
}

/// Load all aliases.
pub fn load_aliases(state_dir: &Path) -> Result<Vec<Alias>> {
    let Some(value) = read_json(&net_dir(state_dir).join("aliases.json"))? else {
        return Ok(Vec::new());
    };
    let mut aliases: Vec<Alias> = serde_json::from_value(value["aliases"].clone())
        .map_err(|error| NetError::State(error.to_string()))?;
    aliases.sort_by(|a, b| a.alias.cmp(&b.alias));
    Ok(aliases)
}

/// Save all aliases.
pub fn save_aliases(state_dir: &Path, aliases: &[Alias]) -> Result<()> {
    let value = json!({"aliases": aliases});
    write_json(&net_dir(state_dir).join("aliases.json"), &value)
}

/// Insert or replace an alias (auto-mount: `mounted = true`).
pub fn upsert_alias(state_dir: &Path, alias: &str, node: &str, addr: &str) -> Result<()> {
    let mut aliases = load_aliases(state_dir)?;
    aliases.retain(|entry| entry.alias != alias);
    aliases.push(Alias {
        alias: alias.to_string(),
        node: node.to_string(),
        addr: addr.to_string(),
        mounted: true,
    });
    save_aliases(state_dir, &aliases)
}

/// Rename an alias (`codex net alias <node> <name>`).
pub fn rename_alias(state_dir: &Path, node: &str, name: &str) -> Result<Option<Alias>> {
    let mut aliases = load_aliases(state_dir)?;
    let Some(index) = aliases
        .iter()
        .position(|entry| entry.node == node || entry.alias == node)
    else {
        return Ok(None);
    };
    let node_id = aliases[index].node.clone();
    aliases.retain(|other| other.alias != name || other.node == node_id);
    let mut updated = None;
    for entry in &mut aliases {
        if entry.node == node_id {
            entry.alias = name.to_string();
            updated = Some(entry.clone());
        }
    }
    save_aliases(state_dir, &aliases)?;
    Ok(updated)
}

/// Hide an alias locally (`codex net unmount <alias>`).
pub fn unmount_alias(state_dir: &Path, alias: &str) -> Result<bool> {
    let mut aliases = load_aliases(state_dir)?;
    let mut changed = false;
    for entry in &mut aliases {
        if entry.alias == alias && entry.mounted {
            entry.mounted = false;
            changed = true;
        }
    }
    if changed {
        save_aliases(state_dir, &aliases)?;
    }
    Ok(changed)
}

/// Load the pending invites.
pub fn load_invites(state_dir: &Path) -> Result<Vec<SignedInvite>> {
    let Some(value) = read_json(&net_dir(state_dir).join("invites.json"))? else {
        return Ok(Vec::new());
    };
    let mut invites = Vec::new();
    if let Some(items) = value["invites"].as_array() {
        for item in items {
            invites.push(SignedInvite::from_json(item)?);
        }
    }
    Ok(invites)
}

/// Save the pending invites.
pub fn save_invites(state_dir: &Path, invites: &[SignedInvite]) -> Result<()> {
    let value = json!({"invites": invites.iter().map(SignedInvite::to_json).collect::<Vec<_>>()});
    write_json(&net_dir(state_dir).join("invites.json"), &value)
}

/// Load the config store the node gate serves (dotted path → JSON value).
pub fn load_config_store(
    state_dir: &Path,
) -> Result<std::collections::BTreeMap<String, JsonValue>> {
    let Some(value) = read_json(&net_dir(state_dir).join("config.json"))? else {
        return Ok(Default::default());
    };
    let mut store = std::collections::BTreeMap::new();
    if let Some(map) = value.as_object() {
        for (key, item) in map {
            store.insert(key.clone(), item.clone());
        }
    }
    Ok(store)
}

/// Save the config store.
pub fn save_config_store(
    state_dir: &Path,
    store: &std::collections::BTreeMap<String, JsonValue>,
) -> Result<()> {
    let map: serde_json::Map<String, JsonValue> =
        store.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
    write_json(
        &net_dir(state_dir).join("config.json"),
        &JsonValue::Object(map),
    )
}

/// The audit log path.
pub fn audit_path(state_dir: &Path) -> PathBuf {
    net_dir(state_dir).join("audit.jsonl")
}

/// Record which transport this node serves on (`loopback` or `iroh`, with the ticket when iroh).
pub fn save_transport(
    state_dir: &Path,
    transport: &str,
    ticket: Option<&str>,
    local_only: bool,
) -> Result<()> {
    let path = net_dir(state_dir).join("transport.json");
    std::fs::create_dir_all(net_dir(state_dir))
        .map_err(|error| NetError::State(error.to_string()))?;
    let value = serde_json::json!({
        "transport": transport,
        "ticket": ticket,
        "local_only": local_only,
    });
    std::fs::write(
        &path,
        serde_json::to_string_pretty(&value).unwrap_or_default(),
    )
    .map_err(|error| NetError::State(error.to_string()))
}

/// The transport record of `state_dir`, when this node served at least once.
pub fn load_transport(state_dir: &Path) -> Option<serde_json::Value> {
    let text = std::fs::read_to_string(net_dir(state_dir).join("transport.json")).ok()?;
    serde_json::from_str(&text).ok()
}
