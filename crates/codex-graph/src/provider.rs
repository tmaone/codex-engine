//! The provider table (§7.7, R26): standard operations mapped to modern utilities when they are
//! present — routable, never replaced. The table is data (`providers.toml`), the resolver picks the
//! first present preferred tool, then the fallback chain, then the native command, and answers
//! with the argv the caller should run.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use codex_proto::{Cell, CellKind, CellPath, CodexError, DataValue, Facet, FacetMap, SegmentKind};
use serde::{Deserialize, Serialize};
use serde_json::{Value as JsonValue, json};

use crate::resolver::{Resolver, child_path, nearby};

/// One operation of the provider table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct OpSpec {
    /// What the operation does.
    #[serde(default)]
    pub desc: String,
    /// The preferred tools, in order.
    #[serde(default)]
    pub prefer: Vec<String>,
    /// The fallback tools when nothing preferred is present.
    #[serde(default)]
    pub fallback: Vec<String>,
    /// Per-tool arguments.
    #[serde(default)]
    pub args: BTreeMap<String, Vec<String>>,
}

/// The provider table: operation → preference lists.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ProviderTable {
    ops: BTreeMap<String, OpSpec>,
}

#[derive(Debug, Deserialize)]
struct TableFile {
    ops: BTreeMap<String, OpSpec>,
}

impl ProviderTable {
    /// The built-in table (the modern utilities are routable defaults).
    pub fn builtin() -> Self {
        let file: TableFile =
            toml::from_str(include_str!("../providers.toml")).unwrap_or(TableFile {
                ops: BTreeMap::new(),
            });
        Self { ops: file.ops }
    }

    /// Overlay a user table (entries override built-ins per op).
    pub fn with_user(mut self, path: Option<&Path>) -> Self {
        let Some(path) = path else { return self };
        let Ok(text) = std::fs::read_to_string(path) else {
            return self;
        };
        let Ok(file) = toml::from_str::<TableFile>(&text) else {
            return self;
        };
        for (op, spec) in file.ops {
            self.ops.insert(op, spec);
        }
        self
    }

    /// The operation names, sorted.
    pub fn ops(&self) -> Vec<String> {
        self.ops.keys().cloned().collect()
    }

    /// One operation.
    pub fn op(&self, name: &str) -> Option<&OpSpec> {
        self.ops.get(name)
    }

    /// Resolve one operation against a `PATH` snapshot: the first present preferred tool, else the
    /// first present fallback, else the native command (marked unavailable when nothing is on
    /// `PATH`).
    pub fn resolve(&self, op: &str, path_var: &str) -> Option<Resolved> {
        let spec = self.ops.get(op)?;
        let mut tried: Vec<JsonValue> = Vec::new();
        for (source, list) in [("prefer", &spec.prefer), ("fallback", &spec.fallback)] {
            for tool in list {
                let present = on_path(tool, path_var);
                tried.push(json!({"tool": tool, "layer": source, "present": present}));
                if present {
                    let args = spec.args.get(tool).cloned().unwrap_or_default();
                    let mut argv = vec![tool.clone()];
                    argv.extend(args.iter().cloned());
                    return Some(Resolved {
                        op: op.to_string(),
                        tool: tool.clone(),
                        args,
                        source: source.to_string(),
                        argv,
                        available: true,
                        tried,
                    });
                }
            }
        }
        let native = spec
            .prefer
            .iter()
            .chain(spec.fallback.iter())
            .find(|tool| tool.starts_with("builtin:"))
            .cloned()
            .or_else(|| spec.fallback.last().cloned())
            .unwrap_or_default();
        Some(Resolved {
            op: op.to_string(),
            tool: native.clone(),
            args: Vec::new(),
            source: "native".to_string(),
            argv: vec![native],
            available: false,
            tried,
        })
    }
}

/// A resolved operation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Resolved {
    /// The operation.
    pub op: String,
    /// The chosen tool.
    pub tool: String,
    /// The arguments for the tool.
    pub args: Vec<String>,
    /// Which layer answered: `prefer`, `fallback` or `native`.
    pub source: String,
    /// The argv the caller runs.
    pub argv: Vec<String>,
    /// Whether the chosen tool is on PATH.
    pub available: bool,
    /// Every candidate that was tried, in order.
    pub tried: Vec<JsonValue>,
}

/// Whether `tool` is an executable on an explicit `PATH`.
pub fn on_path(tool: &str, path_var: &str) -> bool {
    for dir in path_var.split(':').filter(|d| !d.is_empty()) {
        let candidate = Path::new(dir).join(tool);
        if is_executable(&candidate) {
            return true;
        }
    }
    false
}

#[cfg(unix)]
fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path)
        .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}

#[cfg(not(unix))]
fn is_executable(path: &Path) -> bool {
    path.is_file()
}

/// The config file: `CODEX_CONFIG_HOME/providers.toml`, else `$XDG_CONFIG_HOME/codex/providers.toml`,
/// else `~/.config/codex/providers.toml`.
pub fn config_path() -> Option<PathBuf> {
    if let Ok(dir) = std::env::var("CODEX_CONFIG_HOME")
        && !dir.is_empty()
    {
        return Some(PathBuf::from(dir).join("providers.toml"));
    }
    if let Ok(dir) = std::env::var("XDG_CONFIG_HOME")
        && !dir.is_empty()
    {
        return Some(PathBuf::from(dir).join("codex").join("providers.toml"));
    }
    let home = std::env::var("HOME").ok()?;
    Some(PathBuf::from(home).join(".config/codex/providers.toml"))
}

/// The `provider` domain resolver: `provider.<op>` is the resolved choice, `provider.<op>.argv`
/// the argv, `provider.<op>.tried` the candidate layers.
#[derive(Debug, Clone)]
pub struct ProviderResolver {
    path_var: String,
    table: ProviderTable,
}

impl ProviderResolver {
    /// A resolver over an explicit `PATH` snapshot and table.
    pub fn new(path_var: &str, table: ProviderTable) -> Self {
        Self {
            path_var: path_var.to_string(),
            table,
        }
    }

    /// The resolver from the environment.
    pub fn from_env() -> Self {
        let path_var = std::env::var("PATH").unwrap_or_default();
        let config = config_path();
        let table = ProviderTable::builtin().with_user(config.as_deref());
        Self::new(&path_var, table)
    }

    /// The table behind the resolver.
    pub fn table(&self) -> &ProviderTable {
        &self.table
    }

    /// Resolve one operation against this resolver's PATH.
    pub fn resolve_op(&self, op: &str) -> Option<Resolved> {
        self.table.resolve(op, &self.path_var)
    }
}

fn keys_of(path: &CellPath) -> Vec<String> {
    let mut keys = Vec::new();
    for segment in &path.segments {
        if let SegmentKind::Key(name) = &segment.kind {
            keys.push(name.clone());
        }
    }
    keys
}

impl Resolver for ProviderResolver {
    fn domain(&self) -> &'static str {
        "provider"
    }

    fn resolve(&self, path: &CellPath) -> Result<Cell, CodexError> {
        let keys = keys_of(path);
        if keys.is_empty() {
            let ops: Vec<JsonValue> = self
                .table
                .ops
                .iter()
                .map(|(op, spec)| {
                    json!({
                        "op": op,
                        "desc": spec.desc,
                        "prefer": spec.prefer,
                        "fallback": spec.fallback,
                    })
                })
                .collect();
            let value = DataValue::from_json(json!({"ops": ops})).unwrap_or(DataValue::Null);
            let mut cell = Cell::new(path.clone(), CellKind::Configuration, value.clone());
            cell.set_facet(Facet::Value, value);
            cell.set_facet(Facet::Kind, CellKind::Configuration.to_value());
            cell.set_facet(Facet::Type, DataValue::Str("Map[ops]".to_string()));
            cell.set_facet(
                Facet::Desc,
                DataValue::Str(
                    "the provider table: operations mapped to preferred tools (routable, never replaced)"
                        .to_string(),
                ),
            );
            cell.set_facet(Facet::DescOrigin, DataValue::Str("generated".to_string()));
            cell.set_facet(Facet::Tier, DataValue::Int(2));
            return Ok(cell);
        }
        let op = &keys[0];
        let Some(resolved) = self.resolve_op(op) else {
            return Err(CodexError::NotFound {
                path: path.to_string(),
                candidates: nearby(op, self.table.ops().iter().map(String::as_str)),
            });
        };
        let (value, type_label) = if keys.len() > 1 {
            match keys[1].as_str() {
                "argv" => (json!(resolved.argv), "List[String]"),
                "tool" => (json!(resolved.tool), "String"),
                "tried" => (json!(resolved.tried), "List[Layer]"),
                _ => {
                    return Err(CodexError::NotFound {
                        path: path.to_string(),
                        candidates: vec![
                            "argv".to_string(),
                            "tool".to_string(),
                            "tried".to_string(),
                        ],
                    });
                }
            }
        } else {
            (
                serde_json::to_value(&resolved).unwrap_or(JsonValue::Null),
                "Map[op,tool,args,source,argv,available,tried]",
            )
        };
        let data = DataValue::from_json(value).unwrap_or(DataValue::Null);
        let mut cell = Cell::new(path.clone(), CellKind::Configuration, data.clone());
        cell.set_facet(Facet::Value, data);
        cell.set_facet(Facet::Kind, CellKind::Configuration.to_value());
        cell.set_facet(Facet::Type, DataValue::Str(type_label.to_string()));
        cell.set_facet(
            Facet::Desc,
            DataValue::Str(format!(
                "provider.{op} resolved to `{}` ({})",
                resolved.tool, resolved.source
            )),
        );
        cell.set_facet(Facet::DescOrigin, DataValue::Str("generated".to_string()));
        cell.set_facet(Facet::Tier, DataValue::Int(2));
        cell.set_facet(Facet::Status, DataValue::Str(resolved.source.clone()));
        Ok(cell)
    }

    fn children(&self, path: &CellPath) -> Result<Vec<Cell>, CodexError> {
        let keys = keys_of(path);
        if !keys.is_empty() {
            return Ok(Vec::new());
        }
        let mut cells = Vec::new();
        for op in self.table.ops() {
            let child = child_path(path, &op);
            if let Ok(cell) = self.resolve(&child) {
                cells.push(cell);
            }
        }
        Ok(cells)
    }

    fn facets(&self, path: &CellPath, _wanted: &[Facet]) -> Result<FacetMap, CodexError> {
        Ok(self.resolve(path)?.facets)
    }
}
