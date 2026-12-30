//! The `node` root domain: the network's nodes (§37.3).
//!
//! `node.<alias>.<rest>` (the local, renameable, unique-per-host binding) and the canonical
//! `node.<fingerprint>.<rest>` are both the alias key as far as this resolver is concerned — the
//! backend decides how to reach the remote. Resolution is: the local alias table (the backend) →
//! the transport → the remote node's own gate (its refusals, epochs and audit are the remote's).
//! `net.*` stays the host's own network state; `node.*` is the network's nodes.

use std::fmt;

use codex_proto::{Cell, CellKind, CellPath, CodexError, DataValue, Facet, FacetMap, SegmentKind};

use crate::resolver::{Resolver, child_path};

/// What the backend answers for one remote cell.
#[derive(Debug, Clone, PartialEq)]
pub struct NodeAnswer {
    /// The cell value.
    pub value: DataValue,
    /// The type label.
    pub type_label: String,
    /// The description.
    pub desc: String,
    /// Where the answer came from (the transport address).
    pub source: String,
}

/// The `node` domain's backend seam: the network crate implements it.
pub trait NodeBackend: fmt::Debug + Send + Sync {
    /// Resolve `node.<alias>.<rest>` (the alias table → transport → the remote's gate).
    fn resolve(&self, alias: &str, rest: &[String]) -> Result<NodeAnswer, CodexError>;

    /// Write `node.<alias>.<rest>` through the remote gate.
    fn write(
        &self,
        alias: &str,
        rest: &[String],
        value: &DataValue,
    ) -> Result<NodeAnswer, CodexError>;

    /// The mounted aliases.
    fn aliases(&self) -> Vec<String>;
}

/// The `node` root-domain resolver over a [`NodeBackend`].
#[derive(Debug)]
pub struct NodeResolver {
    backend: Box<dyn NodeBackend>,
}

impl NodeResolver {
    /// Mount the resolver over a backend.
    pub fn new(backend: Box<dyn NodeBackend>) -> Self {
        Self { backend }
    }

    /// The backend behind the resolver (writes go through it).
    pub fn backend(&self) -> &dyn NodeBackend {
        self.backend.as_ref()
    }

    fn answer_cell(&self, path: &CellPath, answer: NodeAnswer) -> Cell {
        let mut cell = Cell::new(path.clone(), CellKind::Configuration, answer.value.clone());
        cell.set_facet(Facet::Value, answer.value);
        cell.set_facet(Facet::Kind, CellKind::Configuration.to_value());
        cell.set_facet(Facet::Type, DataValue::Str(answer.type_label));
        cell.set_facet(Facet::Desc, DataValue::Str(answer.desc));
        cell.set_facet(Facet::DescOrigin, DataValue::Str("generated".to_string()));
        cell.set_facet(Facet::Source, DataValue::Str(answer.source));
        cell.set_facet(Facet::Tier, DataValue::Int(3));
        cell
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

impl Resolver for NodeResolver {
    fn domain(&self) -> &'static str {
        "node"
    }

    fn resolve(&self, path: &CellPath) -> Result<Cell, CodexError> {
        let keys = keys_of(path);
        if keys.is_empty() {
            let mut cell = Cell::new(path.clone(), CellKind::Directory, DataValue::Null);
            cell.set_facet(Facet::Value, DataValue::Null);
            cell.set_facet(Facet::Kind, CellKind::Directory.to_value());
            cell.set_facet(
                Facet::Desc,
                DataValue::Str(
                    "the network's nodes: node.<alias>.<domain>.<path> (auto-mounted at join)"
                        .to_string(),
                ),
            );
            cell.set_facet(Facet::DescOrigin, DataValue::Str("generated".to_string()));
            cell.set_facet(Facet::Tier, DataValue::Int(3));
            return Ok(cell);
        }
        let alias = &keys[0];
        let rest = keys[1..].to_vec();
        let answer = self.backend.resolve(alias, &rest)?;
        Ok(self.answer_cell(path, answer))
    }

    fn children(&self, path: &CellPath) -> Result<Vec<Cell>, CodexError> {
        if !path.is_root() {
            return Ok(Vec::new());
        }
        let mut cells = Vec::new();
        for alias in self.backend.aliases() {
            let child = child_path(path, &alias);
            if let Ok(cell) = self.resolve(&child) {
                cells.push(cell);
            }
        }
        cells.sort_by_key(|cell| cell.path.to_string());
        Ok(cells)
    }

    fn facets(&self, path: &CellPath, _wanted: &[Facet]) -> Result<FacetMap, CodexError> {
        Ok(self.resolve(path)?.facets)
    }
}
