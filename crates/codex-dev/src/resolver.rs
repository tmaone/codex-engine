//! The `dev` and `container` domain resolvers (§12.1, §12.7).

use std::path::PathBuf;

use codex_graph::Resolver;
use codex_proto::{
    Cell, CellKind, CellPath, CodexError, DataValue, ErrorCode, ErrorPayload, Facet, FacetMap,
    SegmentKind,
};
use serde_json::{Value as JsonValue, json};

use codex_toolchain::{ToolchainId, ToolchainStore};

use crate::container;
use crate::db;
use crate::model::{DevModel, SUBDOMOMAIN_FAMILY, tree_json};
use crate::views;

fn keys_of(path: &CellPath) -> Vec<String> {
    let mut keys = Vec::new();
    for segment in &path.segments {
        if let SegmentKind::Key(name) = &segment.kind {
            keys.push(name.clone());
        }
    }
    keys
}

fn cell(path: &CellPath, value: JsonValue, desc: &str) -> Cell {
    let data = DataValue::from_json(value).unwrap_or(DataValue::Null);
    let mut cell = Cell::with_basic_facets(path.clone(), CellKind::Configuration, data);
    cell.set_facet(Facet::Desc, DataValue::Str(desc.to_string()));
    cell
}

fn not_found(path: &CellPath, candidates: Vec<String>) -> CodexError {
    CodexError::NotFound {
        path: path.to_string(),
        candidates,
    }
}

/// The `dev` root-domain resolver.
#[derive(Debug, Clone)]
pub struct DevResolver {
    model: DevModel,
    path: String,
    root: PathBuf,
    ext: Vec<String>,
}

impl DevResolver {
    /// A resolver over the built-in model, one PATH snapshot, one working directory and the
    /// enabled extension families.
    pub fn new(model: DevModel, path: &str, root: PathBuf, ext: Vec<String>) -> Self {
        Self {
            model,
            path: path.to_string(),
            root,
            ext,
        }
    }

    /// The resolver from the environment.
    pub fn from_env() -> Self {
        let store = ToolchainStore::from_env();
        let ext = store
            .current()
            .and_then(|text| ToolchainId::parse(&text).ok())
            .map(|id| id.ext)
            .unwrap_or_default();
        // T185: the graph's location root is the home directory, not the process cwd — a
        // `dev.files` view resolves a relative path against it, so the caller's cwd is irrelevant
        let root = std::env::var_os("HOME")
            .map(PathBuf::from)
            .filter(|home| !home.as_os_str().is_empty())
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
        Self::new(
            DevModel::builtin(),
            &std::env::var("PATH").unwrap_or_default(),
            root,
            ext,
        )
    }

    fn subdomain_cell(&self, name: &str) -> Option<JsonValue> {
        let toolset = self.model.subdomain(name)?;
        Some(json!({
            "name": name,
            "path": format!("dev.{name}"),
            "enabled": self.model.enabled_subdomains(&self.ext).contains(&name.to_string()),
            "default": toolset.default,
            "optional": toolset.optional,
            "coverage": toolset.default_coverage(),
            "first_need": "the OS development baseline, then the whole default toolset; optionals are never auto-installed",
        }))
    }

    fn resolve_keys(&self, path: &CellPath, keys: &[String]) -> Result<JsonValue, CodexError> {
        if keys.is_empty() || keys[0] == "tree" {
            return Ok(tree_json(&self.model, &self.ext));
        }
        // T171: `dev.baseline` — the OS development baseline execution plan (report only)
        if keys[0] == "baseline" {
            let platform = db::baseline_platform();
            let id = ToolchainId::host(&self.path);
            return Ok(db::baseline_plan(platform, &self.path, &id));
        }
        // T171: `dev.<subdomain>.ensure` — the dry-run ensure plan of the whole default toolset
        if keys.len() == 2 && keys[1] == "ensure" && self.model.subdomain(&keys[0]).is_some() {
            let id = ToolchainId::host(&self.path);
            return db::ensure_plan(&self.model, &keys[0], &id, &self.path, true)
                .ok_or_else(|| not_found(path, vec!["ensure".to_string()]));
        }
        match keys[0].as_str() {
            "enabled" => Ok(json!(self.model.enabled_subdomains(&self.ext))),
            "lang" => {
                if keys.len() == 1 {
                    let rows: Vec<JsonValue> = self
                        .model
                        .languages()
                        .into_iter()
                        .map(|(id, row)| {
                            json!({
                                "id": id,
                                "tier": row.tier,
                                "compiler": row.compiler,
                                "package_manager": row.package_manager,
                                "lsp": row.lsp,
                            })
                        })
                        .collect();
                    return Ok(json!({"languages": rows}));
                }
                let id = &keys[1];
                let Some(row) = self.model.lang(id) else {
                    return Err(not_found(path, self.model.language_ids()));
                };
                if keys.len() == 2 {
                    return Ok(json!({
                        "id": id,
                        "tier": row.tier,
                        "row": row.row(),
                        "lsp": {"server": row.lsp, "provider": row.lsp_provider, "licence": row.lsp_licence},
                        "default": row.default,
                        "optional": row.optional,
                    }));
                }
                let field = keys[2].as_str();
                let row_value = serde_json::to_value(row).unwrap_or(JsonValue::Null);
                if let Some(value) = row_value.get(field) {
                    return Ok(value.clone());
                }
                if field == "pep668" {
                    let python = codex_toolchain::probe_on_path(&row.compiler, &self.path);
                    let answer = python
                        .as_deref()
                        .and_then(crate::model::pep668_answer)
                        .unwrap_or(json!({"managed": false}));
                    return Ok(answer);
                }
                Err(not_found(
                    path,
                    vec![
                        "compiler".to_string(),
                        "build".to_string(),
                        "package_manager".to_string(),
                        "lint".to_string(),
                        "format".to_string(),
                        "lsp".to_string(),
                        "version_manager".to_string(),
                        "pep668".to_string(),
                    ],
                ))
            }
            "lsp" => {
                if keys.len() == 1 {
                    return Ok(json!({"servers": self.model.lsp_servers(&self.path)}));
                }
                if keys[1] == "installed" {
                    // T185: the language server resolved through the declared server id AND
                    // PATH: the resolved path, or null with the reason
                    let rows: Vec<JsonValue> = self
                        .model
                        .languages()
                        .into_iter()
                        .filter(|(_, row)| !row.lsp.is_empty())
                        .map(|(lang, row)| {
                            let file_named = row.lsp.contains('.') || row.lsp.contains(' ');
                            let resolved = if file_named {
                                None
                            } else {
                                codex_toolchain::probe_on_path(&row.lsp, &self.path)
                                    .map(|path| path.display().to_string())
                            };
                            let reason = if file_named {
                                Some(format!(
                                    "`{}` is a file-named server, not a binary on PATH",
                                    row.lsp
                                ))
                            } else if resolved.is_none() {
                                Some(format!("`{}` is not on PATH", row.lsp))
                            } else {
                                None
                            };
                            json!({
                                "lang": lang,
                                "server": row.lsp,
                                "declared": row.lsp,
                                "provider": row.lsp_provider,
                                "licence": row.lsp_licence,
                                "resolved": resolved,
                                "reason": reason,
                            })
                        })
                        .collect();
                    return Ok(json!({"servers": rows}));
                }
                Err(not_found(
                    path,
                    vec!["servers".to_string(), "installed".to_string()],
                ))
            }
            "edit" => {
                let view = self.model.edit_view();
                if keys.len() == 1 {
                    return Ok(view);
                }
                view.get(&keys[1])
                    .cloned()
                    .ok_or_else(|| not_found(path, vec!["user".to_string(), "agent".to_string()]))
            }
            "db" => {
                let view = db::db_view(&self.model);
                if keys.len() == 1 {
                    return Ok(view);
                }
                view.get(&keys[1]).cloned().ok_or_else(|| {
                    not_found(
                        path,
                        vec![
                            "default".to_string(),
                            "optional".to_string(),
                            "installed".to_string(),
                            "state".to_string(),
                        ],
                    )
                })
            }
            "files" => {
                if keys.len() == 1 {
                    return Ok(json!({
                        "types": views::VIEW_TYPES,
                        "rule": "fs owns bytes; dev.files.<type> owns structure and is offered only when its toolset is enabled",
                    }));
                }
                // T185: `dev.files.types.<mime>` lists the view type for a MIME type
                if keys[1] == "types" {
                    let types: Vec<JsonValue> = views::VIEW_TYPES
                        .iter()
                        .map(|filetype| {
                            json!({
                                "type": filetype,
                                "mime": views::mime_of(filetype),
                                "fields": views::view_fields(filetype),
                            })
                        })
                        .collect();
                    if keys.len() == 2 {
                        return Ok(json!({"types": types}));
                    }
                    return match views::type_of_mime(&keys[2]) {
                        Some(filetype) => Ok(json!({
                            "type": filetype,
                            "mime": keys[2],
                            "fields": views::view_fields(filetype),
                        })),
                        None => Err(not_found(
                            path,
                            views::VIEW_TYPES
                                .iter()
                                .map(|t| views::mime_of(t).to_string())
                                .collect(),
                        )),
                    };
                }
                // T185: `dev.files."<path>"[.<field>]` — the type comes from the extension and
                // the path is resolved against the graph root (absolute unchanged; a missing
                // path is the typed absence)
                if !views::VIEW_TYPES.contains(&keys[1].as_str()) {
                    let file = keys[1].as_str();
                    let Some(filetype) = views::infer_type(file) else {
                        return Err(CodexError::Coded(ErrorPayload::new(
                            ErrorCode::NotFound,
                            format!(
                                "no view for `{file}`: its extension names none of {} (or use dev.files.<type>.<file>.<field>)",
                                views::VIEW_TYPES.join(", ")
                            ),
                        )));
                    };
                    let offered = self.model.view_offered(filetype, &self.ext);
                    if !offered {
                        return Err(CodexError::Coded(ErrorPayload::new(
                            ErrorCode::NotFound,
                            format!(
                                "dev.files.{filetype} is not offered: enable its toolset first"
                            ),
                        )));
                    }
                    if keys.len() == 2 {
                        let mut values = serde_json::Map::new();
                        for field in views::view_fields(filetype) {
                            if let Ok(value) = views::view(&self.root, filetype, file, field) {
                                values.insert(field.to_string(), value);
                            }
                        }
                        if values.is_empty() {
                            return Err(CodexError::Coded(ErrorPayload::new(
                                ErrorCode::NotFound,
                                format!(
                                    "cannot read {} relative to the graph root {}",
                                    file,
                                    self.root.display()
                                ),
                            )));
                        }
                        return Ok(json!({"file": file, "type": filetype, "values": values}));
                    }
                    return views::view(&self.root, filetype, file, &keys[2]).map_err(|message| {
                        CodexError::Coded(ErrorPayload::new(ErrorCode::NotFound, message))
                    });
                }
                let filetype = keys[1].as_str();
                let offered = self.model.view_offered(filetype, &self.ext);
                if keys.len() == 2 {
                    return Ok(json!({
                        "type": filetype,
                        "fields": views::view_fields(filetype),
                        "offered": offered,
                    }));
                }
                if !offered {
                    return Err(CodexError::Coded(ErrorPayload::new(
                        ErrorCode::NotFound,
                        format!("dev.files.{filetype} is not offered: enable its toolset first"),
                    )));
                }
                let file = &keys[2];
                if keys.len() == 3 {
                    let mut values = serde_json::Map::new();
                    for field in views::view_fields(filetype) {
                        if let Ok(value) = views::view(&self.root, filetype, file, field) {
                            values.insert(field.to_string(), value);
                        }
                    }
                    return Ok(json!({"file": file, "type": filetype, "values": values}));
                }
                views::view(&self.root, filetype, file, &keys[3]).map_err(|message| {
                    CodexError::Coded(ErrorPayload::new(ErrorCode::NotFound, message))
                })
            }
            other => {
                if let Some(value) = self.subdomain_cell(other) {
                    return Ok(value);
                }
                Err(not_found(path, {
                    let mut candidates: Vec<String> = SUBDOMOMAIN_FAMILY
                        .iter()
                        .map(|(sub, _)| (*sub).to_string())
                        .collect();
                    candidates.sort();
                    candidates.dedup();
                    candidates.extend(
                        ["lang", "lsp", "edit", "db", "files", "tree", "enabled"]
                            .iter()
                            .map(|s| (*s).to_string()),
                    );
                    candidates
                }))
            }
        }
    }
}

impl Resolver for DevResolver {
    fn domain(&self) -> &'static str {
        "dev"
    }

    fn resolve(&self, path: &CellPath) -> Result<Cell, CodexError> {
        let keys = keys_of(path);
        let value = self.resolve_keys(path, &keys)?;
        Ok(cell(path, value, &format!("dev.{}", keys.join("."))))
    }

    fn children(&self, path: &CellPath) -> Result<Vec<Cell>, CodexError> {
        let keys = keys_of(path);
        if !keys.is_empty() {
            return Ok(Vec::new());
        }
        let subs: Vec<JsonValue> = tree_json(&self.model, &self.ext)["subdomains"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let mut children = Vec::new();
        for sub in subs {
            let name = sub["name"].as_str().map(str::to_string);
            if let Some(name) = name
                && let Ok(child_path) = format!("dev.{name}").parse::<CellPath>()
            {
                children.push(cell(&child_path, sub, &format!("dev.{name}")));
            }
        }
        Ok(children)
    }

    fn facets(&self, path: &CellPath, _wanted: &[Facet]) -> Result<FacetMap, CodexError> {
        Ok(self.resolve(path)?.facets)
    }
}

/// The `container` root-domain resolver.
#[derive(Debug, Clone)]
pub struct ContainerResolver {
    path: String,
    root: PathBuf,
}

impl ContainerResolver {
    /// A resolver over one PATH snapshot and working directory.
    pub fn new(path: &str, root: PathBuf) -> Self {
        Self {
            path: path.to_string(),
            root,
        }
    }

    /// The resolver from the environment.
    pub fn from_env() -> Self {
        Self::new(
            &std::env::var("PATH").unwrap_or_default(),
            std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
        )
    }
}

impl Resolver for ContainerResolver {
    fn domain(&self) -> &'static str {
        "container"
    }

    fn resolve(&self, path: &CellPath) -> Result<Cell, CodexError> {
        let keys = keys_of(path);
        let runtime = container::default_runtime(&self.path);
        if keys.is_empty() {
            let value = json!({
                "runtimes": container::RUNTIMES,
                "runtime": runtime,
                "fields": container::READ_FIELDS,
                "write_ops": container::WRITE_OPS,
            });
            return Ok(cell(path, value, "container"));
        }
        let runtime = keys[0].clone();
        if keys.len() == 1 {
            let value = json!({
                "runtime": runtime,
                "fields": container::READ_FIELDS,
                "write_ops": container::WRITE_OPS,
                "note": "operations go through the write gate",
            });
            return Ok(cell(path, value, &format!("container.{runtime}")));
        }
        let field = keys[1].as_str();
        if container::WRITE_OPS.contains(&field) {
            return Err(CodexError::Coded(ErrorPayload::new(
                ErrorCode::GrantDenied,
                format!(
                    "container.{runtime}.{field} is a write: the write gate refuses it without a grant"
                ),
            )));
        }
        let value = match field {
            "version" => container::version(&runtime).map_err(|message| {
                CodexError::Coded(ErrorPayload::new(ErrorCode::Validation, message))
            })?,
            "ps" => container::ps(&runtime).map_err(|message| {
                CodexError::Coded(ErrorPayload::new(ErrorCode::Validation, message))
            })?,
            "images" => container::images(&runtime).map_err(|message| {
                CodexError::Coded(ErrorPayload::new(ErrorCode::Validation, message))
            })?,
            "running" => container::running(&runtime).map_err(|message| {
                CodexError::Coded(ErrorPayload::new(ErrorCode::Validation, message))
            })?,
            "limits" => container::limits(&runtime),
            "compose" => container::compose(&runtime, &self.root),
            "build" => container::build(&runtime, &self.root),
            _other => {
                return Err(not_found(
                    path,
                    container::READ_FIELDS
                        .iter()
                        .map(|f| (*f).to_string())
                        .chain(container::WRITE_OPS.iter().map(|f| (*f).to_string()))
                        .collect::<Vec<_>>(),
                ));
            }
        };
        Ok(cell(path, value, &format!("container.{runtime}.{field}")))
    }

    fn children(&self, path: &CellPath) -> Result<Vec<Cell>, CodexError> {
        let keys = keys_of(path);
        if !keys.is_empty() {
            return Ok(Vec::new());
        }
        let mut children = Vec::new();
        for runtime in container::RUNTIMES {
            if let Ok(child_path) = format!("container.{runtime}").parse::<CellPath>() {
                children.push(cell(
                    &child_path,
                    json!({"runtime": runtime, "fields": container::READ_FIELDS}),
                    &format!("container.{runtime}"),
                ));
            }
        }
        Ok(children)
    }

    fn facets(&self, path: &CellPath, _wanted: &[Facet]) -> Result<FacetMap, CodexError> {
        Ok(self.resolve(path)?.facets)
    }
}
