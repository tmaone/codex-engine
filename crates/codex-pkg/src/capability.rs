//! The capability query: `capability.<cat>@candidates` and `codex pkg candidates` (§13.6;
//! ORD-144/T149). Candidates come from the refreshed store when present, otherwise from the
//! embedded seed; queries never spawn a process or touch the network.

use std::path::PathBuf;

use codex_graph::Resolver;
use codex_proto::{
    Cell, CellKind, CellPath, CodexError, DataValue, ErrorCode, ErrorPayload, Facet, FacetMap,
    Segment, SegmentKind, Span,
};
use serde_json::{Value, json};

use crate::classify;
use crate::rank::{self, RankedCandidate};
use crate::record::Manager;
use crate::store::{Catalogue, Store};

fn validation(message: impl Into<String>) -> CodexError {
    CodexError::Coded(ErrorPayload::new(ErrorCode::Validation, message))
}

fn cell_from_json(
    path: &CellPath,
    kind: CellKind,
    value: Value,
    desc: impl Into<String>,
) -> Result<Cell, CodexError> {
    let data = DataValue::from_json(value).map_err(validation)?;
    let mut cell = Cell::with_basic_facets(path.clone(), kind, data);
    cell.set_facet(Facet::Desc, DataValue::Str(desc.into()));
    cell.set_facet(Facet::DescOrigin, DataValue::Str("generated".to_string()));
    Ok(cell)
}

fn key_segments(path: &CellPath) -> Result<Vec<String>, CodexError> {
    let mut keys = Vec::new();
    for segment in &path.segments {
        match &segment.kind {
            SegmentKind::Key(name) => keys.push(name.clone()),
            _ => return Err(validation("capability paths use key segments only")),
        }
    }
    Ok(keys)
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

fn manager_label(manager: Option<Manager>) -> String {
    match manager {
        Some(manager) => manager.as_str().to_string(),
        None => "all".to_string(),
    }
}

/// Ranked candidates for a capability from the store (or embedded seed fallback).
///
/// Classification, ecosystem popularity normalisation and manager multiplicity use the full
/// catalogue set; `manager_filter` restricts only returned candidates and `limit` truncates
/// after deterministic sorting.
pub fn candidates(
    store: &Store,
    capability: &str,
    manager_filter: Option<Manager>,
    limit: Option<usize>,
) -> Result<Vec<RankedCandidate>, CodexError> {
    if !classify::has_capability(capability) {
        return Err(CodexError::NotFound {
            path: format!("capability.{capability}@candidates"),
            candidates: classify::capability_ids(),
        });
    }
    let mut owned: Vec<(Manager, Catalogue)> = Vec::new();
    for manager in Manager::ALL {
        owned.push((manager, store.catalogue(manager)?));
    }
    let entries: Vec<(Manager, &crate::record::CatalogueRecord)> = owned
        .iter()
        .flat_map(|(manager, catalogue)| {
            catalogue
                .records
                .iter()
                .map(move |record| (*manager, record))
        })
        .collect();
    rank::rank_candidates(&entries, Some(capability), manager_filter, limit)
}

/// Resolver for the engine-space `capability` meta-object.
#[derive(Debug, Clone)]
pub struct CapabilityResolver {
    store: Store,
}

impl Default for CapabilityResolver {
    fn default() -> Self {
        Self::new()
    }
}

impl CapabilityResolver {
    /// Resolver using the cache root from the environment (`CODEX_CACHE_DIR`, XDG, HOME).
    pub fn new() -> Self {
        let store = Store::from_env().unwrap_or_else(|_| {
            let fallback = std::env::temp_dir().join("codex-cache");
            Store::at(fallback)
        });
        Self { store }
    }

    /// Resolver over an explicit store.
    pub fn with_store(store: Store) -> Self {
        Self { store }
    }

    /// Resolver at an explicit cache root.
    pub fn at(cache_root: impl Into<PathBuf>) -> Self {
        Self {
            store: Store::at(cache_root),
        }
    }

    /// The underlying catalogue store.
    pub fn store(&self) -> &Store {
        &self.store
    }

    fn root_cell(&self, path: &CellPath) -> Result<Cell, CodexError> {
        let ids = classify::capability_ids();
        let vocabulary = classify::vocabulary();
        cell_from_json(
            path,
            CellKind::Directory,
            json!({
                "vocabulary_version": vocabulary.version,
                "vocabulary_built": vocabulary.built,
                "capability_count": ids.len(),
                "capabilities": ids,
            }),
            "capability vocabulary (deterministic rule classifier)",
        )
    }

    fn candidates_cell(&self, path: &CellPath, capability: &str) -> Result<Cell, CodexError> {
        let list = candidates(&self.store, capability, None, None)?;
        let value = serde_json::to_value(&list)
            .map_err(|error| validation(format!("cannot encode candidates: {error}")))?;
        cell_from_json(
            path,
            CellKind::Directory,
            value,
            format!("capability.{capability}@candidates ({})", list.len()),
        )
    }
}

impl Resolver for CapabilityResolver {
    fn domain(&self) -> &'static str {
        "capability"
    }

    fn resolve(&self, path: &CellPath) -> Result<Cell, CodexError> {
        let keys = key_segments(path)?;
        if keys.is_empty() {
            return self.root_cell(path);
        }
        if keys.len() >= 2 && keys.last().is_some_and(|key| key == "candidates") {
            let category = keys[..keys.len() - 1].join(".");
            return self.candidates_cell(path, &category);
        }
        Err(CodexError::NotFound {
            path: path.to_string(),
            candidates: vec!["capability.<category>.candidates".to_string()],
        })
    }

    fn children(&self, path: &CellPath) -> Result<Vec<Cell>, CodexError> {
        let keys = key_segments(path)?;
        if keys.is_empty() {
            let mut cells = Vec::new();
            for id in classify::capability_ids() {
                let child = child_path(path, &id);
                cells.push(cell_from_json(
                    &child,
                    CellKind::Directory,
                    json!({ "capability": id }),
                    format!("capability.{id}"),
                )?);
            }
            cells.sort_by_key(|cell| cell.path.to_string());
            return Ok(cells);
        }
        self.resolve(path)?;
        Ok(Vec::new())
    }

    fn facets(&self, path: &CellPath, _wanted: &[Facet]) -> Result<FacetMap, CodexError> {
        Ok(self.resolve(path)?.facets)
    }
}

/// Human-readable summary used by the CLI text output (manager label helper).
pub fn candidates_heading(capability: &str, manager: Option<Manager>) -> String {
    format!("capability {capability} ({})", manager_label(manager))
}
