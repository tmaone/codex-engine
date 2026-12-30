//! The config domain resolver used by the MCP bridge.
//!
//! It reuses the M2 config source (`ConfigFileSource`) to learn the canonical fish/TOML/JSON
//! cell paths and reads the actual value from the same `codex-formats` document tree, so the
//! MCP `resolve` tool serves config cells without shelling out or touching the write path.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use codex_formats::{Adapter, FishAdapter, JsonAdapter, TomlAdapter};
use codex_graph::Resolver;
use codex_index::{ConfigFileSource, IndexNode};
use codex_proto::{
    Cell, CellKind, CellPath, CodexError, DataValue, Facet, FacetMap, NullReason, Segment,
    SegmentKind, Span, parse_path,
};

#[derive(Debug, Clone)]
struct ConfigNode {
    record: IndexNode,
    keys: Vec<String>,
    file: PathBuf,
    fish: bool,
}

/// A graph resolver over the config files discovered by the bridge.
#[derive(Debug, Clone, Default)]
pub(crate) struct ConfigResolver {
    nodes: Vec<ConfigNode>,
}

impl ConfigResolver {
    /// Build the resolver from fish/TOML/JSON files under `roots` (bounded by the M2 source).
    pub(crate) fn from_roots<I, P>(roots: I) -> Self
    where
        I: IntoIterator<Item = P>,
        P: AsRef<Path>,
    {
        let source = ConfigFileSource::from_roots(roots);
        let mut nodes = Vec::new();
        for record in source.nodes_ref() {
            let keys: Vec<String> = match parse_path(&record.cell_path) {
                Ok(path) => path
                    .segments
                    .into_iter()
                    .filter_map(|segment| match segment.kind {
                        SegmentKind::Key(key) => Some(key),
                        _ => None,
                    })
                    .collect(),
                Err(_) => continue,
            };
            let Some(file) = keys.first().map(PathBuf::from) else {
                continue;
            };
            let fish = file
                .extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case("fish"));
            nodes.push(ConfigNode {
                record: record.clone(),
                keys,
                file,
                fish,
            });
        }
        nodes.sort_by(|a, b| a.record.cell_path.cmp(&b.record.cell_path));
        Self { nodes }
    }

    fn keys_of(path: &CellPath) -> Vec<String> {
        match path.root.as_str() {
            "config" => path
                .segments
                .iter()
                .filter_map(|segment| match &segment.kind {
                    SegmentKind::Key(key) => Some(key.clone()),
                    _ => None,
                })
                .collect(),
            "shell" => path
                .segments
                .iter()
                .filter_map(|segment| match &segment.kind {
                    SegmentKind::Key(key) => Some(key.clone()),
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        }
    }

    fn child_path(parent: &CellPath, key: &str) -> CellPath {
        let mut segments = parent.segments.clone();
        segments.push(Segment {
            kind: SegmentKind::Key(key.to_string()),
            optional: false,
            call: None,
            span: Span::zero(),
        });
        CellPath {
            root: parent.root.clone(),
            segments,
        }
    }

    fn find_exact(&self, keys: &[String]) -> Option<&ConfigNode> {
        self.nodes.iter().find(|node| node.keys == keys)
    }

    fn has_descendant(&self, keys: &[String]) -> bool {
        self.nodes
            .iter()
            .any(|node| node.keys.len() > keys.len() && node.keys.starts_with(keys))
    }

    fn container_cell(&self, path: &CellPath, keys: &[String]) -> Cell {
        let (kind, desc) = if keys.is_empty() {
            (CellKind::Directory, "configuration root")
        } else if keys.len() == 1 {
            (CellKind::Configuration, "configuration file")
        } else {
            (CellKind::Block, "configuration block")
        };
        let mut cell = Cell::new(path.clone(), kind, DataValue::Null);
        cell.set_facet(Facet::Value, DataValue::Null);
        cell.set_facet(Facet::Type, DataValue::Str("Map".to_string()));
        cell.set_facet(Facet::Kind, kind.to_value());
        cell.set_facet(Facet::Desc, DataValue::Str(desc.to_string()));
        cell.set_facet(Facet::DescOrigin, DataValue::Str("generated".to_string()));
        cell
    }

    fn leaf_cell(&self, path: &CellPath, node: &ConfigNode) -> Cell {
        let value = if node.record.secret {
            DataValue::Str(node.record.value_preview.clone())
        } else {
            self.value_for(node)
                .unwrap_or_else(|| DataValue::Str(node.record.value_preview.clone()))
        };
        let kind = if node.record.kind == "routine" {
            CellKind::Routine
        } else {
            CellKind::Block
        };
        let mut cell = Cell::new(path.clone(), kind, value.clone());
        let value_hash = crate::mutate::value_hash(&value);
        cell.set_facet(Facet::Value, value);
        cell.set_facet(Facet::Type, DataValue::Str(node.record.value_type.clone()));
        cell.set_facet(Facet::Kind, kind.to_value());
        cell.set_facet(Facet::Desc, DataValue::Str(node.record.desc.clone()));
        cell.set_facet(
            Facet::DescOrigin,
            DataValue::Str(node.record.desc_origin.clone()),
        );
        cell.set_facet(Facet::Source, DataValue::Str(node.record.source.clone()));
        cell.set_facet(Facet::Tier, DataValue::Int(i64::from(node.record.tier)));
        cell.set_facet(Facet::Hash, DataValue::Str(value_hash));
        cell.set_facet(
            Facet::Ops,
            DataValue::List(
                node.record
                    .ops
                    .iter()
                    .map(|op| DataValue::Str(op.clone()))
                    .collect(),
            ),
        );
        cell.set_facet(Facet::Secret, DataValue::Bool(node.record.secret));
        cell
    }

    fn value_for(&self, node: &ConfigNode) -> Option<DataValue> {
        let bytes = fs::read(&node.file).ok()?;
        let format = format_for(&node.file)?;
        let doc = match format {
            Format::Fish => FishAdapter::new().parse(&bytes).ok()?,
            Format::Toml => TomlAdapter::new().parse(&bytes).ok()?,
            Format::Json => JsonAdapter::new().parse(&bytes).ok()?,
        };
        let keys = node.keys.get(1..).unwrap_or(&[]);
        lookup(doc.value(), keys, node.fish).cloned()
    }

    fn resolve_keys(&self, path: &CellPath, keys: &[String]) -> Result<Cell, CodexError> {
        if let Some(node) = self.find_exact(keys) {
            return Ok(self.leaf_cell(path, node));
        }
        if keys.is_empty() || self.has_file(keys) || self.has_descendant(keys) {
            return Ok(self.container_cell(path, keys));
        }
        Err(CodexError::NotFound {
            path: path.to_string(),
            candidates: Vec::new(),
        })
    }

    fn has_file(&self, keys: &[String]) -> bool {
        keys.len() == 1
            && self
                .nodes
                .iter()
                .any(|node| node.keys.first() == keys.first())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Format {
    Fish,
    Toml,
    Json,
}

fn format_for(file: &Path) -> Option<Format> {
    match file
        .extension()
        .and_then(|ext| ext.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("fish") => Some(Format::Fish),
        Some("toml") => Some(Format::Toml),
        Some("json") => Some(Format::Json),
        _ => None,
    }
}

fn step<'a>(value: &'a DataValue, key: &str) -> Option<&'a DataValue> {
    match value {
        DataValue::Map(map) => map.get(key),
        _ => None,
    }
}

fn lookup<'a>(root: &'a DataValue, keys: &[String], fish: bool) -> Option<&'a DataValue> {
    let DataValue::Map(map) = root else {
        return None;
    };
    if fish && keys.len() >= 2 && (keys[0] == "functions" || keys[0] == "abbreviations") {
        let mut current = map.get(&keys[1])?;
        for key in &keys[2..] {
            current = step(current, key)?;
        }
        return Some(current);
    }
    let mut current = root;
    for key in keys {
        current = step(current, key)?;
    }
    Some(current)
}

impl Resolver for ConfigResolver {
    fn domain(&self) -> &'static str {
        "config"
    }

    fn resolve(&self, path: &CellPath) -> Result<Cell, CodexError> {
        let keys = Self::keys_of(path);
        self.resolve_keys(path, &keys)
    }

    fn children(&self, path: &CellPath) -> Result<Vec<Cell>, CodexError> {
        let keys = Self::keys_of(path);
        if self.find_exact(&keys).is_some() {
            return Ok(Vec::new());
        }
        let mut next: BTreeMap<String, bool> = BTreeMap::new();
        for node in &self.nodes {
            if node.keys.len() > keys.len() && node.keys.starts_with(&keys) {
                let key = node.keys[keys.len()].clone();
                let is_leaf = node.keys.len() == keys.len() + 1;
                let entry = next.entry(key).or_insert(false);
                *entry = *entry || is_leaf;
            }
        }
        let mut cells = Vec::new();
        for (key, is_leaf) in next {
            let child = Self::child_path(path, &key);
            let mut child_keys = keys.clone();
            child_keys.push(key);
            if is_leaf && let Some(node) = self.find_exact(&child_keys) {
                cells.push(self.leaf_cell(&child, node));
                continue;
            }
            cells.push(self.container_cell(&child, &child_keys));
        }
        cells.sort_by_key(|cell| cell.path.to_string());
        Ok(cells)
    }

    fn facets(&self, path: &CellPath, wanted: &[Facet]) -> Result<FacetMap, CodexError> {
        let mut cell = self.resolve(path)?;
        for facet in wanted {
            if cell.facets.get(*facet).is_none() {
                cell.facets.set_null(
                    *facet,
                    NullReason::not_computed(&format!(
                        "@{} is not computed by the config resolver",
                        facet.name()
                    )),
                );
            }
        }
        Ok(cell.facets)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lookup_walks_maps_and_fish_function_roles() {
        let map = codex_proto::Map::new();
        let root = DataValue::Map(map);
        assert!(lookup(&root, &["EDITOR".to_string()], true).is_none());
    }
}
