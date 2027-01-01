//! The `claims` source — the claim ledger as JSONL shards (ORD-192 / T196).
//!
//! The ledger is `data/claims/<source_id>/<release>.jsonl` (one append-only JSONL per source and
//! release, §33.0/§33.7) plus its rebuildable SQLite index (`claims.db*`). The source mirrors the
//! JSONL tree read-only: every directory and every `.jsonl` file; the SQLite files are not
//! presented (an index is derived, not a shard).

use std::path::{Path, PathBuf};

use crate::ro::{RoTree, ro_volume};

/// The maximum number of shards the walk records.
const MAX_SHARDS: usize = 4096;
/// The maximum depth the walk descends.
const MAX_DEPTH: usize = 3;

/// The `claims` source: the claim ledger's JSONL shards, read-only.
#[derive(Debug, Clone)]
pub struct ClaimsSource {
    tree: RoTree,
    root: PathBuf,
}

fn walk(root: &Path, dir: &Path, depth: usize, tree: &mut RoTree, count: &mut usize) {
    if depth > MAX_DEPTH {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .collect();
    paths.sort();
    for path in paths {
        if *count >= MAX_SHARDS {
            return;
        }
        let Some(name) = path
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
        else {
            continue;
        };
        if name.starts_with('.') || name.starts_with("claims.db") {
            continue;
        }
        let Ok(relative) = path.strip_prefix(root) else {
            continue;
        };
        let relative = relative.to_string_lossy().replace('\\', "/");
        if path.is_dir() {
            tree.dir(&relative);
            walk(root, &path, depth + 1, tree, count);
        } else if name.ends_with(".jsonl") && path.is_file() {
            tree.backing(&relative, path);
            *count += 1;
        }
    }
}

impl ClaimsSource {
    /// Open the claim ledger at `root` (`data/claims`).
    pub fn open(root: &Path) -> Result<Self, String> {
        if !root.is_dir() {
            return Err(format!(
                "the claim ledger `{}` is not a directory",
                root.display()
            ));
        }
        let mut tree = RoTree::new("claims");
        let mut count = 0;
        walk(root, root, 1, &mut tree, &mut count);
        Ok(Self {
            tree,
            root: root.to_path_buf(),
        })
    }

    /// The source's name.
    pub fn name(&self) -> &str {
        self.tree.name()
    }

    /// The ledger directory the source serves.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The number of JSONL shards listed.
    pub fn count(&self) -> usize {
        self.tree.file_count()
    }
}

ro_volume!(ClaimsSource);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Volume;

    #[test]
    fn the_ledger_shards_are_mirrored_and_the_sqlite_index_is_not() {
        let temp = tempfile::tempdir().expect("tempdir");
        let ledger = temp.path().join("claims");
        std::fs::create_dir_all(ledger.join("arch-files")).expect("dir");
        std::fs::create_dir_all(ledger.join("_aux")).expect("dir");
        std::fs::write(
            ledger.join("arch-files/2026-12-26.jsonl"),
            "{\"claim_id\":\"c1\"}\n",
        )
        .expect("shard");
        std::fs::write(ledger.join("_aux/cards.jsonl"), "{\"claim_id\":\"c2\"}\n").expect("shard");
        std::fs::write(ledger.join("claims.db"), b"sqlite").expect("db");
        std::fs::write(ledger.join("notes.txt"), b"not a shard").expect("txt");
        let source = ClaimsSource::open(&ledger).expect("open");
        assert_eq!(source.count(), 2);
        let root: Vec<String> = source
            .readdir("/")
            .expect("root")
            .into_iter()
            .map(|entry| entry.name)
            .collect();
        assert_eq!(root, vec!["_aux".to_string(), "arch-files".to_string()]);
        let shard = source
            .read("/arch-files/2026-12-26.jsonl", 0, 4096)
            .expect("shard");
        assert_eq!(String::from_utf8_lossy(&shard), "{\"claim_id\":\"c1\"}\n");
        assert!(matches!(
            source.getattr("/claims.db"),
            Err(crate::VfsError::NotFound)
        ));
        assert!(matches!(
            source.unlink("/arch-files/2026-12-26.jsonl"),
            Err(crate::VfsError::ReadOnly)
        ));
        assert!(ClaimsSource::open(&temp.path().join("absent")).is_err());
    }
}
