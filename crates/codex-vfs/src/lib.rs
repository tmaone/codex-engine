//! `codex-vfs` — the transport-neutral filesystem core (2-R100 §13; ORD-190 / T194).
//!
//! One filesystem implementation, thin swappable transports. This crate owns the semantics: the
//! [`Volume`] trait (getattr, lookup, readdir, read, write, create, unlink, mkdir, rmdir, rename,
//! truncate, statfs, xattr) and the sources that answer it. It carries **no FUSE types** and knows
//! no transport: [`share::ShareSource`] serves a netnode share over the op-protocol client through
//! the grant gate and audit; the libfuse-t adapter ([`codex-mount-fuse`](../../codex-mount-fuse))
//! is a thin translation of FUSE callbacks into [`Volume`] calls, and a later FSKit module or
//! NFS adapter reuses the same core unchanged.
//!
//! The error model is POSIX-shaped at the edge ([`VfsError::errno`]: macOS errno numbers — the
//! FUSE-T adapter is macOS-only) and typed in the core; a transport that cannot carry an operation
//! returns [`VfsError::Unsupported`] (the typed `E_UNSUPPORTED` of 2-R100 §13.1), never a silent
//! difference.

#![allow(clippy::module_name_repetitions)]

pub use codex_proto::addr;
pub mod caps;
pub mod claims;
pub mod conformance;
pub mod control;
pub mod gate;
pub mod graph;
pub mod home;
pub use codex_proto::literal;
pub mod mem;
pub mod models;
pub mod remote;
pub mod ro;
pub mod rpc;
pub mod seed;
pub mod sessions;
pub mod share;
pub mod spec;

use std::fmt;

pub use caps::Capabilities;
pub use mem::MemVolume;
pub use remote::{RemoteVolume, VolumeInfo};
pub use spec::MountSpec;

/// A directory's mode bits (`S_IFDIR | 0755`).
pub const MODE_DIR: u32 = 0o040_755;
/// A file's mode bits (`S_IFREG | 0644`).
pub const MODE_FILE: u32 = 0o100_644;

/// The kind of a directory entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A regular file.
    File,
    /// A directory.
    Dir,
}

impl Kind {
    /// The full `st_mode` (type bits + the default permission bits).
    pub fn mode(self) -> u32 {
        match self {
            Kind::File => MODE_FILE,
            Kind::Dir => MODE_DIR,
        }
    }
}

/// The attributes of one path (`getattr` / `lookup`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attr {
    /// File or directory.
    pub kind: Kind,
    /// Size in bytes (0 for a directory).
    pub size: u64,
    /// `st_mode`: type bits and permissions.
    pub mode: u32,
    /// Modification time (unix seconds).
    pub mtime: u64,
    /// Link count (2 for a directory, 1 for a file).
    pub nlink: u32,
}

impl Attr {
    /// A file attribute with the default mode.
    pub fn file(size: u64, mtime: u64) -> Self {
        Self {
            kind: Kind::File,
            size,
            mode: MODE_FILE,
            mtime,
            nlink: 1,
        }
    }

    /// A directory attribute with the default mode.
    pub fn dir(mtime: u64) -> Self {
        Self {
            kind: Kind::Dir,
            size: 0,
            mode: MODE_DIR,
            mtime,
            nlink: 2,
        }
    }
}

/// One entry of a directory listing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirEntry {
    /// The name within the directory (no slash).
    pub name: String,
    /// File or directory.
    pub kind: Kind,
}

/// Filesystem statistics (`statfs`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StatFs {
    /// The number of files (entries) in the volume.
    pub files: u64,
    /// Bytes used by them.
    pub used_bytes: u64,
    /// The preferred I/O block size.
    pub block_size: u64,
    /// A nominal total size (the mount presents a network volume of unbounded growth: the
    /// adapter reports `used + free_headroom`).
    pub total_bytes: u64,
}

/// The core error: POSIX-shaped, typed, transport-neutral.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VfsError {
    /// `ENOENT`.
    NotFound,
    /// `ENOTDIR`.
    NotDir,
    /// `EISDIR`.
    IsDir,
    /// `EEXIST`.
    Exists,
    /// `ENOTEMPTY`.
    NotEmpty,
    /// `EROFS` (the volume or the share is read-only).
    ReadOnly,
    /// `EACCES`: the grant gate refused (the reason names the capability).
    PermissionDenied(String),
    /// `EINVAL`.
    Invalid(String),
    /// `ENOTSUP`: the transport or the source cannot carry the operation.
    Unsupported(String),
    /// `EIO`: the transport failed.
    Io(String),
}

impl VfsError {
    /// The macOS errno the adapter returns for this error.
    ///
    /// macOS numbers (the FUSE-T adapter is macOS-only): ENOENT 2, EIO 5, EACCES 13, EEXIST 17,
    /// ENOTDIR 20, EISDIR 21, EINVAL 22, EROFS 30, ENOTSUP 45, ENOTEMPTY 66.
    pub fn errno(&self) -> i32 {
        match self {
            VfsError::NotFound => 2,
            VfsError::Io(_) => 5,
            VfsError::PermissionDenied(_) => 13,
            VfsError::Exists => 17,
            VfsError::NotDir => 20,
            VfsError::IsDir => 21,
            VfsError::Invalid(_) => 22,
            VfsError::ReadOnly => 30,
            VfsError::Unsupported(_) => 45,
            VfsError::NotEmpty => 66,
        }
    }
}

impl fmt::Display for VfsError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            VfsError::NotFound => write!(formatter, "not found"),
            VfsError::NotDir => write!(formatter, "not a directory"),
            VfsError::IsDir => write!(formatter, "is a directory"),
            VfsError::Exists => write!(formatter, "exists"),
            VfsError::NotEmpty => write!(formatter, "directory not empty"),
            VfsError::ReadOnly => write!(formatter, "read-only"),
            VfsError::PermissionDenied(reason) => write!(formatter, "permission denied: {reason}"),
            VfsError::Invalid(reason) => write!(formatter, "invalid: {reason}"),
            VfsError::Unsupported(reason) => write!(formatter, "unsupported: {reason}"),
            VfsError::Io(reason) => write!(formatter, "io: {reason}"),
        }
    }
}

impl std::error::Error for VfsError {}

/// Normalise a VFS path: no leading or trailing slash, no `.`, no empty segment; `..` is refused
/// (the adapter sees only paths inside the mount). Returns `""` for the root.
pub fn normalise(path: &str) -> Result<String, VfsError> {
    let mut segments: Vec<&str> = Vec::new();
    for segment in path.split('/') {
        match segment {
            "" | "." => {}
            ".." => {
                return Err(VfsError::Invalid(
                    "`..` does not name a path in the volume".to_string(),
                ));
            }
            other => segments.push(other),
        }
    }
    Ok(segments.join("/"))
}

/// Join a normalised parent and a child name.
pub fn join(parent: &str, name: &str) -> String {
    if parent.is_empty() {
        name.to_string()
    } else if name.is_empty() {
        parent.to_string()
    } else {
        format!("{parent}/{name}")
    }
}

/// The filesystem operations a volume serves — the transport-neutral core (2-R100 §13.1).
///
/// Every transport adapter (`codex-mount-fuse` on FUSE-T, a later FSKit module, an NFS adapter)
/// translates its callbacks into these calls and translates [`VfsError::errno`] back. Paths are
/// volume paths (`/a/b`, `/` for the root).
pub trait Volume: Send + Sync {
    /// The attributes of one path.
    fn getattr(&self, path: &str) -> Result<Attr, VfsError>;

    /// Look a child name up in a directory (FUSE `lookup`).
    fn lookup(&self, parent: &str, name: &str) -> Result<Attr, VfsError> {
        if name.is_empty() || name == "." || name == ".." || name.contains('/') {
            return Err(VfsError::Invalid(format!(
                "`{name}` is not a name in a directory"
            )));
        }
        self.getattr(&format!("{}/{name}", parent.trim_end_matches('/')))
    }

    /// The entries of a directory (without `.` and `..`).
    fn readdir(&self, path: &str) -> Result<Vec<DirEntry>, VfsError>;

    /// Read at most `size` bytes at `offset`.
    fn read(&self, path: &str, offset: u64, size: u32) -> Result<Vec<u8>, VfsError>;

    /// Write `data` at `offset` and return how many bytes were written (buffered until
    /// [`Volume::flush`]).
    fn write(&self, path: &str, offset: u64, data: &[u8]) -> Result<u32, VfsError>;

    /// Commit the buffered content of one path (FUSE `flush` / `release` / `fsync`).
    fn flush(&self, path: &str) -> Result<(), VfsError>;

    /// Create an empty file (FUSE `create`); fails with [`VfsError::Exists`] when it exists.
    fn create(&self, path: &str, mode: u32) -> Result<(), VfsError>;

    /// Remove a file (FUSE `unlink`).
    fn unlink(&self, path: &str) -> Result<(), VfsError>;

    /// Create a directory.
    fn mkdir(&self, path: &str, mode: u32) -> Result<(), VfsError>;

    /// Remove an empty directory.
    fn rmdir(&self, path: &str) -> Result<(), VfsError>;

    /// Rename a file (`rename(from, to)`).
    fn rename(&self, from: &str, to: &str) -> Result<(), VfsError>;

    /// Truncate (or extend, zero-filled) a file to `size`.
    fn truncate(&self, path: &str, size: u64) -> Result<(), VfsError>;

    /// Filesystem statistics.
    fn statfs(&self) -> Result<StatFs, VfsError>;

    /// Whether the volume refuses writes (the adapter reflects this in its mount options).
    fn read_only(&self) -> bool {
        false
    }

    /// The capabilities the source declares, when it declares them (`None` = unknown).
    fn capabilities(&self) -> Option<Capabilities> {
        None
    }

    /// Read an extended attribute; `E_UNSUPPORTED` unless the volume carries xattrs.
    fn getxattr(&self, _path: &str, _name: &str) -> Result<Option<Vec<u8>>, VfsError> {
        Err(VfsError::Unsupported(
            "this volume carries no extended attributes".to_string(),
        ))
    }

    /// Write an extended attribute (refused unless the source carries xattrs).
    fn setxattr(&self, _path: &str, _name: &str, _value: &[u8]) -> Result<(), VfsError> {
        Err(VfsError::Unsupported(
            "this volume carries no extended attributes".to_string(),
        ))
    }

    /// List the extended attribute names of a path.
    fn listxattr(&self, _path: &str) -> Result<Vec<String>, VfsError> {
        Err(VfsError::Unsupported(
            "this volume carries no extended attributes".to_string(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_normalise_and_refuse_an_escape() {
        assert_eq!(normalise("/").expect("root"), "");
        assert_eq!(normalise("/a//b/./c").expect("path"), "a/b/c");
        assert!(matches!(normalise("/a/../b"), Err(VfsError::Invalid(_))));
        assert_eq!(join("", "a"), "a");
        assert_eq!(join("a", "b"), "a/b");
    }

    #[test]
    fn errors_carry_macos_errnos() {
        assert_eq!(VfsError::NotFound.errno(), 2);
        assert_eq!(VfsError::PermissionDenied("x".to_string()).errno(), 13);
        assert_eq!(VfsError::ReadOnly.errno(), 30);
        assert_eq!(VfsError::Unsupported("x".to_string()).errno(), 45);
        assert_eq!(VfsError::NotEmpty.errno(), 66);
        assert_eq!(Kind::Dir.mode(), MODE_DIR);
        assert_eq!(Kind::File.mode(), MODE_FILE);
    }
}
