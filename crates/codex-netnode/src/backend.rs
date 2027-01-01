//! The `node` domain backend for `codex-graph`: resolves `node.<alias>.<rest>` by dialling the
//! alias's remote daemon and asking it over the op protocol (the remote gate, its refusals, its
//! epochs and its audit stay the remote's).

use std::path::{Path, PathBuf};

use codex_graph::node::NodeAnswer;
use codex_proto::{CodexError, DataValue, ErrorCode, ErrorPayload};
use serde_json::{Value as JsonValue, json};

use crate::catalog::Catalog;
use crate::client::{NodeClient, Reply};
use crate::drisl::Value;
use crate::grants::{AuditLog, Decision};
use crate::server::now;
use crate::state::{self, Alias};

fn coded(code: ErrorCode, message: impl Into<String>) -> CodexError {
    CodexError::Coded(ErrorPayload::new(code, message.into()))
}

fn reply_error(path: &str, code: &str, message: &str) -> CodexError {
    match code {
        "E_GRANT_DENIED" => coded(ErrorCode::GrantDenied, message.to_string()),
        "E_NEEDS_CONFIRM" => coded(ErrorCode::NeedsConfirm, message.to_string()),
        "E_NOT_FOUND" => coded(ErrorCode::NotFound, message.to_string()),
        "E_UNAVAILABLE" => coded(ErrorCode::Unavailable, message.to_string()),
        _ => coded(ErrorCode::Validation, format!("{}: {message}", path)),
    }
}

/// The node backend over a state directory's alias table.
#[derive(Debug)]
pub struct RemoteBackend {
    state_dir: PathBuf,
}

impl RemoteBackend {
    /// A backend over an explicit state directory.
    pub fn new(state_dir: &Path) -> Self {
        Self {
            state_dir: state_dir.to_path_buf(),
        }
    }

    /// A backend over the default state directory.
    pub fn from_env() -> Self {
        Self::new(&state::default_state_dir())
    }

    fn mounted_aliases(&self) -> Result<Vec<Alias>, CodexError> {
        state::load_aliases(&self.state_dir)
            .map(|aliases| aliases.into_iter().filter(|alias| alias.mounted).collect())
            .map_err(|error| coded(ErrorCode::Unavailable, error.to_string()))
    }

    /// The mounted peer aliases (T209: placement consults the roster's peers).
    pub fn peer_aliases(&self) -> Vec<String> {
        self.mounted_aliases()
            .map(|aliases| aliases.into_iter().map(|alias| alias.alias).collect())
            .unwrap_or_default()
    }

    /// A client for a mounted peer alias, or `None` when the alias is not mounted or the peer
    /// cannot be dialled (T209).
    pub fn peer_client(&self, alias_name: &str) -> Option<NodeClient> {
        let aliases = self.mounted_aliases().ok()?;
        let alias = aliases.iter().find(|entry| entry.alias == alias_name)?;
        self.connect(alias).ok()
    }

    /// Dial the alias's remote node.
    fn connect(&self, alias: &Alias) -> Result<NodeClient, CodexError> {
        let key = state::load_key(&self.state_dir, true)
            .map_err(|error| coded(ErrorCode::Unavailable, error.to_string()))?
            .ok_or_else(|| coded(ErrorCode::Unavailable, "no node key"))?;
        let network = state::load_meta(&self.state_dir)
            .ok()
            .flatten()
            .map(|meta| meta.network_id)
            .unwrap_or_default();
        let catalog = Catalog::build(&key, &network);
        let mut client = NodeClient::connect(&alias.addr, &key, &catalog).map_err(|error| {
            coded(
                ErrorCode::Unavailable,
                format!("node `{}`: {error}", alias.alias),
            )
        })?;
        // T187: the peer's roster (carried in HELLO) merges on connect
        let _ = client.absorb_roster(&self.state_dir);
        Ok(client)
    }

    /// Federation (SR-14): when the peer belongs to another network, the local roster's peering
    /// record for it must list `capability` in `ask`; returns the peering record id (empty for an
    /// own-network peer). A missing peering or an unlisted capability is denied before the op is
    /// sent and audited, with the peering record id when one exists.
    fn federation_ask(
        &self,
        alias: &Alias,
        client: &NodeClient,
        capability: &str,
        op: &str,
        path: &str,
    ) -> Result<String, CodexError> {
        let own = state::load_meta(&self.state_dir)
            .ok()
            .flatten()
            .map(|meta| meta.network_id)
            .unwrap_or_default();
        if client.peer_network.is_empty() || client.peer_network == own {
            return Ok(String::new());
        }
        let log = state::load_log(&self.state_dir)
            .map_err(|error| coded(ErrorCode::Unavailable, error.to_string()))?;
        let roster = log.state();
        let Some(peering) = roster.peerings.get(&client.peer_network) else {
            let reason = format!(
                "no peering with network `{}`: `{op}` is refused",
                client.peer_network
            );
            self.audit_out_p(
                alias,
                op,
                capability,
                path,
                &Decision::Deny(reason.clone()),
                "",
            );
            return Err(coded(ErrorCode::GrantDenied, reason));
        };
        if !peering
            .ask
            .iter()
            .any(|grant| crate::grants::capability_matches(grant, capability))
        {
            let reason = format!(
                "capability `{capability}` is not granted to this network by peering {} with `{}`",
                peering.record, client.peer_network
            );
            self.audit_out_p(
                alias,
                op,
                capability,
                path,
                &Decision::Deny(reason.clone()),
                &peering.record,
            );
            return Err(coded(ErrorCode::GrantDenied, reason));
        }
        Ok(peering.record.clone())
    }

    /// Append an outbound audit record that crossed a federation peering.
    fn audit_out_p(
        &self,
        alias: &Alias,
        op: &str,
        capability: &str,
        path: &str,
        decision: &Decision,
        peering: &str,
    ) {
        let epoch = state::load_log(&self.state_dir)
            .map(|log| log.state().epoch)
            .unwrap_or(0);
        if let Ok(mut audit) = AuditLog::open(&state::audit_path(&self.state_dir)) {
            if peering.is_empty() {
                let _ = audit.append(
                    "out",
                    epoch,
                    &alias.node,
                    capability,
                    op,
                    path,
                    decision,
                    now(),
                );
            } else {
                let _ = audit.append_peering(
                    "out",
                    epoch,
                    &alias.node,
                    capability,
                    op,
                    path,
                    decision,
                    peering,
                    now(),
                );
            }
        }
    }

    /// Write a value into a remote alias's config store through its gate (`codex net set`).
    pub fn write_value(
        &self,
        alias_name: &str,
        rest: &[String],
        value: &JsonValue,
    ) -> Result<JsonValue, CodexError> {
        let aliases = self.mounted_aliases()?;
        let alias = aliases
            .iter()
            .find(|entry| entry.alias == alias_name)
            .ok_or_else(|| CodexError::NotFound {
                path: format!("node.{alias_name}"),
                candidates: aliases.iter().map(|a| a.alias.clone()).collect(),
            })?;
        // `node.<alias>.config.<path>` and `net set <alias> <path>` address the same store key
        let parts: &[String] =
            if rest.first().map(String::as_str) == Some("config") && rest.len() > 1 {
                &rest[1..]
            } else {
                rest
            };
        let path = parts.join(".");
        let mut client = self.connect(alias)?;
        let peering = self.federation_ask(alias, &client, "config.write", "SET", &path)?;
        let reply = client
            .set(&path, Value::from_json(value))
            .map_err(|error| coded(ErrorCode::Unavailable, error.to_string()))?;
        match reply {
            Reply::Value(message) => {
                self.audit_out_p(
                    alias,
                    "SET",
                    "config.write",
                    &path,
                    &Decision::Allow,
                    &peering,
                );
                Ok(message
                    .get("value")
                    .map(Value::to_json)
                    .unwrap_or(json!({"path": path, "value": value})))
            }
            Reply::Error { code, message } => {
                let decision = if code == "E_NEEDS_CONFIRM" {
                    Decision::NeedsConfirm(message.clone())
                } else {
                    Decision::Deny(message.clone())
                };
                self.audit_out_p(alias, "SET", "config.write", &path, &decision, &peering);
                Err(reply_error(&path, &code, &message))
            }
        }
    }
}

impl codex_graph::node::NodeBackend for RemoteBackend {
    fn resolve(&self, alias_name: &str, rest: &[String]) -> Result<NodeAnswer, CodexError> {
        let aliases = self.mounted_aliases()?;
        let alias = aliases
            .iter()
            .find(|entry| entry.alias == alias_name)
            .ok_or_else(|| CodexError::NotFound {
                path: format!("node.{alias_name}"),
                candidates: aliases.iter().map(|a| a.alias.clone()).collect(),
            })?;
        if rest.is_empty() {
            return Ok(NodeAnswer {
                value: DataValue::from_json(json!({
                    "alias": alias.alias,
                    "node": alias.node,
                    "addr": alias.addr,
                    "mounted": alias.mounted,
                }))
                .unwrap_or(DataValue::Null),
                type_label: "Map[alias,node,addr,mounted]".to_string(),
                desc: format!("remote node `{}` (auto-mounted)", alias.alias),
                source: format!("node:{}", alias.addr),
            });
        }
        let mut client = self.connect(alias)?;
        let domain = rest[0].as_str();
        match domain {
            "caps" => {
                let peering =
                    self.federation_ask(alias, &client, "network.catalog", "CAPS", "caps")?;
                let catalog: Catalog = client
                    .caps()
                    .map_err(|error| coded(ErrorCode::Validation, error.to_string()))?;
                self.audit_out_p(
                    alias,
                    "CAPS",
                    "network.catalog",
                    "caps",
                    &Decision::Allow,
                    &peering,
                );
                let mut value = catalog.to_json();
                value["verified"] = json!(true);
                Ok(NodeAnswer {
                    value: DataValue::from_json(value).unwrap_or(DataValue::Null),
                    type_label: "Map[node,network,digest,descriptors]".to_string(),
                    desc: format!("the signed capability catalog of `{}`", alias.alias),
                    source: format!("node:{}", alias.addr),
                })
            }
            "graph" => {
                // `node.<alias>.graph.get.<path…>` and `node.<alias>.graph.tree[.<prefix…>]`
                // (T187): the node's host graph under the `graph.read` grant, default deny.
                let head = rest.get(1).map(String::as_str).unwrap_or("");
                match head {
                    "get" => {
                        let path = rest[2..].join(".");
                        if path.is_empty() {
                            return Err(coded(
                                ErrorCode::Validation,
                                "node.<alias>.graph.get needs a cell path",
                            ));
                        }
                        let peering =
                            self.federation_ask(alias, &client, "graph.read", "GET", &path)?;
                        let reply = client.graph_get(&path).map_err(|error| {
                            coded(
                                ErrorCode::Unavailable,
                                format!("node `{}`: {error}", alias.alias),
                            )
                        })?;
                        match reply {
                            Reply::Value(message) => {
                                self.audit_out_p(
                                    alias,
                                    "GET",
                                    "graph.read",
                                    &path,
                                    &Decision::Allow,
                                    &peering,
                                );
                                Ok(NodeAnswer {
                                    value: DataValue::from_json(
                                        message
                                            .get("value")
                                            .map(Value::to_json)
                                            .unwrap_or(json!(null)),
                                    )
                                    .unwrap_or(DataValue::Null),
                                    type_label: "Graph[cell]".to_string(),
                                    desc: format!(
                                        "`{path}` of the host graph of `{}`",
                                        alias.alias
                                    ),
                                    source: format!("node:{}", alias.addr),
                                })
                            }
                            Reply::Error { code, message } => {
                                self.audit_out_p(
                                    alias,
                                    "GET",
                                    "graph.read",
                                    &path,
                                    &Decision::Deny(message.clone()),
                                    &peering,
                                );
                                Err(reply_error(&path, &code, &message))
                            }
                        }
                    }
                    "tree" => {
                        let prefix = rest[2..].join(".");
                        let peering =
                            self.federation_ask(alias, &client, "graph.read", "TREE", &prefix)?;
                        let reply = client.graph_tree(&prefix).map_err(|error| {
                            coded(
                                ErrorCode::Unavailable,
                                format!("node `{}`: {error}", alias.alias),
                            )
                        })?;
                        match reply {
                            Reply::Value(message) => {
                                self.audit_out_p(
                                    alias,
                                    "TREE",
                                    "graph.read",
                                    &prefix,
                                    &Decision::Allow,
                                    &peering,
                                );
                                Ok(NodeAnswer {
                                    value: DataValue::from_json(
                                        message
                                            .get("keys")
                                            .map(Value::to_json)
                                            .unwrap_or(json!([])),
                                    )
                                    .unwrap_or(DataValue::Null),
                                    type_label: "List[String]".to_string(),
                                    desc: format!(
                                        "the graph children of `{prefix}` on `{}`",
                                        alias.alias
                                    ),
                                    source: format!("node:{}", alias.addr),
                                })
                            }
                            Reply::Error { code, message } => {
                                self.audit_out_p(
                                    alias,
                                    "TREE",
                                    "graph.read",
                                    &prefix,
                                    &Decision::Deny(message.clone()),
                                    &peering,
                                );
                                Err(reply_error(&prefix, &code, &message))
                            }
                        }
                    }
                    other => {
                        let path = if other.is_empty() {
                            format!("node.{alias_name}.graph")
                        } else {
                            format!("node.{alias_name}.graph.{other}")
                        };
                        Err(CodexError::NotFound {
                            path,
                            candidates: vec!["get".to_string(), "tree".to_string()],
                        })
                    }
                }
            }
            "srv" => {
                // `node.<alias>.srv` (SRV_LIST) and `node.<alias>.srv.<name>` (SRV_DESCRIBE): the
                // peer's srv registry under the `srv.read` grant, default deny (ORD-204 / T208).
                if rest.len() > 2 {
                    return Err(coded(
                        ErrorCode::Validation,
                        "node.<alias>.srv takes one entry name",
                    ));
                }
                let name = rest.get(1).cloned();
                let subject = name.clone().unwrap_or_default();
                let op = if name.is_some() {
                    "SRV_DESCRIBE"
                } else {
                    "SRV_LIST"
                };
                let peering =
                    self.federation_ask(alias, &client, crate::srv::SRV_READ, op, &subject)?;
                let reply = match &name {
                    Some(name) => client.srv_describe(name),
                    None => client.srv_list(),
                }
                .map_err(|error| {
                    coded(
                        ErrorCode::Unavailable,
                        format!("node `{}`: {error}", alias.alias),
                    )
                })?;
                let path = if subject.is_empty() {
                    format!("node.{alias_name}.srv")
                } else {
                    format!("node.{alias_name}.srv.{subject}")
                };
                match reply {
                    Reply::Value(message) => {
                        self.audit_out_p(
                            alias,
                            op,
                            crate::srv::SRV_READ,
                            &subject,
                            &Decision::Allow,
                            &peering,
                        );
                        let (value, type_label, desc) = match &name {
                            Some(name) => (
                                message
                                    .get("entry")
                                    .map(Value::to_json)
                                    .unwrap_or(json!(null)),
                                "Srv[entry]".to_string(),
                                format!("srv/{name} of `{}`", alias.alias),
                            ),
                            None => (
                                message
                                    .get("entries")
                                    .map(Value::to_json)
                                    .unwrap_or(json!([])),
                                "List[Srv[entry]]".to_string(),
                                format!("the srv registry of `{}`", alias.alias),
                            ),
                        };
                        Ok(NodeAnswer {
                            value: DataValue::from_json(value).unwrap_or(DataValue::Null),
                            type_label,
                            desc,
                            source: format!("node:{}", alias.addr),
                        })
                    }
                    Reply::Error { code, message } => {
                        self.audit_out_p(
                            alias,
                            op,
                            crate::srv::SRV_READ,
                            &subject,
                            &Decision::Deny(message.clone()),
                            &peering,
                        );
                        Err(reply_error(&path, &code, &message))
                    }
                }
            }
            "config" => {
                if rest.len() == 1 {
                    let peering = self.federation_ask(alias, &client, "config.read", "TREE", "")?;
                    let reply = client
                        .tree("")
                        .map_err(|error| coded(ErrorCode::Unavailable, error.to_string()))?;
                    return match reply {
                        Reply::Value(message) => {
                            self.audit_out_p(
                                alias,
                                "TREE",
                                "config.read",
                                "",
                                &Decision::Allow,
                                &peering,
                            );
                            Ok(NodeAnswer {
                                value: DataValue::from_json(
                                    message.get("keys").map(Value::to_json).unwrap_or(json!([])),
                                )
                                .unwrap_or(DataValue::Null),
                                type_label: "List[String]".to_string(),
                                desc: format!("the config keys of `{}`", alias.alias),
                                source: format!("node:{}", alias.addr),
                            })
                        }
                        Reply::Error { code, message } => {
                            self.audit_out_p(
                                alias,
                                "TREE",
                                "config.read",
                                "",
                                &Decision::Deny(message.clone()),
                                &peering,
                            );
                            Err(reply_error("config", &code, &message))
                        }
                    };
                }
                let path = rest[1..].join(".");
                let peering = self.federation_ask(alias, &client, "config.read", "GET", &path)?;
                let reply = client
                    .get(&path)
                    .map_err(|error| coded(ErrorCode::Unavailable, error.to_string()))?;
                match reply {
                    Reply::Value(message) => {
                        self.audit_out_p(
                            alias,
                            "GET",
                            "config.read",
                            &path,
                            &Decision::Allow,
                            &peering,
                        );
                        let value = message
                            .get("value")
                            .map(Value::to_json)
                            .unwrap_or(JsonValue::Null);
                        Ok(NodeAnswer {
                            value: DataValue::from_json(value).unwrap_or(DataValue::Null),
                            type_label: "Value".to_string(),
                            desc: format!("node.{}.config.{path}", alias.alias),
                            source: format!("node:{}", alias.addr),
                        })
                    }
                    Reply::Error { code, message } => {
                        let decision = if code == "E_NEEDS_CONFIRM" {
                            Decision::NeedsConfirm(message.clone())
                        } else {
                            Decision::Deny(message.clone())
                        };
                        self.audit_out_p(alias, "GET", "config.read", &path, &decision, &peering);
                        Err(reply_error(&path, &code, &message))
                    }
                }
            }
            "models" => {
                let peering = self.federation_ask(
                    alias,
                    &client,
                    "models.serve",
                    "MODEL_CAPS",
                    "models.caps",
                )?;
                let caps = client
                    .model_caps()
                    .map_err(|error| coded(ErrorCode::Validation, error.to_string()))?;
                self.audit_out_p(
                    alias,
                    "MODEL_CAPS",
                    "models.serve",
                    "models.caps",
                    &Decision::Allow,
                    &peering,
                );
                Ok(NodeAnswer {
                    value: DataValue::from_json(caps).unwrap_or(DataValue::Null),
                    type_label: "Map[models,stub,weights_travel]".to_string(),
                    desc: format!("the model catalog of `{}`", alias.alias),
                    source: format!("node:{}", alias.addr),
                })
            }
            other => Err(coded(
                ErrorCode::NotFound,
                format!(
                    "node.{alias_name}.{other}: part A serves `caps` and `config` over a remote node (dispatch, \
                     mounts and model serving land in parts B/C)"
                ),
            )),
        }
    }

    fn write(
        &self,
        alias: &str,
        rest: &[String],
        value: &DataValue,
    ) -> Result<NodeAnswer, CodexError> {
        let json = value.to_json();
        let written = self.write_value(alias, rest, &json)?;
        Ok(NodeAnswer {
            value: DataValue::from_json(written).unwrap_or(DataValue::Null),
            type_label: "Value".to_string(),
            desc: format!("written to node.{alias}.config.{}", rest.join(".")),
            source: format!("node:{alias}"),
        })
    }

    fn aliases(&self) -> Vec<String> {
        self.mounted_aliases()
            .map(|aliases| aliases.into_iter().map(|a| a.alias).collect())
            .unwrap_or_default()
    }
}

/// Build a `DataValue` from DRISL bytes (a small helper for the CLI).
pub fn value_to_data(value: &Value) -> DataValue {
    DataValue::from_json(value.to_json()).unwrap_or(DataValue::Null)
}
