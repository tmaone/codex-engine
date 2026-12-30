//! `codex net …` — the codex network foundation (M9.0-A; ORD-156; §37.1–§37.4).

use codex_netnode::backend::RemoteBackend;
use codex_netnode::bundle::Bundle;
use codex_netnode::catalog::Catalog;
use codex_netnode::client::{NodeClient, Reply};
use codex_netnode::grants::{AuditLog, Decision, Grant, load_peer_grants, save_peer_grants};
use codex_netnode::identity::{network_id, short_id_of};
use codex_netnode::invite::SignedInvite;
use codex_netnode::model;
use codex_netnode::roster::{Event, Log, Op, SignedEvent};
use codex_netnode::script::{self, Stmt};
use codex_netnode::server::now;
use codex_netnode::share::{self, HistoryEntry, Share};
use codex_netnode::state::load_aliases as load_alias_table;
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
    use crate::cli::{
        NetBundleCommand, NetCommand, NetConfigCommand, NetJobCommand, NetModelCommand,
        NetShareCommand,
    };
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
        NetCommand::Peer {
            alias,
            node,
            addr,
            json,
        } => {
            upsert_alias(&state_dir, &alias, &node, &addr)
                .map_err(|error| validation(error.to_string()))?;
            render(
                &json!({"alias": alias, "node": node, "addr": addr, "mounted": true}),
                json,
            )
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
            classes,
            max_concurrent,
            ctx_max,
            allow_remote_context,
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
                classes,
                max_concurrent: max_concurrent.unwrap_or(0),
                ctx_max: ctx_max.unwrap_or(0),
                allow_remote_context,
            });
            let path = save_peer_grants(&state_dir, &node, &grants)
                .map_err(|error| validation(error.to_string()))?;
            render(
                &json!({"peer": node, "grants": grants.grants.len(), "file": path.to_string_lossy()}),
                json,
            )
        }
        NetCommand::Audit { json, tail } => {
            let audit_in = AuditLog::open(&state::audit_path(&state_dir))
                .map_err(|error| validation(error.to_string()))?;
            let audit_out = AuditLog::open(&state::audit_out_path(&state_dir))
                .map_err(|error| validation(error.to_string()))?;
            let in_json = audit_in.to_json(tail);
            let out_json = audit_out.to_json(tail);
            let verified = in_json["verified"] == true && out_json["verified"] == true;
            let mut records = Vec::new();
            for source in [&in_json, &out_json] {
                if let Some(items) = source["records"].as_array() {
                    records.extend(items.iter().cloned());
                }
            }
            render(
                &json!({
                    "verified": verified,
                    "count": records.len(),
                    "in": {"count": in_json["count"], "verified": in_json["verified"]},
                    "out": {"count": out_json["count"], "verified": out_json["verified"]},
                    "records": records,
                }),
                json,
            )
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
        NetCommand::Dispatch {
            peer,
            script: script_text,
            overlay,
            json,
        } => {
            let overlay_value = overlay_json(&overlay);
            if peer == "local" {
                let result = dispatch_local(&state_dir, &script_text, &overlay_value)?;
                render(&result, json)
            } else {
                let (mut client, alias) = connect_to(&state_dir, &peer)?;
                let reply = client
                    .dispatch(
                        &script_text,
                        &codex_netnode::Value::from_json(&overlay_value),
                    )
                    .map_err(|error| validation(error.to_string()))?;
                match reply {
                    Reply::Value(message) => {
                        let result: JsonValue =
                            serde_json::from_str(message.text("result").unwrap_or("{}"))
                                .unwrap_or(JsonValue::Null);
                        if !result["error"].is_null() {
                            let code = result["error"]["code"].as_str().unwrap_or("E_EXEC");
                            let message = result["error"]["message"]
                                .as_str()
                                .unwrap_or("")
                                .to_string();
                            audit_out(
                                &state_dir,
                                &alias.node,
                                "dispatch",
                                "DISPATCH",
                                "script",
                                &Decision::Deny(message.clone()),
                            );
                            return Err(validation(format!("{code}: {message}")));
                        }
                        audit_out(
                            &state_dir,
                            &alias.node,
                            "dispatch",
                            "DISPATCH",
                            "script",
                            &Decision::Allow,
                        );
                        render(&result, json)
                    }
                    Reply::Error { code, message } => {
                        audit_out(
                            &state_dir,
                            &alias.node,
                            "dispatch",
                            "DISPATCH",
                            "script",
                            &Decision::Deny(message.clone()),
                        );
                        Err(validation(format!("{code}: {message}")))
                    }
                }
            }
        }
        NetCommand::Model { command } => match command {
            NetModelCommand::Caps { alias, json } => match alias {
                None => render(&model::caps_json(), json),
                Some(name) => {
                    let (mut client, _alias) = connect_to(&state_dir, &name)?;
                    let caps = client
                        .model_caps()
                        .map_err(|error| validation(error.to_string()))?;
                    render(&caps, json)
                }
            },
            NetModelCommand::Infer {
                prompt,
                slot,
                alias,
                max_tokens,
                context,
                json,
            } => {
                let alias_name = match alias {
                    Some(name) => name,
                    None => {
                        let store = state::load_config_store(&state_dir)
                            .map_err(|error| validation(error.to_string()))?;
                        let binding = store
                            .get(&format!("models.{slot}.default"))
                            .and_then(|value| value.as_str().map(str::to_string))
                            .ok_or_else(|| {
                                validation(format!("no local binding models.{slot}.default"))
                            })?;
                        binding
                            .strip_prefix("node.")
                            .and_then(|rest| rest.split('.').next())
                            .map(str::to_string)
                            .ok_or_else(|| {
                                validation(format!(
                                    "binding `{binding}` is not node.<alias>.<rest>"
                                ))
                            })?
                    }
                };
                let context_text = context.unwrap_or_default();
                let (mut client, target) = connect_to(&state_dir, &alias_name)?;
                let reply = client
                    .model_infer(&slot, &prompt, max_tokens, &context_text)
                    .map_err(|error| validation(error.to_string()))?;
                match reply {
                    Reply::Value(message) => {
                        audit_out(
                            &state_dir,
                            &target.node,
                            "models.infer",
                            "MODEL_INFER",
                            &slot,
                            &Decision::Allow,
                        );
                        render(&reply_value(&message), json)
                    }
                    Reply::Error { code, message } => {
                        audit_out(
                            &state_dir,
                            &target.node,
                            "models.infer",
                            "MODEL_INFER",
                            &slot,
                            &Decision::Deny(message.clone()),
                        );
                        Err(validation(format!("{code}: {message}")))
                    }
                }
            }
        },
        NetCommand::Share { command } => match command {
            NetShareCommand::Create {
                name,
                path,
                mode,
                visibility,
                member,
                mirror,
                json,
            } => {
                let root = std::path::PathBuf::from(&path);
                std::fs::create_dir_all(&root).map_err(|error| validation(error.to_string()))?;
                let files = share::scan(&root, &["*.tmp".to_string()])
                    .map_err(|error| validation(error.to_string()))?;
                let key = share::new_key().map_err(|error| validation(error.to_string()))?;
                let share_object = Share {
                    name: name.clone(),
                    kind: "files".to_string(),
                    mode,
                    visibility,
                    members: member,
                    mirrors: mirror,
                    path: root.to_string_lossy().to_string(),
                    base: files
                        .iter()
                        .map(|(path, entry)| (path.clone(), entry.hash.clone()))
                        .collect(),
                    files,
                    epoch: 1,
                    history: vec![HistoryEntry {
                        epoch: 1,
                        at: now(),
                        by: node_short(&state_dir)?,
                        summary: "created".to_string(),
                    }],
                    conflicts: Vec::new(),
                    ignore: vec!["*.tmp".to_string()],
                    versioning: "keep-conflicts".to_string(),
                    key,
                    tombstones: std::collections::BTreeMap::new(),
                };
                share::save_share(&state_dir, &share_object)
                    .map_err(|error| validation(error.to_string()))?;
                seed_local_blobs(&state_dir, &share_object, &root)?;
                render(&share_object.to_json(), json)
            }
            NetShareCommand::AddMember { name, node } => {
                let mut share_object = load_share_or_err(&state_dir, &name)?;
                if !share_object.members.contains(&node) {
                    share_object.members.push(node.clone());
                }
                share::save_share(&state_dir, &share_object)
                    .map_err(|error| validation(error.to_string()))?;
                Ok(format!(
                    "{name}: member {node} added ({} members)\n",
                    share_object.members.len()
                ))
            }
            NetShareCommand::AddMirror { name, node } => {
                let mut share_object = load_share_or_err(&state_dir, &name)?;
                if !share_object.mirrors.contains(&node) {
                    share_object.mirrors.push(node.clone());
                }
                share::save_share(&state_dir, &share_object)
                    .map_err(|error| validation(error.to_string()))?;
                Ok(format!(
                    "{name}: mirror {node} added ({} mirrors)\n",
                    share_object.mirrors.len()
                ))
            }
            NetShareCommand::List { json } => {
                let names = share::list_shares(&state_dir)
                    .map_err(|error| validation(error.to_string()))?;
                if json {
                    render(&json!({"shares": names}), true)
                } else {
                    Ok(if names.is_empty() {
                        "no shares\n".to_string()
                    } else {
                        format!("{}\n", names.join("\n"))
                    })
                }
            }
            NetShareCommand::Info { name, json } => {
                let share_object = load_share_or_err(&state_dir, &name)?;
                render(&share_object.to_json(), json)
            }
            NetShareCommand::Join {
                name,
                from,
                path,
                mirror,
                json,
            } => {
                let (mut client, alias) = connect_to(&state_dir, &from)?;
                let message = reply_or_error(
                    client
                        .share_get(&name)
                        .map_err(|error| validation(error.to_string()))?,
                    "share get",
                )?;
                let manifest: JsonValue =
                    serde_json::from_str(message.text("manifest").unwrap_or("{}"))
                        .map_err(|error| validation(error.to_string()))?;
                let key = manifest["key"].as_str().unwrap_or("").to_string();
                let confidential = manifest["confidential"].as_bool().unwrap_or(false);
                let root = std::path::PathBuf::from(&path);
                std::fs::create_dir_all(&root).map_err(|error| validation(error.to_string()))?;
                let entries = share::manifest_entries(&manifest);
                let mut files = std::collections::BTreeMap::new();
                let mut base = std::collections::BTreeMap::new();
                let mut blocks = 0usize;
                let mut bytes_total = 0usize;
                for entry in &entries {
                    let mut bytes = Vec::new();
                    for block in &entry.blocks {
                        let plain = fetch_block(&mut client, block, &key, confidential)?;
                        bytes.extend_from_slice(&plain);
                        blocks += 1;
                    }
                    if share::root_of(&bytes) != entry.hash {
                        return Err(validation(format!(
                            "`{}` does not match its root",
                            entry.path
                        )));
                    }
                    let target = root.join(&entry.path);
                    if let Some(parent) = target.parent() {
                        std::fs::create_dir_all(parent)
                            .map_err(|error| validation(error.to_string()))?;
                    }
                    std::fs::write(&target, &bytes)
                        .map_err(|error| validation(error.to_string()))?;
                    bytes_total += bytes.len();
                    base.insert(entry.path.clone(), entry.hash.clone());
                    files.insert(entry.path.clone(), entry.clone());
                }
                let strings = |key: &str| -> Vec<String> {
                    manifest[key]
                        .as_array()
                        .map(|items| {
                            items
                                .iter()
                                .filter_map(|item| item.as_str().map(str::to_string))
                                .collect()
                        })
                        .unwrap_or_default()
                };
                let share_object = Share {
                    name: name.clone(),
                    kind: manifest["kind"].as_str().unwrap_or("files").to_string(),
                    mode: manifest["mode"].as_str().unwrap_or("sync").to_string(),
                    visibility: manifest["visibility"]
                        .as_str()
                        .unwrap_or("private")
                        .to_string(),
                    members: strings("members"),
                    mirrors: strings("mirrors"),
                    path: root.to_string_lossy().to_string(),
                    files,
                    epoch: manifest["epoch"].as_u64().unwrap_or(1),
                    history: Vec::new(),
                    conflicts: Vec::new(),
                    ignore: Vec::new(),
                    versioning: "keep-conflicts".to_string(),
                    key,
                    base,
                    tombstones: std::collections::BTreeMap::new(),
                };
                share::save_share(&state_dir, &share_object)
                    .map_err(|error| validation(error.to_string()))?;
                audit_out(
                    &state_dir,
                    &alias.node,
                    "share.read",
                    "SHARE_GET",
                    &name,
                    &Decision::Allow,
                );
                render(
                    &json!({
                        "name": name,
                        "path": share_object.path,
                        "files": entries.len(),
                        "blocks": blocks,
                        "bytes": bytes_total,
                        "mirror": mirror,
                        "epoch": share_object.epoch,
                        "confidential": confidential,
                    }),
                    json,
                )
            }
            NetShareCommand::Push { name, to, json } => {
                let mut share_object = load_share_or_err(&state_dir, &name)?;
                if !share_object.can_publish() {
                    return Err(validation(format!(
                        "mode `{}` does not publish local changes (upstream or sync does)",
                        share_object.mode
                    )));
                }
                let root = std::path::PathBuf::from(&share_object.path);
                let scanned = share::scan(&root, &share_object.ignore)
                    .map_err(|error| validation(error.to_string()))?;
                seed_local_blobs(&state_dir, &share_object, &root)?;
                let mut tombstones = share_object.tombstones.clone();
                for path in share_object.base.keys() {
                    if !scanned.contains_key(path) && !tombstones.contains_key(path) {
                        tombstones.insert(path.clone(), share_object.epoch + 1);
                    }
                }
                let mut manifest_share = share_object.clone();
                manifest_share.files = scanned.clone();
                manifest_share.tombstones = tombstones.clone();
                let manifest = share::manifest_json(&manifest_share, false);
                let (mut client, alias) = connect_to(&state_dir, &to)?;
                let message = reply_or_error(
                    client
                        .share_put(&manifest)
                        .map_err(|error| validation(error.to_string()))?,
                    "share put",
                )?;
                let value = reply_value(&message);
                let wanted: Vec<String> = value["wanted"]
                    .as_array()
                    .map(|items| {
                        items
                            .iter()
                            .filter_map(|item| item.as_str().map(str::to_string))
                            .collect()
                    })
                    .unwrap_or_default();
                let mut sent = 0usize;
                for block in &wanted {
                    for entry in scanned.values() {
                        if !entry.blocks.iter().any(|candidate| candidate == block) {
                            continue;
                        }
                        let bytes = std::fs::read(root.join(&entry.path))
                            .map_err(|error| validation(error.to_string()))?;
                        for chunk in bytes.chunks(share::BLOCK_SIZE) {
                            if share::block_id(chunk) == *block {
                                let payload = if share_object.confidential() {
                                    share::encrypt(&share_object.key, chunk)
                                        .map_err(|error| validation(error.to_string()))?
                                } else {
                                    chunk.to_vec()
                                };
                                reply_or_error(
                                    client
                                        .blob_put(block, payload)
                                        .map_err(|error| validation(error.to_string()))?,
                                    "blob put",
                                )?;
                                sent += 1;
                            }
                        }
                    }
                }
                for path in value["accepted"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|item| item.as_str())
                {
                    if let Some(entry) = scanned.get(path) {
                        share_object
                            .base
                            .insert(path.to_string(), entry.hash.clone());
                        share_object.files.insert(path.to_string(), entry.clone());
                    }
                }
                for path in tombstones.keys() {
                    share_object.base.remove(path);
                    share_object.files.remove(path);
                }
                share_object.tombstones = tombstones;
                share::bump(
                    &mut share_object,
                    &node_short(&state_dir)?,
                    &format!("push to {}", alias.alias),
                );
                share::save_share(&state_dir, &share_object)
                    .map_err(|error| validation(error.to_string()))?;
                audit_out(
                    &state_dir,
                    &alias.node,
                    "share.write",
                    "SHARE_PUT",
                    &name,
                    &Decision::Allow,
                );
                render(
                    &json!({
                        "share": name,
                        "to": alias.alias,
                        "accepted": value["accepted"],
                        "conflicts": value["conflicts"],
                        "wanted": wanted.len(),
                        "blocks_sent": sent,
                        "epoch": share_object.epoch,
                    }),
                    json,
                )
            }
            NetShareCommand::Pull { name, from, json } => {
                let mut share_object = load_share_or_err(&state_dir, &name)?;
                if !share_object.can_apply() {
                    return Err(validation(format!(
                        "mode `{}` does not apply remote changes (downstream or sync does)",
                        share_object.mode
                    )));
                }
                let (mut client, alias) = connect_to(&state_dir, &from)?;
                let message = reply_or_error(
                    client
                        .share_get(&name)
                        .map_err(|error| validation(error.to_string()))?,
                    "share get",
                )?;
                let manifest: JsonValue =
                    serde_json::from_str(message.text("manifest").unwrap_or("{}"))
                        .map_err(|error| validation(error.to_string()))?;
                let key = manifest["key"].as_str().unwrap_or("").to_string();
                if !key.is_empty() && share_object.key.is_empty() {
                    share_object.key = key.clone();
                }
                let confidential = share_object.confidential();
                let root = std::path::PathBuf::from(&share_object.path);
                std::fs::create_dir_all(&root).map_err(|error| validation(error.to_string()))?;
                let node = node_short(&state_dir)?;
                let epoch = share_object.epoch + 1;
                let mut applied = Vec::new();
                let mut conflicts: Vec<JsonValue> = Vec::new();
                let mut blocks = 0usize;
                for incoming in share::manifest_entries(&manifest) {
                    let local_now = share::hash_file(&root.join(&incoming.path))
                        .map_err(|error| validation(error.to_string()))?;
                    let local_hash = local_now.as_ref().map(|entry| entry.hash.clone());
                    let base = share_object.base.get(&incoming.path).cloned();
                    if local_hash.as_deref() == Some(incoming.hash.as_str()) {
                        share_object
                            .base
                            .insert(incoming.path.clone(), incoming.hash.clone());
                        share_object
                            .files
                            .insert(incoming.path.clone(), incoming.clone());
                        continue;
                    }
                    let local_changed = match (&local_hash, &base) {
                        (Some(local), Some(base)) => local != base,
                        (Some(_), None) => true,
                        (None, _) => false,
                    };
                    let remote_changed = match (&base, &incoming.hash) {
                        (Some(base), hash) => hash != base,
                        (None, _) => true,
                    };
                    if local_changed && !remote_changed {
                        continue;
                    }
                    if local_changed && remote_changed {
                        let copy = share::conflict_copy(&incoming.path, &node, epoch);
                        let copy_path = root.join(&copy);
                        if let Some(parent) = copy_path.parent() {
                            std::fs::create_dir_all(parent)
                                .map_err(|error| validation(error.to_string()))?;
                        }
                        std::fs::copy(root.join(&incoming.path), &copy_path)
                            .map_err(|error| validation(error.to_string()))?;
                        if let Some(mut entry) = share::hash_file(&copy_path)
                            .map_err(|error| validation(error.to_string()))?
                        {
                            entry.path = copy.clone();
                            share_object.base.insert(copy.clone(), entry.hash.clone());
                            share_object.files.insert(copy.clone(), entry);
                        }
                        share_object.conflicts.push(share::Conflict {
                            path: incoming.path.clone(),
                            copy: copy.clone(),
                            node: node.clone(),
                            epoch,
                        });
                        conflicts.push(json!({"path": incoming.path, "copy": copy, "node": node, "epoch": epoch}));
                    }
                    let mut bytes = Vec::new();
                    for block in &incoming.blocks {
                        let plain =
                            fetch_block(&mut client, block, &share_object.key, confidential)?;
                        bytes.extend_from_slice(&plain);
                        blocks += 1;
                    }
                    if share::root_of(&bytes) != incoming.hash {
                        return Err(validation(format!(
                            "`{}` does not match its root",
                            incoming.path
                        )));
                    }
                    let target = root.join(&incoming.path);
                    if let Some(parent) = target.parent() {
                        std::fs::create_dir_all(parent)
                            .map_err(|error| validation(error.to_string()))?;
                    }
                    std::fs::write(&target, &bytes)
                        .map_err(|error| validation(error.to_string()))?;
                    share_object
                        .base
                        .insert(incoming.path.clone(), incoming.hash.clone());
                    share_object
                        .files
                        .insert(incoming.path.clone(), incoming.clone());
                    applied.push(incoming.path);
                }
                if !applied.is_empty() || !conflicts.is_empty() {
                    share::bump(
                        &mut share_object,
                        &node,
                        &format!("pull from {}: {} file(s)", alias.alias, applied.len()),
                    );
                }
                share::save_share(&state_dir, &share_object)
                    .map_err(|error| validation(error.to_string()))?;
                let _ = seed_local_blobs(&state_dir, &share_object, &root);
                audit_out(
                    &state_dir,
                    &alias.node,
                    "share.read",
                    "SHARE_GET",
                    &name,
                    &Decision::Allow,
                );
                render(
                    &json!({
                        "share": name,
                        "from": alias.alias,
                        "applied": applied,
                        "conflicts": conflicts,
                        "blocks": blocks,
                        "epoch": share_object.epoch,
                    }),
                    json,
                )
            }
            NetShareCommand::Stash {
                name,
                relpath,
                to,
                json,
            } => {
                let share_object = load_share_or_err(&state_dir, &name)?;
                let data = std::fs::read(std::path::Path::new(&share_object.path).join(&relpath))
                    .map_err(|error| validation(error.to_string()))?;
                let (mut client, alias) = connect_to(&state_dir, &to)?;
                let ids = send_blocks(&mut client, &share_object, &data)?;
                let ciphertext = share_object.confidential();
                audit_out(
                    &state_dir,
                    &alias.node,
                    "blob.write",
                    "BLOB_PUT",
                    &ids.join(","),
                    &Decision::Allow,
                );
                render(
                    &json!({
                        "share": name,
                        "file": relpath,
                        "to": alias.alias,
                        "blobs": ids,
                        "ciphertext": ciphertext,
                        "plaintext_bytes": data.len(),
                    }),
                    json,
                )
            }
            NetShareCommand::FetchBlob {
                blob,
                share: name,
                from,
                json,
            } => {
                let share_object = load_share_or_err(&state_dir, &name)?;
                let (mut client, _alias) = connect_to(&state_dir, &from)?;
                let plain = fetch_block(
                    &mut client,
                    &blob,
                    &share_object.key,
                    share_object.confidential(),
                )?;
                render(
                    &json!({
                        "blob": blob,
                        "share": name,
                        "decrypted": share_object.confidential(),
                        "bytes": plain.len(),
                        "root": share::block_id(&plain),
                    }),
                    json,
                )
            }
        },
        NetCommand::Bundle { command } => match command {
            NetBundleCommand::Put {
                to,
                dir,
                entry,
                run,
                json,
            } => {
                let root = std::path::PathBuf::from(&dir);
                let id = root
                    .file_name()
                    .map(|name| name.to_string_lossy().to_string())
                    .unwrap_or_else(|| "bundle".to_string());
                let bundle = Bundle::from_dir(&id, &root, &entry)
                    .map_err(|error| validation(error.to_string()))?;
                let (mut client, alias) = connect_to(&state_dir, &to)?;
                reply_or_error(
                    client
                        .bundle_put(&bundle.to_json())
                        .map_err(|error| validation(error.to_string()))?,
                    "bundle put",
                )?;
                audit_out(
                    &state_dir,
                    &alias.node,
                    "bundle.write",
                    "BUNDLE_PUT",
                    &id,
                    &Decision::Allow,
                );
                if !run {
                    return render(
                        &json!({"bundle": id, "files": bundle.files.len(), "ran": false}),
                        json,
                    );
                }
                let script_text = format!("bundle {id} {entry}");
                let reply = client
                    .dispatch(&script_text, &codex_netnode::Value::from_json(&json!({})))
                    .map_err(|error| validation(error.to_string()))?;
                match reply {
                    Reply::Value(message) => {
                        let result: JsonValue =
                            serde_json::from_str(message.text("result").unwrap_or("{}"))
                                .unwrap_or(JsonValue::Null);
                        let decision = if result["error"].is_null() {
                            Decision::Allow
                        } else {
                            Decision::Deny(
                                result["error"]["message"]
                                    .as_str()
                                    .unwrap_or("")
                                    .to_string(),
                            )
                        };
                        audit_out(
                            &state_dir,
                            &alias.node,
                            "bundle.run",
                            "DISPATCH",
                            &id,
                            &decision,
                        );
                        render(
                            &json!({"bundle": id, "files": bundle.files.len(), "ran": true, "run": result}),
                            json,
                        )
                    }
                    Reply::Error { code, message } => Err(validation(format!("{code}: {message}"))),
                }
            }
            NetBundleCommand::Get { from, id, json } => {
                let (mut client, _alias) = connect_to(&state_dir, &from)?;
                let message = reply_or_error(
                    client
                        .bundle_get(&id)
                        .map_err(|error| validation(error.to_string()))?,
                    "bundle get",
                )?;
                let bundle: JsonValue =
                    serde_json::from_str(message.text("bundle").unwrap_or("{}"))
                        .unwrap_or(JsonValue::Null);
                render(&bundle, json)
            }
        },
        NetCommand::Job { command } => match command {
            NetJobCommand::Start {
                peer,
                script: script_text,
                json,
            } => {
                let (mut client, _alias) = connect_to(&state_dir, &peer)?;
                let message = reply_or_error(
                    client
                        .job_start(&script_text)
                        .map_err(|error| validation(error.to_string()))?,
                    "job start",
                )?;
                render(&reply_value(&message), json)
            }
            NetJobCommand::Status { peer, job, json } => {
                let (mut client, _alias) = connect_to(&state_dir, &peer)?;
                let message = reply_or_error(
                    client
                        .job_status(&job)
                        .map_err(|error| validation(error.to_string()))?,
                    "job status",
                )?;
                render(&reply_value(&message), json)
            }
            NetJobCommand::Cancel { peer, job, json } => {
                let (mut client, _alias) = connect_to(&state_dir, &peer)?;
                let message = reply_or_error(
                    client
                        .job_cancel(&job)
                        .map_err(|error| validation(error.to_string()))?,
                    "job cancel",
                )?;
                render(&reply_value(&message), json)
            }
        },
    }
}

fn alias_entry(
    state_dir: &std::path::Path,
    name: &str,
) -> Result<codex_netnode::state::Alias, CodexError> {
    let aliases = load_alias_table(state_dir).map_err(|error| validation(error.to_string()))?;
    let candidates: Vec<String> = aliases
        .iter()
        .filter(|entry| entry.mounted)
        .map(|entry| entry.alias.clone())
        .collect();
    aliases
        .into_iter()
        .find(|entry| entry.alias == name && entry.mounted)
        .ok_or_else(|| CodexError::NotFound {
            path: format!("node.{name}"),
            candidates,
        })
}

fn connect_to(
    state_dir: &std::path::Path,
    name: &str,
) -> Result<(NodeClient, codex_netnode::state::Alias), CodexError> {
    let alias = alias_entry(state_dir, name)?;
    let key = load_key(state_dir, true)
        .map_err(|error| validation(error.to_string()))?
        .ok_or_else(|| validation("no node key"))?;
    let catalog = Catalog::build(
        &key,
        &load_meta(state_dir)
            .ok()
            .flatten()
            .map(|meta| meta.network_id)
            .unwrap_or_default(),
    );
    let client = NodeClient::connect(&alias.addr, &key, &catalog)
        .map_err(|error| validation(format!("{} is unavailable: {error}", alias.addr)))?;
    Ok((client, alias))
}

fn audit_out(
    state_dir: &std::path::Path,
    principal: &str,
    capability: &str,
    op: &str,
    path: &str,
    decision: &Decision,
) {
    let epoch = load_log(state_dir)
        .map(|log| log.state().epoch)
        .unwrap_or(0);
    if let Ok(mut audit) = AuditLog::open(&codex_netnode::state::audit_out_path(state_dir)) {
        let _ = audit.append(
            "out",
            epoch,
            principal,
            capability,
            op,
            path,
            decision,
            now(),
        );
    }
}

fn overlay_json(overlays: &[String]) -> JsonValue {
    let mut map = serde_json::Map::new();
    for item in overlays {
        if let Some((key, value)) = item.split_once('=') {
            map.insert(key.to_string(), script::parse_value(value));
        }
    }
    JsonValue::Object(map)
}

fn reply_value(message: &codex_netnode::Message) -> JsonValue {
    message
        .get("value")
        .map(|value| value.to_json())
        .unwrap_or(JsonValue::Null)
}

fn reply_or_error(reply: Reply, what: &str) -> Result<codex_netnode::Message, CodexError> {
    match reply {
        Reply::Value(message) => Ok(message),
        Reply::Error { code, message } => Err(validation(format!("{what}: {code}: {message}"))),
    }
}

/// The local evaluator: forwards `node.<alias>.*` statements to the remote through the backend.
fn dispatch_local(
    state_dir: &std::path::Path,
    script_text: &str,
    overlay: &JsonValue,
) -> Result<JsonValue, CodexError> {
    let backend = RemoteBackend::new(state_dir);
    let mut value = JsonValue::Null;
    let mut log: Vec<String> = Vec::new();
    for line in script_text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        for statement in script::parse(trimmed).map_err(validation)? {
            match statement {
                Stmt::Get(path) => {
                    if let Some(key) = path.strip_prefix("overlay.") {
                        value = overlay.get(key).cloned().unwrap_or(JsonValue::Null);
                        log.push(format!("get {path} -> {value}"));
                        continue;
                    }
                    if let Some(rest) = path.strip_prefix("node.") {
                        let parts: Vec<String> = rest.split('.').map(str::to_string).collect();
                        let answer =
                            codex_graph::NodeBackend::resolve(&backend, &parts[0], &parts[1..])
                                .map_err(|error| validation(error.to_string()))?;
                        value = answer.value.to_json();
                        log.push(format!("get {path} -> {value}"));
                    } else {
                        let store = state::load_config_store(state_dir)
                            .map_err(|error| validation(error.to_string()))?;
                        value = store.get(&path).cloned().ok_or_else(|| {
                            validation(format!("no local config value at `{path}`"))
                        })?;
                    }
                }
                Stmt::Set { path, value: text } => {
                    let parsed = script::parse_value(&text);
                    let rest = path.strip_prefix("node.").ok_or_else(|| {
                        validation("local dispatch forwards `node.<alias>.*` writes only")
                    })?;
                    let parts: Vec<String> = rest.split('.').map(str::to_string).collect();
                    backend
                        .write_value(&parts[0], &parts[1..], &parsed)
                        .map_err(|error| validation(error.to_string()))?;
                    log.push(format!("set {path}"));
                }
                Stmt::Append { path, value: item } => {
                    let rest = path.strip_prefix("node.").ok_or_else(|| {
                        validation("local dispatch forwards `node.<alias>.*` writes only")
                    })?;
                    let parts: Vec<String> = rest.split('.').map(str::to_string).collect();
                    let current =
                        codex_graph::NodeBackend::resolve(&backend, &parts[0], &parts[1..])
                            .map(|answer| answer.value.to_json())
                            .unwrap_or(JsonValue::Null);
                    let mut list = match current {
                        JsonValue::Array(items) => items,
                        _ => Vec::new(),
                    };
                    list.push(JsonValue::String(item));
                    backend
                        .write_value(&parts[0], &parts[1..], &JsonValue::Array(list))
                        .map_err(|error| validation(error.to_string()))?;
                    log.push(format!("append {path}"));
                }
                other => {
                    return Err(validation(format!(
                        "local dispatch forwards get/set/append on node.<alias>.* only: {other:?}"
                    )));
                }
            }
        }
    }
    Ok(json!({"value": value, "log": log, "artifacts": [], "overlay": overlay}))
}

/// Fetch one block from a peer, decrypt when the share is confidential, verify its hash.
fn fetch_block(
    client: &mut NodeClient,
    block: &str,
    key: &str,
    confidential: bool,
) -> Result<Vec<u8>, CodexError> {
    let message = reply_or_error(
        client
            .blob_get(block)
            .map_err(|error| validation(error.to_string()))?,
        "blob",
    )?;
    let raw = message
        .get("value")
        .and_then(|value| value.get("data"))
        .and_then(|data| data.as_bytes())
        .unwrap_or(&[])
        .to_vec();
    let plain = if confidential {
        share::decrypt(key, &raw).map_err(|error| validation(error.to_string()))?
    } else {
        raw
    };
    if share::block_id(&plain) != block {
        return Err(validation(format!("block `{block}` does not verify")));
    }
    Ok(plain)
}

/// Send a file's blocks to a peer (encrypted when confidential); returns the blob ids sent.
fn send_blocks(
    client: &mut NodeClient,
    share_like: &Share,
    data: &[u8],
) -> Result<Vec<String>, CodexError> {
    let mut ids = Vec::new();
    for chunk in data.chunks(share::BLOCK_SIZE) {
        let id = share::block_id(chunk);
        let payload = if share_like.confidential() {
            share::encrypt(&share_like.key, chunk).map_err(|error| validation(error.to_string()))?
        } else {
            chunk.to_vec()
        };
        reply_or_error(
            client
                .blob_put(&id, payload)
                .map_err(|error| validation(error.to_string()))?,
            "blob put",
        )?;
        ids.push(id);
    }
    Ok(ids)
}

/// Keep this node's own blob store seeded with the share's blocks so it can serve them (encrypted
/// when the share is confidential).
fn seed_local_blobs(
    state_dir: &std::path::Path,
    share_object: &Share,
    root: &std::path::Path,
) -> Result<(), CodexError> {
    let scanned =
        share::scan(root, &share_object.ignore).map_err(|error| validation(error.to_string()))?;
    let dir = state_dir.join("net").join("blobs");
    std::fs::create_dir_all(&dir).map_err(|error| validation(error.to_string()))?;
    for entry in scanned.values() {
        let bytes =
            std::fs::read(root.join(&entry.path)).map_err(|error| validation(error.to_string()))?;
        for chunk in bytes.chunks(share::BLOCK_SIZE) {
            let id = share::block_id(chunk);
            let clean: String = id
                .chars()
                .map(|c| {
                    if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                        c
                    } else {
                        '_'
                    }
                })
                .collect();
            let path = dir.join(clean);
            if path.is_file() {
                continue;
            }
            let payload = if share_object.confidential() {
                share::encrypt(&share_object.key, chunk)
                    .map_err(|error| validation(error.to_string()))?
            } else {
                chunk.to_vec()
            };
            std::fs::write(&path, payload).map_err(|error| validation(error.to_string()))?;
        }
    }
    Ok(())
}

fn load_share_or_err(state_dir: &std::path::Path, name: &str) -> Result<Share, CodexError> {
    share::load_share(state_dir, name)
        .map_err(|error| validation(error.to_string()))?
        .ok_or_else(|| validation(format!("no share named `{name}` on this node")))
}

fn node_short(state_dir: &std::path::Path) -> Result<String, CodexError> {
    let key = load_key(state_dir, true)
        .map_err(|error| validation(error.to_string()))?
        .ok_or_else(|| validation("no node key"))?;
    Ok(codex_netnode::short_id_of(&key.node_id()))
}
