//! The `fs` resolver — files and directories by `lstat` (§7.5; R14: stat facts, no file
//! content read to answer a stat).
//!
//! `fs` is the root `/`; `fs.~` and a quoted `"~/…"` key are the home directory. Segments are
//! joined lexically; `lstat` (not `stat`) gives the kind and the facts, so a symlink stays a
//! symlink: kind `file`, `@desc` naming its target. `@hash` is computed only by
//! [`Resolver::facets`] when `Facet::Hash` is asked for.

use std::fs::Metadata;
use std::io;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use codex_proto::{
    Cell, CellKind, CellPath, CodexError, DataValue, Facet, FacetMap, NullReason, Segment,
    SegmentKind,
};

use crate::resolver::{
    Resolver, child_path, last_is_optional, nearby, not_computed_in_m0, optional_null,
};

/// The `fs` domain resolver over the real filesystem, with a configurable home directory.
#[derive(Debug, Clone)]
pub struct FsResolver {
    home: PathBuf,
}

impl FsResolver {
    /// A resolver whose `~` is `home`.
    pub fn new(home: impl Into<PathBuf>) -> Self {
        Self { home: home.into() }
    }

    /// A resolver for the running user: `~` is `$HOME` (`/` when unset).
    pub fn from_env() -> Self {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/"));
        Self::new(home)
    }

    /// The directory `~` names.
    pub fn home(&self) -> &Path {
        &self.home
    }

    /// The filesystem path a cell path below `fs` addresses. Lexical only — nothing is
    /// checked against the filesystem here.
    fn target(&self, path: &CellPath) -> Result<PathBuf, CodexError> {
        let mut current = PathBuf::from("/");
        for segment in &path.segments {
            match &segment.kind {
                SegmentKind::Home => current = self.home.clone(),
                SegmentKind::Key(key) => {
                    if key == "~" {
                        current = self.home.clone();
                    } else if let Some(rest) = key.strip_prefix("~/") {
                        current = self.home.join(rest);
                    } else if Path::new(key).is_absolute() {
                        current = PathBuf::from(key);
                    } else if !key.is_empty() && key != "." {
                        current.push(key);
                    }
                }
                SegmentKind::Index(_)
                | SegmentKind::Wildcard
                | SegmentKind::Range { .. }
                | SegmentKind::Call => {
                    // Indexing and fan-out are not part of M0's fs surface.
                    return Err(CodexError::NotFound {
                        path: path.to_string(),
                        candidates: Vec::new(),
                    });
                }
            }
        }
        Ok(current)
    }

    fn cell_for(&self, path: &CellPath, target: &Path, metadata: &Metadata) -> Cell {
        let file_type = metadata.file_type();
        let is_dir = file_type.is_dir();
        let kind = if is_dir {
            CellKind::Directory
        } else {
            CellKind::File
        };
        let mut cell = Cell::new(path.clone(), kind, DataValue::Path(target.to_path_buf()));
        cell.set_facet(Facet::Value, DataValue::Path(target.to_path_buf()));
        cell.set_facet(Facet::Kind, kind.to_value());
        cell.set_facet(Facet::Type, DataValue::Str("Path".to_string()));
        cell.set_facet(Facet::Size, DataValue::Int(size_int(metadata.len())));
        match metadata.modified() {
            Ok(time) => match time.duration_since(UNIX_EPOCH) {
                Ok(age) => cell.set_facet(Facet::Mtime, DataValue::Int(secs_int(age.as_secs()))),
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
        let desc = if file_type.is_symlink() {
            match std::fs::read_link(target) {
                Ok(link) => format!("symbolic link → {}", link.display()),
                Err(_) => "symbolic link".to_string(),
            }
        } else if is_dir {
            "directory".to_string()
        } else {
            "file".to_string()
        };
        cell.set_facet(Facet::Desc, DataValue::Str(desc));
        cell.set_facet(Facet::DescOrigin, DataValue::Str("generated".to_string()));
        if is_dir {
            cell.set_null_facet(
                Facet::Ext,
                NullReason::new("@ext does not apply to kind `directory`"),
            );
        } else {
            match target.extension().and_then(|ext| ext.to_str()) {
                Some(ext) => cell.set_facet(Facet::Ext, DataValue::Str(ext.to_string())),
                None => {
                    cell.set_null_facet(Facet::Ext, NullReason::new("no extension on this path"))
                }
            }
        }
        cell.set_null_facet(
            Facet::Hash,
            NullReason::not_computed("hash is computed on request only"),
        );
        cell
    }

    /// Names within edit distance ≤ 2 of a missing child, as sibling cell paths.
    fn suggest(&self, path: &CellPath, target: &Path) -> Vec<String> {
        let Some(parent) = target.parent() else {
            return Vec::new();
        };
        let Some(wanted) = target.file_name().and_then(|name| name.to_str()) else {
            return Vec::new();
        };
        let Ok(read) = std::fs::read_dir(parent) else {
            return Vec::new();
        };
        let names: Vec<String> = read
            .flatten()
            .filter_map(|entry| entry.file_name().into_string().ok())
            .collect();
        let hits = nearby(wanted, names.iter().map(String::as_str));
        let base: Vec<Segment> = path
            .segments
            .split_last()
            .map(|(_, rest)| rest.to_vec())
            .unwrap_or_default();
        let parent_path = CellPath {
            root: path.root.clone(),
            segments: base,
        };
        hits.into_iter()
            .map(|name| child_path(&parent_path, &name).to_string())
            .collect()
    }
}

impl Resolver for FsResolver {
    fn domain(&self) -> &'static str {
        "fs"
    }

    fn resolve(&self, path: &CellPath) -> Result<Cell, CodexError> {
        let target = self.target(path)?;
        match std::fs::symlink_metadata(&target) {
            Ok(metadata) => Ok(self.cell_for(path, &target, &metadata)),
            Err(_) => {
                if last_is_optional(path) {
                    Ok(optional_null(
                        path,
                        &format!("no such path `{}`", target.display()),
                    ))
                } else {
                    Err(CodexError::NotFound {
                        path: path.to_string(),
                        candidates: self.suggest(path, &target),
                    })
                }
            }
        }
    }

    fn children(&self, path: &CellPath) -> Result<Vec<Cell>, CodexError> {
        let cell = self.resolve(path)?;
        if cell.kind != Some(CellKind::Directory) {
            return Ok(Vec::new());
        }
        let target = self.target(path)?;
        let Ok(read) = std::fs::read_dir(&target) else {
            return Ok(Vec::new());
        };
        let mut cells: Vec<Cell> = Vec::new();
        for entry in read.flatten() {
            let name = entry.file_name();
            let Some(name) = name.to_str() else {
                // Non-UTF-8 names have no cell path in the §7.2 grammar; skipped.
                continue;
            };
            let child = child_path(path, name);
            let entry_path = entry.path();
            if let Ok(metadata) = std::fs::symlink_metadata(&entry_path) {
                cells.push(self.cell_for(&child, &entry_path, &metadata));
            }
            // An entry that vanished between the listing and the lstat is skipped.
        }
        cells.sort_by_key(|a| a.path.to_string());
        Ok(cells)
    }

    fn facets(&self, path: &CellPath, wanted: &[Facet]) -> Result<FacetMap, CodexError> {
        let mut cell = self.resolve(path)?;
        for &facet in wanted {
            match facet {
                Facet::Hash => match cell.kind {
                    Some(CellKind::File) => {
                        let target = self.target(path)?;
                        match hash_file(&target) {
                            Ok(hash) => cell.set_facet(Facet::Hash, DataValue::Str(hash)),
                            Err(error) => cell.set_null_facet(
                                Facet::Hash,
                                NullReason::unavailable(&format!("cannot read the file: {error}")),
                            ),
                        }
                    }
                    Some(kind) => cell.set_null_facet(
                        Facet::Hash,
                        NullReason::new(format!(
                            "@hash does not apply to kind `{}`: directories have no file bytes",
                            kind.as_str()
                        )),
                    ),
                    None => cell.set_null_facet(
                        Facet::Hash,
                        NullReason::new("@hash does not apply: the cell has no kind"),
                    ),
                },
                // Already computed by `resolve` — as a value or as null with the reason.
                Facet::Value
                | Facet::Kind
                | Facet::Type
                | Facet::Desc
                | Facet::DescOrigin
                | Facet::Size
                | Facet::Mtime
                | Facet::Ext => {}
                other => {
                    if cell.facet_value(other).is_some() || cell.facets.is_null(other) {
                        continue;
                    }
                    let reason = match cell.kind {
                        Some(kind) if !other.applies_to(kind) => {
                            NullReason::not_applicable_to_facet(other, kind)
                        }
                        Some(_) => not_computed_in_m0(other, "fs"),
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

/// blake3 of a file's bytes, first 16 hex characters (§7.4 `@hash`). Streams; never loads the
/// whole file into memory.
fn hash_file(path: &Path) -> io::Result<String> {
    let mut file = std::fs::File::open(path)?;
    let mut hasher = blake3::Hasher::new();
    io::copy(&mut file, &mut hasher)?;
    let hex = hasher.finalize().to_hex();
    Ok(hex.as_str().chars().take(16).collect())
}

fn size_int(len: u64) -> i64 {
    i64::try_from(len).unwrap_or(i64::MAX)
}

fn secs_int(secs: u64) -> i64 {
    i64::try_from(secs).unwrap_or(i64::MAX)
}

/// A fixture tree: `a.txt` (5 bytes), `sub/inner.txt`, `link → a.txt`, `dirlink → sub`.
#[cfg(test)]
fn fixture() -> (tempfile::TempDir, FsResolver) {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    std::fs::write(root.join("a.txt"), b"hello").expect("write a.txt");
    std::fs::create_dir(root.join("sub")).expect("mkdir sub");
    std::fs::write(root.join("sub/inner.txt"), b"inner").expect("write inner.txt");
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink("a.txt", root.join("link")).expect("symlink file");
        std::os::unix::fs::symlink("sub", root.join("dirlink")).expect("symlink dir");
    }
    let resolver = FsResolver::new(root);
    (dir, resolver)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(text: &str) -> CellPath {
        text.parse().expect("path")
    }

    #[test]
    fn home_is_a_directory_with_stat_facts() {
        let (_dir, fs) = fixture();
        let cell = fs.resolve(&path("fs.~")).expect("resolve");
        assert_eq!(cell.kind, Some(CellKind::Directory));
        assert_eq!(cell.value, DataValue::Path(fs.home().to_path_buf()));
        assert_eq!(
            cell.facet_value(Facet::Desc),
            Some(&DataValue::Str("directory".into()))
        );
        assert!(matches!(
            cell.facet_value(Facet::Size),
            Some(DataValue::Int(_))
        ));
        assert!(matches!(
            cell.facet_value(Facet::Mtime),
            Some(DataValue::Int(_))
        ));
        assert!(cell.facets.is_null(Facet::Ext));
        assert_eq!(cell.type_label(), "Path");
    }

    #[test]
    fn a_file_reports_size_ext_and_a_deferred_hash() {
        let (_dir, fs) = fixture();
        let cell = fs.resolve(&path("fs.~.\"a.txt\"")).expect("resolve");
        assert_eq!(cell.kind, Some(CellKind::File));
        assert_eq!(cell.facet_value(Facet::Size), Some(&DataValue::Int(5)));
        assert_eq!(
            cell.facet_value(Facet::Ext),
            Some(&DataValue::Str("txt".into()))
        );
        assert_eq!(
            cell.facets.null_why(Facet::Hash),
            Some("not computed: hash is computed on request only")
        );
        assert_eq!(cell.value, DataValue::Path(fs.home().join("a.txt")));
    }

    #[test]
    fn a_quoted_home_prefix_is_expanded() {
        let (_dir, fs) = fixture();
        let cited = fs.resolve(&path("fs.\"~/a.txt\"")).expect("resolve");
        let dotted = fs.resolve(&path("fs.~.\"a.txt\"")).expect("resolve");
        assert_eq!(cited.value, dotted.value);
    }

    #[test]
    fn an_absolute_key_replaces_the_current_path() {
        let (_dir, fs) = fixture();
        let cell = fs.resolve(&path("fs.\"/etc/hosts\""));
        // /etc/hosts exists on macOS and Linux hosts; either way the value is the path, not a
        // join under home.
        match cell {
            Ok(cell) => assert_eq!(cell.value, DataValue::Path("/etc/hosts".into())),
            Err(err) => assert_eq!(err.code(), codex_proto::ErrorCode::NotFound),
        }
        assert_eq!(
            fs.target(&path("fs.\"~/a.txt\"")).expect("target"),
            fs.home().join("a.txt")
        );
        assert_eq!(
            fs.target(&path("fs.\"/etc/hosts\"")).expect("target"),
            PathBuf::from("/etc/hosts")
        );
        assert_eq!(
            fs.target(&path("fs")).expect("root target"),
            PathBuf::from("/")
        );
    }

    #[test]
    fn hash_is_computed_only_on_request() {
        let (_dir, fs) = fixture();
        let facets = fs
            .facets(&path("fs.~.\"a.txt\""), &[Facet::Hash])
            .expect("facets");
        let expected: String = blake3::hash(b"hello")
            .to_hex()
            .as_str()
            .chars()
            .take(16)
            .collect();
        assert_eq!(expected.len(), 16);
        assert_eq!(facets.value(Facet::Hash), Some(&DataValue::Str(expected)));
    }

    #[test]
    fn hash_of_a_directory_reads_null_with_a_reason() {
        let (_dir, fs) = fixture();
        let facets = fs
            .facets(&path("fs.~.sub"), &[Facet::Hash])
            .expect("facets");
        assert!(
            facets
                .null_why(Facet::Hash)
                .is_some_and(|why| why.contains("directories have no file bytes")),
            "{:?}",
            facets.null_why(Facet::Hash)
        );
    }

    #[cfg(unix)]
    #[test]
    fn an_unreadable_file_still_stats_and_hashes_to_null_with_a_reason() {
        use std::os::unix::fs::PermissionsExt;

        let (_dir, fs) = fixture();
        let target = fs.home().join("a.txt");
        let original = std::fs::metadata(&target).expect("metadata");
        std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o000)).expect("chmod");
        let cell = fs
            .resolve(&path("fs.~.\"a.txt\""))
            .expect("stat never reads contents");
        assert_eq!(cell.facet_value(Facet::Size), Some(&DataValue::Int(5)));
        let facets = fs
            .facets(&path("fs.~.\"a.txt\""), &[Facet::Hash])
            .expect("facets");
        let why = facets.null_why(Facet::Hash).expect("null reason");
        assert!(
            why.starts_with("unavailable: cannot read the file"),
            "{why}"
        );
        std::fs::set_permissions(&target, original.permissions()).expect("restore mode");
    }

    #[test]
    fn children_are_sorted_and_include_hidden_files() {
        let (_dir, fs) = fixture();
        std::fs::write(fs.home().join(".hidden"), b"x").expect("write .hidden");
        let children = fs.children(&path("fs.~")).expect("children");
        let names: Vec<String> = children.iter().map(|c| c.path.to_string()).collect();
        assert_eq!(
            names,
            vec![
                "fs.~.\".hidden\"",
                "fs.~.\"a.txt\"",
                "fs.~.dirlink",
                "fs.~.link",
                "fs.~.sub"
            ]
        );
        let sub = children
            .iter()
            .find(|c| c.path.to_string() == "fs.~.sub")
            .expect("sub");
        assert_eq!(sub.kind, Some(CellKind::Directory));
        let hidden = children
            .iter()
            .find(|c| c.path.to_string() == "fs.~.\".hidden\"")
            .expect("hidden");
        assert_eq!(hidden.kind, Some(CellKind::File));
    }

    #[cfg(unix)]
    #[test]
    fn symlinks_are_not_followed_and_say_what_they_point_at() {
        let (_dir, fs) = fixture();
        let link = fs.resolve(&path("fs.~.link")).expect("resolve");
        assert_eq!(link.kind, Some(CellKind::File));
        assert_eq!(
            link.facet_value(Facet::Desc),
            Some(&DataValue::Str("symbolic link → a.txt".into()))
        );
        let dirlink = fs.resolve(&path("fs.~.dirlink")).expect("resolve");
        assert_eq!(dirlink.kind, Some(CellKind::File));
        assert!(
            fs.children(&path("fs.~.dirlink"))
                .expect("children")
                .is_empty()
        );
        // Running through a symlinked directory still works: the OS follows the component.
        let inner = fs
            .resolve(&path("fs.~.dirlink.\"inner.txt\""))
            .expect("resolve");
        assert_eq!(inner.facet_value(Facet::Size), Some(&DataValue::Int(5)));
    }

    #[test]
    fn a_file_has_no_children() {
        let (_dir, fs) = fixture();
        assert!(
            fs.children(&path("fs.~.\"a.txt\""))
                .expect("children")
                .is_empty()
        );
    }

    #[test]
    fn a_missing_path_is_not_found_with_sibling_candidates() {
        let (_dir, fs) = fixture();
        let err = fs.resolve(&path("fs.~.\"a.tx\"")).expect_err("missing");
        match err {
            CodexError::NotFound { path, candidates } => {
                assert_eq!(path, "fs.~.\"a.tx\"");
                assert_eq!(candidates, vec!["fs.~.\"a.txt\"".to_string()]);
            }
            other => panic!("expected NotFound, got {other:?}"),
        }
    }

    #[test]
    fn an_optional_segment_yields_a_null_cell() {
        let (_dir, fs) = fixture();
        let cell = fs.resolve(&path("fs.~.nope?")).expect("optional");
        assert_eq!(cell.kind, None);
        assert_eq!(cell.value, DataValue::Null);
        assert!(cell.facets.is_null(Facet::Kind));
    }

    #[test]
    fn indexing_is_not_part_of_the_m0_fs_surface() {
        let (_dir, fs) = fixture();
        let err = fs.resolve(&path("fs.~[0]")).expect_err("index");
        assert_eq!(err.code(), codex_proto::ErrorCode::NotFound);
    }

    #[test]
    fn facets_requested_that_are_not_computed_read_null_with_a_reason() {
        let (_dir, fs) = fixture();
        let facets = fs
            .facets(&path("fs.~.\"a.txt\""), &[Facet::Ops, Facet::Writable])
            .expect("facets");
        assert!(
            facets
                .null_why(Facet::Writable)
                .is_some_and(|why| why.contains("fs resolver")),
            "{:?}",
            facets.null_why(Facet::Writable)
        );
        assert!(facets.null_why(Facet::Ops).is_some());
        // The computed ones are untouched.
        assert_eq!(facets.value(Facet::Size), Some(&DataValue::Int(5)));
    }
}
