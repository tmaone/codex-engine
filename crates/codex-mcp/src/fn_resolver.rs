//! A small `fn.user.*` resolver for the MCP bridge, backed by `codex-index`'s `FnSource`.

use std::path::Path;

use codex_graph::Resolver;
use codex_index::{FnSource, IndexNode, NodeSource};
use codex_proto::{
    Cell, CellKind, CellPath, CodexError, DataValue, Facet, FacetMap, Segment, SegmentKind, Span,
};

#[derive(Debug, Clone)]
pub(crate) struct FnResolver {
    nodes: Vec<IndexNode>,
}

impl FnResolver {
    pub(crate) fn new(config_root: &Path) -> Self {
        Self {
            nodes: FnSource::new(config_root).nodes(),
        }
    }

    fn find(&self, path: &CellPath) -> Option<&IndexNode> {
        let text = path.to_string();
        self.nodes.iter().find(|node| node.cell_path == text)
    }

    fn child_path(parent: &CellPath, name: &str) -> CellPath {
        let mut segments = parent.segments.clone();
        segments.push(Segment {
            kind: SegmentKind::Key(name.to_string()),
            optional: false,
            call: None,
            span: Span::zero(),
        });
        CellPath {
            root: parent.root.clone(),
            segments,
        }
    }

    fn cell_from_node(&self, path: &CellPath, node: &IndexNode) -> Cell {
        let mut cell = Cell::new(
            path.clone(),
            CellKind::Routine,
            DataValue::Str(node.value_preview.clone()),
        );
        cell.set_facet(Facet::Value, DataValue::Str(node.value_preview.clone()));
        cell.set_facet(Facet::Kind, CellKind::Routine.to_value());
        cell.set_facet(Facet::Type, DataValue::Str(node.value_type.clone()));
        cell.set_facet(Facet::Desc, DataValue::Str(node.desc.clone()));
        cell.set_facet(Facet::DescOrigin, DataValue::Str(node.desc_origin.clone()));
        if !node.source.is_empty() {
            cell.set_facet(Facet::Source, DataValue::Str(node.source.clone()));
        }
        cell.set_facet(
            Facet::Ops,
            DataValue::List(node.ops.iter().cloned().map(DataValue::Str).collect()),
        );
        cell.set_facet(Facet::Hash, DataValue::Str(node.hash.clone()));
        cell
    }
}

impl Resolver for FnResolver {
    fn domain(&self) -> &'static str {
        "fn"
    }

    fn resolve(&self, path: &CellPath) -> Result<Cell, CodexError> {
        if let Some(node) = self.find(path) {
            return Ok(self.cell_from_node(path, node));
        }
        let prefix = format!("{}.", path);
        if path.segments.is_empty()
            || self
                .nodes
                .iter()
                .any(|node| node.cell_path.starts_with(&prefix))
        {
            return Ok(Cell::new(
                path.clone(),
                CellKind::Directory,
                DataValue::Null,
            ));
        }
        Err(CodexError::NotFound {
            path: path.to_string(),
            candidates: Vec::new(),
        })
    }

    fn children(&self, path: &CellPath) -> Result<Vec<Cell>, CodexError> {
        let prefix = if path.segments.is_empty() {
            "fn".to_string()
        } else {
            path.to_string()
        };
        let mut names = Vec::new();
        for node in &self.nodes {
            let Some(rest) = node.cell_path.strip_prefix(&format!("{prefix}.")) else {
                continue;
            };
            let segment = rest.split('.').next().unwrap_or(rest);
            if !names.iter().any(|name: &String| name == segment) {
                names.push(segment.to_string());
            }
        }
        names.sort();
        let mut out = Vec::new();
        for name in names {
            let child = Self::child_path(path, &name);
            out.push(self.resolve(&child)?);
        }
        Ok(out)
    }

    fn facets(&self, path: &CellPath, _wanted: &[Facet]) -> Result<FacetMap, CodexError> {
        Ok(self.resolve(path)?.facets)
    }
}
