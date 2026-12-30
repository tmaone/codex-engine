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
        NodeClient::connect(&alias.addr, &key, &catalog).map_err(|error| {
            coded(
                ErrorCode::Unavailable,
                format!("node `{}`: {error}", alias.alias),
            )
        })
    }

    /// Append an outbound audit record (the client side).
    fn audit_out(
        &self,
        alias: &Alias,
        op: &str,
        capability: &str,
        path: &str,
        decision: &Decision,
    ) {
        let epoch = state::load_log(&self.state_dir)
            .map(|log| log.state().epoch)
            .unwrap_or(0);
        if let Ok(mut audit) = AuditLog::open(&state::audit_path(&self.state_dir)) {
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
        let reply = client
            .set(&path, Value::from_json(value))
            .map_err(|error| coded(ErrorCode::Unavailable, error.to_string()))?;
        match reply {
            Reply::Value(message) => {
                self.audit_out(alias, "SET", "config.write", &path, &Decision::Allow);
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
                self.audit_out(alias, "SET", "config.write", &path, &decision);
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
                let catalog: Catalog = client
                    .caps()
                    .map_err(|error| coded(ErrorCode::Validation, error.to_string()))?;
                self.audit_out(alias, "CAPS", "network.catalog", "caps", &Decision::Allow);
                let mut value = catalog.to_json();
                value["verified"] = json!(true);
                Ok(NodeAnswer {
                    value: DataValue::from_json(value).unwrap_or(DataValue::Null),
                    type_label: "Map[node,network,digest,descriptors]".to_string(),
                    desc: format!("the signed capability catalog of `{}`", alias.alias),
                    source: format!("node:{}", alias.addr),
                })
            }
            "config" => {
                if rest.len() == 1 {
                    let reply = client
                        .tree("")
                        .map_err(|error| coded(ErrorCode::Unavailable, error.to_string()))?;
                    return match reply {
                        Reply::Value(message) => {
                            self.audit_out(alias, "TREE", "config.read", "", &Decision::Allow);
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
                            self.audit_out(
                                alias,
                                "TREE",
                                "config.read",
                                "",
                                &Decision::Deny(message.clone()),
                            );
                            Err(reply_error("config", &code, &message))
                        }
                    };
                }
                let path = rest[1..].join(".");
                let reply = client
                    .get(&path)
                    .map_err(|error| coded(ErrorCode::Unavailable, error.to_string()))?;
                match reply {
                    Reply::Value(message) => {
                        self.audit_out(alias, "GET", "config.read", &path, &Decision::Allow);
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
                        self.audit_out(alias, "GET", "config.read", &path, &decision);
                        Err(reply_error(&path, &code, &message))
                    }
                }
            }
            "models" => {
                let caps = client
                    .model_caps()
                    .map_err(|error| coded(ErrorCode::Validation, error.to_string()))?;
                self.audit_out(
                    alias,
                    "MODEL_CAPS",
                    "models.serve",
                    "models.caps",
                    &Decision::Allow,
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
