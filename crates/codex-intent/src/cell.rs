//! `intent.<id>` cells (§15.1): the intent as an object the graph can read — one cell per intent
//! with the fields as children (`text`, `actors`, `goal`, `objects`, `constraints`, `success`,
//! `plan`, `state`, `report`, `confidence`) and `@desc` / `@status` facets.

use codex_graph::Resolver;
use codex_proto::{
    Cell, CellKind, CellPath, CodexError, DataValue, ErrorCode, ErrorPayload, Facet, FacetMap,
    SegmentKind,
};
use serde_json::{Value as JsonValue, json};

use crate::engine::{IntentStore, Record};

/// The intent field names exposed as cells (the §15.1 facet list).
pub const FIELDS: &[&str] = &[
    "text",
    "actors",
    "goal",
    "objects",
    "constraints",
    "success",
    "plan",
    "state",
    "report",
    "confidence",
];

/// The §15.1 facet for an intent field name (T170: `intent.<id>@goal` and friends).
pub fn facet_for_field(field: &str) -> Option<Facet> {
    Some(match field {
        "text" => Facet::Text,
        "actors" => Facet::Actors,
        "goal" => Facet::Goal,
        "objects" => Facet::Objects,
        "constraints" => Facet::Constraints,
        "success" => Facet::Success,
        "plan" => Facet::Plan,
        "state" => Facet::State,
        "report" => Facet::Report,
        "confidence" => Facet::Confidence,
        _ => return None,
    })
}

/// The `intent` root-domain resolver over an `IntentStore`.
#[derive(Debug, Clone)]
pub struct IntentResolver {
    store: IntentStore,
}

impl IntentResolver {
    /// A resolver over `store`.
    pub fn new(store: IntentStore) -> Self {
        Self { store }
    }

    /// The store behind the resolver.
    pub fn store(&self) -> &IntentStore {
        &self.store
    }

    fn keys(path: &CellPath) -> Option<Vec<String>> {
        let mut keys = Vec::new();
        for segment in &path.segments {
            match &segment.kind {
                SegmentKind::Key(name) => keys.push(name.clone()),
                _ => return None,
            }
        }
        Some(keys)
    }

    fn text_cell(path: &CellPath, value: JsonValue, kind: CellKind) -> Cell {
        let data = DataValue::from_json(value).unwrap_or(DataValue::Null);
        Cell::with_basic_facets(path.clone(), kind, data)
    }

    fn children_cell(path: &CellPath, keys: &[String]) -> Cell {
        let mut cell = Self::text_cell(path, json!(keys), CellKind::Directory);
        cell.set_facet(Facet::Desc, DataValue::Str("intents".to_string()));
        cell
    }
}

/// The value of one intent field.
pub fn field_value(record: &Record, field: &str) -> Option<JsonValue> {
    match field {
        "text" => Some(json!(record.text)),
        "actors" => Some(json!([record.actor])),
        "goal" => Some(json!(record.parsed.fields.goal.name())),
        "objects" => serde_json::to_value(&record.parsed.fields.objects).ok(),
        "constraints" => serde_json::to_value(&record.parsed.fields.constraints).ok(),
        "success" => serde_json::to_value(&record.parsed.fields.success).ok(),
        "plan" => record
            .plan
            .as_ref()
            .and_then(|plan| serde_json::to_value(plan).ok()),
        "state" => Some(json!(record.state.name())),
        "report" => Some(json!(record.report_line())),
        "confidence" => Some(json!(record.confidence)),
        _ => None,
    }
}

impl Resolver for IntentResolver {
    fn domain(&self) -> &'static str {
        "intent"
    }

    fn resolve(&self, path: &CellPath) -> Result<Cell, CodexError> {
        let keys = Self::keys(path).unwrap_or_default();
        if keys.is_empty() {
            let ids: Vec<String> = self.store.list().into_iter().map(|r| r.id).collect();
            return Ok(Self::children_cell(path, &ids));
        }
        let id = &keys[0];
        let record = self.store.load(id).map_err(|_| CodexError::NotFound {
            path: path.to_string(),
            candidates: self
                .store
                .list()
                .into_iter()
                .rev()
                .take(5)
                .map(|r| r.id)
                .collect(),
        })?;
        if keys.len() == 1 {
            let mut value = serde_json::Map::new();
            for field in FIELDS {
                if let Some(field_value) = field_value(&record, field) {
                    value.insert((*field).to_string(), field_value);
                }
            }
            let mut cell = Self::text_cell(path, JsonValue::Object(value), CellKind::Directory);
            cell.set_facet(Facet::Desc, DataValue::Str(record.text.clone()));
            cell.set_facet(
                Facet::Status,
                DataValue::Str(record.state.name().to_string()),
            );
            // the §15.1 facets: `intent.<id>@goal`, `@plan`, `@state`, … (the same values as the
            // field cells)
            for field in FIELDS {
                if let (Some(facet), Some(value)) =
                    (facet_for_field(field), field_value(&record, field))
                    && let Ok(data) = DataValue::from_json(value)
                {
                    cell.set_facet(facet, data);
                }
            }
            return Ok(cell);
        }
        let field = keys[1].as_str();
        match field_value(&record, field) {
            Some(value) => {
                let mut cell = Self::text_cell(path, value.clone(), CellKind::Configuration);
                cell.set_facet(Facet::Desc, DataValue::Str(format!("intent.{id} {field}")));
                if let Some(facet) = facet_for_field(field)
                    && let Ok(data) = DataValue::from_json(value)
                {
                    cell.set_facet(facet, data);
                }
                Ok(cell)
            }
            None => Err(CodexError::Coded(ErrorPayload::new(
                ErrorCode::NotFound,
                format!(
                    "intent `{id}` has no field `{field}` (fields: {})",
                    FIELDS.join(", ")
                ),
            ))),
        }
    }

    fn children(&self, path: &CellPath) -> Result<Vec<Cell>, CodexError> {
        let keys = Self::keys(path).unwrap_or_default();
        if keys.is_empty() {
            return Ok(self
                .store
                .list()
                .into_iter()
                .map(|record| {
                    let child = match format!("intent.{}", record.id).parse::<CellPath>() {
                        Ok(child_path) => child_path,
                        Err(_) => path.clone(),
                    };
                    let mut cell = Self::text_cell(
                        &child,
                        json!({"text": record.text, "state": record.state.name()}),
                        CellKind::Directory,
                    );
                    cell.set_facet(Facet::Desc, DataValue::Str(record.text.clone()));
                    cell
                })
                .collect());
        }
        if keys.len() == 1 {
            let record = self
                .store
                .load(&keys[0])
                .map_err(|_| CodexError::NotFound {
                    path: path.to_string(),
                    candidates: Vec::new(),
                })?;
            let mut children = Vec::new();
            for field in FIELDS {
                let child_path = format!("intent.{}.{}", keys[0], field)
                    .parse::<CellPath>()
                    .unwrap_or_else(|_| path.clone());
                if let Some(value) = field_value(&record, field) {
                    children.push(Self::text_cell(&child_path, value, CellKind::Configuration));
                }
            }
            return Ok(children);
        }
        Ok(Vec::new())
    }

    fn facets(&self, path: &CellPath, _wanted: &[Facet]) -> Result<FacetMap, CodexError> {
        Ok(self.resolve(path)?.facets)
    }
}
