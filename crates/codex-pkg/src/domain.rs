//! The `pkg` domain resolver: `pkg.<mgr>.catalog.<name>`, `pkg.<mgr>.catalog.count`,
//! `pkg.<mgr>.refreshed` (§13.5; ORD-143).

use std::path::PathBuf;

use codex_graph::Resolver;
use codex_proto::{
    Cell, CellKind, CellPath, CodexError, DataValue, ErrorCode, ErrorPayload, Facet, FacetMap,
    Segment, SegmentKind, Span,
};
use serde_json::{Value, json};

use crate::record::{CatalogueRecord, Manager};
use crate::store::Store;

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
            _ => return Err(validation("pkg paths use key segments only")),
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

fn manager_names() -> Vec<String> {
    Manager::ALL
        .into_iter()
        .map(|manager| manager.as_str().to_string())
        .collect()
}

fn parse_manager(path: &CellPath, key: &str) -> Result<Manager, CodexError> {
    Manager::parse(key).ok_or_else(|| CodexError::NotFound {
        path: path.to_string(),
        candidates: manager_names(),
    })
}

fn record_json(record: &CatalogueRecord) -> Result<Value, CodexError> {
    serde_json::to_value(record).map_err(|error| validation(error.to_string()))
}

/// Resolver over the live package store (`<cache>/pkg`) with embedded seed fallback.
#[derive(Debug, Clone)]
pub struct PkgResolver {
    store: Store,
}

impl Default for PkgResolver {
    fn default() -> Self {
        Self::new()
    }
}

impl PkgResolver {
    /// Resolver using the cache root from the environment (`CODEX_CACHE_DIR`, XDG, HOME).
    pub fn new() -> Self {
        let store = Store::from_env().unwrap_or_else(|_| {
            let fallback = std::env::temp_dir().join("codex-cache");
            Store::at(fallback)
        });
        Self { store }
    }

    /// Resolver over an explicit store (tests/fixtures).
    pub fn with_store(store: Store) -> Self {
        Self { store }
    }

    /// Resolver at an explicit cache root.
    pub fn at(cache_root: impl Into<PathBuf>) -> Self {
        Self {
            store: Store::at(cache_root),
        }
    }

    /// The underlying store.
    pub fn store(&self) -> &Store {
        &self.store
    }

    fn root_cell(&self, path: &CellPath) -> Result<Cell, CodexError> {
        // Preserve the R1 absence contract for the bare domain root while the catalogue cells
        // below `pkg.<manager>.catalog` are provided (existing golden tests pin `get pkg`).
        Ok(codex_graph::Mount::absent_cell(path))
    }

    fn manager_cell(&self, path: &CellPath, manager: Manager) -> Result<Cell, CodexError> {
        let catalogue = self.store.catalogue(manager)?;
        let value = json!({
            "manager": manager.as_str(),
            "count": catalogue.count(),
            "refreshed_at": catalogue.refreshed_at,
            "source": catalogue.source,
            "from_store": catalogue.from_store,
        });
        cell_from_json(
            path,
            CellKind::Directory,
            value,
            format!("package catalogue for {}", manager.as_str()),
        )
    }

    fn refreshed_cell(&self, path: &CellPath, manager: Manager) -> Result<Cell, CodexError> {
        let catalogue = self.store.catalogue(manager)?;
        let value = match catalogue.refreshed_at {
            Some(timestamp) => Value::String(timestamp),
            None => Value::Null,
        };
        cell_from_json(
            path,
            CellKind::Configuration,
            value,
            format!(
                "pkg.{}@refreshed (null until a live refresh)",
                manager.as_str()
            ),
        )
    }

    fn catalog_cell(&self, path: &CellPath, manager: Manager) -> Result<Cell, CodexError> {
        let catalogue = self.store.catalogue(manager)?;
        let value = json!({
            "manager": manager.as_str(),
            "count": catalogue.count(),
            "source": catalogue.source,
            "from_store": catalogue.from_store,
        });
        cell_from_json(
            path,
            CellKind::Directory,
            value,
            format!(
                "pkg.{}.catalog ({} records)",
                manager.as_str(),
                catalogue.count()
            ),
        )
    }

    fn count_cell(&self, path: &CellPath, manager: Manager) -> Result<Cell, CodexError> {
        let catalogue = self.store.catalogue(manager)?;
        cell_from_json(
            path,
            CellKind::Configuration,
            json!(catalogue.count()),
            format!("pkg.{}@count", manager.as_str()),
        )
    }

    fn record_cell(
        &self,
        path: &CellPath,
        manager: Manager,
        name: &str,
    ) -> Result<Cell, CodexError> {
        let catalogue = self.store.catalogue(manager)?;
        let Some(record) = catalogue.find(name) else {
            return Err(CodexError::NotFound {
                path: path.to_string(),
                candidates: catalogue.candidates(name, 5),
            });
        };
        let mut record = record.clone();
        let _ = crate::classify::apply_categories(&mut record);
        cell_from_json(
            path,
            CellKind::Package,
            record_json(&record)?,
            format!("catalogue record {} in {}", record.name, manager.as_str()),
        )
    }
}

impl Resolver for PkgResolver {
    fn domain(&self) -> &'static str {
        "pkg"
    }

    fn resolve(&self, path: &CellPath) -> Result<Cell, CodexError> {
        let keys = key_segments(path)?;
        if keys.is_empty() {
            return self.root_cell(path);
        }
        let manager = parse_manager(path, &keys[0])?;
        match keys.as_slice() {
            [_] => self.manager_cell(path, manager),
            [_, field] if field == "refreshed" => self.refreshed_cell(path, manager),
            [_, field] if field == "catalog" => self.catalog_cell(path, manager),
            [_, field, name] if field == "catalog" && name == "count" => {
                self.count_cell(path, manager)
            }
            [_, field, ..] if field == "catalog" => {
                let name = keys[2..].join(".");
                self.record_cell(path, manager, &name)
            }
            // Other manager subtrees are not provided; keep the R1 absent-node contract that
            // existing `pkg.brew.installed.*` golden tests pin.
            _ => Ok(codex_graph::Mount::absent_cell(path)),
        }
    }

    fn children(&self, path: &CellPath) -> Result<Vec<Cell>, CodexError> {
        let keys = key_segments(path)?;
        if keys.is_empty() {
            let mut cells = Vec::new();
            for manager in Manager::ALL {
                cells.push(self.manager_cell(&child_path(path, manager.as_str()), manager)?);
            }
            cells.sort_by_key(|cell| cell.path.to_string());
            return Ok(cells);
        }
        let manager = parse_manager(path, &keys[0])?;
        let mut cells = Vec::new();
        match keys.as_slice() {
            [_] => {
                cells.push(self.catalog_cell(&child_path(path, "catalog"), manager)?);
                cells.push(self.refreshed_cell(&child_path(path, "refreshed"), manager)?);
            }
            [_, field] if field == "catalog" => {
                cells.push(self.count_cell(&child_path(path, "count"), manager)?);
                let catalogue = self.store.catalogue(manager)?;
                for record in &catalogue.records {
                    let child = child_path(path, &record.name);
                    cells.push(self.record_cell(&child, manager, &record.name)?);
                }
            }
            _ => {
                self.resolve(path)?;
            }
        }
        cells.sort_by_key(|cell| cell.path.to_string());
        Ok(cells)
    }

    fn facets(&self, path: &CellPath, _wanted: &[Facet]) -> Result<FacetMap, CodexError> {
        Ok(self.resolve(path)?.facets)
    }
}
