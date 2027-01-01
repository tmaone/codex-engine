//! [`RoTree`] — the read-only tree volume the read-only sources are built on (ORD-192 / T196).
//!
//! `sessions`, `seed`, `models` and `claims` each present an existing store as a small read-only
//! directory tree: the source walks its store once at open (metadata only — a 36 GB model store
//! is never read into memory), records a [`RoEntry`] per file (bytes, or a backing file read on
//! demand) and serves the [`Volume`] trait from that snapshot. Every mutation is `EROFS`.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;

use crate::{Attr, Capabilities, DirEntry, Kind, StatFs, VfsError, Volume, join, normalise};

/// One file of the tree: its bytes in memory, or a backing file read on demand.
#[derive(Debug, Clone)]
pub enum RoEntry {
    /// In-memory bytes (a rendered seed file, a provenance JSON, a small file).
    Bytes(Vec<u8>),
    /// A file on disk (the store file itself), with its size and mtime at snapshot time.
    Backing {
        /// The store file.
        path: PathBuf,
        /// Its size in bytes.
        size: u64,
        /// Its mtime (unix seconds).
        mtime: u64,
    },
}

impl RoEntry {
    fn size(&self) -> u64 {
        match self {
            RoEntry::Bytes(bytes) => bytes.len() as u64,
            RoEntry::Backing { size, .. } => *size,
        }
    }

    fn mtime(&self) -> u64 {
        match self {
            RoEntry::Bytes(_) => 0,
            RoEntry::Backing { mtime, .. } => *mtime,
        }
    }
}

/// A read-only directory tree.
#[derive(Debug, Clone)]
pub struct RoTree {
    name: String,
    dirs: BTreeSet<String>,
    files: BTreeMap<String, RoEntry>,
    mtime: u64,
}

impl RoTree {
    /// An empty tree (the root always exists).
    pub fn new(name: impl Into<String>) -> Self {
        let mut dirs = BTreeSet::new();
        dirs.insert(String::new());
        Self {
            name: name.into(),
            dirs,
            files: BTreeMap::new(),
            mtime: 0,
        }
    }

    /// The volume's name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Explicit mtime for the rendered entries (unix seconds).
    pub fn at(mut self, mtime: u64) -> Self {
        self.mtime = mtime;
        self
    }

    fn mark_dir(&mut self, path: &str) {
        let mut current = String::new();
        for segment in path.split('/').filter(|segment| !segment.is_empty()) {
            current = join(&current, segment);
            self.dirs.insert(current.clone());
        }
    }

    /// Add a directory (ancestors included).
    pub fn dir(&mut self, path: &str) -> &mut Self {
        let path: String = path.trim_matches('/').to_string();
        self.mark_dir(&path);
        self
    }

    /// Add an in-memory file (ancestors included).
    pub fn file(&mut self, path: &str, bytes: Vec<u8>) -> &mut Self {
        let path: String = path.trim_matches('/').to_string();
        if let Some((parent, _)) = path.rsplit_once('/') {
            self.mark_dir(parent);
        }
        self.files.insert(path, RoEntry::Bytes(bytes));
        self
    }

    /// Add a backing file (its size and mtime are read now; the bytes later).
    pub fn backing(&mut self, path: &str, on_disk: PathBuf) -> &mut Self {
        let path: String = path.trim_matches('/').to_string();
        let (size, mtime) = std::fs::metadata(&on_disk)
            .map(|meta| (meta.len(), mtime_of(&meta)))
            .unwrap_or((0, self.mtime));
        if let Some((parent, _)) = path.rsplit_once('/') {
            self.mark_dir(parent);
        }
        self.files.insert(
            path,
            RoEntry::Backing {
                path: on_disk,
                size,
                mtime,
            },
        );
        self
    }

    /// The number of files in the tree.
    pub fn file_count(&self) -> usize {
        self.files.len()
    }

    /// The total bytes of the tree's files.
    pub fn total_bytes(&self) -> u64 {
        self.files.values().map(RoEntry::size).sum()
    }

    fn key(path: &str) -> Result<String, VfsError> {
        normalise(path)
    }

    fn is_dir(&self, key: &str) -> bool {
        self.dirs.contains(key)
    }
}

/// The mtime of a file as unix seconds.
pub fn mtime_of(meta: &std::fs::Metadata) -> u64 {
    meta.modified()
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

fn read_backing(path: &PathBuf, offset: u64, size: u32) -> Result<Vec<u8>, VfsError> {
    let mut file = std::fs::File::open(path)
        .map_err(|error| VfsError::Io(format!("{}: {error}", path.display())))?;
    if offset > 0 {
        file.seek(SeekFrom::Start(offset))
            .map_err(|error| VfsError::Io(format!("{}: {error}", path.display())))?;
    }
    let mut buffer = vec![0u8; size as usize];
    let mut filled = 0usize;
    while filled < buffer.len() {
        match file.read(&mut buffer[filled..]) {
            Ok(0) => break,
            Ok(read) => filled += read,
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
            Err(error) => return Err(VfsError::Io(format!("{}: {error}", path.display()))),
        }
    }
    buffer.truncate(filled);
    Ok(buffer)
}

impl Volume for RoTree {
    fn getattr(&self, path: &str) -> Result<Attr, VfsError> {
        let key = Self::key(path)?;
        if self.is_dir(&key) {
            return Ok(Attr::dir(self.mtime));
        }
        match self.files.get(&key) {
            Some(entry) => Ok(Attr::file(entry.size(), entry.mtime())),
            None => Err(VfsError::NotFound),
        }
    }

    fn readdir(&self, path: &str) -> Result<Vec<DirEntry>, VfsError> {
        let key = Self::key(path)?;
        if !self.is_dir(&key) {
            return match self.files.contains_key(&key) {
                true => Err(VfsError::NotDir),
                false => Err(VfsError::NotFound),
            };
        }
        let mut entries: Vec<DirEntry> = Vec::new();
        let prefix = if key.is_empty() {
            String::new()
        } else {
            format!("{key}/")
        };
        for dir in &self.dirs {
            if dir.is_empty() || !dir.starts_with(&prefix) || dir == &key {
                continue;
            }
            let rest = &dir[prefix.len()..];
            if !rest.is_empty() && !rest.contains('/') {
                entries.push(DirEntry {
                    name: rest.to_string(),
                    kind: Kind::Dir,
                });
            }
        }
        for file in self.files.keys() {
            if !file.starts_with(&prefix) {
                continue;
            }
            let rest = &file[prefix.len()..];
            if !rest.is_empty() && !rest.contains('/') {
                entries.push(DirEntry {
                    name: rest.to_string(),
                    kind: Kind::File,
                });
            }
        }
        entries.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(entries)
    }

    fn read(&self, path: &str, offset: u64, size: u32) -> Result<Vec<u8>, VfsError> {
        let key = Self::key(path)?;
        if self.is_dir(&key) {
            return Err(VfsError::IsDir);
        }
        match self.files.get(&key) {
            None => Err(VfsError::NotFound),
            Some(RoEntry::Bytes(bytes)) => {
                let start = offset.min(bytes.len() as u64) as usize;
                let end = (start + size as usize).min(bytes.len());
                Ok(bytes[start..end].to_vec())
            }
            Some(RoEntry::Backing { path, .. }) => read_backing(path, offset, size),
        }
    }

    fn write(&self, _path: &str, _offset: u64, _data: &[u8]) -> Result<u32, VfsError> {
        Err(VfsError::ReadOnly)
    }

    fn flush(&self, _path: &str) -> Result<(), VfsError> {
        Err(VfsError::ReadOnly)
    }

    fn create(&self, _path: &str, _mode: u32) -> Result<(), VfsError> {
        Err(VfsError::ReadOnly)
    }

    fn unlink(&self, _path: &str) -> Result<(), VfsError> {
        Err(VfsError::ReadOnly)
    }

    fn mkdir(&self, _path: &str, _mode: u32) -> Result<(), VfsError> {
        Err(VfsError::ReadOnly)
    }

    fn rmdir(&self, _path: &str) -> Result<(), VfsError> {
        Err(VfsError::ReadOnly)
    }

    fn rename(&self, _from: &str, _to: &str) -> Result<(), VfsError> {
        Err(VfsError::ReadOnly)
    }

    fn truncate(&self, _path: &str, _size: u64) -> Result<(), VfsError> {
        Err(VfsError::ReadOnly)
    }

    fn statfs(&self) -> Result<StatFs, VfsError> {
        let used = self.total_bytes();
        Ok(StatFs {
            files: self.files.len() as u64,
            used_bytes: used,
            block_size: 4096,
            total_bytes: used + (1u64 << 30),
        })
    }

    fn read_only(&self) -> bool {
        true
    }

    fn capabilities(&self) -> Option<Capabilities> {
        Some(Capabilities::source())
    }
}

/// Delegate every [`Volume`] call to `self.tree` (the read-only sources are thin snapshots over
/// a [`RoTree`]).
macro_rules! ro_volume {
    ($ty:ty) => {
        impl $crate::Volume for $ty {
            fn getattr(&self, path: &str) -> Result<$crate::Attr, $crate::VfsError> {
                self.tree.getattr(path)
            }
            fn readdir(&self, path: &str) -> Result<Vec<$crate::DirEntry>, $crate::VfsError> {
                self.tree.readdir(path)
            }
            fn read(
                &self,
                path: &str,
                offset: u64,
                size: u32,
            ) -> Result<Vec<u8>, $crate::VfsError> {
                self.tree.read(path, offset, size)
            }
            fn write(
                &self,
                _path: &str,
                _offset: u64,
                _data: &[u8],
            ) -> Result<u32, $crate::VfsError> {
                Err($crate::VfsError::ReadOnly)
            }
            fn flush(&self, _path: &str) -> Result<(), $crate::VfsError> {
                Err($crate::VfsError::ReadOnly)
            }
            fn create(&self, _path: &str, _mode: u32) -> Result<(), $crate::VfsError> {
                Err($crate::VfsError::ReadOnly)
            }
            fn unlink(&self, _path: &str) -> Result<(), $crate::VfsError> {
                Err($crate::VfsError::ReadOnly)
            }
            fn mkdir(&self, _path: &str, _mode: u32) -> Result<(), $crate::VfsError> {
                Err($crate::VfsError::ReadOnly)
            }
            fn rmdir(&self, _path: &str) -> Result<(), $crate::VfsError> {
                Err($crate::VfsError::ReadOnly)
            }
            fn rename(&self, _from: &str, _to: &str) -> Result<(), $crate::VfsError> {
                Err($crate::VfsError::ReadOnly)
            }
            fn truncate(&self, _path: &str, _size: u64) -> Result<(), $crate::VfsError> {
                Err($crate::VfsError::ReadOnly)
            }
            fn statfs(&self) -> Result<$crate::StatFs, $crate::VfsError> {
                self.tree.statfs()
            }
            fn read_only(&self) -> bool {
                true
            }
            fn capabilities(&self) -> Option<$crate::Capabilities> {
                Some($crate::Capabilities::source())
            }
        }
    };
}
pub(crate) use ro_volume;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tree_lists_reads_and_refuses_every_mutation() {
        let mut tree = RoTree::new("t").at(7);
        tree.file("a.txt", b"hello".to_vec());
        tree.dir("sub/deep");
        tree.file("sub/deep/b.txt", b"world!".to_vec());
        assert_eq!(tree.file_count(), 2);
        assert_eq!(tree.total_bytes(), 11);
        let root = tree.readdir("/").expect("root");
        assert_eq!(
            root,
            vec![
                DirEntry {
                    name: "a.txt".to_string(),
                    kind: Kind::File
                },
                DirEntry {
                    name: "sub".to_string(),
                    kind: Kind::Dir
                }
            ]
        );
        let sub = tree.readdir("/sub").expect("sub");
        assert_eq!(sub.len(), 1);
        assert_eq!(sub[0].kind, Kind::Dir);
        assert_eq!(tree.read("/a.txt", 0, 3).expect("read"), b"hel");
        assert_eq!(tree.read("/sub/deep/b.txt", 3, 10).expect("read"), b"ld!");
        assert_eq!(tree.read("/a.txt", 100, 10).expect("eof"), b"");
        assert!(matches!(tree.getattr("/"), Ok(attr) if attr.kind == Kind::Dir));
        assert_eq!(tree.getattr("/sub/deep/b.txt").expect("attr").size, 6);
        assert!(matches!(tree.readdir("/a.txt"), Err(VfsError::NotDir)));
        assert!(matches!(tree.getattr("/missing"), Err(VfsError::NotFound)));
        assert!(matches!(tree.read("/", 0, 1), Err(VfsError::IsDir)));
        assert!(matches!(tree.create("/x", 0o644), Err(VfsError::ReadOnly)));
        assert!(matches!(
            tree.write("/a.txt", 0, b"x"),
            Err(VfsError::ReadOnly)
        ));
        assert!(matches!(tree.flush("/a.txt"), Err(VfsError::ReadOnly)));
        assert!(matches!(tree.unlink("/a.txt"), Err(VfsError::ReadOnly)));
        assert!(matches!(tree.mkdir("/d", 0o755), Err(VfsError::ReadOnly)));
        assert!(matches!(tree.rmdir("/sub"), Err(VfsError::ReadOnly)));
        assert!(matches!(
            tree.rename("/a.txt", "/b"),
            Err(VfsError::ReadOnly)
        ));
        assert!(matches!(
            tree.truncate("/a.txt", 1),
            Err(VfsError::ReadOnly)
        ));
        assert!(matches!(tree.getattr("/a/../b"), Err(VfsError::Invalid(_))));
        assert!(tree.read_only());
        assert_eq!(tree.capabilities(), Some(Capabilities::source()));
    }
}
