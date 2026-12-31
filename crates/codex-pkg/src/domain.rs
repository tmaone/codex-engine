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

/// The manager's own search (T185): the first of `brew`, `nix`, `apt-cache`, `dnf`, `pacman` on
/// PATH, its read-only search argv, the parsed rows (cached under
/// `<state>/pkg/search-<term>.json`, TTL `CODEX_PKG_SEARCH_TTL_SECS`, default 300 s), the source
/// description, and — when no manager ran — the reason. Never fails: the reason rides along.
fn manager_search(term: &str) -> (Vec<serde_json::Value>, Option<String>, Option<String>) {
    if term.is_empty() {
        return (Vec::new(), None, None);
    }
    let path = std::env::var("PATH").unwrap_or_default();
    let managers: [(&str, Vec<&str>); 5] = [
        ("brew", vec!["search", term]),
        ("nix", vec!["search", "nixpkgs", term]),
        ("apt-cache", vec!["search", term]),
        ("dnf", vec!["search", term]),
        ("pacman", vec!["-Ss", term]),
    ];
    let sanitized: String = term
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '-' || ch == '.' || ch == '_' {
                ch
            } else {
                '_'
            }
        })
        .take(48)
        .collect();
    let state = state_dir();
    let ttl: u64 = std::env::var("CODEX_PKG_SEARCH_TTL_SECS")
        .ok()
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(300);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    // a fresh cache entry answers even when the manager has since left PATH (T185: cached)
    for (bin, args) in &managers {
        let cache_path = state
            .join("pkg")
            .join(format!("search-{bin}-{sanitized}.json"));
        if let Ok(text) = std::fs::read_to_string(&cache_path)
            && let Ok(cached) = serde_json::from_str::<serde_json::Value>(&text)
            && let Some(fetched) = cached["fetched_at"].as_u64()
            && now.saturating_sub(fetched) < ttl
            && let Some(rows) = cached["rows"].as_array()
        {
            let source = format!("{bin} {}", args.join(" "));
            return (
                rows.iter()
                    .map(|row| {
                        let mut row = row.clone();
                        if let Some(obj) = row.as_object_mut() {
                            obj.insert("cached".to_string(), json!(true));
                        }
                        row
                    })
                    .collect(),
                Some(source),
                None,
            );
        }
    }
    let found = managers.iter().find_map(|(bin, args)| {
        let path_var = &path;
        path_var
            .split(':')
            .filter(|dir| !dir.is_empty())
            .map(|dir| std::path::Path::new(dir).join(bin))
            .find(|candidate| candidate.is_file())
            .map(|bin_path| (*bin, args.clone(), bin_path))
    });
    let Some((bin, args, bin_path)) = found else {
        return (
            Vec::new(),
            None,
            Some(
                "no package manager on PATH (tried brew, nix, apt-cache, dnf, pacman)".to_string(),
            ),
        );
    };
    let cache_path = state
        .join("pkg")
        .join(format!("search-{bin}-{sanitized}.json"));
    let output = std::process::Command::new(&bin_path).args(&args).output();
    let source = format!("{bin} {}", args.join(" "));
    let rows: Vec<serde_json::Value> = match output {
        Ok(output) if output.status.success() => {
            let text = String::from_utf8_lossy(&output.stdout).to_string();
            parse_manager_rows(bin, &text, term, &source)
        }
        Ok(output) => {
            return (
                Vec::new(),
                Some(source),
                Some(format!(
                    "`{bin} {}` exited {}: {}",
                    args.join(" "),
                    output.status.code().unwrap_or(-1),
                    String::from_utf8_lossy(&output.stderr).trim()
                )),
            );
        }
        Err(error) => {
            return (
                Vec::new(),
                Some(source),
                Some(format!("`{bin}` did not run: {error}")),
            );
        }
    };
    if let Some(parent) = cache_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(
        &cache_path,
        json!({"fetched_at": now, "term": term, "manager": bin, "source": source, "rows": rows})
            .to_string(),
    );
    let mut rows = rows;
    for row in &mut rows {
        if let Some(obj) = row.as_object_mut() {
            obj.insert("cached".to_string(), json!(false));
        }
    }
    (rows, Some(source), None)
}

/// Parse one manager's search output into rows: `brew` prints bare names (one per line);
/// `apt-cache`/`dnf` print `name - summary`; `pacman -Ss` prints `repo/name version` then the
/// indented description; `nix search` prints `* nixpkgs#name (version)`.
fn parse_manager_rows(bin: &str, text: &str, term: &str, source: &str) -> Vec<serde_json::Value> {
    let mut rows = Vec::new();
    let mut pending_pacman: Option<(String, Option<String>)> = None;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with("==>") || trimmed.starts_with("Warning") {
            continue;
        }
        match bin {
            "brew" => {
                if let Some(name) = trimmed.split_whitespace().next()
                    && name.to_ascii_lowercase().contains(term)
                {
                    rows.push(json!({"name": name, "manager": "brew", "source": source}));
                }
            }
            "pacman" => {
                if line.starts_with(char::is_whitespace) {
                    if let Some((name, _)) = pending_pacman.take() {
                        rows.push(json!({"name": name, "summary": trimmed, "manager": "pacman", "source": source}));
                    }
                } else if let Some(rest) = trimmed.split_whitespace().next() {
                    // `repo/name version`
                    let name = rest.rsplit('/').next().unwrap_or(rest);
                    pending_pacman = Some((name.to_string(), None));
                }
            }
            "nix" => {
                let stripped = trimmed.trim_start_matches(['*', ' ']);
                if let Some(hash_pos) = stripped.find('#') {
                    let name = stripped[hash_pos + 1..]
                        .split(|c: char| c.is_whitespace() || c == '(')
                        .next()
                        .unwrap_or("");
                    if !name.is_empty() && name.to_ascii_lowercase().contains(term) {
                        rows.push(json!({"name": name, "manager": "nix", "source": source}));
                    }
                }
            }
            _ => {
                // apt-cache / dnf: `name - summary` (dnf may prefix `name.arch`)
                if let Some((name, summary)) = trimmed.split_once(" : ").or_else(|| {
                    if trimmed.contains(" - ") {
                        let mut parts = trimmed.splitn(2, " - ");
                        Some((parts.next().unwrap_or(""), parts.next().unwrap_or("")))
                    } else {
                        None
                    }
                }) {
                    let name = name.split('.').next().unwrap_or(name).trim();
                    if !name.is_empty() && name.to_ascii_lowercase().contains(term) {
                        rows.push(json!({
                            "name": name,
                            "summary": summary.trim(),
                            "manager": bin,
                            "source": source,
                        }));
                    }
                }
            }
        }
    }
    if let Some((name, _)) = pending_pacman.take() {
        rows.push(json!({"name": name, "manager": "pacman", "source": source}));
    }
    rows.truncate(20);
    rows
}

fn state_dir() -> std::path::PathBuf {
    if let Ok(dir) = std::env::var("CODEX_STATE_DIR")
        && !dir.is_empty()
    {
        return std::path::PathBuf::from(dir);
    }
    if let Ok(dir) = std::env::var("XDG_STATE_HOME")
        && !dir.is_empty()
    {
        return std::path::PathBuf::from(dir).join("codex");
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    std::path::PathBuf::from(home).join(".local/state/codex")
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

    /// One field of an option record (`pkg.nix.option.<path>.<field>`), or `None` when the
    /// record or the field is absent.
    fn option_field_cell(
        &self,
        path: &CellPath,
        manager: Manager,
        name: &str,
        field: &str,
    ) -> Result<Option<Cell>, CodexError> {
        if manager != Manager::Nix {
            return Ok(None);
        }
        let options_dir = options_cache_dir(self.store.cache_root());
        let file_path = options_dir.join(format!("{name}.json"));
        if !file_path.is_file() {
            return Ok(None);
        }
        let text = fs::read_to_string(&file_path).map_err(validation_err)?;
        let value: serde_json::Value = serde_json::from_str(&text).map_err(validation_err)?;
        let key = if field == "source" {
            "option_source"
        } else {
            field
        };
        match value.get(key) {
            Some(field_value) if !field_value.is_null() => Ok(Some(cell_from_json(
                path,
                CellKind::Package,
                field_value.clone(),
                format!("Nix option {name}.{field}"),
            )?)),
            _ => Ok(None),
        }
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

    /// `pkg.search.<term>`: every catalogue is searched; each hit names the catalogue source it
    /// came from (`source` is the catalogue's provenance label).
    fn search_cell(&self, path: &CellPath, query: &str) -> Result<Cell, CodexError> {
        let needle = query.trim().to_ascii_lowercase();
        let mut hits: Vec<serde_json::Value> = Vec::new();
        let mut sources: Vec<serde_json::Value> = Vec::new();
        for manager in Manager::ALL {
            let Ok(catalogue) = self.store.catalogue(manager) else {
                continue;
            };
            sources.push(json!({
                "manager": manager.as_str(),
                "records": catalogue.records.len(),
                "source": catalogue.source,
            }));
            for record in &catalogue.records {
                let name = record.name.to_ascii_lowercase();
                if needle.is_empty() || !name.contains(&needle) {
                    continue;
                }
                let rank = if name == needle {
                    0
                } else if name.starts_with(&needle) {
                    1
                } else {
                    2
                };
                hits.push(json!({
                    "name": record.name,
                    "version": record.version,
                    "summary": record.summary,
                    "manager": manager.as_str(),
                    "source": catalogue.source,
                    "rank": rank,
                }));
            }
        }
        hits.sort_by(|a, b| {
            a["rank"]
                .as_u64()
                .cmp(&b["rank"].as_u64())
                .then_with(|| a["name"].as_str().cmp(&b["name"].as_str()))
        });
        hits.truncate(20);
        // T185: the manager's own search behind the read-only path (`brew search <term>`,
        // `nix search nixpkgs <term>`, `apt-cache search`, `dnf search`, `pacman -Ss`), cached
        // under `<state>/pkg/search-<term>.json` for a short TTL; typed failure when no manager
        // is on PATH and the catalogue has no hit either
        let (manager_rows, manager_source, manager_error) = manager_search(&needle);
        let mut all = hits;
        all.extend(manager_rows.iter().cloned());
        if all.is_empty() && manager_error.is_some() {
            return Err(CodexError::Coded(ErrorPayload::new(
                ErrorCode::NotFound,
                format!(
                    "pkg.search.`{query}`: no hit in the catalogue and {}",
                    manager_error.clone().unwrap_or_default()
                ),
            )));
        }
        let value = json!({
            "query": query,
            "count": all.len(),
            "hits": all,
            "sources": sources,
            "manager": manager_source,
            "manager_error": manager_error,
        });
        cell_from_json(
            path,
            CellKind::Configuration,
            value,
            format!(
                "search for `{query}`: catalogue hits plus the manager's own search (read-only, cached)"
            ),
        )
    }

    /// `pkg.nix.profile`: the nix profile elements (`nix profile list`); absent for other
    /// managers. The command is read-only; when `nix` is not on PATH the cell answers with
    /// `available: false` and the reason rather than failing.
    fn profile_cell(&self, path: &CellPath, manager: Manager) -> Result<Cell, CodexError> {
        if manager != Manager::Nix {
            return Ok(codex_graph::Mount::absent_cell(path));
        }
        let output = std::process::Command::new("nix")
            .args(["profile", "list", "--json"])
            .output();
        let value = match output {
            Ok(output) if output.status.success() => {
                let text = String::from_utf8_lossy(&output.stdout).to_string();
                match serde_json::from_str::<serde_json::Value>(&text) {
                    Ok(parsed) => json!({
                        "manager": "nix",
                        "available": true,
                        "source": "nix profile list --json",
                        "elements": profile_elements(&parsed),
                        "raw": parsed,
                    }),
                    Err(error) => json!({
                        "manager": "nix",
                        "available": true,
                        "source": "nix profile list --json",
                        "elements": [],
                        "error": format!("not JSON: {error}"),
                    }),
                }
            }
            Ok(output) => json!({
                "manager": "nix",
                "available": false,
                "source": "nix profile list --json",
                "elements": [],
                "error": String::from_utf8_lossy(&output.stderr).trim().to_string(),
            }),
            Err(error) => json!({
                "manager": "nix",
                "available": false,
                "source": "nix profile list --json",
                "elements": [],
                "error": format!("`nix` did not run: {error}"),
            }),
        };
        cell_from_json(
            path,
            CellKind::Configuration,
            value,
            "nix profile elements (first-class manager, R22)".to_string(),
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
        // Top-level `pkg.default` (R13: the host's default manager) and `pkg.search.<term>`
        // (M5, acceptance 3: a search that names the catalogue source it answered from).
        if keys[0] == "default" && keys.len() == 1 {
            return self.default_cell(path, Manager::Brew);
        }
        if keys[0] == "search" {
            let query = keys[1..].join(" ");
            return self.search_cell(path, &query);
        }
        let manager = parse_manager(path, &keys[0])?;
        match keys.as_slice() {
            [_] => self.manager_cell(path, manager),
            [_, field] if field == "profile" => self.profile_cell(path, manager),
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
                let rest: Vec<String> = keys[2..].to_vec();
                let whole = rest.join(".");
                if let Ok(cell) = self.option_record_cell(path, manager, &whole) {
                    return Ok(cell);
                }
                // `pkg.nix.option.<path>.<field>` (SR-13, §13.8): the last segment selects one
                // field of the record for the `name` before it (`type`, `default`, `example`,
                // `source`, `description`).
                const OPTION_FIELDS: [&str; 6] = [
                    "type",
                    "default",
                    "example",
                    "source",
                    "description",
                    "writes",
                ];
                if rest.len() >= 2
                    && let Some(last) = rest.last()
                    && OPTION_FIELDS.contains(&last.as_str())
                {
                    let name = rest[..rest.len() - 1].join(".");
                    if let Some(cell) = self.option_field_cell(path, manager, &name, last)? {
                        return Ok(cell);
                    }
                }
                self.option_record_cell(path, manager, &whole)
            }
            // R178: the Nix installer status and offer (`pkg.nix.installer`)
            [_, field] if field == "installer" => {
                if manager != Manager::Nix {
                    return Ok(codex_graph::Mount::absent_cell(path));
                }
                let status =
                    crate::nix::installer_status(&std::env::var("PATH").unwrap_or_default());
                Ok(cell_from_json(
                    path,
                    CellKind::Package,
                    status,
                    "Nix installer status",
                )?)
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

/// The profile elements of a `nix profile list --json` answer: objects with `path`/`storePath`,
/// `name` and `attrPath` when present.
fn profile_elements(parsed: &serde_json::Value) -> Vec<serde_json::Value> {
    let mut elements = Vec::new();
    let entries: Vec<&serde_json::Value> = match parsed.get("elements") {
        Some(serde_json::Value::Object(map)) => map.values().collect(),
        Some(serde_json::Value::Array(items)) => items.iter().collect(),
        _ => Vec::new(),
    };
    for entry in entries {
        let name = entry["name"]
            .as_str()
            .or_else(|| entry["attrPath"].as_str())
            .unwrap_or("")
            .to_string();
        let path = entry["storePath"]
            .as_str()
            .or_else(|| entry["path"].as_str())
            .unwrap_or("")
            .to_string();
        elements.push(json!({
            "name": name,
            "attr_path": entry["attrPath"].clone(),
            "store_path": path,
            "original_url": entry["originalUrl"].clone(),
            "active": entry["active"].clone(),
        }));
    }
    elements.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
    elements
}
