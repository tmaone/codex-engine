//! `codex net …` — the codex network foundation (M9.0-A; ORD-156; §37.1–§37.4).

use codex_netnode::backend::RemoteBackend;
use codex_netnode::catalog::Catalog;
use codex_netnode::client::{NodeClient, Reply};
use codex_netnode::grants::{AuditLog, Grant, load_peer_grants, save_peer_grants};
use codex_netnode::identity::{network_id, short_id_of};
use codex_netnode::invite::SignedInvite;
use codex_netnode::roster::{Event, Log, Op, SignedEvent};
use codex_netnode::server::now;
use codex_netnode::state::{
    self, NodeMeta, load_aliases, load_invites, load_key, load_log, load_meta, rename_alias,
    save_invites, save_log, save_meta, unmount_alias, upsert_alias,
};
use codex_proto::{CodexError, ErrorCode, ErrorPayload};
use serde_json::{Value as JsonValue, json};

fn validation(message: impl Into<String>) -> CodexError {
    CodexError::Coded(ErrorPayload::new(ErrorCode::Validation, message.into()))
}

fn render(value: &JsonValue, json: bool) -> Result<String, CodexError> {
    if json {
        serde_json::to_string_pretty(value)
            .map_err(|error| validation(format!("cannot serialize: {error}")))
    } else {
        Ok(format!(
            "{}\n",
            serde_json::to_string_pretty(value).unwrap_or_default()
        ))
    }
}

fn node_name(state_dir: &std::path::Path) -> String {
    std::env::var("CODEX_NODE_NAME")
        .ok()
        .filter(|name| !name.is_empty())
        .or_else(|| load_meta(state_dir).ok().flatten().map(|meta| meta.name))
        .unwrap_or_else(|| "node".to_string())
}

fn catalog_for(state_dir: &std::path::Path) -> Result<Catalog, CodexError> {
    let key = load_key(state_dir, true)
        .map_err(|error| validation(error.to_string()))?
        .ok_or_else(|| validation("no node key"))?;
    let network = load_meta(state_dir)
        .ok()
        .flatten()
        .map(|meta| meta.network_id)
        .unwrap_or_default();
    Ok(Catalog::build(&key, &network))
}

/// Run `codex net …`.
pub(crate) fn run_net(cmd: crate::cli::NetCommand) -> Result<String, CodexError> {
    use crate::cli::{NetCommand, NetConfigCommand};
    let state_dir = state::default_state_dir();
    match cmd {
        NetCommand::Init { name, node, json } => {
            let key = load_key(&state_dir, true)
                .map_err(|error| validation(error.to_string()))?
                .ok_or_else(|| validation("no node key"))?;
            let node_id = key.node_id();
            let network_id = network_id(&name, &key.public());
            let mut log = load_log(&state_dir).map_err(|error| validation(error.to_string()))?;
            if log.is_empty() {
                let event = Event {
                    network: network_id.clone(),
                    epoch: 1,
                    author: node_id.clone(),
                    seq: 1,
                    op: Op::Add {
                        node: node_id.clone(),
                        invite: "genesis".to_string(),
                        roles: vec!["coordinator".to_string()],
                    },
                };
                let signed = SignedEvent::sign(&key, event)
                    .map_err(|error| validation(error.to_string()))?;
                log.insert(signed)
                    .map_err(|error| validation(error.to_string()))?;
                save_log(&state_dir, &log).map_err(|error| validation(error.to_string()))?;
            }
            let meta = NodeMeta {
                name: node.unwrap_or_else(|| node_name(&state_dir)),
                network: name.clone(),
                network_id: network_id.clone(),
                node_id: node_id.clone(),
            };
            save_meta(&state_dir, &meta).map_err(|error| validation(error.to_string()))?;
            let summary = json!({
                "network": name,
                "network_id": network_id,
                "node": node_id,
                "short": short_id_of(&node_id),
                "epoch": log.epoch(),
                "roles": ["coordinator"],
            });
            render(&summary, json)
        }
        NetCommand::Invite { roles, ttl, json } => {
            let key = load_key(&state_dir, false)
                .map_err(|error| validation(error.to_string()))?
                .ok_or_else(|| {
                    validation("no node key: run `codex net init --name <network>` first")
                })?;
            let meta = load_meta(&state_dir)
                .map_err(|error| validation(error.to_string()))?
                .ok_or_else(|| {
                    validation("no node meta: run `codex net init --name <network>` first")
                })?;
            let log = load_log(&state_dir).map_err(|error| validation(error.to_string()))?;
            let state = log.state();
            if !state.may_invite(&key.node_id()) {
                return Err(validation(format!(
                    "this node may not invite under the roster policy `{}`",
                    state.invite_policy
                )));
            }
            let role_list: Vec<String> = roles
                .split(',')
                .map(|role| role.trim().to_string())
                .filter(|role| !role.is_empty())
                .collect();
            let signed = SignedInvite::create(
                &key,
                &meta.network_id,
                role_list,
                log.next_epoch(),
                ttl,
                now(),
            )
            .map_err(|error| validation(error.to_string()))?;
            let mut invites =
                load_invites(&state_dir).map_err(|error| validation(error.to_string()))?;
            invites.push(signed.clone());
            save_invites(&state_dir, &invites).map_err(|error| validation(error.to_string()))?;
            let summary = signed.to_json();
            if json {
                render(&summary, true)
            } else {
                Ok(format!(
                    "invite code: {}\n  invite id: {}\n  roles: {}\n  expires_at: {}\n",
                    summary["code"].as_str().unwrap_or(""),
                    summary["id"].as_str().unwrap_or(""),
                    summary["roles"],
                    summary["expires_at"],
                ))
            }
        }
        NetCommand::Join {
            code,
            peer,
            alias,
            name,
            json,
        } => {
            let key = load_key(&state_dir, true)
                .map_err(|error| validation(error.to_string()))?
                .ok_or_else(|| validation("no node key"))?;
            let catalog = Catalog::build(
                &key,
                &state::load_meta(&state_dir)
                    .ok()
                    .flatten()
                    .map(|m| m.network_id)
                    .unwrap_or_default(),
            );
            let mut client = NodeClient::connect(&peer, &key, &catalog)
                .map_err(|error| validation(format!("cannot reach {peer}: {error}")))?;
            let reply = client
                .join(&code, &key)
                .map_err(|error| validation(error.to_string()))?;
            match reply {
                Reply::Value(message) if message.op == "JOINED" => {
                    let Some(codex_netnode::drisl::Value::Array(events)) =
                        message.get("events").cloned()
                    else {
                        return Err(validation("JOINED carried no roster events"));
                    };
                    let incoming =
                        Log::from_values(&events).map_err(|error| validation(error.to_string()))?;
                    let mut log =
                        load_log(&state_dir).map_err(|error| validation(error.to_string()))?;
                    log.merge(&incoming)
                        .map_err(|error| validation(error.to_string()))?;
                    save_log(&state_dir, &log).map_err(|error| validation(error.to_string()))?;
                    let state = log.state();
                    let network_name = state
                        .network
                        .split(':')
                        .next()
                        .unwrap_or("network")
                        .to_string();
                    let meta = NodeMeta {
                        name: name.unwrap_or_else(|| node_name(&state_dir)),
                        network: network_name,
                        network_id: state.network.clone(),
                        node_id: key.node_id(),
                    };
                    save_meta(&state_dir, &meta).map_err(|error| validation(error.to_string()))?;
                    let alias_name = alias.unwrap_or_else(|| short_id_of(&client.peer));
                    upsert_alias(&state_dir, &alias_name, &client.peer, &peer)
                        .map_err(|error| validation(error.to_string()))?;
                    let summary = json!({
                        "node": key.node_id(),
                        "short": short_id_of(&key.node_id()),
                        "network": meta.network,
                        "network_id": state.network,
                        "epoch": state.epoch,
                        "members": state.members.len(),
                        "alias": alias_name,
                        "peer": client.peer,
                        "addr": peer,
                    });
                    render(&summary, json)
                }
                Reply::Value(message) => {
                    Err(validation(format!("unexpected reply `{}`", message.op)))
                }
                Reply::Error { code, message } => {
                    Err(validation(format!("join refused: {code}: {message}")))
                }
            }
        }
        NetCommand::Serve { addr, port_file } => {
            codex_netnode::serve(&state_dir, &addr, port_file.as_deref())
                .map_err(|error| validation(error.to_string()))?;
            Ok(String::new())
        }
        NetCommand::Alias { node, name, json } => {
            let renamed = rename_alias(&state_dir, &node, &name)
                .map_err(|error| validation(error.to_string()))?;
            match renamed {
                Some(alias) => render(
                    &json!({"alias": alias.alias, "node": alias.node, "addr": alias.addr}),
                    json,
                ),
                None => Err(CodexError::NotFound {
                    path: format!("node.{node}"),
                    candidates: load_aliases(&state_dir)
                        .map(|aliases| aliases.into_iter().map(|a| a.alias).collect())
                        .unwrap_or_default(),
                }),
            }
        }
        NetCommand::Unmount { alias } => {
            let changed =
                unmount_alias(&state_dir, &alias).map_err(|error| validation(error.to_string()))?;
            Ok(if changed {
                format!("unmounted {alias}")
            } else {
                format!("{alias} was not mounted")
            })
        }
        NetCommand::Remotes { json } => {
            let aliases =
                load_aliases(&state_dir).map_err(|error| validation(error.to_string()))?;
            if json {
                render(&json!({"aliases": aliases}), true)
            } else {
                let mut out = String::new();
                for alias in aliases {
                    out.push_str(&format!(
                        "{} → {} at {}{}\n",
                        alias.alias,
                        short_id_of(&alias.node),
                        alias.addr,
                        if alias.mounted { "" } else { " (unmounted)" }
                    ));
                }
                if out.is_empty() {
                    out.push_str("no remotes\n");
                }
                Ok(out)
            }
        }
        NetCommand::Caps { peer, json } => match peer {
            None => {
                let catalog = catalog_for(&state_dir)?;
                if json {
                    render(&catalog.to_json(), true)
                } else {
                    let mut out = format!(
                        "catalog of {} ({}, digest {})\n",
                        catalog.node, catalog.network, catalog.digest
                    );
                    for descriptor in &catalog.descriptors {
                        out.push_str(&format!(
                            "  {} [{}] scope={} constraints={} state={}\n",
                            descriptor.id,
                            descriptor.kind,
                            descriptor.scope,
                            descriptor.constraints.join(","),
                            descriptor.state
                        ));
                    }
                    Ok(out)
                }
            }
            Some(alias_name) => {
                let aliases =
                    load_aliases(&state_dir).map_err(|error| validation(error.to_string()))?;
                let alias = aliases
                    .iter()
                    .find(|entry| entry.alias == alias_name)
                    .ok_or_else(|| CodexError::NotFound {
                        path: format!("node.{alias_name}"),
                        candidates: aliases.iter().map(|a| a.alias.clone()).collect(),
                    })?;
                let key = load_key(&state_dir, true)
                    .map_err(|error| validation(error.to_string()))?
                    .ok_or_else(|| validation("no node key"))?;
                let catalog = catalog_for(&state_dir)?;
                let mut client =
                    NodeClient::connect(&alias.addr, &key, &catalog).map_err(|error| {
                        validation(format!("{} is unavailable: {error}", alias.addr))
                    })?;
                let remote = client
                    .caps()
                    .map_err(|error| validation(error.to_string()))?;
                let mut value = remote.to_json();
                value["verified"] = json!(true);
                render(&value, json)
            }
        },
        NetCommand::Config { command } => {
            let mut store = state::load_config_store(&state_dir)
                .map_err(|error| validation(error.to_string()))?;
            match command {
                NetConfigCommand::Set { path, value, json } => {
                    let parsed: JsonValue =
                        serde_json::from_str(&value).unwrap_or(JsonValue::String(value.clone()));
                    store.insert(path.clone(), parsed);
                    state::save_config_store(&state_dir, &store)
                        .map_err(|error| validation(error.to_string()))?;
                    render(&json!({"path": path, "value": store.get(&path)}), json)
                }
                NetConfigCommand::Get { path, json } => match store.get(&path) {
                    Some(value) => render(value, json),
                    None => Err(CodexError::NotFound {
                        path: format!("config.{path}"),
                        candidates: store.keys().cloned().collect(),
                    }),
                },
                NetConfigCommand::List { json } => render(&json!(store), json),
            }
        }
        NetCommand::Grant {
            node,
            capability,
            roots,
            user,
            confirm,
            expires,
            json,
        } => {
            let mut grants = load_peer_grants(&state_dir, &node)
                .map_err(|error| validation(error.to_string()))?;
            grants.grants.push(Grant {
                capability,
                roots,
                user,
                confirm,
                expires,
            });
            let path = save_peer_grants(&state_dir, &node, &grants)
                .map_err(|error| validation(error.to_string()))?;
            render(
                &json!({"peer": node, "grants": grants.grants.len(), "file": path.to_string_lossy()}),
                json,
            )
        }
        NetCommand::Audit { json, tail } => {
            let audit = AuditLog::open(&state::audit_path(&state_dir))
                .map_err(|error| validation(error.to_string()))?;
            render(&audit.to_json(tail), json)
        }
        NetCommand::Set {
            alias,
            path,
            value,
            json,
        } => {
            let backend = RemoteBackend::new(&state_dir);
            let parts: Vec<String> = path.split('.').map(str::to_string).collect();
            let parsed: JsonValue =
                serde_json::from_str(&value).unwrap_or(JsonValue::String(value.clone()));
            let answer = backend.write_value(&alias, &parts, &parsed)?;
            render(
                &json!({"alias": alias, "path": path, "value": answer}),
                json,
            )
        }
        NetCommand::Get { alias, path, json } => {
            let backend = RemoteBackend::new(&state_dir);
            let parts: Vec<String> = path.split('.').map(str::to_string).collect();
            let answer = codex_graph::NodeBackend::resolve(&backend, &alias, &parts)
                .map_err(|error| validation(error.to_string()))?;
            render(&answer.value.to_json(), json)
        }
        NetCommand::Sync { addr, json } => {
            let key = load_key(&state_dir, true)
                .map_err(|error| validation(error.to_string()))?
                .ok_or_else(|| validation("no node key"))?;
            let catalog = catalog_for(&state_dir)?;
            let mut client = NodeClient::connect(&addr, &key, &catalog)
                .map_err(|error| validation(format!("cannot reach {addr}: {error}")))?;
            let mut log = load_log(&state_dir).map_err(|error| validation(error.to_string()))?;
            let local: Vec<codex_netnode::Value> = log.to_values();
            let remote_events = client
                .roster_put(&local)
                .map_err(|error| validation(error.to_string()))?;
            let incoming =
                Log::from_values(&remote_events).map_err(|error| validation(error.to_string()))?;
            let added = log
                .merge(&incoming)
                .map_err(|error| validation(error.to_string()))?;
            save_log(&state_dir, &log).map_err(|error| validation(error.to_string()))?;
            let state = log.state();
            render(
                &json!({
                    "peer": addr,
                    "added": added,
                    "epoch": state.epoch,
                    "members": state.members.len(),
                    "events": log.len(),
                }),
                json,
            )
        }
        NetCommand::Status { json } => {
            let meta = load_meta(&state_dir).map_err(|error| validation(error.to_string()))?;
            let log = load_log(&state_dir).map_err(|error| validation(error.to_string()))?;
            let state = log.state();
            let aliases =
                load_aliases(&state_dir).map_err(|error| validation(error.to_string()))?;
            let summary = json!({
                "meta": meta,
                "epoch": state.epoch,
                "events": log.len(),
                "members": state.members.len(),
                "invite_policy": state.invite_policy,
                "roster": state.to_json(),
                "aliases": aliases,
            });
            render(&summary, json)
        }
    }
}
