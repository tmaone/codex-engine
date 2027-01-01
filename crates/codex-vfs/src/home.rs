//! The `home` source: a workspace set as a volume (ORD-191 / T195; §37.9).
//!
//! A workspace set is a share of kind `workspace` whose `paths` are the selected home roots
//! (relative: `.config/fish`, `notes`, …). The volume shows the set's tree under those roots and
//! nothing else: a read of a path outside the declared roots is [`VfsError::NotFound`] (invisible),
//! a write there is [`VfsError::PermissionDenied`] — the set never grows a root it did not declare.
//! Everything else is the [`ShareSource`] over the netnode client through the grant gate and
//! audit.

use crate::caps::Capabilities;
use crate::share::{ShareOptions, ShareSource};
use crate::{Attr, DirEntry, StatFs, VfsError, Volume, normalise};

/// Whether `path` (a normalised share path) is the root or falls under one of the declared home
/// roots.
pub fn allowed(paths: &[String], path: &str) -> bool {
    if path.is_empty() {
        return true;
    }
    paths.iter().any(|root| {
        let root = root.trim_matches('/');
        if root.is_empty() {
            return true;
        }
        path == root || path.starts_with(&format!("{root}/"))
    })
}

/// Whether `path` (a normalised share path) is an ancestor of a declared home root (an
/// intermediate directory like `.config` above `.config/fish`): visible in the tree, never
/// writable.
pub fn ancestor(paths: &[String], path: &str) -> bool {
    !path.is_empty()
        && paths.iter().any(|root| {
            let root = root.trim_matches('/');
            root.starts_with(&format!("{path}/"))
        })
}

/// Whether `path` is shown by the volume: a declared root, inside one, or above one.
pub fn visible(paths: &[String], path: &str) -> bool {
    allowed(paths, path) || ancestor(paths, path)
}

fn outside(path: &str) -> VfsError {
    VfsError::PermissionDenied(format!(
        "`{path}` is outside the workspace set's declared home paths"
    ))
}

/// A workspace set served as a [`Volume`].
#[derive(Debug)]
pub struct HomeSource {
    inner: ShareSource,
    set: String,
    paths: Vec<String>,
}

impl HomeSource {
    /// Open the workspace set `options.name` on the peer and read its declared home paths.
    pub fn open(options: &ShareOptions) -> Result<Self, VfsError> {
        let inner = ShareSource::open(options)?;
        let kind = inner.kind();
        if kind != "workspace" {
            return Err(VfsError::Invalid(format!(
                "share `{}` is not a workspace set (kind `{kind}`)",
                options.name
            )));
        }
        let paths = inner.workspace_paths();
        if paths.is_empty() {
            return Err(VfsError::Invalid(format!(
                "workspace set `{}` declares no home paths",
                options.name
            )));
        }
        if !inner.prefix().is_empty() {
            return Err(VfsError::Invalid(
                "the home source mounts the workspace set root (prefix must be empty)".to_string(),
            ));
        }
        Ok(Self {
            inner,
            set: options.name.clone(),
            paths,
        })
    }

    /// The set's name.
    pub fn set(&self) -> &str {
        &self.set
    }

    /// The declared home roots (relative).
    pub fn paths(&self) -> &[String] {
        &self.paths
    }

    /// The capabilities the source declares.
    pub fn capabilities(&self) -> Capabilities {
        Capabilities::share()
    }

    fn share_path(&self, path: &str) -> Result<String, VfsError> {
        normalise(path)
    }

    /// The share path for a mutating op: refused unless inside the declared home roots.
    fn write_path(&self, path: &str) -> Result<String, VfsError> {
        let share_path = self.share_path(path)?;
        if !allowed(&self.paths, &share_path) {
            return Err(outside(&share_path));
        }
        Ok(share_path)
    }
}

impl Volume for HomeSource {
    fn getattr(&self, path: &str) -> Result<Attr, VfsError> {
        let share_path = self.share_path(path)?;
        if !visible(&self.paths, &share_path) {
            return Err(VfsError::NotFound);
        }
        if ancestor(&self.paths, &share_path) && !share_path.is_empty() {
            // an intermediate directory above a declared root exists only as a directory
            if !self
                .inner
                .getattr(&share_path)
                .map(|attr| attr.kind == crate::Kind::Dir)
                .unwrap_or(false)
            {
                return Ok(Attr::dir(0));
            }
        }
        self.inner.getattr(&share_path)
    }

    fn readdir(&self, path: &str) -> Result<Vec<DirEntry>, VfsError> {
        let share_path = self.share_path(path)?;
        if !visible(&self.paths, &share_path) {
            return Err(VfsError::NotFound);
        }
        let entries = match self.inner.readdir(&share_path) {
            Ok(entries) => entries,
            Err(VfsError::NotFound) if ancestor(&self.paths, &share_path) => Vec::new(),
            Err(error) => return Err(error),
        };
        // only the declared roots and their trees are visible (an intermediate directory shows
        // just the path towards a root)
        let filtered: Vec<DirEntry> = entries
            .into_iter()
            .filter(|entry| visible(&self.paths, &crate::join(&share_path, &entry.name)))
            .collect();
        Ok(filtered)
    }

    fn read(&self, path: &str, offset: u64, size: u32) -> Result<Vec<u8>, VfsError> {
        let share_path = self.share_path(path)?;
        if !allowed(&self.paths, &share_path) {
            return Err(VfsError::NotFound);
        }
        self.inner.read(&share_path, offset, size)
    }

    fn write(&self, path: &str, offset: u64, data: &[u8]) -> Result<u32, VfsError> {
        let share_path = self.write_path(path)?;
        self.inner.write(&share_path, offset, data)
    }

    fn flush(&self, path: &str) -> Result<(), VfsError> {
        let share_path = self.share_path(path)?;
        self.inner.flush(&share_path)
    }

    fn create(&self, path: &str, mode: u32) -> Result<(), VfsError> {
        let share_path = self.write_path(path)?;
        self.inner.create(&share_path, mode)
    }

    fn unlink(&self, path: &str) -> Result<(), VfsError> {
        let share_path = self.write_path(path)?;
        self.inner.unlink(&share_path)
    }

    fn mkdir(&self, path: &str, mode: u32) -> Result<(), VfsError> {
        let share_path = self.write_path(path)?;
        self.inner.mkdir(&share_path, mode)
    }

    fn rmdir(&self, path: &str) -> Result<(), VfsError> {
        let share_path = self.write_path(path)?;
        self.inner.rmdir(&share_path)
    }

    fn rename(&self, from: &str, to: &str) -> Result<(), VfsError> {
        let from_path = self.write_path(from)?;
        let to_path = self.write_path(to)?;
        self.inner.rename(&from_path, &to_path)
    }

    fn truncate(&self, path: &str, size: u64) -> Result<(), VfsError> {
        let share_path = self.write_path(path)?;
        self.inner.truncate(&share_path, size)
    }

    fn statfs(&self) -> Result<StatFs, VfsError> {
        self.inner.statfs()
    }

    fn read_only(&self) -> bool {
        self.inner.read_only()
    }

    fn capabilities(&self) -> Option<Capabilities> {
        Some(self.capabilities())
    }

    fn getxattr(&self, path: &str, name: &str) -> Result<Option<Vec<u8>>, VfsError> {
        let share_path = self.share_path(path)?;
        self.inner.getxattr(&share_path, name)
    }

    fn setxattr(&self, path: &str, name: &str, value: &[u8]) -> Result<(), VfsError> {
        let share_path = self.write_path(path)?;
        self.inner.setxattr(&share_path, name, value)
    }

    fn listxattr(&self, path: &str) -> Result<Vec<String>, VfsError> {
        let share_path = self.share_path(path)?;
        self.inner.listxattr(&share_path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn declared_roots_admit_their_tree_and_nothing_else() {
        let paths = vec![".config/fish".to_string(), "notes".to_string()];
        assert!(allowed(&paths, ""));
        assert!(allowed(&paths, "notes"));
        assert!(allowed(&paths, "notes/todo.md"));
        assert!(allowed(&paths, ".config/fish/config.fish"));
        assert!(!allowed(&paths, ".config/fishy"));
        assert!(!allowed(&paths, ".config"));
        assert!(!allowed(&paths, "outside.txt"));
        assert!(!allowed(&paths, "notes-backup/x"));
        assert!(matches!(
            outside("outside.txt"),
            VfsError::PermissionDenied(_)
        ));
    }
}
