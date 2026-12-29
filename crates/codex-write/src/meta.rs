//! File metadata the gate classifies on: the injectable [`FileMeta`] (W7 and the §24.8 table).

use std::fs::Metadata;
use std::os::unix::fs::MetadataExt;

/// The metadata of a target file the gate's refusals depend on.
///
/// Everything the §24.8 table and W7 need about the file itself, as plain data: tests construct
/// every row without root or special files ([`FileMeta::new`]), and the real gate fills it from
/// `std::fs::metadata` ([`FileMeta::from_metadata`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileMeta {
    /// Permission bits (`mode & 0o7777`).
    pub mode: u32,
    /// Owning user id.
    pub uid: u32,
    /// Link count (`nlink`).
    pub nlink: u64,
    /// The regular-file flag (a device, fifo, socket or directory is not regular).
    pub is_regular: bool,
    /// The `@managed_by=brew` extended attribute (M1 never reads xattrs, so the real gate always
    /// passes `false`; the brew keg path prefixes are checked directly).
    pub managed_by_brew: bool,
    /// Device id of the file (the commit re-verifies `(st_dev, st_ino)` against it; `0` when
    /// built by hand with [`FileMeta::new`]).
    pub dev: u64,
    /// Inode number of the file (`0` when built by hand with [`FileMeta::new`]).
    pub ino: u64,
    /// Owning group id (`0` when built by hand with [`FileMeta::new`]).
    pub gid: u32,
}

impl FileMeta {
    /// Build metadata by hand (tests, pure classification); `dev`, `ino` and `gid` are `0`.
    pub const fn new(mode: u32, uid: u32, nlink: u64, is_regular: bool) -> Self {
        Self {
            mode,
            uid,
            nlink,
            is_regular,
            managed_by_brew: false,
            dev: 0,
            ino: 0,
            gid: 0,
        }
    }

    /// Metadata of a real file (`std::fs::metadata`; symlinks are already resolved).
    pub fn from_metadata(metadata: &Metadata) -> Self {
        Self {
            mode: metadata.mode() & 0o7777,
            uid: metadata.uid(),
            nlink: metadata.nlink(),
            is_regular: metadata.file_type().is_file(),
            managed_by_brew: false,
            dev: metadata.dev(),
            ino: metadata.ino(),
            gid: metadata.gid(),
        }
    }

    /// The same metadata with the `@managed_by=brew` flag set (tests and future xattr reads).
    pub const fn with_brew_managed(mut self, managed: bool) -> Self {
        self.managed_by_brew = managed;
        self
    }

    /// The mode as four octal digits (`0644`).
    pub fn mode_octal(&self) -> String {
        format!("{:04o}", self.mode & 0o7777)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode_prints_four_octal_digits() {
        assert_eq!(FileMeta::new(0o644, 501, 1, true).mode_octal(), "0644");
        assert_eq!(FileMeta::new(0o444, 0, 1, true).mode_octal(), "0444");
        assert_eq!(FileMeta::new(0o4755, 0, 1, true).mode_octal(), "4755");
    }

    #[test]
    fn from_metadata_reads_a_real_file() {
        let dir = std::env::temp_dir();
        let path = dir.join(format!("codex-write-meta-{}.tmp", std::process::id()));
        std::fs::write(&path, b"x").expect("write");
        let metadata = std::fs::metadata(&path).expect("stat");
        let meta = FileMeta::from_metadata(&metadata);
        assert!(meta.is_regular);
        assert_eq!(meta.nlink, 1);
        assert_eq!(meta.uid, metadata.uid());
        assert_eq!(meta.mode, metadata.mode() & 0o7777);
        assert!(!meta.managed_by_brew);
        std::fs::remove_file(&path).expect("cleanup");
    }
}
