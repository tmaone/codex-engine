//! The `models` source — the model store with a provenance JSON next to each weight (ORD-192 /
//! T196).
//!
//! A model store is a directory of weight files (and shard directories). The source walks it once
//! at open (metadata only: the store can be tens of gigabytes), lists every regular file as a
//! read-only file backed by the store, and adds `<file>.provenance.json` beside each one:
//! `{name, path, store, size, mtime, sha256}` — `sha256` is the sidecar `<file>.sha256` when the
//! store ships one, else `null` (the mount never hashes a weight).

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::ro::{RoTree, mtime_of, ro_volume};

/// The maximum number of entries the walk records (a guard on a runaway store).
const MAX_ENTRIES: usize = 4096;
/// The maximum depth the walk descends.
const MAX_DEPTH: usize = 4;

/// The `models` source: a model store as a read-only tree.
#[derive(Debug, Clone)]
pub struct ModelsSource {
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
        if *count >= MAX_ENTRIES {
            return;
        }
        let Some(name) = path
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
        else {
            continue;
        };
        if name.starts_with('.') || name.ends_with(".sha256") {
            continue;
        }
        let Ok(meta) = std::fs::metadata(&path) else {
            continue;
        };
        let Ok(relative) = path.strip_prefix(root) else {
            continue;
        };
        let relative = relative.to_string_lossy().replace('\\', "/");
        if meta.is_dir() {
            tree.dir(&relative);
            walk(root, &path, depth + 1, tree, count);
        } else if meta.is_file() {
            let size = meta.len();
            let mtime = mtime_of(&meta);
            let sidecar = path.with_file_name(format!("{name}.sha256"));
            let sha256 = std::fs::read_to_string(&sidecar)
                .ok()
                .and_then(|text| text.split_whitespace().next().map(str::to_string));
            tree.backing(&relative, path.clone());
            let provenance: Value = json!({
                "name": name,
                "path": relative,
                "store": root.to_string_lossy(),
                "size": size,
                "mtime": mtime,
                "sha256": sha256,
            });
            let bytes = serde_json::to_vec_pretty(&provenance).unwrap_or_else(|_| b"{}".to_vec());
            tree.file(&format!("{relative}.provenance.json"), bytes);
            *count += 1;
        }
    }
}

impl ModelsSource {
    /// Open the model store at `root`.
    pub fn open(root: &Path) -> Result<Self, String> {
        if !root.is_dir() {
            return Err(format!(
                "the model store `{}` is not a directory",
                root.display()
            ));
        }
        let mut tree = RoTree::new("models");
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

    /// The store directory the source serves.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The number of weights listed.
    pub fn count(&self) -> usize {
        self.tree.file_count() / 2
    }
}

ro_volume!(ModelsSource);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Volume;

    #[test]
    fn a_model_store_lists_weights_with_provenance_beside_them() {
        let temp = tempfile::tempdir().expect("tempdir");
        let store = temp.path().join("models");
        std::fs::create_dir_all(store.join("shard")).expect("dir");
        std::fs::write(store.join("tiny.gguf"), b"GGUF\x01\x02").expect("weight");
        std::fs::write(store.join("tiny.gguf.sha256"), "ab12  tiny.gguf\n").expect("sidecar");
        std::fs::write(store.join("shard/part1.gguf"), b"part").expect("shard");
        std::fs::create_dir_all(store.join(".cache")).expect("cache");
        std::fs::write(store.join(".cache/junk"), b"junk").expect("junk");
        let source = ModelsSource::open(&store).expect("open");
        assert_eq!(
            source.count(),
            2,
            "two weights, the hidden cache is skipped"
        );
        let root: Vec<String> = source
            .readdir("/")
            .expect("root")
            .into_iter()
            .map(|entry| entry.name)
            .collect();
        assert!(root.contains(&"tiny.gguf".to_string()), "{root:?}");
        assert!(root.contains(&"tiny.gguf.provenance.json".to_string()));
        assert!(root.contains(&"shard".to_string()));
        assert!(!root.contains(&".cache".to_string()));
        let weight = source.read("/tiny.gguf", 0, 64).expect("weight");
        assert_eq!(weight, b"GGUF\x01\x02");
        let provenance: Value = serde_json::from_slice(
            &source
                .read("/tiny.gguf.provenance.json", 0, 4096)
                .expect("provenance"),
        )
        .expect("json");
        assert_eq!(provenance["name"], "tiny.gguf");
        assert_eq!(provenance["size"], 6);
        assert_eq!(provenance["sha256"], "ab12");
        let shard: Value = serde_json::from_slice(
            &source
                .read("/shard/part1.gguf.provenance.json", 0, 4096)
                .expect("shard provenance"),
        )
        .expect("json");
        assert_eq!(shard["path"], "shard/part1.gguf");
        assert!(shard["sha256"].is_null());
        assert!(matches!(
            source.write("/tiny.gguf", 0, b"x"),
            Err(crate::VfsError::ReadOnly)
        ));
        assert!(ModelsSource::open(&temp.path().join("absent")).is_err());
    }
}
