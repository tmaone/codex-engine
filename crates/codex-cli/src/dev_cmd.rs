//! `codex dev` and `codex container` handlers (§12; M7.5; ORD-154).

use codex_dev::{DevModel, container, db, views};
use codex_proto::{CodexError, ErrorCode, ErrorPayload};
use codex_toolchain::{ToolchainId, ToolchainStore, probe_on_path};
use serde_json::{Value as JsonValue, json};

fn validation(message: impl Into<String>) -> CodexError {
    CodexError::Coded(ErrorPayload::new(ErrorCode::Validation, message))
}

fn path_var() -> String {
    std::env::var("PATH").unwrap_or_default()
}

fn json_string(value: &JsonValue) -> Result<String, CodexError> {
    serde_json::to_string_pretty(value)
        .map_err(|error| validation(format!("cannot serialize: {error}")))
}

fn current_id() -> ToolchainId {
    let store = ToolchainStore::from_env();
    store
        .current()
        .and_then(|text| ToolchainId::parse(&text).ok())
        .unwrap_or_else(|| ToolchainId::host(&path_var()))
}

/// Run `codex dev …`.
pub(crate) fn run_dev(cmd: crate::cli::DevCommand) -> Result<String, CodexError> {
    use crate::cli::{DevCommand, DevDbCommand};
    let model = DevModel::builtin();
    let path = path_var();
    let id = current_id();
    match cmd {
        DevCommand::Tree { json } => {
            let value = codex_dev::tree_json(&model, &id.ext);
            if json {
                json_string(&value)
            } else {
                let mut out = format!(
                    "dev domain (toolchain {}, ext: {})\n",
                    id.canonical(),
                    if id.ext.is_empty() {
                        "-".to_string()
                    } else {
                        id.ext.join(",")
                    }
                );
                for sub in value["subdomains"].as_array().into_iter().flatten() {
                    out.push_str(&format!(
                        "  {} default=[{}] optional=[{}]{} coverage {:.2}\n",
                        sub["name"].as_str().unwrap_or(""),
                        join(&sub["default"]),
                        join(&sub["optional"]),
                        if sub["enabled"].as_bool().unwrap_or(false) {
                            " enabled"
                        } else {
                            ""
                        },
                        sub["coverage"].as_f64().unwrap_or(0.0),
                    ));
                }
                out.push_str(&format!("enabled: {}\n", join(&value["enabled"])));
                Ok(out)
            }
        }
        DevCommand::Lang { id: lang, json } => match lang {
            Some(id) => {
                let Some(row) = model.lang(&id) else {
                    return Err(validation(format!(
                        "unknown language `{id}` (known: {})",
                        model.language_ids().join(", ")
                    )));
                };
                let python = probe_on_path(&row.compiler, &path);
                let pep668 = python
                    .as_deref()
                    .and_then(codex_dev::pep668_answer)
                    .unwrap_or(json!({"managed": false}));
                let value = json!({
                    "id": id,
                    "tier": row.tier,
                    "row": row.row(),
                    "lsp": {"server": row.lsp, "provider": row.lsp_provider, "licence": row.lsp_licence},
                    "default": row.default,
                    "optional": row.optional,
                    "pep668": pep668,
                });
                if json {
                    json_string(&value)
                } else {
                    Ok(format!(
                        "dev.lang.{id} ({}) compiler={} build={} pkg={} lint={} format={} lsp={} ({}, {}) version_manager={}\n",
                        row.tier,
                        row.compiler,
                        row.build,
                        row.package_manager,
                        row.lint,
                        row.format,
                        row.lsp,
                        row.lsp_provider,
                        row.lsp_licence,
                        row.version_manager
                    ))
                }
            }
            None => {
                let rows: Vec<JsonValue> = model
                    .languages()
                    .into_iter()
                    .map(|(id, row)| json!({"id": id, "tier": row.tier, "compiler": row.compiler, "package_manager": row.package_manager, "lsp": row.lsp}))
                    .collect();
                if json {
                    json_string(&json!({"languages": rows}))
                } else {
                    let mut out = String::new();
                    for row in rows {
                        out.push_str(&format!(
                            "{} ({}) {} pkg={} lsp={}\n",
                            row["id"].as_str().unwrap_or(""),
                            row["tier"].as_str().unwrap_or(""),
                            row["compiler"].as_str().unwrap_or(""),
                            row["package_manager"].as_str().unwrap_or(""),
                            row["lsp"].as_str().unwrap_or(""),
                        ));
                    }
                    Ok(out)
                }
            }
        },
        DevCommand::Lsp { json } => {
            let servers = model.lsp_servers(&path);
            if json {
                json_string(&json!({"servers": servers}))
            } else {
                let mut out = String::new();
                for server in servers {
                    out.push_str(&format!(
                        "{} {} ({}, {}) installed={}\n",
                        server["lang"].as_str().unwrap_or(""),
                        server["server"].as_str().unwrap_or(""),
                        server["provider"].as_str().unwrap_or(""),
                        server["licence"].as_str().unwrap_or(""),
                        server["installed"]
                    ));
                }
                Ok(out)
            }
        }
        DevCommand::Edit { json } => {
            let view = model.edit_view();
            if json {
                json_string(&view)
            } else {
                Ok(format!(
                    "dev.edit.user editors: {}\ndev.edit.agent transforms: {} (requires_editor=false)\n",
                    join(&view["user"]["editors"]),
                    join(&JsonValue::Array(
                        view["agent"]["transforms"]
                            .as_array()
                            .map(|t| t.iter().map(|x| x["name"].clone()).collect::<Vec<_>>())
                            .unwrap_or_default()
                    )),
                ))
            }
        }
        DevCommand::Db { command } => match command {
            DevDbCommand::Status { json } => {
                let view = db::db_view(&model);
                if json {
                    json_string(&view)
                } else {
                    Ok(format!(
                        "dev.db default=[{}] optional=[{}] installed={}\n",
                        join(&view["default"]),
                        join(&view["optional"]),
                        view["installed"]
                    ))
                }
            }
            DevDbCommand::Query {
                sql,
                simulate,
                json,
            } => {
                let outcome = db::query(&model, &id, &path, &sql, simulate);
                let value = serde_json::to_value(&outcome)
                    .map_err(|error| validation(format!("cannot serialize: {error}")))?;
                if json {
                    json_string(&value)
                } else {
                    let mut out = format!(
                        "{}{} default=[{}] optional=[{}]\n",
                        if outcome.first_query {
                            "first query: ensured "
                        } else {
                            "query: "
                        },
                        outcome.sql,
                        outcome.default.join(","),
                        outcome.optional.join(","),
                    );
                    for tool in &outcome.tools {
                        out.push_str(&format!(
                            "  {} present_before={} manager={} argv={} present_after={}\n",
                            tool.tool,
                            tool.present_before,
                            tool.manager.as_deref().unwrap_or("-"),
                            tool.argv.join(" "),
                            tool.present_after,
                        ));
                    }
                    if let Some(result) = &outcome.result {
                        out.push_str(&format!("result: {result}\n"));
                    }
                    if let Some(error) = &outcome.error {
                        out.push_str(&format!("error: {error}\n"));
                    }
                    Ok(out)
                }
            }
        },
        DevCommand::Files {
            filetype,
            file,
            field,
            json,
        } => {
            let root = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
            let value = views::view(&root, &filetype, &file, &field).map_err(validation)?;
            if json {
                json_string(&value)
            } else {
                Ok(format!(
                    "dev.files.{filetype}.{file}.{field} = {}\n",
                    serde_json::to_string(&value).unwrap_or_default()
                ))
            }
        }
    }
}

fn join(value: &JsonValue) -> String {
    value
        .as_array()
        .map(|items| {
            items
                .iter()
                .map(|item| item.as_str().unwrap_or("").to_string())
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default()
}

/// Run `codex container …`.
pub(crate) fn run_container(cmd: crate::cli::ContainerCommand) -> Result<String, CodexError> {
    use crate::cli::ContainerCommand;
    let path = path_var();
    let render = |value: JsonValue, json: bool| -> Result<String, CodexError> {
        if json {
            json_string(&value)
        } else {
            Ok(format!(
                "{}\n",
                serde_json::to_string(&value).unwrap_or_default()
            ))
        }
    };
    match cmd {
        ContainerCommand::Ps { runtime, json } => {
            let runtime = runtime.unwrap_or_else(|| container::default_runtime(&path));
            let view = container::ps(&runtime).map_err(validation)?;
            if json {
                json_string(&view)
            } else {
                let mut out = String::new();
                for c in view["containers"].as_array().into_iter().flatten() {
                    out.push_str(&format!(
                        "{} {} {} {}\n",
                        c["id"].as_str().unwrap_or(""),
                        c["image"].as_str().unwrap_or(""),
                        c["status"].as_str().unwrap_or(""),
                        c["name"].as_str().unwrap_or("")
                    ));
                }
                if out.is_empty() {
                    out.push_str("no containers\n");
                }
                Ok(out)
            }
        }
        ContainerCommand::Images { runtime, json } => {
            let runtime = runtime.unwrap_or_else(|| container::default_runtime(&path));
            render(container::images(&runtime).map_err(validation)?, json)
        }
        ContainerCommand::Version { runtime, json } => {
            let runtime = runtime.unwrap_or_else(|| container::default_runtime(&path));
            render(container::version(&runtime).map_err(validation)?, json)
        }
        ContainerCommand::Limits { runtime, json } => {
            let runtime = runtime.unwrap_or_else(|| container::default_runtime(&path));
            render(container::limits(&runtime), json)
        }
        ContainerCommand::Run { image, runtime } => {
            let _ = runtime;
            Err(CodexError::Coded(ErrorPayload::new(
                ErrorCode::GrantDenied,
                format!(
                    "container.run ({image}) is a write: the write gate refuses it without a grant"
                ),
            )))
        }
    }
}
