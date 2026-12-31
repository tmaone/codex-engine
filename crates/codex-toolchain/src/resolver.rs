//! The graph resolvers: `toolchain.<id>` cells (§11.1: `@layers`, `@pkg`, `@tools`,
//! `@capabilities`, `@ext`, `@lock`) and `tool.<bin>` cards (§11.4).

use codex_graph::Resolver;
use codex_proto::{
    Cell, CellKind, CellPath, CodexError, DataValue, ErrorCode, ErrorPayload, Facet, FacetMap,
    SegmentKind,
};
use serde_json::{Value as JsonValue, json};

use crate::ground::CardStore;
use crate::id::ToolchainId;
use crate::model::{Families, Toolchain, ToolchainStore};

fn keys_of(path: &CellPath) -> Option<Vec<String>> {
    let mut keys = Vec::new();
    for segment in &path.segments {
        match &segment.kind {
            SegmentKind::Key(name) => keys.push(name.clone()),
            _ => return None,
        }
    }
    Some(keys)
}

fn json_cell(path: &CellPath, value: JsonValue, desc: &str) -> Cell {
    let data = DataValue::from_json(value).unwrap_or(DataValue::Null);
    let mut cell = Cell::with_basic_facets(path.clone(), CellKind::Directory, data);
    cell.set_facet(Facet::Desc, DataValue::Str(desc.to_string()));
    cell.set_facet(Facet::DescOrigin, DataValue::Str("generated".to_string()));
    cell
}

/// The `toolchain` root domain: one cell per id (`toolchain.<id>`).
#[derive(Debug, Clone)]
pub struct ToolchainResolver {
    store: ToolchainStore,
    path: String,
    families: Families,
}

impl ToolchainResolver {
    /// A resolver over `store` with a PATH snapshot and the loaded families.
    pub fn new(store: ToolchainStore, path: &str, families: Families) -> Self {
        Self {
            store,
            path: path.to_string(),
            families,
        }
    }

    /// The resolver from the environment (state store, `PATH`, built-in families plus the
    /// user's families directory).
    pub fn from_env() -> Self {
        let store = ToolchainStore::from_env();
        let mut families = Families::builtin();
        let _ = families.load_dir(&store.families_dir());
        let path = std::env::var("PATH").unwrap_or_default();
        Self::new(store, &path, families)
    }

    fn toolchain_for(
        &self,
        keys: &[String],
    ) -> Result<(Toolchain, Option<crate::model::Lock>), CodexError> {
        let id_text = keys.join(".");
        let id = ToolchainId::parse(&id_text).map_err(|message| {
            CodexError::Coded(ErrorPayload::new(
                ErrorCode::Validation,
                format!("bad toolchain id: {message}"),
            ))
        })?;
        let toolchain = Toolchain::of(&id, &self.families, &self.path);
        let lock = self.store.load_lock(&id.canonical());
        Ok((toolchain, lock))
    }
}

impl Resolver for ToolchainResolver {
    fn domain(&self) -> &'static str {
        "toolchain"
    }

    fn resolve(&self, path: &CellPath) -> Result<Cell, CodexError> {
        let keys = keys_of(path).unwrap_or_default();
        if keys.is_empty() {
            let ids: Vec<String> = self
                .store
                .events()
                .into_iter()
                .map(|event| event.id)
                .collect::<std::collections::BTreeSet<_>>()
                .into_iter()
                .collect();
            return Ok(json_cell(path, json!(ids), "toolchains"));
        }
        let (toolchain, lock) = self.toolchain_for(&keys)?;
        let value = toolchain.facets_json(lock.as_ref());
        Ok(json_cell(
            path,
            value,
            &format!("toolchain {}", toolchain.id_text),
        ))
    }

    fn children(&self, path: &CellPath) -> Result<Vec<Cell>, CodexError> {
        let keys = keys_of(path).unwrap_or_default();
        if !keys.is_empty() {
            return Ok(Vec::new());
        }
        let mut children = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        for event in self.store.events() {
            if !seen.insert(event.id.clone()) {
                continue;
            }
            if let Ok(child_path) = format!("toolchain.{}", event.id).parse::<CellPath>() {
                children.push(json_cell(&child_path, json!(event.id), "toolchain"));
            }
        }
        Ok(children)
    }

    fn facets(&self, path: &CellPath, wanted: &[Facet]) -> Result<FacetMap, CodexError> {
        let mut facets = self.resolve(path)?.facets;
        let keys = keys_of(path).unwrap_or_default();
        if keys.is_empty() {
            return Ok(facets);
        }
        let (toolchain, lock) = self.toolchain_for(&keys)?;
        for &facet in wanted {
            match facet {
                Facet::Capabilities => {
                    let value = toolchain.facets_json(lock.as_ref())["capabilities"].clone();
                    if let Ok(data) = DataValue::from_json(value) {
                        facets.set(Facet::Capabilities, data);
                    }
                }
                Facet::Providers => {
                    let rows: Vec<JsonValue> = toolchain
                        .capabilities()
                        .into_iter()
                        .map(|(capability, providers)| {
                            json!({
                                "capability": capability,
                                "providers": providers
                                    .iter()
                                    .map(|provider| json!({
                                        "tool": provider.tool,
                                        "layer": provider.layer,
                                        "available": provider.available,
                                        "confidence": provider.confidence,
                                        "toolchain": toolchain.id_text,
                                    }))
                                    .collect::<Vec<_>>(),
                            })
                        })
                        .collect();
                    if let Ok(data) = DataValue::from_json(json!(rows)) {
                        facets.set(Facet::Providers, data);
                    }
                }
                _ => {}
            }
        }
        Ok(facets)
    }
}

/// The `tool` root domain: one cell per grounded `tool.<bin>` card.
#[derive(Debug, Clone)]
pub struct ToolResolver {
    cards: CardStore,
}

impl ToolResolver {
    /// A resolver over the card cache.
    pub fn new(cards: CardStore) -> Self {
        Self { cards }
    }

    /// The resolver over the state store's card cache.
    pub fn from_env() -> Self {
        Self::new(CardStore::new(ToolchainStore::from_env().cards_dir()))
    }
}

impl Resolver for ToolResolver {
    fn domain(&self) -> &'static str {
        "tool"
    }

    fn resolve(&self, path: &CellPath) -> Result<Cell, CodexError> {
        let keys = keys_of(path).unwrap_or_default();
        if keys.is_empty() {
            let bins: Vec<String> = self.cards.list().into_iter().map(|card| card.bin).collect();
            return Ok(json_cell(path, json!(bins), "grounded tools"));
        }
        let bin = keys[0].clone();
        let Some(card) = self.cards.load(&bin) else {
            return Err(CodexError::NotFound {
                path: path.to_string(),
                candidates: self
                    .cards
                    .list()
                    .into_iter()
                    .take(5)
                    .map(|card| card.bin)
                    .collect(),
            });
        };
        let value = serde_json::to_value(&card).unwrap_or(JsonValue::Null);
        if keys.len() == 1 {
            return Ok(json_cell(path, value, &format!("tool card {bin}")));
        }
        let field = &keys[1];
        match value.get(field) {
            Some(field_value) => Ok(json_cell(
                path,
                field_value.clone(),
                &format!("tool.{bin}.{field}"),
            )),
            None => Err(CodexError::NotFound {
                path: path.to_string(),
                candidates: value
                    .as_object()
                    .map(|object| object.keys().cloned().collect())
                    .unwrap_or_default(),
            }),
        }
    }

    fn children(&self, path: &CellPath) -> Result<Vec<Cell>, CodexError> {
        let keys = keys_of(path).unwrap_or_default();
        if !keys.is_empty() {
            return Ok(Vec::new());
        }
        let mut children = Vec::new();
        for card in self.cards.list() {
            if let Ok(child_path) = format!("tool.{}", card.bin).parse::<CellPath>() {
                children.push(json_cell(
                    &child_path,
                    json!({"bin": card.bin, "summary": card.summary.value}),
                    "tool card",
                ));
            }
        }
        Ok(children)
    }

    fn facets(&self, path: &CellPath, _wanted: &[Facet]) -> Result<FacetMap, CodexError> {
        Ok(self.resolve(path)?.facets)
    }
}
