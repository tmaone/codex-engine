//! `codex net …` — the codex network foundation (M9.0-A; ORD-156; §37.1–§37.4).

use codex_client::cli::NetPeerCommand;
use codex_netnode::backend::RemoteBackend;
use codex_netnode::bundle::Bundle;
use codex_netnode::catalog::Catalog;
use codex_netnode::client::{NodeClient, Reply};
use codex_netnode::grants::{AuditLog, Decision, Grant, load_peer_grants, save_peer_grants};
use codex_netnode::identity::{NodeKey, network_id, short_id_of};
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
pub(crate) fn run_net(cmd: codex_client::cli::NetCommand) -> Result<String, CodexError> {
    use codex_client::cli::{
        MirrorCommand, NetBundleCommand, NetCommand, NetConfigCommand, NetHomeCommand,
        NetJobCommand, NetModelCommand, NetShareCommand,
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
            fresh_key,
            json,
        } => {
            let key = if fresh_key {
                // a removed node must re-join with a fresh key (reauth)
                let fresh = NodeKey::generate().map_err(|error| validation(error.to_string()))?;
                match codex_netnode::keystore::store(&state_dir, &fresh) {
                    Ok(()) => {}
                    Err(error) => {
                        eprintln!(
                            "warning: the OS credential store is unavailable ({error}); the fresh node key falls back to the 0600 file"
                        );
                        fresh
                            .save(&codex_netnode::identity::key_path(&state_dir))
                            .map_err(|error| validation(error.to_string()))?;
                    }
                }
                fresh
            } else {
                load_key(&state_dir, true)
                    .map_err(|error| validation(error.to_string()))?
                    .ok_or_else(|| validation("no node key"))?
            };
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
            // T187: the peer's roster (carried in HELLO) merges on connect — no `net sync` needed
            let _ = client.absorb_roster(&state_dir);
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
        NetCommand::Serve {
            addr,
            port_file,
            transport,
            no_relay,
        } => {
            match transport.as_str() {
                "iroh" => {
                    codex_netnode::serve_iroh(&state_dir, port_file.as_deref(), no_relay)
                        .map_err(|error| validation(error.to_string()))?;
                }
                "libp2p" => {
                    codex_netnode::serve_libp2p(&state_dir, port_file.as_deref())
                        .map_err(|error| validation(error.to_string()))?;
                }
                "loopback" => {
                    codex_netnode::serve(&state_dir, &addr, port_file.as_deref())
                        .map_err(|error| validation(error.to_string()))?;
                }
                other => {
                    return Err(validation(format!(
                        "unknown transport `{other}` (loopback, iroh, libp2p)"
                    )));
                }
            }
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
        NetCommand::Peer { command } => match command {
            NetPeerCommand::Add {
                network,
                node,
                grant,
                ask,
                json: print_json,
            } => {
                let (key, meta, mut log) = local_roster(&state_dir)?;
                let state = log.state();
                if !state.has_role(&key.node_id(), "coordinator") {
                    return Err(validation("only a coordinator may sign a peering record"));
                }
                if network.is_empty() || node.is_empty() {
                    return Err(validation(
                        "a peering record needs <network-id> and <node-id>",
                    ));
                }
                let signed = append_op(
                    &key,
                    &meta,
                    &mut log,
                    Op::Peering {
                        network: network.clone(),
                        node: node.clone(),
                        expose: grant.clone(),
                        ask: ask.clone(),
                    },
                )?;
                save_log(&state_dir, &log).map_err(|error| validation(error.to_string()))?;
                render(
                    &json!({
                        "network": network,
                        "node": node,
                        "expose": grant,
                        "ask": ask,
                        "record": signed.cid,
                        "epoch": log.state().epoch,
                    }),
                    print_json,
                )
            }
            NetPeerCommand::List { json: print_json } => {
                let (_key, _meta, log) = local_roster(&state_dir)?;
                let state = log.state();
                let peerings: Vec<JsonValue> = state
                    .peerings
                    .values()
                    .map(|peering| {
                        json!({
                            "network": peering.network,
                            "node": peering.node,
                            "expose": peering.expose,
                            "ask": peering.ask,
                            "record": peering.record,
                            "epoch": peering.epoch,
                        })
                    })
                    .collect();
                if print_json {
                    render(&json!({"peerings": peerings, "epoch": state.epoch}), true)
                } else if peerings.is_empty() {
                    Ok("no peering records\n".to_string())
                } else {
                    let mut out = String::new();
                    for peering in &peerings {
                        out.push_str(&format!(
                            "{}  node={}  expose={}  ask={}  record={}  epoch={}\n",
                            peering["network"].as_str().unwrap_or(""),
                            peering["node"].as_str().unwrap_or(""),
                            peering["expose"]
                                .as_array()
                                .map(|items| items
                                    .iter()
                                    .filter_map(JsonValue::as_str)
                                    .collect::<Vec<_>>()
                                    .join(","))
                                .unwrap_or_default(),
                            peering["ask"]
                                .as_array()
                                .map(|items| items
                                    .iter()
                                    .filter_map(JsonValue::as_str)
                                    .collect::<Vec<_>>()
                                    .join(","))
                                .unwrap_or_default(),
                            peering["record"].as_str().unwrap_or(""),
                            peering["epoch"].as_u64().unwrap_or(0),
                        ));
                    }
                    Ok(out)
                }
            }
            NetPeerCommand::Revoke {
                network,
                json: print_json,
            } => {
                let (key, meta, mut log) = local_roster(&state_dir)?;
                let state = log.state();
                if !state.has_role(&key.node_id(), "coordinator") {
                    return Err(validation("only a coordinator may revoke a peering record"));
                }
                if !state.peerings.contains_key(&network) {
                    return Err(validation(format!(
                        "no peering record with network `{network}`"
                    )));
                }
                let signed = append_op(
                    &key,
                    &meta,
                    &mut log,
                    Op::PeeringRevoke {
                        network: network.clone(),
                    },
                )?;
                save_log(&state_dir, &log).map_err(|error| validation(error.to_string()))?;
                render(
                    &json!({
                        "revoked": network,
                        "record": signed.cid,
                        "epoch": log.state().epoch,
                    }),
                    print_json,
                )
            }
            NetPeerCommand::Bind {
                alias,
                node,
                addr,
                json: print_json,
            } => {
                upsert_alias(&state_dir, &alias, &node, &addr)
                    .map_err(|error| validation(error.to_string()))?;
                render(
                    &json!({"alias": alias, "node": node, "addr": addr, "mounted": true}),
                    print_json,
                )
            }
        },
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
                let _ = client.absorb_roster(&state_dir);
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
            max_requests,
            window_secs,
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
                max_requests: max_requests.unwrap_or(0),
                window_secs: window_secs.unwrap_or(0),
                allow_remote_context,
                via: None,
                chain: Vec::new(),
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
        NetCommand::Remove { node, json } => {
            let (key, meta, mut log) = local_roster(&state_dir)?;
            let state = log.state();
            if !state.may_invite(&key.node_id()) {
                return Err(validation(format!(
                    "this node may not change the roster under the policy `{}`",
                    state.invite_policy
                )));
            }
            if !state.is_member(&node) {
                return Err(validation(format!(
                    "`{node}` is not a member of this network"
                )));
            }
            let signed = append_op(&key, &meta, &mut log, Op::Remove { node: node.clone() })?;
            save_log(&state_dir, &log).map_err(|error| validation(error.to_string()))?;
            let after = log.state();
            render(
                &json!({
                    "removed": node,
                    "event": signed.cid,
                    "epoch": after.epoch,
                    "members": after.members.len(),
                }),
                json,
            )
        }
        NetCommand::Reauth { node, ttl, json } => {
            let (key, meta, mut log) = local_roster(&state_dir)?;
            let state = log.state();
            if !state.may_invite(&key.node_id()) {
                return Err(validation(format!(
                    "this node may not change the roster under the policy `{}`",
                    state.invite_policy
                )));
            }
            let removed = if state.is_member(&node) {
                append_op(&key, &meta, &mut log, Op::Remove { node: node.clone() })?;
                save_log(&state_dir, &log).map_err(|error| validation(error.to_string()))?;
                true
            } else {
                false
            };
            let signed = SignedInvite::create(
                &key,
                &meta.network_id,
                vec!["member".to_string()],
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
            render(
                &json!({
                    "node": node,
                    "removed": removed,
                    "invite": summary["code"],
                    "invite_id": summary["id"],
                    "expires_at": summary["expires_at"],
                    "requires": "a fresh key: the node re-joins with `codex net join <code> --peer <addr> --fresh-key`",
                }),
                json,
            )
        }
        NetCommand::Leave { json } => {
            let (key, meta, mut log) = local_roster(&state_dir)?;
            let node = key.node_id();
            if !log.state().is_member(&node) {
                return Err(validation("this node is not a member of the network"));
            }
            let signed = append_op(&key, &meta, &mut log, Op::Remove { node: node.clone() })?;
            save_log(&state_dir, &log).map_err(|error| validation(error.to_string()))?;
            let after = log.state();
            render(
                &json!({
                    "left": meta.network_id,
                    "node": node,
                    "event": signed.cid,
                    "epoch": after.epoch,
                    "member": after.is_member(&node),
                }),
                json,
            )
        }
        NetCommand::Home { command } => match command {
            NetHomeCommand::Attach {
                set,
                from,
                path,
                json,
            } => home_attach(&state_dir, &set, &from, &path, json),
        },
        NetCommand::Sync { addr, json } => {
            let key = load_key(&state_dir, true)
                .map_err(|error| validation(error.to_string()))?
                .ok_or_else(|| validation("no node key"))?;
            let catalog = catalog_for(&state_dir)?;
            let mut client = NodeClient::connect(&addr, &key, &catalog)
                .map_err(|error| validation(format!("cannot reach {addr}: {error}")))?;
            let _ = client.absorb_roster(&state_dir);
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
                "keystore": codex_netnode::keystore::source(&state_dir).map(|source| source.name()),
                "transport": transport_name(&state_dir, &aliases),
                "ticket": codex_netnode::state::load_transport(&state_dir)
                    .and_then(|record| record["ticket"].as_str().map(str::to_string)),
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
                schema,
                stream,
                json,
            } => model_infer_cmd(
                &state_dir,
                &slot,
                &prompt,
                alias.as_deref(),
                max_tokens,
                context.as_deref(),
                schema.as_deref(),
                stream,
                json,
            ),
            NetModelCommand::Embed {
                input,
                slot,
                alias,
                json,
            } => model_embed_cmd(&state_dir, &slot, &input, alias.as_deref(), json),
            NetModelCommand::Rerank {
                query,
                doc,
                slot,
                alias,
                json,
            } => model_rerank_cmd(&state_dir, &slot, &query, &doc, alias.as_deref(), json),
        },
        NetCommand::Mirror { command } => match command {
            MirrorCommand::Attach {
                name,
                from,
                path,
                json,
            } => run_net(NetCommand::Share {
                command: NetShareCommand::Join {
                    name,
                    from,
                    path,
                    mirror: true,
                    json,
                },
            }),
            MirrorCommand::List { json } => {
                let mut mirrors: Vec<JsonValue> = Vec::new();
                for name in
                    share::list_shares(&state_dir).map_err(|error| validation(error.to_string()))?
                {
                    if let Some(share_object) = share::load_share(&state_dir, &name)
                        .map_err(|error| validation(error.to_string()))?
                        && share_object.mirror
                    {
                        mirrors.push(json!({
                            "name": share_object.name,
                            "path": share_object.path,
                            "role": share_object.role(),
                            "files": share_object.files.len(),
                            "mirrors": share_object.mirrors,
                            "epoch": share_object.epoch,
                        }));
                    }
                }
                if json {
                    render(&json!({"mirrors": mirrors}), true)
                } else if mirrors.is_empty() {
                    Ok("no mirrors held on this node\n".to_string())
                } else {
                    let mut out = String::new();
                    for row in &mirrors {
                        out.push_str(&format!(
                            "{}  role={}  files={}  mirror_of={}  path={}\n",
                            row["name"].as_str().unwrap_or(""),
                            row["role"].as_str().unwrap_or(""),
                            row["files"].as_u64().unwrap_or(0),
                            row["mirrors"]
                                .as_array()
                                .map(|items| items
                                    .iter()
                                    .filter_map(|item| item.as_str())
                                    .collect::<Vec<_>>()
                                    .join(","))
                                .unwrap_or_default(),
                            row["path"].as_str().unwrap_or(""),
                        ));
                    }
                    Ok(out)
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
                kind,
                home_path,
                require_replicas,
                json,
            } => {
                if kind != "files" && kind != "workspace" {
                    return Err(validation(format!(
                        "unknown share kind `{kind}` (files, workspace)"
                    )));
                }
                let workspace = kind == "workspace";
                let root = std::path::PathBuf::from(&path);
                std::fs::create_dir_all(&root).map_err(|error| validation(error.to_string()))?;
                let ignore = vec!["*.tmp".to_string()];
                let mut scan =
                    share::scan(&root, &ignore).map_err(|error| validation(error.to_string()))?;
                if workspace {
                    for item in &home_path {
                        if item.starts_with('/')
                            || item.split('/').any(|segment| {
                                segment.is_empty() || segment == "." || segment == ".."
                            })
                        {
                            return Err(validation(format!(
                                "workspace path `{item}` must be a normalised path relative to the home root"
                            )));
                        }
                    }
                    scan.retain(|relative, _| {
                        home_path.iter().any(|root_path| {
                            relative == root_path || relative.starts_with(&format!("{root_path}/"))
                        })
                    });
                }
                let key = share::new_key().map_err(|error| validation(error.to_string()))?;
                let share_object = Share {
                    name: name.clone(),
                    kind: kind.clone(),
                    paths: if workspace {
                        home_path.clone()
                    } else {
                        Vec::new()
                    },
                    require_replicas: if workspace {
                        match require_replicas {
                            Some(0) => {
                                return Err(validation(
                                    "a workspace set requires at least one replica (--require-replicas >= 1)",
                                ));
                            }
                            Some(count) => count,
                            None => 1,
                        }
                    } else {
                        require_replicas.unwrap_or(0)
                    },
                    mode,
                    visibility,
                    members: member,
                    mirrors: mirror,
                    path: root.to_string_lossy().to_string(),
                    base: scan
                        .iter()
                        .map(|(path, entry)| (path.clone(), entry.hash.clone()))
                        .collect(),
                    files: scan,
                    epoch: 1,
                    history: vec![HistoryEntry {
                        epoch: 1,
                        at: now(),
                        by: node_short(&state_dir)?,
                        summary: "created".to_string(),
                    }],
                    conflicts: Vec::new(),
                    ignore,
                    versioning: "keep-conflicts".to_string(),
                    key,
                    tombstones: std::collections::BTreeMap::new(),
                    mirror: false,
                };
                share::validate_workspace(&share_object)
                    .map_err(|error| validation(error.to_string()))?;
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
                if mirror && !key.is_empty() {
                    // a mirror holds ciphertext only (§37.6, D13): the owner withholds the key;
                    // a peer handing one out is refused rather than trusted with plaintext here
                    return Err(validation(format!(
                        "`{name}` handed a per-share key to a mirror: a mirror holds ciphertext only (refuse and check the grant on `{from}`)"
                    )));
                }
                for entry in &entries {
                    if mirror {
                        // hold + serve: fetch the sealed blocks into this node's blob store, never
                        // decrypt them; the replica directory stays empty of plaintext
                        let blob_dir = state_dir.join("net").join("blobs");
                        std::fs::create_dir_all(&blob_dir)
                            .map_err(|error| validation(error.to_string()))?;
                        for block in &entry.blocks {
                            let sealed = fetch_block_raw(&mut client, block)?;
                            if confidential && sealed.len() < 40 {
                                return Err(validation(format!(
                                    "block `{block}` is not a sealed block ({} bytes)",
                                    sealed.len()
                                )));
                            }
                            let clean: String = block
                                .chars()
                                .map(|c| {
                                    if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                                        c
                                    } else {
                                        '_'
                                    }
                                })
                                .collect();
                            std::fs::write(blob_dir.join(&clean), &sealed)
                                .map_err(|error| validation(error.to_string()))?;
                            blocks += 1;
                            bytes_total += sealed.len();
                        }
                        base.insert(entry.path.clone(), entry.hash.clone());
                        files.insert(entry.path.clone(), entry.clone());
                        continue;
                    }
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
                    paths: strings("paths"),
                    require_replicas: manifest["require_replicas"].as_u64().unwrap_or(0) as u32,
                    mode: manifest["mode"].as_str().unwrap_or("sync").to_string(),
                    visibility: manifest["visibility"]
                        .as_str()
                        .unwrap_or("private")
                        .to_string(),
                    members: strings("members"),
                    mirrors: strings("mirrors"),
                    mirror,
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
                // keep this node's own blob store seeded so it can serve the blocks it holds and
                // a later push/pull asks only for what changed (block delta)
                if !share_object.mirror {
                    seed_local_blobs(&state_dir, &share_object, &root)?;
                }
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
                        "mirror": share_object.mirror,
                        "role": share_object.role(),
                        "ciphertext_only": share_object.mirror,
                        "key_received": !share_object.key.is_empty(),
                        "epoch": share_object.epoch,
                        "confidential": confidential,
                    }),
                    json,
                )
            }
            NetShareCommand::Push { name, to, json } => {
                let mut share_object = load_share_or_err(&state_dir, &name)?;
                if !share_object.can_publish() {
                    if share_object.mirror {
                        return Err(validation(format!(
                            "`{name}` is held as a mirror (read-only replica, §37.6): a mirror holds and serves the manifest and the blocks and originates no write"
                        )));
                    }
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
                // a wanted block id is sent once (a file of identical blocks names the same id
                // many times; the receiver stores by id, so repeats are pure waste)
                'blocks: for block in &wanted {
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
                                continue 'blocks;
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
                let mut reused = 0usize;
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
                        // a block this node already holds is not fetched again (block delta)
                        let plain =
                            match local_block(&state_dir, block, &share_object.key, confidential) {
                                Some(plain) => {
                                    reused += 1;
                                    plain
                                }
                                None => {
                                    blocks += 1;
                                    fetch_block(
                                        &mut client,
                                        block,
                                        &share_object.key,
                                        confidential,
                                    )?
                                }
                            };
                        bytes.extend_from_slice(&plain);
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
                        "reused_blocks": reused,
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

pub(crate) fn connect_to(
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
    let mut client = NodeClient::connect(&alias.addr, &key, &catalog)
        .map_err(|error| validation(format!("{} is unavailable: {error}", alias.addr)))?;
    let _ = client.absorb_roster(state_dir);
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
    // one append from the chain head alone: no full re-read and re-parse of the log per op (T191)
    let _ = codex_netnode::grants::append_detached(
        &codex_netnode::state::audit_out_path(state_dir),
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

/// A block this node already holds in its own blob store (ciphertext when confidential),
/// decrypted and verified against the block id. `None` when it is not held (fetch it).
fn local_block(
    state_dir: &std::path::Path,
    block: &str,
    key: &str,
    confidential: bool,
) -> Option<Vec<u8>> {
    let clean: String = block
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let path = state_dir.join("net").join("blobs").join(clean);
    let raw = std::fs::read(path).ok()?;
    let plain = if confidential {
        share::decrypt(key, &raw).ok()?
    } else {
        raw
    };
    (share::block_id(&plain) == block).then_some(plain)
}

/// `BLOB_GET` without decrypting: the raw stored bytes (a mirror holds ciphertext only).
fn fetch_block_raw(client: &mut NodeClient, block: &str) -> Result<Vec<u8>, CodexError> {
    let message = reply_or_error(
        client
            .blob_get(block)
            .map_err(|error| validation(error.to_string()))?,
        "blob",
    )?;
    Ok(message
        .get("value")
        .and_then(|value| value.get("data"))
        .and_then(|data| data.as_bytes())
        .unwrap_or(&[])
        .to_vec())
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

/// The class function `models.effective` resolves a `--slot` under.
fn function_for_slot(slot: &str) -> &'static str {
    match slot {
        "coding" => "code",
        "language" => "parse",
        "embedding" | "embed" => "embed.code",
        "rerank" => "shortlist",
        _ => "infer",
    }
}

/// The alias a `node.<alias>.models…` target names.
fn alias_of_target(target: &str) -> Option<String> {
    target
        .strip_prefix("node.")
        .and_then(|rest| rest.split('.').next())
        .filter(|alias| !alias.is_empty())
        .map(str::to_string)
}

/// The local answer when no remote node serves the call: the deterministic stub, labelled.
fn local_model_answer(
    state_dir: &std::path::Path,
    slot: &str,
    prompt: &str,
    max_tokens: u64,
    schema: Option<&str>,
) -> (JsonValue, JsonValue) {
    // T210: consult the answer store before the compute (the store's key carries the slot, the
    // prompt, max_tokens, the schema, the temperature and the seed)
    let node = codex_netnode::answers::node_name(Some(state_dir));
    let schema_value = schema.and_then(|text| serde_json::from_str::<JsonValue>(text).ok());
    let answered = codex_netnode::answers::infer(
        &node,
        slot,
        prompt,
        max_tokens,
        schema_value.as_ref(),
        None,
        None,
        codex_netnode::answers::Reuse::Class,
    );
    let meta = json!({
        "key": answered.key,
        "reused": answered.reused,
        "state": answered.state,
        "hits": answered.hits,
    });
    (answered.answer, meta)
}

/// `codex net model infer`: resolve the slot through `models.effective` (§30.15/§30.17), call the
/// bound node's `MODEL_INFER` (schema gate, streaming), and fall back to the local default with
/// `coverage = degraded` when the node is unreachable (never on an explicit `--alias`).
#[allow(clippy::too_many_arguments)]
fn model_infer_cmd(
    state_dir: &std::path::Path,
    slot: &str,
    prompt: &str,
    alias: Option<&str>,
    max_tokens: u64,
    context: Option<&str>,
    schema: Option<&str>,
    stream: bool,
    json: bool,
) -> Result<String, CodexError> {
    let effective = codex_models::domain::effective(slot, function_for_slot(slot));
    let resolution = json!({
        "cell": effective.source_cell,
        "target": effective.target,
        "kind": effective.kind,
        "served_locally": effective.served_locally,
        "coverage": effective.coverage,
        "note": effective.note,
        "error": effective.error,
    });
    let alias_name = alias
        .map(str::to_string)
        .or_else(|| alias_of_target(&effective.target));
    let Some(alias_name) = alias_name else {
        return match effective.kind.as_str() {
            "local" => {
                let (answer, meta) =
                    local_model_answer(state_dir, slot, prompt, max_tokens, schema);
                render(
                    &json!({
                        "via": "local",
                        "slot": slot,
                        "resolution": resolution,
                        "value": answer,
                        "answer": meta,
                    }),
                    json,
                )
            }
            _ => Err(validation(format!(
                "no model binding resolves class `{slot}`: models.effective is `{}` ({}) — bind one with `codex models bind {slot}.default node.<alias>.models.{slot}`",
                effective.target, effective.note
            ))),
        };
    };
    let context_text = context.unwrap_or_default();
    let (mut client, target) = match connect_to(state_dir, &alias_name) {
        Ok(pair) => pair,
        Err(error) if alias.is_none() => {
            return local_fallback(
                state_dir,
                slot,
                prompt,
                max_tokens,
                schema,
                json,
                &resolution,
                &error.to_string(),
            );
        }
        Err(error) => return Err(error),
    };
    let reply = client
        .model_infer_with(slot, prompt, max_tokens, context_text, schema, stream)
        .map_err(|error| validation(error.to_string()))?;
    match reply {
        Reply::Value(message) => {
            audit_out(
                state_dir,
                &target.node,
                "models.infer",
                "model.infer",
                slot,
                &Decision::Allow,
            );
            let mut value = reply_value(&message);
            if let Some(object) = value.as_object_mut() {
                object.insert("via".to_string(), json!("node"));
                object.insert("alias".to_string(), json!(target.alias));
                object.insert("resolution".to_string(), resolution);
            }
            render(&value, json)
        }
        Reply::Error { code, message } => {
            audit_out(
                state_dir,
                &target.node,
                "models.infer",
                "model.infer",
                slot,
                &Decision::Deny(message.clone()),
            );
            let reason = format!("{code}: {message}");
            if alias.is_none() && (code == "E_UNAVAILABLE" || code == "E_TIMEOUT") {
                return local_fallback(
                    state_dir,
                    slot,
                    prompt,
                    max_tokens,
                    schema,
                    json,
                    &resolution,
                    &reason,
                );
            }
            Err(validation(reason))
        }
    }
}

/// The local fallback of §30.17: the node is unreachable → the local default answers and the
/// coverage is reported `degraded` (the engine never waits on a network for the parse hot path).
#[allow(clippy::too_many_arguments)]
fn local_fallback(
    state_dir: &std::path::Path,
    slot: &str,
    prompt: &str,
    max_tokens: u64,
    schema: Option<&str>,
    json: bool,
    resolution: &JsonValue,
    reason: &str,
) -> Result<String, CodexError> {
    let store =
        state::load_config_store(state_dir).map_err(|error| validation(error.to_string()))?;
    let local_cell = ["models.local.default", "models.default"]
        .iter()
        .find(|cell| store.contains_key(**cell))
        .map(|cell| (*cell).to_string());
    let (answer, meta) = local_model_answer(state_dir, slot, prompt, max_tokens, schema);
    render(
        &json!({
            "via": "local",
            "fallback": true,
            "reason": reason,
            "slot": slot,
            "local_cell": local_cell,
            "coverage": "degraded",
            "resolution": resolution,
            "value": answer,
            "answer": meta,
        }),
        json,
    )
}

/// `codex net model embed`: `MODEL_EMBED` on the bound node (the real embedder there when
/// installed, the stub otherwise), resolved through `models.effective`.
fn model_embed_cmd(
    state_dir: &std::path::Path,
    slot: &str,
    input: &str,
    alias: Option<&str>,
    json: bool,
) -> Result<String, CodexError> {
    let effective = codex_models::domain::effective(slot, function_for_slot(slot));
    let alias_name = alias
        .map(str::to_string)
        .or_else(|| alias_of_target(&effective.target));
    let Some(alias_name) = alias_name else {
        let node = codex_netnode::answers::node_name(Some(state_dir));
        let answered = codex_netnode::answers::embed(&node, slot, input);
        return render(
            &json!({
                "via": "local",
                "slot": slot,
                "target": effective.target,
                "value": answered.answer,
                "answer": {
                    "key": answered.key,
                    "reused": answered.reused,
                    "state": answered.state,
                    "hits": answered.hits,
                },
            }),
            json,
        );
    };
    let (mut client, target) = connect_to(state_dir, &alias_name)?;
    let reply = client
        .model_embed(slot, input)
        .map_err(|error| validation(error.to_string()))?;
    match reply {
        Reply::Value(message) => {
            audit_out(
                state_dir,
                &target.node,
                "models.embed",
                "model.embed",
                slot,
                &Decision::Allow,
            );
            let mut value = reply_value(&message);
            if let Some(object) = value.as_object_mut() {
                object.insert("via".to_string(), json!("node"));
                object.insert("alias".to_string(), json!(target.alias));
            }
            render(&value, json)
        }
        Reply::Error { code, message } => {
            audit_out(
                state_dir,
                &target.node,
                "models.embed",
                "model.embed",
                slot,
                &Decision::Deny(message.clone()),
            );
            Err(validation(format!("{code}: {message}")))
        }
    }
}

/// `codex net model rerank`: `MODEL_RERANK` on the bound node.
fn model_rerank_cmd(
    state_dir: &std::path::Path,
    slot: &str,
    query: &str,
    documents: &[String],
    alias: Option<&str>,
    json: bool,
) -> Result<String, CodexError> {
    let effective = codex_models::domain::effective(slot, function_for_slot(slot));
    let alias_name = alias
        .map(str::to_string)
        .or_else(|| alias_of_target(&effective.target));
    let Some(alias_name) = alias_name else {
        let node = codex_netnode::answers::node_name(Some(state_dir));
        let answered = codex_netnode::answers::rerank(&node, slot, query, documents);
        return render(
            &json!({
                "via": "local",
                "slot": slot,
                "target": effective.target,
                "value": answered.answer,
                "answer": {
                    "key": answered.key,
                    "reused": answered.reused,
                    "state": answered.state,
                    "hits": answered.hits,
                },
            }),
            json,
        );
    };
    let (mut client, target) = connect_to(state_dir, &alias_name)?;
    let reply = client
        .model_rerank(slot, query, documents)
        .map_err(|error| validation(error.to_string()))?;
    match reply {
        Reply::Value(message) => {
            audit_out(
                state_dir,
                &target.node,
                "models.rerank",
                "model.rerank",
                slot,
                &Decision::Allow,
            );
            let mut value = reply_value(&message);
            if let Some(object) = value.as_object_mut() {
                object.insert("via".to_string(), json!("node"));
                object.insert("alias".to_string(), json!(target.alias));
            }
            render(&value, json)
        }
        Reply::Error { code, message } => {
            audit_out(
                state_dir,
                &target.node,
                "models.rerank",
                "model.rerank",
                slot,
                &Decision::Deny(message.clone()),
            );
            Err(validation(format!("{code}: {message}")))
        }
    }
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

/// Load the local key, meta and roster log.
fn local_roster(state_dir: &std::path::Path) -> Result<(NodeKey, NodeMeta, Log), CodexError> {
    let key = load_key(state_dir, false)
        .map_err(|error| validation(error.to_string()))?
        .ok_or_else(|| validation("no node key: run `codex net init --name <network>` first"))?;
    let meta = load_meta(state_dir)
        .map_err(|error| validation(error.to_string()))?
        .ok_or_else(|| validation("no node meta: run `codex net init --name <network>` first"))?;
    let log = load_log(state_dir).map_err(|error| validation(error.to_string()))?;
    Ok((key, meta, log))
}

/// Sign one roster op with the local key and insert it into the local log.
fn append_op(
    key: &NodeKey,
    meta: &NodeMeta,
    log: &mut Log,
    op: Op,
) -> Result<SignedEvent, CodexError> {
    let event = Event {
        network: meta.network_id.clone(),
        epoch: log.next_epoch(),
        author: key.node_id(),
        seq: log.next_seq(&key.node_id()),
        op,
    };
    let signed = SignedEvent::sign(key, event).map_err(|error| validation(error.to_string()))?;
    log.insert(signed.clone())
        .map_err(|error| validation(error.to_string()))?;
    Ok(signed)
}

fn strings_of(value: &JsonValue, key: &str) -> Vec<String> {
    value[key]
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

/// `codex net home attach <set> --from <alias>` (§37.9): restore a workspace set under $HOME,
/// verify each file's BLAKE3 root against the manifest, and record the result.
fn home_attach(
    state_dir: &std::path::Path,
    set: &str,
    from: &str,
    only_paths: &[String],
    json: bool,
) -> Result<String, CodexError> {
    let record = restore_workspace_set(state_dir, set, from, only_paths)?;
    render(&record, json)
}

/// Restore a workspace set under `$HOME` from a peer (or a mirror), verify every file's BLAKE3
/// root against the manifest, save the local share object and the attachment record
/// (`home/attach-<set>.json`), and return the record. Refuses a set with fewer mirrors than
/// `require_replicas` and never accepts a path outside the home root.
pub(crate) fn restore_workspace_set(
    state_dir: &std::path::Path,
    set: &str,
    from: &str,
    only_paths: &[String],
) -> Result<JsonValue, CodexError> {
    let home = std::env::var_os("HOME")
        .filter(|value| !value.is_empty())
        .map(std::path::PathBuf::from)
        .ok_or_else(|| validation("cannot locate HOME"))?;
    let (mut client, alias) = connect_to(state_dir, from)?;
    let message = reply_or_error(
        client
            .share_get(set)
            .map_err(|error| validation(error.to_string()))?,
        "share get",
    )?;
    let manifest: JsonValue = serde_json::from_str(message.text("manifest").unwrap_or("{}"))
        .map_err(|error| validation(error.to_string()))?;
    let kind = manifest["kind"].as_str().unwrap_or("files").to_string();
    if kind != "workspace" {
        return Err(validation(format!(
            "`{set}` is a `{kind}` share, not a workspace set"
        )));
    }
    if manifest["visibility"].as_str() == Some("common") {
        return Err(validation(
            "a workspace set is never public (the manifest says `common`)",
        ));
    }
    let set_paths = strings_of(&manifest, "paths");
    if set_paths.is_empty() {
        return Err(validation(format!(
            "workspace set `{set}` names no home paths"
        )));
    }
    let wanted: Vec<String> = if only_paths.is_empty() {
        set_paths.clone()
    } else {
        only_paths.to_vec()
    };
    for item in &wanted {
        let covered = set_paths
            .iter()
            .any(|root| item == root || item.starts_with(&format!("{root}/")));
        if !covered {
            return Err(validation(format!(
                "`{item}` is not covered by the workspace set (paths: {})",
                set_paths.join(", ")
            )));
        }
    }
    let require_replicas = manifest["require_replicas"].as_u64().unwrap_or(0);
    let mirrors = strings_of(&manifest, "mirrors");
    if (mirrors.len() as u64) < require_replicas {
        return Err(validation(format!(
            "workspace set `{set}` requires {require_replicas} replica(s); the manifest lists {}",
            mirrors.len()
        )));
    }
    let key = match manifest["key"].as_str() {
        Some(key) if !key.is_empty() => key.to_string(),
        // a mirror never hands out the per-share key (§37.6, D13): a node that already holds the
        // key from an earlier attach (or as a member) decrypts the mirror's ciphertext with it
        _ => share::load_share(state_dir, set)
            .ok()
            .flatten()
            .map(|share_object| share_object.key)
            .unwrap_or_default(),
    };
    let confidential = manifest["confidential"].as_bool().unwrap_or(false);
    if confidential && key.is_empty() {
        return Err(validation(format!(
            "workspace set `{set}` is confidential and `{from}` handed out no key (a mirror never does): attach from the owner first, or from a member holding the key"
        )));
    }
    let entries = share::manifest_entries(&manifest);
    let mut files = std::collections::BTreeMap::new();
    let mut base = std::collections::BTreeMap::new();
    let mut restored = 0usize;
    let mut mismatches: Vec<JsonValue> = Vec::new();
    let mut blocks = 0usize;
    let mut bytes_total = 0usize;
    for entry in &entries {
        let selected = wanted
            .iter()
            .any(|root| entry.path == *root || entry.path.starts_with(&format!("{root}/")));
        if !selected {
            continue;
        }
        if entry.path.starts_with('/')
            || entry
                .path
                .split('/')
                .any(|segment| segment.is_empty() || segment == "..")
        {
            return Err(validation(format!(
                "`{}` escapes the home root",
                entry.path
            )));
        }
        let mut bytes = Vec::new();
        for block in &entry.blocks {
            let plain = fetch_block(&mut client, block, &key, confidential)?;
            bytes.extend_from_slice(&plain);
            blocks += 1;
        }
        let actual = share::root_of(&bytes);
        if actual != entry.hash {
            mismatches.push(json!({
                "path": entry.path,
                "expected": entry.hash,
                "actual": actual,
            }));
            continue;
        }
        let target = home.join(&entry.path);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(|error| validation(error.to_string()))?;
        }
        std::fs::write(&target, &bytes).map_err(|error| validation(error.to_string()))?;
        restored += 1;
        bytes_total += bytes.len();
        base.insert(entry.path.clone(), entry.hash.clone());
        files.insert(entry.path.clone(), entry.clone());
    }
    let share_object = Share {
        name: set.to_string(),
        kind: "workspace".to_string(),
        paths: set_paths.clone(),
        require_replicas: require_replicas as u32,
        mode: manifest["mode"].as_str().unwrap_or("sync").to_string(),
        visibility: manifest["visibility"]
            .as_str()
            .unwrap_or("private")
            .to_string(),
        members: strings_of(&manifest, "members"),
        mirrors,
        path: home.to_string_lossy().to_string(),
        files,
        epoch: manifest["epoch"].as_u64().unwrap_or(1),
        history: Vec::new(),
        conflicts: Vec::new(),
        ignore: Vec::new(),
        versioning: "keep-conflicts".to_string(),
        key,
        base,
        tombstones: std::collections::BTreeMap::new(),
        mirror: false,
    };
    share::save_share(state_dir, &share_object).map_err(|error| validation(error.to_string()))?;
    let record = json!({
        "set": set,
        "from": alias.alias,
        "peer": alias.node,
        "home": home.to_string_lossy().to_string(),
        "paths": wanted,
        "files": restored + mismatches.len(),
        "restored": restored,
        "verified": restored,
        "mismatches": mismatches,
        "blocks": blocks,
        "bytes": bytes_total,
        "epoch": share_object.epoch,
        "require_replicas": require_replicas,
        "mirrors": share_object.mirrors.len(),
        "attached_at": now(),
    });
    let record_dir = state_dir.join("home");
    std::fs::create_dir_all(&record_dir).map_err(|error| validation(error.to_string()))?;
    let record_path = record_dir.join(format!("attach-{set}.json"));
    std::fs::write(
        &record_path,
        serde_json::to_string_pretty(&record).unwrap_or_default(),
    )
    .map_err(|error| validation(error.to_string()))?;
    audit_out(
        state_dir,
        &alias.node,
        "share.read",
        "SHARE_GET",
        set,
        &Decision::Allow,
    );
    if !mismatches.is_empty() {
        return Err(validation(format!(
            "{restored} file(s) restored, {} failed hash verification: {}",
            mismatches.len(),
            mismatches
                .iter()
                .filter_map(|item| item["path"].as_str())
                .collect::<Vec<_>>()
                .join(", ")
        )));
    }
    Ok(record)
}

/// The transport this node reports: `iroh` when it served over iroh or dials any ticket alias,
/// else `loopback`.
fn transport_name(
    state_dir: &std::path::Path,
    aliases: &[codex_netnode::state::Alias],
) -> &'static str {
    if let Some(record) = codex_netnode::state::load_transport(state_dir) {
        match record["transport"].as_str() {
            Some("iroh") => return "iroh",
            Some("libp2p") => return "libp2p",
            _ => {}
        }
    }
    if aliases
        .iter()
        .any(|alias| codex_netnode::iroh_transport::is_ticket(&alias.addr))
    {
        return "iroh";
    }
    if aliases
        .iter()
        .any(|alias| codex_netnode::libp2p_transport::is_ticket(&alias.addr))
    {
        return "libp2p";
    }
    "loopback"
}
