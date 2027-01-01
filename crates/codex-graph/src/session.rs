//! The `session` domain (T181, ORD-177; §22.1): sessions are cells — `session.<id>` carries the
//! card's facets (`@started`, `@ended`, `@cwd`, `@project`, `@steps`, `@tags`, `@topics`,
//! `@outcome`, `@path`, `@size`, `@status`).
//!
//! The cells are read from the session journal's derived store ([`codex_journal::store`]); the
//! catalog lists closed sessions from its lines and running sessions from their card slots. The
//! store is a cache: when it is absent the journal files are read directly. The session root is
//! `CODEX_SESSION_DIR`, else `$CODEX_STATE_DIR/sessions`, else `~/.local/state/codex/sessions`.

use std::path::PathBuf;

use codex_journal::catalog::{self, CardLite};
use codex_proto::{
    Cell, CellKind, CellPath, CodexError, DataValue, Facet, FacetMap, NullReason, SegmentKind,
};

use crate::resolver::{Resolver, nearby};

/// `session.<id>` — sessions as cells (§22.1).
#[derive(Debug)]
pub struct SessionResolver {
    root: Option<PathBuf>,
}

impl SessionResolver {
    /// The resolver over the session root from the process environment.
    pub fn from_env() -> Self {
        let explicit = std::env::var("CODEX_SESSION_DIR")
            .ok()
            .filter(|dir| !dir.is_empty());
        let root = explicit.map(PathBuf::from).or_else(|| {
            codex_proto::home::state_root(&codex_proto::home::env_lookup)
                .map(|resolved| resolved.dir.join("sessions"))
        });
        Self { root }
    }

    /// The resolver over an explicit session root.
    pub fn with_root(root: impl Into<PathBuf>) -> Self {
        Self {
            root: Some(root.into()),
        }
    }

    /// The cards of every session under the root (closed from the catalog, running from their
    /// card slots — the open merge is `catalog::list`'s job).
    fn cards(&self) -> Vec<CardLite> {
        match &self.root {
            Some(root) => catalog::list(root),
            None => Vec::new(),
        }
    }

    fn find_card(&self, id: &str) -> Option<CardLite> {
        let root = self.root.as_ref()?;
        catalog::get(root, id)
    }

    fn cell(&self, path: &CellPath, card: &CardLite) -> Cell {
        let mut cell = Cell::new(
            path.clone(),
            CellKind::File,
            DataValue::Str(card.summary_short.clone()),
        );
        cell.set_facet(Facet::Kind, CellKind::File.to_value());
        cell.set_facet(Facet::Value, DataValue::Str(card.summary_short.clone()));
        cell.set_facet(Facet::Status, DataValue::Str(card.status.clone()));
        cell.set_facet(Facet::Desc, DataValue::Str(format!("session {}", card.id)));
        cell.set_facet(Facet::DescOrigin, DataValue::Str("generated".to_string()));
        self.apply_facets(&mut cell, card);
        cell
    }

    fn apply_facets(&self, cell: &mut Cell, card: &CardLite) {
        cell.set_facet(Facet::Started, DataValue::Str(card.created.clone()));
        match &card.closed {
            Some(closed) => cell.set_facet(Facet::Ended, DataValue::Str(closed.clone())),
            None => {
                cell.facets
                    .set_null(Facet::Ended, NullReason::new("the session is still open"));
            }
        }
        cell.set_facet(Facet::Cwd, DataValue::Str(card.cwd.clone()));
        match &card.project_root {
            Some(project) => cell.set_facet(Facet::Project, DataValue::Str(project.clone())),
            None => {
                cell.facets.set_null(
                    Facet::Project,
                    NullReason::new("the session has no project root"),
                );
            }
        }
        cell.set_facet(Facet::Steps, DataValue::Int(card.steps as i64));
        cell.set_facet(
            Facet::Tags,
            DataValue::List(card.tags.iter().cloned().map(DataValue::Str).collect()),
        );
        cell.set_facet(
            Facet::Topics,
            DataValue::List(card.topics.iter().cloned().map(DataValue::Str).collect()),
        );
        match &card.outcome {
            Some(outcome) => cell.set_facet(Facet::Outcome, DataValue::Str(outcome.clone())),
            None => {
                cell.facets.set_null(
                    Facet::Outcome,
                    NullReason::new("the session has no outcome yet"),
                );
            }
        }
        cell.set_facet(Facet::Path, DataValue::Str(card.path.clone()));
        let size = std::fs::metadata(&card.path)
            .map(|meta| meta.len() as i64)
            .unwrap_or(0);
        cell.set_facet(Facet::Size, DataValue::Int(size));
    }

    fn root_cell(&self, path: &CellPath) -> Cell {
        let mut cell = Cell::new(path.clone(), CellKind::Directory, DataValue::Null);
        cell.set_facet(Facet::Kind, CellKind::Directory.to_value());
        cell.set_facet(Facet::Value, DataValue::Null);
        cell.set_facet(
            Facet::Desc,
            DataValue::Str(format!(
                "sessions ({})",
                self.root
                    .as_ref()
                    .map(|root| root.display().to_string())
                    .unwrap_or_else(|| "no session root".to_string())
            )),
        );
        cell.set_facet(Facet::DescOrigin, DataValue::Str("generated".to_string()));
        cell
    }
}

/// Resolve the session root from the environment: `CODEX_SESSION_DIR`, else
/// `<state root>/sessions` (the codex home's `state/sessions`, §6.3: `~/.codex/state/sessions`,
/// or `$CODEX_STATE_DIR/sessions` through the legacy alias).
pub fn session_root_from(
    session_dir: Option<&str>,
    state_dir: Option<&str>,
    home: Option<&str>,
) -> Option<PathBuf> {
    if let Some(dir) = session_dir.filter(|dir| !dir.is_empty()) {
        return Some(PathBuf::from(dir));
    }
    if let Some(state) = state_dir.filter(|state| !state.is_empty()) {
        return Some(PathBuf::from(state).join("sessions"));
    }
    home.filter(|home| !home.is_empty()).map(|home| {
        PathBuf::from(home)
            .join(".codex")
            .join("state")
            .join("sessions")
    })
}

fn session_name(path: &CellPath) -> Option<String> {
    let segment = path.segments.first()?;
    match &segment.kind {
        SegmentKind::Key(name) => Some(name.clone()),
        _ => None,
    }
}

impl Resolver for SessionResolver {
    fn domain(&self) -> &'static str {
        "session"
    }

    fn resolve(&self, path: &CellPath) -> Result<Cell, CodexError> {
        let Some(name) = session_name(path) else {
            return Ok(self.root_cell(path));
        };
        if path.segments.len() > 1 {
            let cards = self.cards();
            return Err(CodexError::NotFound {
                path: path.to_string(),
                candidates: nearby(&name, cards.iter().map(|card| card.id.as_str())),
            });
        }
        match self.find_card(&name) {
            Some(card) => Ok(self.cell(path, &card)),
            None => {
                let cards = self.cards();
                Err(CodexError::NotFound {
                    path: path.to_string(),
                    candidates: nearby(&name, cards.iter().map(|card| card.id.as_str())),
                })
            }
        }
    }

    fn children(&self, path: &CellPath) -> Result<Vec<Cell>, CodexError> {
        if !path.segments.is_empty() {
            return Ok(Vec::new());
        }
        let mut cells = Vec::new();
        for card in self.cards() {
            let mut child = path.clone();
            child.segments.push(codex_proto::Segment {
                kind: SegmentKind::Key(card.id.clone()),
                optional: false,
                call: None,
                span: codex_proto::Span::zero(),
            });
            cells.push(self.cell(&child, &card));
        }
        Ok(cells)
    }

    fn facets(&self, path: &CellPath, _wanted: &[Facet]) -> Result<FacetMap, CodexError> {
        let cell = self.resolve(path)?;
        Ok(cell.facets)
    }
}
