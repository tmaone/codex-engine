//! The `pkg` domain resolver: `pkg.<mgr>.catalog.<name>`, `pkg.<mgr>.catalog.count`,
//! `pkg.<mgr>.refreshed` (§13.5; ORD-143).

use std::fs;
use std::path::PathBuf;

use codex_graph::Resolver;
use codex_proto::{
    Cell, CellKind, CellPath, CodexError, DataValue, ErrorCode, ErrorPayload, Facet, FacetMap,
    Segment, SegmentKind, Span,
};
use serde_json::{Value, json};

use crate::nix::{CounterOffer, NixOptionRecord, options_cache_dir};
use crate::record::{CatalogueRecord, Manager};
use crate::search::DefaultManagerCell;
use crate::store::Store;

fn validation(message: impl Into<String>) -> CodexError {
    CodexError::Coded(ErrorPayload::new(ErrorCode::Validation, message))
}

fn validation_err<E: std::fmt::Display>(error: E) -> CodexError {
    validation(format!("{error}"))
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

    fn option_root_cell(&self, path: &CellPath, manager: Manager) -> Result<Cell, CodexError> {
        if manager != Manager::Nix {
            return Ok(codex_graph::Mount::absent_cell(path));
        }
        let options_dir = options_cache_dir(self.store.cache_root());
        let mut count = 0;
        if options_dir.is_dir()
            && let Ok(entries) = fs::read_dir(&options_dir)
        {
            count = entries.filter_map(Result::ok).count();
        }
        let value = json!({
            "manager": "nix",
            "count": count,
            "source": "nixpkgs option JSON files",
        });
        cell_from_json(
            path,
            CellKind::Directory,
            value,
            "Nix option knowledge (pkg.nix.option.*)",
        )
    }

    fn option_record_cell(
        &self,
        path: &CellPath,
        manager: Manager,
        name: &str,
    ) -> Result<Cell, CodexError> {
        if manager != Manager::Nix {
            return Ok(codex_graph::Mount::absent_cell(path));
        }
        let options_dir = options_cache_dir(self.store.cache_root());
        let file_path = options_dir.join(format!("{name}.json"));
        if !file_path.is_file() {
            return Err(CodexError::NotFound {
                path: path.to_string(),
                candidates: Vec::new(),
            });
        }
        let text = fs::read_to_string(&file_path).map_err(validation_err)?;
        let record: NixOptionRecord = serde_json::from_str(&text).map_err(validation_err)?;
        cell_from_json(
            path,
            CellKind::Package,
            serde_json::to_value(&record).map_err(validation_err)?,
            format!("Nix option {name}"),
        )
    }

    fn counter_offer_cell(
        &self,
        path: &CellPath,
        manager: Manager,
        name: &str,
    ) -> Result<Cell, CodexError> {
        let offer = CounterOffer::check(&self.store, manager, name)?;
        match offer {
            Some(offer) => cell_from_json(
                path,
                CellKind::Package,
                serde_json::to_value(&offer).map_err(validation_err)?,
                format!("Nix counter-offer for {name} from {}", manager.as_str()),
            ),
            None => Ok(codex_graph::Mount::absent_cell(path)),
        }
    }

    fn counter_offer_root_cell(
        &self,
        path: &CellPath,
        manager: Manager,
    ) -> Result<Cell, CodexError> {
        if manager != Manager::Nix {
            return Ok(codex_graph::Mount::absent_cell(path));
        }
        let catalogue = self.store.catalogue(manager)?;
        let mut count = 0;
        for record in &catalogue.records {
            if CounterOffer::check(&self.store, manager, &record.name)?.is_some() {
                count += 1;
            }
        }
        let value = json!({
            "manager": manager.as_str(),
            "count": count,
            "source": "nix counter-offers",
        });
        cell_from_json(
            path,
            CellKind::Directory,
            value,
            format!("Nix counter-offers for {} packages", manager.as_str()),
        )
    }

    fn default_cell(&self, path: &CellPath, _manager: Manager) -> Result<Cell, CodexError> {
        let default_cell = DefaultManagerCell::from_store(&self.store);
        cell_from_json(
            path,
            CellKind::Configuration,
            serde_json::to_value(&default_cell).map_err(validation_err)?,
            "default package manager for this host".to_string(),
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
            [_, field] if field == "option" => self.option_root_cell(path, manager),
            [_, field, ..] if field == "option" => {
                let name = keys[2..].join(".");
                self.option_record_cell(path, manager, &name)
            }
            [_, field] if field == "counter_offer" => {
                let name = keys[1..].join(".");
                self.counter_offer_cell(path, manager, &name)
            }
            [_, field] if field == "default" => self.default_cell(path, manager),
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
                if manager == Manager::Nix {
                    cells.push(self.option_root_cell(&child_path(path, "option"), manager)?);
                    cells.push(
                        self.counter_offer_root_cell(&child_path(path, "counter_offer"), manager)?,
                    );
                }
                cells.push(self.default_cell(&child_path(path, "default"), manager)?);
            }
            [_, field] if field == "catalog" => {
                cells.push(self.count_cell(&child_path(path, "count"), manager)?);
                let catalogue = self.store.catalogue(manager)?;
                for record in &catalogue.records {
                    let child = child_path(path, &record.name);
                    cells.push(self.record_cell(&child, manager, &record.name)?);
                }
            }
            [_, field] if field == "option" => {
                if manager == Manager::Nix {
                    let options_dir = options_cache_dir(self.store.cache_root());
                    if options_dir.is_dir()
                        && let Ok(entries) = fs::read_dir(&options_dir)
                    {
                        for entry in entries.filter_map(Result::ok) {
                            if let Some(name) = entry.file_name().to_str()
                                && name.ends_with(".json")
                            {
                                let opt_name = name.strip_suffix(".json").unwrap_or(name);
                                let child = child_path(path, opt_name);
                                cells.push(self.option_record_cell(&child, manager, opt_name)?);
                            }
                        }
                    }
                }
            }
            [_, field] if field == "counter_offer" => {
                let catalogue = self.store.catalogue(manager)?;
                for record in &catalogue.records {
                    let child = child_path(path, &record.name);
                    cells.push(self.counter_offer_cell(&child, manager, &record.name)?);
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
