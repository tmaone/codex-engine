//! The `bin` resolver — executables on `$PATH` by name (§7.5; R14: file list + stat, no
//! `--help`, nothing executed).
//!
//! One index per resolver, built lazily on first use: each `$PATH` directory in order
//! (canonicalised and scanned once — dedupe by final directory path), its entries that `stat`
//! (following symlinks) as an executable regular file. The first hit per name wins. Laziness
//! matters for the cold-start budget (ORD-006): `codex get env.PATH` never touches `bin`, and
//! scanning ~2,000 `$PATH` entries cost ~20 ms on macOS when it was done in `Graph::host()`.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::Metadata;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};
use std::time::UNIX_EPOCH;

use codex_proto::{
    Cell, CellKind, CellPath, CodexError, DataValue, Facet, FacetMap, NullReason, SegmentKind,
};

use crate::resolver::{Resolver, child_path, nearby, not_computed_in_m0, optional_null};
use crate::switches::{BinSwitchTable, SwitchStore, switch_leaf_cell, switches_container_cell};

/// The directories §7.5 adds to the `$PATH` scan beside the `$PATH` entries themselves.
const EXTRA_DIRS: [&str; 2] = ["/opt/homebrew/bin", "/usr/local/bin"];

/// The `bin` domain resolver: the `$PATH` executable index, plus the `@switches`/`@help`
/// derivation hook when a [`SwitchStore`] is attached (T136).
#[derive(Debug, Clone)]
pub struct BinResolver {
    dirs: Vec<PathBuf>,
    index: OnceLock<BTreeMap<String, PathBuf>>,
    switches: Option<Arc<SwitchStore>>,
}

impl BinResolver {
    /// Build the index from an explicit list of directories (fixtures and tests). No extra
    /// directories are added. The scan happens on first use.
    pub fn new(dirs: Vec<PathBuf>) -> Self {
        Self {
            dirs: dedupe_dirs(&dirs),
            index: OnceLock::new(),
            switches: None,
        }
    }

    /// Attach the derived switch store (§8.6 `bin.<name>.switches`, `@switches`, `@help`).
    pub fn with_switches(mut self, store: SwitchStore) -> Self {
        self.switches = Some(Arc::new(store));
        self
    }

    /// The derived switch table for `name`, when the store has one and the command is indexed.
    pub fn switch_table(&self, name: &str) -> Option<BinSwitchTable> {
        if !self.index().contains_key(name) {
            return None;
        }
        self.switches.as_ref()?.table(name)
    }

    fn index(&self) -> &BTreeMap<String, PathBuf> {
        self.index.get_or_init(|| build_index(&self.dirs))
    }

    /// Build the index from the process `$PATH`, plus `/opt/homebrew/bin` and `/usr/local/bin`
    /// when they are not already listed (§7.5).
    pub fn from_env() -> Self {
        let raw = std::env::var("PATH").unwrap_or_default();
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let resolver = Self::from_path_var(&raw);
        match home {
            Some(home) => resolver.with_profile_bins(crate::nix::profile_bins_for(
                std::path::Path::new("/"),
                &home,
            )),
            None => resolver,
        }
    }

    /// Append nix profile bin directories (SR-13, §7.3 `bin` via nix profiles) after the PATH
    /// and standard directories, skipping duplicates (canonicalised compare).
    pub fn with_profile_bins(mut self, bins: Vec<PathBuf>) -> Self {
        for bin in bins {
            if !self
                .dirs
                .iter()
                .any(|dir| canonical_or_self(dir) == canonical_or_self(&bin))
            {
                self.dirs.push(bin);
            }
        }
        self
    }

    /// Build the index from a `$PATH` string (platform separator), plus the two standard
    /// directories of §7.5 when absent.
    pub fn from_path_var(path: &str) -> Self {
        let mut dirs: Vec<PathBuf> = std::env::split_paths(path)
            .filter(|entry| !entry.as_os_str().is_empty())
            .collect();
        for extra in EXTRA_DIRS {
            let extra = PathBuf::from(extra);
            if !dirs
                .iter()
                .any(|dir| canonical_or_self(dir) == canonical_or_self(&extra))
            {
                dirs.push(extra);
            }
        }
        Self::new(dirs)
    }

    /// The directories scanned, in PATH order, after canonical dedupe.
    pub fn dirs(&self) -> &[PathBuf] {
        &self.dirs
    }

    /// The PATH entry of the command `name`, when it is indexed.
    pub fn lookup(&self, name: &str) -> Option<&PathBuf> {
        self.index().get(name)
    }

    /// Number of commands indexed.
    pub fn len(&self) -> usize {
        self.index().len()
    }

    /// Whether nothing is indexed.
    pub fn is_empty(&self) -> bool {
        self.index().is_empty()
    }

    fn root_cell(&self, path: &CellPath) -> Cell {
        let mut cell = Cell::new(path.clone(), CellKind::Directory, DataValue::Null);
        cell.set_facet(Facet::Value, DataValue::Null);
        cell.set_facet(Facet::Kind, CellKind::Directory.to_value());
        cell.set_facet(
            Facet::Desc,
            DataValue::Str(format!("executables on $PATH ({} entries)", self.len())),
        );
        cell.set_facet(Facet::DescOrigin, DataValue::Str("generated".to_string()));
        cell
    }

    fn bin_cell(&self, path: &CellPath, name: &str, entry: &PathBuf) -> Cell {
        let mut cell = Cell::new(
            path.clone(),
            CellKind::Binary,
            DataValue::Path(entry.clone()),
        );
        cell.set_facet(Facet::Value, DataValue::Path(entry.clone()));
        cell.set_facet(Facet::Kind, CellKind::Binary.to_value());
        cell.set_facet(Facet::Type, DataValue::Str("Path".to_string()));
        let from = entry
            .parent()
            .map(|dir| dir.display().to_string())
            .unwrap_or_default();
        cell.set_facet(
            Facet::Desc,
            DataValue::Str(format!("executable `{name}` from {from}")),
        );
        cell.set_facet(Facet::DescOrigin, DataValue::Str("generated".to_string()));
        match std::fs::metadata(entry) {
            Ok(metadata) => {
                cell.set_facet(Facet::Size, DataValue::Int(size_int(metadata.len())));
                match metadata.modified() {
                    Ok(time) => match time.duration_since(UNIX_EPOCH) {
                        Ok(age) => {
                            cell.set_facet(Facet::Mtime, DataValue::Int(secs_int(age.as_secs())));
                        }
                        Err(_) => cell.set_null_facet(
                            Facet::Mtime,
                            NullReason::new("mtime is before the Unix epoch"),
                        ),
                    },
                    Err(_) => cell.set_null_facet(
                        Facet::Mtime,
                        NullReason::unavailable("the platform reports no mtime for this path"),
                    ),
                }
            }
            Err(_) => {
                cell.set_null_facet(
                    Facet::Size,
                    NullReason::unavailable("the executable vanished after indexing"),
                );
                cell.set_null_facet(
                    Facet::Mtime,
                    NullReason::unavailable("the executable vanished after indexing"),
                );
            }
        }
        cell.set_null_facet(
            Facet::Hash,
            NullReason::not_computed("hash is computed on request only"),
        );
        cell
    }
}

impl Resolver for BinResolver {
    fn domain(&self) -> &'static str {
        "bin"
    }

    fn resolve(&self, path: &CellPath) -> Result<Cell, CodexError> {
        if path.is_root() {
            return Ok(self.root_cell(path));
        }
        let name = match path.segments.first().map(|segment| &segment.kind) {
            Some(SegmentKind::Key(name)) => name.as_str(),
            _ => {
                return Err(CodexError::NotFound {
                    path: path.to_string(),
                    candidates: Vec::new(),
                });
            }
        };
        if path.segments.len() > 1 {
            if let Some(SegmentKind::Key(sub)) = path.segments.get(1).map(|segment| &segment.kind)
                && sub == "switches"
            {
                let index = self.index();
                if !index.contains_key(name) {
                    return Err(CodexError::NotFound {
                        path: path.to_string(),
                        candidates: nearby(name, index.keys().map(String::as_str)),
                    });
                }
                let Some(table) = self.switch_table(name) else {
                    if path.segments.last().is_some_and(|segment| segment.optional) {
                        return Ok(optional_null(
                            path,
                            &format!("no derived switch table for `{name}`"),
                        ));
                    }
                    return Err(CodexError::NotFound {
                        path: path.to_string(),
                        candidates: Vec::new(),
                    });
                };
                match path.segments.len() {
                    2 => return Ok(switches_container_cell(path, &table)),
                    3 => {
                        if let Some(segment) = path.segments.get(2)
                            && let SegmentKind::Key(key) = &segment.kind
                        {
                            if let Some(record) = table.lookup(key) {
                                return Ok(switch_leaf_cell(path, record));
                            }
                            let candidates: Vec<String> =
                                table.switches.iter().map(|record| record.key()).collect();
                            if segment.optional {
                                return Ok(optional_null(
                                    path,
                                    &format!("no switch `{key}` in `{name}`"),
                                ));
                            }
                            return Err(CodexError::NotFound {
                                path: path.to_string(),
                                candidates: nearby(key, candidates.iter().map(String::as_str)),
                            });
                        }
                    }
                    _ => {}
                }
                return Err(CodexError::NotFound {
                    path: path.to_string(),
                    candidates: Vec::new(),
                });
            }
            // T185: `bin.<cmd>.env` (the card's declared variables) and
            // `bin.<cmd>.env.<NAME>` (one variable with @doc/@values from the card)
            if let Some(SegmentKind::Key(sub)) = path.segments.get(1).map(|s| &s.kind)
                && sub == "env"
            {
                let store = crate::env_card::CardStore::seed();
                let Some(card) = store.get(name) else {
                    let mut candidates: Vec<String> = store
                        .cards
                        .keys()
                        .filter(|b| b.starts_with(name))
                        .cloned()
                        .collect();
                    candidates.sort();
                    candidates.truncate(8);
                    return Err(CodexError::NotFound {
                        path: path.to_string(),
                        candidates,
                    });
                };
                if path.segments.len() == 2 {
                    let names: Vec<serde_json::Value> = card
                        .vars
                        .iter()
                        .map(|var| serde_json::json!(var.name))
                        .collect();
                    let value = serde_json::json!({
                        "binary": name,
                        "vars": names,
                        "source": "card",
                    });
                    let mut cell = Cell::with_basic_facets(
                        path.clone(),
                        CellKind::Configuration,
                        DataValue::from_json(value).unwrap_or(DataValue::Null),
                    );
                    cell.set_facet(
                        Facet::Desc,
                        DataValue::Str(format!("the card's environment variables for `{name}`")),
                    );
                    cell.set_facet(Facet::DescOrigin, DataValue::Str("card".to_string()));
                    return Ok(cell);
                }
                let var = match path.segments.get(2).map(|s| &s.kind) {
                    Some(SegmentKind::Key(var)) => var.clone(),
                    _ => {
                        return Err(CodexError::NotFound {
                            path: path.to_string(),
                            candidates: Vec::new(),
                        });
                    }
                };
                let Some(doc) = card.get(&var) else {
                    return Err(CodexError::NotFound {
                        path: path.to_string(),
                        candidates: card.vars.iter().map(|v| v.name.clone()).collect(),
                    });
                };
                let value = serde_json::json!({
                    "binary": name,
                    "name": doc.name,
                    "type": doc.ty,
                    "default": doc.default,
                    "tier": doc.tier.name(),
                    "sources": doc.sources,
                    "secret": doc.secret,
                });
                let mut cell = Cell::with_basic_facets(
                    path.clone(),
                    CellKind::Configuration,
                    DataValue::from_json(value).unwrap_or(DataValue::Null),
                );
                cell.set_facet(Facet::Desc, DataValue::Str(doc.doc.clone()));
                cell.set_facet(Facet::DescOrigin, DataValue::Str("card".to_string()));
                cell.set_facet(Facet::Doc, DataValue::Str(doc.doc.clone()));
                if doc.values.is_empty() {
                    cell.set_null_facet(
                        Facet::Values,
                        NullReason::new(format!("the card declares no values for `{}`", doc.name)),
                    );
                } else {
                    cell.set_facet(
                        Facet::Values,
                        DataValue::List(doc.values.iter().cloned().map(DataValue::Str).collect()),
                    );
                }
                return Ok(cell);
            }

            if path.segments.iter().any(|segment| segment.optional) {
                return Ok(optional_null(path, &format!("`{name}` has no children")));
            }
            return Err(CodexError::NotFound {
                path: path.to_string(),
                candidates: Vec::new(),
            });
        }
        let index = self.index();
        match index.get(name) {
            Some(entry) => Ok(self.bin_cell(path, name, entry)),
            None => {
                if path.segments.last().is_some_and(|segment| segment.optional) {
                    Ok(optional_null(
                        path,
                        &format!("no command `{name}` on $PATH"),
                    ))
                } else {
                    Err(CodexError::NotFound {
                        path: path.to_string(),
                        candidates: nearby(name, index.keys().map(String::as_str)),
                    })
                }
            }
        }
    }

    fn children(&self, path: &CellPath) -> Result<Vec<Cell>, CodexError> {
        if !path.is_root() {
            if let Some(SegmentKind::Key(name)) = path.segments.first().map(|s| &s.kind)
                && let Some(table) = self.switch_table(name)
            {
                if path.segments.len() == 1 {
                    let child = child_path(path, "switches");
                    return Ok(vec![switches_container_cell(&child, &table)]);
                }
                if path.segments.len() == 2
                    && matches!(
                        path.segments.get(1).map(|s| &s.kind),
                        Some(SegmentKind::Key(sub)) if sub == "switches"
                    )
                {
                    let mut cells: Vec<Cell> = table
                        .switches
                        .iter()
                        .map(|record| {
                            let child = child_path(path, &record.key());
                            switch_leaf_cell(&child, record)
                        })
                        .collect();
                    cells.sort_by_key(|cell| cell.path.to_string());
                    return Ok(cells);
                }
            }
            return self.resolve(path).map(|_| Vec::new());
        }
        let index = self.index();
        let mut cells: Vec<Cell> = index
            .keys()
            .map(|name| {
                let child = child_path(path, name);
                match index.get(name) {
                    Some(entry) => self.bin_cell(&child, name, entry),
                    None => Cell::new_absent(child),
                }
            })
            .collect();
        // §7.2: fan-out is ordered byte-lexicographically by cell path (quoted keys included).
        cells.sort_by_key(|a| a.path.to_string());
        Ok(cells)
    }

    fn facets(&self, path: &CellPath, wanted: &[Facet]) -> Result<FacetMap, CodexError> {
        let mut cell = self.resolve(path)?;
        for &facet in wanted {
            match facet {
                Facet::Hash => {
                    if cell.kind == Some(CellKind::Binary) {
                        let name = match cell.path.segments.first().map(|segment| &segment.kind) {
                            Some(SegmentKind::Key(name)) => name.clone(),
                            _ => continue,
                        };
                        let Some(entry) = self.index().get(&name) else {
                            continue;
                        };
                        match hash_file(entry) {
                            Ok(hash) => cell.set_facet(Facet::Hash, DataValue::Str(hash)),
                            Err(error) => cell.set_null_facet(
                                Facet::Hash,
                                NullReason::unavailable(&format!("cannot read the file: {error}")),
                            ),
                        }
                    }
                }
                Facet::Switches | Facet::SwitchesOrigin | Facet::SwitchesConf | Facet::Help
                    if cell.kind == Some(CellKind::Binary) =>
                {
                    let name = match cell.path.segments.first().map(|segment| &segment.kind) {
                        Some(SegmentKind::Key(name)) => name.clone(),
                        _ => continue,
                    };
                    if let Some(table) = self.switch_table(&name) {
                        match facet {
                            Facet::Switches => {
                                cell.set_facet(Facet::Switches, table.switches_value())
                            }
                            Facet::SwitchesOrigin => {
                                cell.set_facet(Facet::SwitchesOrigin, DataValue::Str(table.origin));
                            }
                            Facet::SwitchesConf => cell
                                .set_facet(Facet::SwitchesConf, DataValue::Str(table.confidence)),
                            Facet::Help => cell.set_facet(Facet::Help, DataValue::Str(table.help)),
                            _ => {}
                        }
                        continue;
                    }
                    let reason = if self.switches.is_none() {
                        NullReason::unavailable("no switch store is attached to the bin resolver")
                    } else {
                        NullReason::unavailable(&format!(
                            "no derived switch table for `{name}` (not in the top-30 list)"
                        ))
                    };
                    cell.set_null_facet(facet, reason);
                }
                Facet::Value
                | Facet::Kind
                | Facet::Type
                | Facet::Desc
                | Facet::DescOrigin
                | Facet::Size
                | Facet::Mtime => {}
                other => {
                    if cell.facet_value(other).is_some() || cell.facets.is_null(other) {
                        continue;
                    }
                    let reason = match cell.kind {
                        Some(kind) if !other.applies_to(kind) => {
                            NullReason::not_applicable_to_facet(other, kind)
                        }
                        Some(_) => not_computed_in_m0(other, "bin"),
                        None => NullReason::new(format!(
                            "@{} does not apply: the cell has no kind",
                            other.name()
                        )),
                    };
                    cell.set_null_facet(other, reason);
                }
            }
        }
        Ok(cell.facets)
    }
}

/// Canonical-dedupe `dirs`, keeping PATH order.
fn dedupe_dirs(dirs: &[PathBuf]) -> Vec<PathBuf> {
    let mut ordered: Vec<PathBuf> = Vec::new();
    let mut seen_dirs: BTreeSet<PathBuf> = BTreeSet::new();
    for dir in dirs {
        if seen_dirs.insert(canonical_or_self(dir)) {
            ordered.push(dir.clone());
        }
    }
    ordered
}

/// Scan `dirs` in order: for each entry that stats as an executable regular file, keep the
/// first hit per name.
fn build_index(dirs: &[PathBuf]) -> BTreeMap<String, PathBuf> {
    let mut index: BTreeMap<String, PathBuf> = BTreeMap::new();
    for dir in dirs {
        let Ok(read) = std::fs::read_dir(dir) else {
            continue;
        };
        let mut entries: Vec<_> = read.flatten().collect();
        entries.sort_by_key(|entry| entry.file_name());
        for entry in entries {
            let name_os = entry.file_name();
            let Some(name) = name_os.to_str() else {
                continue;
            };
            if index.contains_key(name) {
                // First hit wins.
                continue;
            }
            let entry_path = dir.join(name);
            let Ok(metadata) = std::fs::metadata(&entry_path) else {
                continue;
            };
            if !metadata.is_file() || !is_executable(&metadata) {
                continue;
            }
            index.insert(name.to_string(), entry_path);
        }
    }
    index
}

fn canonical_or_self(path: &PathBuf) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.clone())
}

#[cfg(unix)]
fn is_executable(metadata: &Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt;
    metadata.permissions().mode() & 0o111 != 0
}

#[cfg(not(unix))]
fn is_executable(_metadata: &Metadata) -> bool {
    // No execute bit off Unix; a regular file on PATH is taken as executable.
    true
}

/// blake3 of a command's bytes, first 16 hex characters (§7.4 `@hash`).
fn hash_file(path: &PathBuf) -> std::io::Result<String> {
    let mut file = std::fs::File::open(path)?;
    let mut hasher = blake3::Hasher::new();
    std::io::copy(&mut file, &mut hasher)?;
    let hex = hasher.finalize().to_hex();
    Ok(hex.as_str().chars().take(16).collect())
}

fn size_int(len: u64) -> i64 {
    i64::try_from(len).unwrap_or(i64::MAX)
}

fn secs_int(secs: u64) -> i64 {
    i64::try_from(secs).unwrap_or(i64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    fn write_exec(path: &std::path::Path, body: &str) {
        use std::os::unix::fs::PermissionsExt;
        std::fs::write(path, body).expect("write");
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    }

    #[cfg(unix)]
    fn fixture() -> (tempfile::TempDir, BinResolver) {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().expect("tempdir");
        let d1 = dir.path().join("d1");
        let d2 = dir.path().join("d2");
        std::fs::create_dir(&d1).expect("mkdir d1");
        std::fs::create_dir(&d2).expect("mkdir d2");
        write_exec(&d1.join("tool-a"), "#!/bin/sh\necho a\n");
        write_exec(&d1.join("same"), "#!/bin/sh\necho d1\n");
        write_exec(&d2.join("same"), "#!/bin/sh\necho d2\n");
        write_exec(&d2.join("only-d2"), "#!/bin/sh\necho d2\n");
        // Not executable.
        std::fs::write(d1.join("tool-b"), b"text").expect("write tool-b");
        // A directory that looks like a command.
        std::fs::create_dir(d1.join("dir-tool")).expect("mkdir dir-tool");
        // A symlink command pointing into d2.
        std::os::unix::fs::symlink(d2.join("only-d2"), d1.join("sym-tool")).expect("symlink");
        // A dangling symlink is not a command.
        std::os::unix::fs::symlink(d1.join("nothing"), d1.join("broken")).expect("symlink");
        // A symlink alias of d1, to prove directory dedupe.
        std::os::unix::fs::symlink(&d1, dir.path().join("d1-link")).expect("dir symlink");
        std::fs::set_permissions(d1.join("dir-tool"), std::fs::Permissions::from_mode(0o755))
            .expect("chmod dir");
        let resolver = BinResolver::new(vec![d1, d2]);
        (dir, resolver)
    }

    fn path(text: &str) -> CellPath {
        text.parse().expect("path")
    }

    #[cfg(unix)]
    #[test]
    fn executables_on_path_are_indexed_by_name() {
        let (dir, bin) = fixture();
        let d1 = dir.path().join("d1");
        let cell = bin.resolve(&path("bin.tool-a")).expect("resolve");
        assert_eq!(cell.kind, Some(CellKind::Binary));
        assert_eq!(cell.value, DataValue::Path(d1.join("tool-a")));
        assert_eq!(cell.type_label(), "Path");
        assert!(matches!(
            cell.facet_value(Facet::Size),
            Some(DataValue::Int(_))
        ));
        assert_eq!(
            bin.resolve(&path("bin.only-d2")).expect("resolve").value,
            DataValue::Path(dir.path().join("d2/only-d2"))
        );
        assert_eq!(bin.len(), 4);
    }

    #[cfg(unix)]
    #[test]
    fn first_hit_wins_on_duplicate_names() {
        let (dir, bin) = fixture();
        let cell = bin.resolve(&path("bin.same")).expect("resolve");
        assert_eq!(cell.value, DataValue::Path(dir.path().join("d1/same")));
    }

    #[cfg(unix)]
    #[test]
    fn non_executables_directories_and_dangling_symlinks_are_not_commands() {
        let (_dir, bin) = fixture();
        for name in ["tool-b", "dir-tool", "broken"] {
            let err = bin.resolve(&path(&format!("bin.{name}"))).expect_err(name);
            assert_eq!(err.code(), codex_proto::ErrorCode::NotFound, "{name}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_symlink_command_is_indexed_under_its_entry_path() {
        let (dir, bin) = fixture();
        let cell = bin.resolve(&path("bin.sym-tool")).expect("resolve");
        assert_eq!(cell.value, DataValue::Path(dir.path().join("d1/sym-tool")));
        assert_eq!(cell.kind, Some(CellKind::Binary));
    }

    #[cfg(unix)]
    #[test]
    fn children_are_the_sorted_commands() {
        let (_dir, bin) = fixture();
        let children = bin.children(&path("bin")).expect("children");
        let names: Vec<String> = children.iter().map(|c| c.path.to_string()).collect();
        assert_eq!(
            names,
            vec!["bin.only-d2", "bin.same", "bin.sym-tool", "bin.tool-a"]
        );
        assert!(children.iter().all(|c| c.kind == Some(CellKind::Binary)));
    }

    #[cfg(unix)]
    #[test]
    fn directories_that_canonicalise_to_one_are_scanned_once() {
        let (dir, _bin) = fixture();
        let d1 = dir.path().join("d1");
        let d1_link = dir.path().join("d1-link");
        let resolver = BinResolver::new(vec![d1_link.clone(), d1.clone(), d1.clone()]);
        assert_eq!(resolver.dirs().len(), 1);
        assert_eq!(resolver.dirs()[0], d1_link);
        assert_eq!(resolver.len(), 3);
    }

    #[cfg(unix)]
    #[test]
    fn a_missing_command_is_not_found_with_candidates() {
        let (_dir, bin) = fixture();
        match bin.resolve(&path("bin.sam")).expect_err("missing") {
            CodexError::NotFound { path, candidates } => {
                assert_eq!(path, "bin.sam");
                assert_eq!(candidates, vec!["same".to_string()]);
            }
            other => panic!("expected NotFound, got {other:?}"),
        }
    }

    #[cfg(unix)]
    #[test]
    fn optional_segment_and_root_behaviour() {
        let (_dir, bin) = fixture();
        let root = bin.resolve(&path("bin")).expect("root");
        assert_eq!(root.kind, Some(CellKind::Directory));
        assert!(
            root.facet_value(Facet::Desc)
                .and_then(DataValue::as_str)
                .is_some_and(|desc| desc.contains("4 entries")),
            "{:?}",
            root.facet_value(Facet::Desc)
        );
        let missing = bin.resolve(&path("bin.nope?")).expect("optional");
        assert_eq!(missing.kind, None);
        assert_eq!(missing.value, DataValue::Null);
        assert!(bin.children(&path("bin.tool-a")).expect("leaf").is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn hash_is_computed_only_on_request_for_a_command() {
        let (dir, bin) = fixture();
        let facets = bin
            .facets(&path("bin.tool-a"), &[Facet::Hash])
            .expect("facets");
        let body = std::fs::read(dir.path().join("d1/tool-a")).expect("read");
        let expected: String = blake3::hash(&body)
            .to_hex()
            .as_str()
            .chars()
            .take(16)
            .collect();
        assert_eq!(facets.value(Facet::Hash), Some(&DataValue::Str(expected)));
        let other = bin
            .facets(&path("bin.tool-a"), &[Facet::Ext, Facet::Writable])
            .expect("facets");
        assert!(
            other
                .null_why(Facet::Ext)
                .is_some_and(|why| why.contains("bin resolver")),
            "{:?}",
            other.null_why(Facet::Ext)
        );
        assert!(other.null_why(Facet::Writable).is_some());
    }

    #[test]
    fn an_empty_index_resolves_the_root_and_finds_nothing() {
        let dir = tempfile::tempdir().expect("tempdir");
        let bin = BinResolver::new(vec![dir.path().join("missing")]);
        assert!(bin.is_empty());
        let root = bin.resolve(&path("bin")).expect("root");
        assert_eq!(root.kind, Some(CellKind::Directory));
        let err = bin.resolve(&path("bin.ls")).expect_err("missing");
        assert_eq!(err.code(), codex_proto::ErrorCode::NotFound);
        assert!(bin.children(&path("bin")).expect("children").is_empty());
    }
}
