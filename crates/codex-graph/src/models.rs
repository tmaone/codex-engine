//! The `models` root domain resolver (T186; §30.13–§30.16): the adopted roster, the enlisted
//! models of this host, the host facts, the five binding cells, `models.effective.<class>.<function>`,
//! `models.coverage.<function>`, `models.tuning.<id>` and the class views. Data and logic live in
//! `codex_models::domain`; this resolver only shapes cells.

use codex_model_domain::domain;
use codex_proto::{Cell, CellKind, CellPath, CodexError, DataValue, Facet, FacetMap, SegmentKind};
use serde_json::{Value as JsonValue, json};

use crate::resolver::{Resolver, nearby};

/// The `models` resolver: mounted under the `models` root.
#[derive(Debug, Default)]
pub struct ModelsResolver;

impl ModelsResolver {
    /// A fresh `models` resolver (stateless: everything reads the seed and the state root).
    pub fn new() -> Self {
        Self
    }
}

fn keys(path: &CellPath) -> Result<Vec<String>, CodexError> {
    let mut keys = Vec::new();
    for segment in &path.segments {
        match &segment.kind {
            SegmentKind::Key(key) => keys.push(key.clone()),
            _ => return Err(not_found(path, Vec::new())),
        }
    }
    Ok(keys)
}

fn not_found(path: &CellPath, candidates: Vec<String>) -> CodexError {
    CodexError::NotFound {
        path: path.to_string(),
        candidates,
    }
}

fn json_cell(path: &CellPath, value: JsonValue, desc: &str) -> Cell {
    let mut cell = Cell::with_basic_facets(
        path.clone(),
        CellKind::Configuration,
        DataValue::from_json(value).unwrap_or(DataValue::Null),
    );
    cell.set_facet(Facet::Desc, DataValue::Str(desc.to_string()));
    cell.set_facet(Facet::DescOrigin, DataValue::Str("generated".to_string()));
    cell
}

fn list_cell(path: &CellPath, names: Vec<String>, desc: &str) -> Cell {
    let mut cell = Cell::with_basic_facets(
        path.clone(),
        CellKind::Directory,
        DataValue::List(names.into_iter().map(DataValue::Str).collect()),
    );
    cell.set_facet(Facet::Desc, DataValue::Str(desc.to_string()));
    cell.set_facet(Facet::DescOrigin, DataValue::Str("generated".to_string()));
    cell
}

fn binding_cell(path: &CellPath, cell_name: &str) -> Cell {
    let cells = domain::bindings();
    match cells.get(cell_name) {
        Some(target) => {
            let mut cell = Cell::with_basic_facets(
                path.clone(),
                CellKind::Configuration,
                DataValue::Str(target.clone()),
            );
            cell.set_facet(
                Facet::Desc,
                DataValue::Str(format!("binding target of models.{cell_name}")),
            );
            cell.set_facet(Facet::DescOrigin, DataValue::Str("user".to_string()));
            cell
        }
        None => {
            let mut cell =
                Cell::with_basic_facets(path.clone(), CellKind::Configuration, DataValue::Null);
            cell.set_facet(
                Facet::Desc,
                DataValue::Str(format!("models.{cell_name} is unset")),
            );
            cell.set_facet(Facet::DescOrigin, DataValue::Str("generated".to_string()));
            cell
        }
    }
}

fn roster_entry_json(entry: &domain::ModelEntry) -> JsonValue {
    serde_json::to_value(entry).unwrap_or(JsonValue::Null)
}

fn navigate(mut value: JsonValue, rest: &[String]) -> Option<JsonValue> {
    for key in rest {
        value = match value {
            JsonValue::Object(map) => map.get(key)?.clone(),
            JsonValue::Array(items) => key
                .parse::<usize>()
                .ok()
                .and_then(|i| items.get(i).cloned())?,
            _ => return None,
        };
    }
    Some(value)
}

/// The functions of one class.
fn class_functions(class: &str) -> Vec<String> {
    domain::FUNCTIONS
        .iter()
        .filter(|(c, _)| *c == class)
        .map(|(_, f)| (*f).to_string())
        .collect()
}

fn is_class(key: &str) -> bool {
    domain::CLASSES.contains(&key)
}

impl Resolver for ModelsResolver {
    fn domain(&self) -> &'static str {
        "models"
    }

    fn resolve(&self, path: &CellPath) -> Result<Cell, CodexError> {
        let keys = keys(path)?;
        let roster = domain::roster();
        if keys.is_empty() {
            let mut names: Vec<String> = vec![
                "adopted".into(),
                "enlisted".into(),
                "host".into(),
                "coverage".into(),
                "effective".into(),
                "tuning".into(),
                "default".into(),
                "local".into(),
                "network".into(),
            ];
            names.extend(domain::CLASSES.iter().map(|c| (*c).to_string()));
            return Ok(list_cell(
                path,
                names,
                &format!(
                    "the models root domain (§30.13) — roster {}",
                    roster.roster_version
                ),
            ));
        }
        // a binding cell wins over the class view: `<class>.default`,
        // `<class>.<function>.default` (the function may carry dots)
        if keys.last().map(String::as_str) == Some("default") {
            let cell_name = keys.join(".");
            if domain::check_cell(&cell_name).is_ok() {
                return Ok(binding_cell(path, &cell_name));
            }
        }
        match keys[0].as_str() {
            "adopted" => {
                if keys.len() == 1 {
                    return Ok(list_cell(
                        path,
                        roster.models.iter().map(|m| m.id.clone()).collect(),
                        "the adopted roster (read-only seed, §30.14)",
                    ));
                }
                let Some(entry) = domain::model(&keys[1]) else {
                    return Err(not_found(
                        path,
                        nearby(&keys[1], roster.models.iter().map(|m| m.id.as_str())),
                    ));
                };
                let value = roster_entry_json(entry);
                let Some(selected) = navigate(value, &keys[2..]) else {
                    return Err(not_found(path, Vec::new()));
                };
                let mut cell = json_cell(
                    path,
                    selected,
                    &format!("models.adopted.{}: {}", entry.id, entry.state),
                );
                cell.set_facet(Facet::Status, DataValue::Str(entry.state.clone()));
                Ok(cell)
            }
            "enlisted" => {
                let map = domain::enlisted();
                if keys.len() == 1 {
                    return Ok(list_cell(
                        path,
                        map.keys().cloned().collect(),
                        "the models enlisted on this host",
                    ));
                }
                match map.get(&keys[1]) {
                    Some(record) => Ok(json_cell(
                        path,
                        json!({
                            "id": keys[1],
                            "enlisted": true,
                            "variant": record.variant,
                            "profile": record.profile,
                            "since": record.since,
                        }),
                        "enlisted on this host",
                    )),
                    None => {
                        if domain::model(&keys[1]).is_some() {
                            Ok(json_cell(
                                path,
                                json!({"id": keys[1], "enlisted": false}),
                                "not enlisted on this host",
                            ))
                        } else {
                            Err(not_found(
                                path,
                                nearby(&keys[1], map.keys().map(String::as_str)),
                            ))
                        }
                    }
                }
            }
            "host" => {
                let facts = domain::host_facts();
                let value = serde_json::to_value(&facts).unwrap_or(JsonValue::Null);
                if keys.len() == 1 {
                    return Ok(json_cell(
                        path,
                        value,
                        "the host facts the tuner reads (models.host.*, §30.16)",
                    ));
                }
                match navigate(value, &keys[1..]) {
                    Some(selected) => Ok(json_cell(
                        path,
                        selected,
                        &format!("models.host.{}", keys[1]),
                    )),
                    None => Err(not_found(
                        path,
                        vec![
                            "ram_total_mb".into(),
                            "cores".into(),
                            "gpu".into(),
                            "unified".into(),
                            "gpu_mem_mb".into(),
                            "disk_free_mb".into(),
                        ],
                    )),
                }
            }
            "coverage" => {
                let rows = domain::coverage();
                if keys.len() == 1 {
                    let map: serde_json::Map<String, JsonValue> = rows
                        .iter()
                        .map(|row| {
                            (
                                row.function.clone(),
                                json!({
                                    "class": row.class,
                                    "state": row.state,
                                    "target": row.target,
                                    "source_cell": row.source_cell,
                                    "note": row.note,
                                    "error": row.error,
                                }),
                            )
                        })
                        .collect();
                    return Ok(json_cell(
                        path,
                        JsonValue::Object(map),
                        "models.coverage: ok | degraded | off per class function (§30.15)",
                    ));
                }
                let found = if keys.len() == 2 {
                    rows.iter().find(|row| row.function == keys[1])
                } else {
                    rows.iter()
                        .find(|row| row.class == keys[1] && row.function == keys[2])
                };
                match found {
                    Some(row) => {
                        let mut cell = json_cell(
                            path,
                            json!({
                                "class": row.class,
                                "function": row.function,
                                "state": row.state,
                                "target": row.target,
                                "source_cell": row.source_cell,
                                "note": row.note,
                                "error": row.error,
                            }),
                            &row.note,
                        );
                        cell.set_facet(Facet::Status, DataValue::Str(row.state.clone()));
                        Ok(cell)
                    }
                    None => Err(not_found(
                        path,
                        rows.iter().map(|row| row.function.clone()).collect(),
                    )),
                }
            }
            "effective" => {
                if keys.len() == 1 {
                    let rows: Vec<JsonValue> = domain::FUNCTIONS
                        .iter()
                        .map(|(class, function)| domain::effective(class, function).to_json())
                        .collect();
                    return Ok(json_cell(
                        path,
                        JsonValue::Array(rows),
                        "models.effective: the resolution of every class function",
                    ));
                }
                if keys.len() < 3 {
                    let class = &keys[1];
                    if !is_class(class) {
                        return Err(not_found(
                            path,
                            domain::CLASSES.map(str::to_string).to_vec(),
                        ));
                    }
                    let rows: Vec<JsonValue> = class_functions(class)
                        .iter()
                        .map(|function| domain::effective(class, function).to_json())
                        .collect();
                    return Ok(json_cell(
                        path,
                        JsonValue::Array(rows),
                        "models.effective.<class>",
                    ));
                }
                let (class, function) = (&keys[1], &keys[2]);
                if !domain::FUNCTIONS.contains(&(class.as_str(), function.as_str())) {
                    return Err(not_found(path, class_functions(class)));
                }
                let eff = domain::effective(class, function);
                let mut cell = json_cell(
                    path,
                    eff.to_json(),
                    &format!(
                        "models.effective.{class}.{function}: {} ({})",
                        eff.target, eff.coverage
                    ),
                );
                cell.set_facet(Facet::Status, DataValue::Str(eff.coverage.clone()));
                Ok(cell)
            }
            "tuning" => {
                if keys.len() == 1 {
                    return Ok(list_cell(
                        path,
                        roster.models.iter().map(|m| m.id.clone()).collect(),
                        "models.tuning.<id>: the derived tuning profile (§30.16)",
                    ));
                }
                let id = &keys[1];
                if domain::model(id).is_none() {
                    return Err(not_found(
                        path,
                        roster.models.iter().map(|m| m.id.clone()).collect(),
                    ));
                }
                let stored = domain::stored_tuning(id);
                let tuning = match stored {
                    Some(value) => value,
                    None => match domain::derive(id, None) {
                        Ok(tuning) => serde_json::to_value(&tuning).unwrap_or(JsonValue::Null),
                        Err(error) => {
                            let mut cell = Cell::with_basic_facets(
                                path.clone(),
                                CellKind::Configuration,
                                DataValue::Null,
                            );
                            cell.set_facet(Facet::Desc, DataValue::Str(error.to_string()));
                            return Ok(cell);
                        }
                    },
                };
                if keys.len() > 2 {
                    return match navigate(tuning, &keys[2..]) {
                        Some(selected) => Ok(json_cell(path, selected, "models.tuning.<id> field")),
                        None => Err(not_found(path, Vec::new())),
                    };
                }
                Ok(json_cell(
                    path,
                    tuning,
                    "models.tuning.<id>: the derived tuning profile",
                ))
            }
            first if is_class(first) => {
                // the class views: models.<class>.<id> (adopted entry) and
                // models.<class>.<function> (the effective resolution)
                if keys.len() == 1 {
                    let models: Vec<String> = roster
                        .models
                        .iter()
                        .filter(|m| m.classes.iter().any(|c| c == first))
                        .map(|m| m.id.clone())
                        .collect();
                    let mut names = class_functions(first);
                    names.extend(models);
                    return Ok(list_cell(
                        path,
                        names,
                        &format!("the {first} class: functions and adopted models"),
                    ));
                }
                let second = &keys[1];
                if domain::FUNCTIONS.contains(&(first, second.as_str())) {
                    let eff = domain::effective(first, second);
                    return Ok(json_cell(path, eff.to_json(), "models.<class>.<function>"));
                }
                if let Some(entry) = domain::model(second)
                    && entry.classes.iter().any(|c| c == first)
                {
                    let mut cell = json_cell(
                        path,
                        roster_entry_json(entry),
                        &format!("models.{first}.{} — adopted", entry.id),
                    );
                    cell.set_facet(Facet::Status, DataValue::Str(entry.state.clone()));
                    return Ok(cell);
                }
                let mut candidates = class_functions(first);
                candidates.extend(
                    roster
                        .models
                        .iter()
                        .filter(|m| m.classes.iter().any(|c| c == first))
                        .map(|m| m.id.clone()),
                );
                Err(not_found(
                    path,
                    nearby(second, candidates.iter().map(String::as_str)),
                ))
            }
            "default" if keys.len() == 1 => Ok(binding_cell(path, "default")),
            "local" if keys.len() == 2 && keys[1] == "default" => {
                Ok(binding_cell(path, "local.default"))
            }
            "network" if keys.len() == 2 && keys[1] == "default" => {
                Ok(binding_cell(path, "network.default"))
            }
            _ => {
                // `<class>.default` and `<class>.<function>.default`
                if keys.last().map(String::as_str) == Some("default") {
                    let cell_name = keys.join(".");
                    if domain::check_cell(&cell_name).is_ok() {
                        return Ok(binding_cell(path, &cell_name));
                    }
                }
                let mut candidates: Vec<String> = vec![
                    "adopted".into(),
                    "enlisted".into(),
                    "host".into(),
                    "coverage".into(),
                    "effective".into(),
                    "tuning".into(),
                    "default".into(),
                    "local".into(),
                    "network".into(),
                ];
                candidates.extend(domain::CLASSES.iter().map(|c| (*c).to_string()));
                Err(not_found(
                    path,
                    nearby(&keys[0], candidates.iter().map(String::as_str)),
                ))
            }
        }
    }

    fn children(&self, path: &CellPath) -> Result<Vec<Cell>, CodexError> {
        let keys = keys(path)?;
        let mut out = Vec::new();
        let names: Vec<String> = match keys.as_slice() {
            [] => vec![
                "adopted".into(),
                "enlisted".into(),
                "host".into(),
                "coverage".into(),
                "effective".into(),
                "tuning".into(),
                "default".into(),
                "local".into(),
                "network".into(),
            ]
            .into_iter()
            .chain(domain::CLASSES.iter().map(|c| (*c).to_string()))
            .collect(),
            [face] if face == "adopted" => roster().models.iter().map(|m| m.id.clone()).collect(),
            [face] if face == "enlisted" => domain::enlisted().keys().cloned().collect(),
            [face] if face == "host" => vec![
                "ram_total_mb".into(),
                "cores".into(),
                "gpu".into(),
                "unified".into(),
                "gpu_mem_mb".into(),
                "disk_free_mb".into(),
            ],
            [face] if face == "coverage" => domain::FUNCTIONS
                .iter()
                .map(|(_, function)| (*function).to_string())
                .collect(),
            [face] if face == "tuning" => roster().models.iter().map(|m| m.id.clone()).collect(),
            [face] if face == "effective" => domain::CLASSES.map(str::to_string).to_vec(),
            [face, class] if face == "effective" => class_functions(class),
            [class] if is_class(class) => class_functions(class),
            _ => Vec::new(),
        };
        for name in names {
            let mut segment = path.segments.clone();
            segment.push(codex_proto::Segment {
                kind: SegmentKind::Key(name.clone()),
                optional: false,
                call: None,
                span: codex_proto::Span::zero(),
            });
            let child = CellPath {
                root: path.root.clone(),
                segments: segment,
            };
            if let Ok(cell) = self.resolve(&child) {
                out.push(cell);
            }
        }
        Ok(out)
    }

    fn facets(&self, path: &CellPath, _wanted: &[Facet]) -> Result<FacetMap, CodexError> {
        let cell = <Self as Resolver>::resolve(self, path)?;
        Ok(cell.facets)
    }
}

fn roster() -> &'static domain::RosterFile {
    domain::roster()
}
