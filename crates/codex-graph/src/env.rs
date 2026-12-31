//! The `env` resolver — the process environment (§7.5, §9.6; R14 skeleton).
//!
//! Holds a snapshot of the process environment taken at construction (`from_process`) or
//! injected (`from_vars` for fixtures, `from_host` for the §7.8 PATH layer sources). `env.PATH`
//! is a `List[Path]` split with the platform separator (§7.5); every other variable is a `Str`.
//! `/etc/shells` comes from the host (line-wise, trimming and `#` comments) and is exposed
//! through [`EnvResolver::login_shells`]; `from_host` also builds the PATH layer stack from the
//! host seam (`/etc/paths`, `/etc/paths.d/*`, provider directories, the fish config, the daemon
//! `PATH`).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use codex_formats::{Adapter, FishAdapter};
use codex_proto::{
    Cell, CellKind, CellPath, CodexError, DataValue, Epoch, Facet, FacetMap, NullReason,
    SegmentKind,
};

use crate::host::Host;
use crate::layers::{Layer, LayerEntry, apply_layers};
use crate::resolver::{Resolver, child_path, nearby, not_computed_in_m0, optional_null};

/// The `env` domain resolver: a snapshot of the process environment.
#[derive(Debug, Clone)]
pub struct EnvResolver {
    vars: BTreeMap<String, String>,
    login_shells: Vec<String>,
    captured_at: Epoch,
    /// The PATH layer stack supplied by a [`Host`]; `None` for `from_vars` fixtures.
    path_layers: Option<Vec<LayerEntry>>,
}

impl EnvResolver {
    /// Snapshot the host environment and its PATH layers (process [`Host`]).
    pub fn from_process() -> Self {
        Self::from_host(&Host::process())
    }

    /// Mount over a [`Host`] snapshot: variables, `/etc/shells`, and the PATH layer sources
    /// (`/etc/paths`, `/etc/paths.d/*`, package providers, the fish config, the daemon PATH).
    pub fn from_host(host: &Host) -> Self {
        Self {
            vars: host.env.clone(),
            login_shells: host.login_shells.clone(),
            captured_at: Epoch::ZERO,
            path_layers: Some(host_path_layers(host)),
        }
    }

    /// A resolver over an explicit variable map (fixtures and tests). No `/etc/shells` read;
    /// `env.PATH` carries a single `env` layer from the daemon.
    pub fn from_vars<I>(vars: I) -> Self
    where
        I: IntoIterator<Item = (String, String)>,
    {
        Self {
            vars: vars.into_iter().collect(),
            login_shells: Vec::new(),
            captured_at: Epoch::ZERO,
            path_layers: None,
        }
    }

    /// Set the epoch the snapshot was taken at (`@stale_after`, §9.6: the daemon start epoch).
    pub fn at_epoch(mut self, epoch: Epoch) -> Self {
        self.captured_at = epoch;
        self
    }

    /// Replace the login-shell list (`/etc/shells` lines) — used by fixtures and tests.
    pub fn with_login_shells(mut self, shells: Vec<String>) -> Self {
        self.login_shells = shells;
        self
    }

    /// The login shells listed in `/etc/shells` (empty when the file is missing or unreadable).
    pub fn login_shells(&self) -> &[String] {
        &self.login_shells
    }

    /// One variable of the snapshot.
    pub fn var(&self, name: &str) -> Option<&str> {
        self.vars.get(name).map(String::as_str)
    }

    /// Every variable name, sorted (BTreeMap order).
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.vars.keys().map(String::as_str)
    }

    fn root_cell(&self, path: &CellPath) -> Cell {
        let mut cell = Cell::new(path.clone(), CellKind::Directory, DataValue::Null);
        cell.set_facet(Facet::Value, DataValue::Null);
        cell.set_facet(Facet::Kind, CellKind::Directory.to_value());
        cell.set_facet(
            Facet::Desc,
            DataValue::Str("the process environment (snapshot)".to_string()),
        );
        cell.set_facet(Facet::DescOrigin, DataValue::Str("generated".to_string()));
        cell.set_facet(Facet::Source, DataValue::Str("daemon".to_string()));
        cell.set_facet(
            Facet::StaleAfter,
            DataValue::Int(epoch_int(self.captured_at)),
        );
        cell.set_facet(Facet::Tier, DataValue::Int(2));
        cell
    }

    fn var_cell(&self, path: &CellPath, name: &str, raw: &str) -> Cell {
        let (value, type_label) = if name == "PATH" {
            (path_list(raw), "List[Path]")
        } else {
            (DataValue::Str(raw.to_string()), "Str")
        };
        let layers_value = value.clone();
        let mut cell = Cell::new(path.clone(), CellKind::Env, value.clone());
        cell.set_facet(Facet::Value, value);
        cell.set_facet(Facet::Kind, CellKind::Env.to_value());
        cell.set_facet(Facet::Type, DataValue::Str(type_label.to_string()));
        cell.set_facet(
            Facet::Desc,
            DataValue::Str(format!("environment variable {name}")),
        );
        cell.set_facet(Facet::DescOrigin, DataValue::Str("generated".to_string()));
        cell.set_facet(Facet::Source, DataValue::Str("daemon".to_string()));
        cell.set_facet(
            Facet::StaleAfter,
            DataValue::Int(epoch_int(self.captured_at)),
        );
        cell.set_facet(Facet::Tier, DataValue::Int(2));
        cell.set_null_facet(
            Facet::Hash,
            NullReason::not_computed("an environment variable has no file bytes"),
        );
        if name == "PATH" {
            let entries = self
                .path_layers
                .clone()
                .unwrap_or_else(|| vec![LayerEntry::new(Layer::Env, "daemon", layers_value)]);
            apply_layers(&mut cell, entries);
            cell.set_facet(Facet::DescOrigin, DataValue::Str("derived".to_string()));
        } else {
            apply_layers(
                &mut cell,
                vec![LayerEntry::new(Layer::Env, "daemon", layers_value)],
            );
        }
        cell
    }

    fn var_name<'a>(&self, path: &'a CellPath) -> Result<&'a str, CodexError> {
        match path.segments.first() {
            Some(segment) => match &segment.kind {
                SegmentKind::Key(name) => Ok(name.as_str()),
                _ => Err(CodexError::NotFound {
                    path: path.to_string(),
                    candidates: Vec::new(),
                }),
            },
            None => Err(CodexError::NotFound {
                path: path.to_string(),
                candidates: Vec::new(),
            }),
        }
    }
}

impl Resolver for EnvResolver {
    fn domain(&self) -> &'static str {
        "env"
    }

    fn resolve(&self, path: &CellPath) -> Result<Cell, CodexError> {
        if path.is_root() {
            return Ok(self.root_cell(path));
        }
        let name = self.var_name(path)?;
        if path.segments.len() > 1 {
            // Variables are leaves: the same reasoning as a missing child of a leaf.
            if path.segments.iter().any(|segment| segment.optional) {
                return Ok(optional_null(path, &format!("`{name}` has no children")));
            }
            return Err(CodexError::NotFound {
                path: path.to_string(),
                candidates: Vec::new(),
            });
        }
        match self.vars.get(name) {
            Some(raw) => Ok(self.var_cell(path, name, raw)),
            None => {
                if path.segments.last().is_some_and(|segment| segment.optional) {
                    Ok(optional_null(
                        path,
                        &format!("no environment variable `{name}`"),
                    ))
                } else {
                    Err(CodexError::NotFound {
                        path: path.to_string(),
                        candidates: nearby(name, self.names()),
                    })
                }
            }
        }
    }

    fn children(&self, path: &CellPath) -> Result<Vec<Cell>, CodexError> {
        if !path.is_root() {
            // A variable is a leaf.
            if self.resolve(path).is_ok() {
                return Ok(Vec::new());
            }
            return self.resolve(path).map(|_| Vec::new());
        }
        let mut cells: Vec<Cell> = self
            .names()
            .map(|name| {
                let child = child_path(path, name);
                let raw = self.vars.get(name).map(String::as_str).unwrap_or_default();
                self.var_cell(&child, name, raw)
            })
            .collect();
        // §7.2: fan-out is ordered byte-lexicographically by cell path (quoted keys included).
        cells.sort_by_key(|a| a.path.to_string());
        Ok(cells)
    }

    fn facets(&self, path: &CellPath, wanted: &[Facet]) -> Result<FacetMap, CodexError> {
        let mut cell = self.resolve(path)?;
        let var = (path.segments.len() == 1)
            .then(|| self.var_name(path).ok())
            .flatten();
        for &facet in wanted {
            if cell.facet_value(facet).is_some() || cell.facets.is_null(facet) {
                continue;
            }
            if let Some(ref name) = var {
                // T185: a curated card first; without one, the deterministic `--help` probe
                // (cached with the content hash). An unprobeable name stays null with the reason.
                let doc: Result<crate::env_card::EnvVarDoc, String> = match var_doc(name) {
                    Some(doc) => Ok(doc),
                    None => {
                        crate::env_card::probe_doc(name, &std::env::var("PATH").unwrap_or_default())
                    }
                };
                let value = match facet {
                    Facet::Chain => serde_json::to_value(self.chain_rows(name))
                        .ok()
                        .and_then(|json| DataValue::from_json(json).ok()),
                    Facet::Doc => doc.as_ref().ok().map(|doc| DataValue::Str(doc.doc.clone())),
                    Facet::Values => doc.as_ref().ok().map(|doc| {
                        DataValue::List(doc.values.iter().cloned().map(DataValue::Str).collect())
                    }),
                    _ => None,
                };
                if let Some(value) = value {
                    cell.set_facet(facet, value);
                    continue;
                }
                if matches!(facet, Facet::Doc | Facet::Values) {
                    let reason = match &doc {
                        Err(reason) => reason.clone(),
                        Ok(_) => format!(
                            "no discovery card documents `{name}` (@{} comes from a card or the --help probe, §10.5)",
                            facet.name()
                        ),
                    };
                    cell.set_null_facet(facet, NullReason::new(reason));
                    continue;
                }
            }
            let reason = match facet {
                Facet::Size | Facet::Mtime | Facet::Ext => {
                    NullReason::not_applicable_to_facet(facet, CellKind::Env)
                }
                other => not_computed_in_m0(other, "env"),
            };
            cell.set_null_facet(facet, reason);
        }
        Ok(cell.facets)
    }
}

/// The chain rows of `name` over the plane set the process environment stands for: the
/// `system` plane holds the process snapshot and `program` inherits it (§10.2, §10.3).
impl EnvResolver {
    fn chain_rows(&self, name: &str) -> Vec<crate::planes::ChainRow> {
        let mut set = crate::planes::PlaneSet::new();
        set.ensure_plane("system");
        set.ensure_plane("program");
        for (var, value) in &self.vars {
            set.add("system", var, Some(value.as_str()), "process env");
        }
        set.chain(name)
    }
}

/// The discovery card entry for a variable, when a curated card documents it (§10.5).
fn var_doc(name: &str) -> Option<crate::env_card::EnvVarDoc> {
    let store = crate::env_card::CardStore::seed();
    for card in store.cards.values() {
        if let Some(doc) = card.get(name) {
            return Some(doc.clone());
        }
    }
    None
}

/// `$PATH` as a list of paths, split with the platform separator (`:` on Unix, `;` on Windows;
/// §7.5 `env.PATH (list, split on \`:\`)`). Empty components are dropped.
fn path_list(raw: &str) -> DataValue {
    let paths: Vec<DataValue> = std::env::split_paths(raw)
        .filter(|entry| !entry.as_os_str().is_empty())
        .map(DataValue::Path)
        .collect();
    DataValue::List(paths)
}

/// A list of directory strings as a `List[Path]` value.
fn path_values(entries: &[String]) -> DataValue {
    DataValue::List(
        entries
            .iter()
            .map(|entry| DataValue::Path(PathBuf::from(entry)))
            .collect(),
    )
}

/// Expand a leading `~` (or `~/…`) against `home`.
fn expand_user(path: &str, home: &Path) -> PathBuf {
    if path == "~" {
        return home.to_path_buf();
    }
    if let Some(rest) = path.strip_prefix("~/") {
        return home.join(rest);
    }
    PathBuf::from(path)
}

/// Convert a fish parsed value item into `List[Path]`, expanding `~`.
fn fish_item_paths(value: &DataValue, home: &Path) -> Vec<DataValue> {
    match value {
        DataValue::Path(path) => vec![DataValue::Path(path.clone())],
        DataValue::Str(text) => {
            if text.contains(std::path::MAIN_SEPARATOR) && !text.contains(':') {
                vec![DataValue::Path(expand_user(text, home))]
            } else {
                std::env::split_paths(text)
                    .filter(|entry| !entry.as_os_str().is_empty())
                    .map(|entry| DataValue::Path(expand_user(&entry.to_string_lossy(), home)))
                    .collect()
            }
        }
        _ => Vec::new(),
    }
}

/// The fish config's `PATH` value from the fish adapter (effective view: `fish_add_path` and
/// `set -gx PATH` in file order), `~` expanded, plus `~/.local/bin` when it exists.
fn fish_user_path_layer(host: &Host) -> Option<LayerEntry> {
    let local_bin = host.home.join(".local/bin");
    let local_bin_present = local_bin.is_dir();
    let mut items: Vec<DataValue> = Vec::new();
    let mut source = None;
    if let Some(config) = &host.fish_config
        && config.is_file()
    {
        source = Some(config.display().to_string());
        if let Ok(bytes) = std::fs::read(config)
            && let Ok(document) = FishAdapter::new().parse(&bytes)
            && let DataValue::Map(map) = document.value()
            && let Some(path_value) = map.get("PATH")
        {
            items = match path_value {
                DataValue::List(entries) => entries
                    .iter()
                    .flat_map(|item| fish_item_paths(item, &host.home))
                    .collect(),
                other => fish_item_paths(other, &host.home),
            };
        }
    }
    if local_bin_present {
        let local = DataValue::Path(local_bin.clone());
        if !items.contains(&local) {
            items.push(local);
        }
        if source.is_none() {
            source = Some(local_bin.display().to_string());
        }
    }
    source.map(|source| LayerEntry::new(Layer::User, source, DataValue::List(items)))
}

/// The PATH layer stack for a [`Host`]:
///
/// * `os_default` — `/etc/paths` (macOS) or the standard Linux default PATH;
/// * `package` — provider directories that exist on the host (Homebrew, Nix, MacPorts);
/// * `admin` — `/etc/paths.d/*` files on macOS (none on Linux);
/// * `user` — the fish config's effective `PATH` view plus `~/.local/bin` when present;
/// * `env` — the daemon's `PATH` (the merged `@value` owner's rule).
fn host_path_layers(host: &Host) -> Vec<LayerEntry> {
    let mut entries = Vec::new();
    entries.push(LayerEntry::new(
        Layer::OsDefault,
        host.os_default_path.source.clone(),
        path_values(&host.os_default_path.entries),
    ));
    for package in &host.package_paths {
        if !package.entries.is_empty() {
            entries.push(LayerEntry::new(
                Layer::Package,
                package.source.clone(),
                path_values(&package.entries),
            ));
        }
    }
    for admin in &host.admin_paths {
        if !admin.entries.is_empty() {
            entries.push(LayerEntry::new(
                Layer::Admin,
                admin.source.clone(),
                path_values(&admin.entries),
            ));
        }
    }
    if let Some(user) = fish_user_path_layer(host) {
        entries.push(user);
    }
    if let Some(raw) = host.var("PATH") {
        entries.push(LayerEntry::new(Layer::Env, "daemon", path_list(raw)));
    }
    entries
}

/// An epoch as the `@stale_after` integer.
fn epoch_int(epoch: Epoch) -> i64 {
    i64::try_from(epoch.get()).unwrap_or(i64::MAX)
}

/// Read `/etc/shells` line-wise: trim, skip blanks and `#` comments. R14 skeleton read — no
/// parsing of any other file.
#[cfg(test)]
fn read_login_shells(path: &Path) -> Vec<String> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(str::to_string)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> EnvResolver {
        EnvResolver::from_vars([
            ("HOME".to_string(), "/home/x".to_string()),
            (
                "PATH".to_string(),
                "/bin:/usr/bin:/usr/local/bin".to_string(),
            ),
            ("PWD".to_string(), "/tmp".to_string()),
            ("SHELL".to_string(), "/bin/zsh".to_string()),
            ("TERM".to_string(), "xterm-256color".to_string()),
        ])
        .at_epoch(Epoch::new(3))
        .with_login_shells(vec!["/bin/sh".to_string(), "/bin/zsh".to_string()])
    }

    fn path(text: &str) -> CellPath {
        text.parse().expect("path")
    }

    #[test]
    fn path_is_a_list_split_on_the_platform_separator() {
        let env = fixture();
        let cell = env.resolve(&path("env.PATH")).expect("resolve");
        assert_eq!(cell.kind, Some(CellKind::Env));
        assert_eq!(
            cell.value,
            DataValue::List(vec![
                DataValue::Path("/bin".into()),
                DataValue::Path("/usr/bin".into()),
                DataValue::Path("/usr/local/bin".into()),
            ])
        );
        assert_eq!(cell.type_label(), "List[Path]");
    }

    #[test]
    fn other_variables_are_strings() {
        let env = fixture();
        for (p, expected) in [
            ("env.HOME", "/home/x"),
            ("env.PWD", "/tmp"),
            ("env.SHELL", "/bin/zsh"),
            ("env.TERM", "xterm-256color"),
        ] {
            let cell = env.resolve(&path(p)).expect("resolve");
            assert_eq!(cell.value, DataValue::Str(expected.to_string()), "{p}");
            assert_eq!(cell.type_label(), "Str", "{p}");
        }
    }

    #[test]
    fn env_nodes_carry_source_stale_after_and_tier() {
        let env = fixture();
        let cell = env.resolve(&path("env.HOME")).expect("resolve");
        assert_eq!(
            cell.facet_value(Facet::Source),
            Some(&DataValue::Str("daemon".into()))
        );
        assert_eq!(
            cell.facet_value(Facet::StaleAfter),
            Some(&DataValue::Int(3))
        );
        assert_eq!(cell.facet_value(Facet::Tier), Some(&DataValue::Int(2)));
        assert!(cell.facets.is_null(Facet::Hash));
    }

    #[test]
    fn root_lists_every_variable_sorted() {
        let env = fixture();
        let root = env.resolve(&path("env")).expect("resolve");
        assert_eq!(root.kind, Some(CellKind::Directory));
        assert_eq!(root.value, DataValue::Null);
        let children = env.children(&path("env")).expect("children");
        let names: Vec<String> = children.iter().map(|c| c.path.to_string()).collect();
        assert_eq!(
            names,
            vec!["env.HOME", "env.PATH", "env.PWD", "env.SHELL", "env.TERM"]
        );
        assert!(children.iter().all(|c| c.kind == Some(CellKind::Env)));
    }

    #[test]
    fn missing_variable_is_not_found_with_candidates() {
        let env = fixture();
        let err = env.resolve(&path("env.PAHT")).expect_err("missing");
        match err {
            CodexError::NotFound { path, candidates } => {
                assert_eq!(path, "env.PAHT");
                assert_eq!(candidates, vec!["PATH".to_string()]);
            }
            other => panic!("expected NotFound, got {other:?}"),
        }
        assert_eq!(
            env.resolve(&path("env.PAHT")).expect_err("code").code(),
            codex_proto::ErrorCode::NotFound
        );
    }

    #[test]
    fn optional_segment_yields_a_null_cell() {
        let env = fixture();
        let cell = env.resolve(&path("env.NOPE?")).expect("optional");
        assert_eq!(cell.kind, None);
        assert_eq!(cell.value, DataValue::Null);
        assert!(cell.facets.is_null(Facet::Kind));
        assert!(
            cell.facets
                .null_why(Facet::Kind)
                .is_some_and(|why| why.contains("NOPE")),
            "{:?}",
            cell.facets.null_why(Facet::Kind)
        );
    }

    #[test]
    fn a_variable_is_a_leaf() {
        let env = fixture();
        assert!(
            env.children(&path("env.PATH"))
                .expect("children")
                .is_empty()
        );
        let err = env.resolve(&path("env.PATH.child")).expect_err("leaf");
        assert_eq!(err.code(), codex_proto::ErrorCode::NotFound);
    }

    #[test]
    fn an_index_segment_is_not_a_variable() {
        let env = fixture();
        let err = env.resolve(&path("env.PATH[0]")).expect_err("index");
        assert_eq!(err.code(), codex_proto::ErrorCode::NotFound);
    }

    #[test]
    fn facets_requested_are_null_with_a_reason() {
        let env = fixture();
        let facets = env
            .facets(
                &path("env.HOME"),
                &[Facet::Size, Facet::Ext, Facet::Writable],
            )
            .expect("facets");
        assert_eq!(
            facets.null_why(Facet::Size),
            Some("@size does not apply to kind `env`")
        );
        assert_eq!(
            facets.null_why(Facet::Ext),
            Some("@ext does not apply to kind `env`")
        );
        assert!(
            facets
                .null_why(Facet::Writable)
                .is_some_and(|why| why.contains("env resolver")),
            "{:?}",
            facets.null_why(Facet::Writable)
        );
        assert_eq!(
            facets.value(Facet::Value),
            Some(&DataValue::Str("/home/x".into()))
        );
    }

    #[test]
    fn login_shells_are_read_line_wise_skipping_comments_and_blanks() {
        let dir = tempfile::tempdir().expect("tempdir");
        let file = dir.path().join("shells");
        std::fs::write(
            &file,
            "# list of acceptable shells\n\n/bin/sh\n/bin/bash\n  /usr/bin/zsh  \n",
        )
        .expect("write");
        assert_eq!(
            read_login_shells(&file),
            vec![
                "/bin/sh".to_string(),
                "/bin/bash".to_string(),
                "/usr/bin/zsh".to_string()
            ]
        );
        assert!(read_login_shells(&dir.path().join("missing")).is_empty());
    }

    #[test]
    fn login_shells_accessor() {
        let env = fixture();
        assert_eq!(env.login_shells(), ["/bin/sh", "/bin/zsh"]);
        assert_eq!(env.var("HOME"), Some("/home/x"));
        assert_eq!(env.var("NOPE"), None);
    }

    #[test]
    fn empty_path_value_is_an_empty_list() {
        let env = EnvResolver::from_vars([("PATH".to_string(), String::new())]);
        let cell = env.resolve(&path("env.PATH")).expect("resolve");
        assert_eq!(cell.value, DataValue::List(Vec::new()));
    }
}
