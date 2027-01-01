//! The capability model (2-R100 §13.1; ORD-191 / T195).
//!
//! Each adapter declares what its transport carries. An operation the transport cannot carry is a
//! typed [`VfsError::Unsupported`] (`E_UNSUPPORTED`) at that adapter, never a silent difference;
//! `codex mount status --json` reports the declared set.

use serde::{Deserialize, Serialize};

use crate::VfsError;

/// What a transport carries. Every field is a hard fact of the transport, not a preference: the
/// conformance suite asserts an unsupported operation returns `E_UNSUPPORTED` for the adapter
/// that declares it absent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Capabilities {
    /// Extended attributes (`getxattr` / `setxattr` / `listxattr`).
    pub xattr: bool,
    /// Symbolic links.
    pub symlinks: bool,
    /// Advisory file locks (`flock` / `fcntl`).
    pub locks: bool,
    /// Change notifications (`FSEvents` / inotify / FUSE notify).
    pub notifications: bool,
    /// Paths are case-sensitive.
    pub case_sensitive: bool,
    /// `rename` of a directory (the share model carries file renames only).
    pub rename_dirs: bool,
    /// `statfs` reaches the filesystem (the transport forwards it). False where the transport
    /// synthesizes the numbers itself — FUSE-T's FSKit backend answers `statfs` from the kernel
    /// with {files 1000000, block_size 1024, total 64 GiB, used 0} and never asks the adapter
    /// (ORD-193, measured).
    #[serde(default = "default_statfs")]
    pub statfs: bool,
}

/// An endpoint that predates the `statfs` field carries statfs (the libfuse adapter's set).
fn default_statfs() -> bool {
    true
}

impl Capabilities {
    /// The FUSE-T / fuse3 adapter (`codex-mount-fuse`): file names are case-sensitive, no xattr,
    /// no symlinks, no locks, no notifications (the C shim answers `getxattr` with `-ENOTSUP`),
    /// and a directory rename is not carried by the share model.
    pub const fn fuse_t() -> Self {
        Self {
            xattr: false,
            symlinks: false,
            locks: false,
            notifications: false,
            case_sensitive: true,
            rename_dirs: false,
            statfs: true,
        }
    }

    /// FUSE-T over its **FSKit backend** (`backend=fskit`, macOS 26+; ORD-193): the libfuse
    /// adapter's set except that `statfs` is synthesized by the kernel and never reaches the
    /// filesystem.
    pub const fn fuse_t_fskit() -> Self {
        Self {
            xattr: false,
            symlinks: false,
            locks: false,
            notifications: false,
            case_sensitive: true,
            rename_dirs: false,
            statfs: false,
        }
    }
    /// The `fuser` adapter (`codex-mount-fuser`: macFUSE 5.5 FSKit backend, or fuser's
    /// experimental-macos-nfs — ORD-193). The same `codex-vfs` core over another transport:
    /// macFUSE's FSKit backend has no FUSE notification API yet and no `allow_other`, the NFS
    /// client carries no extended attributes and invalidates rather than notifies, and the share
    /// model carries no directory rename; so it declares the same set as the libfuse adapter.
    pub const fn fuser() -> Self {
        // T205 measured macFUSE FSKit's statfs as synthesized (the same client-side numbers as the
        // NFS transport: {files 2, used 0, 1024 B, 64 GiB}); the conformance suite failed the
        // declared `statfs: true` and passes with this set.
        Self {
            xattr: false,
            symlinks: false,
            locks: false,
            notifications: false,
            case_sensitive: true,
            rename_dirs: false,
            statfs: false,
        }
    }

    /// The `fuser` adapter over its **experimental-macos-nfs** backend (`codex-mount-fuser-nfs`,
    /// ORD-193): the `fuser` set except that the NFS mount answers `statfs` from the client's own
    /// numbers (measured: {files 2, block_size 1024, total 64 GiB, used 0}).
    pub const fn fuser_nfs() -> Self {
        Self {
            xattr: false,
            symlinks: false,
            locks: false,
            notifications: false,
            case_sensitive: true,
            rename_dirs: false,
            statfs: false,
        }
    }

    /// The share source (`ShareSource` / `HomeSource`): files and directories only; a directory
    /// rename is `E_UNSUPPORTED`, no xattr, no symlinks, case-sensitive names.
    pub const fn share() -> Self {
        Self {
            xattr: false,
            symlinks: false,
            locks: false,
            notifications: false,
            case_sensitive: true,
            rename_dirs: false,
            statfs: true,
        }
    }

    /// A read-only source (`graph`, `sessions`, `seed`, `models`, `claims` — ORD-192): files and
    /// directories only, no xattr, no symlinks, no locks, no notifications, case-sensitive names,
    /// no directory renames; every mutation is `EROFS` (`VfsError::ReadOnly`).
    pub const fn source() -> Self {
        Self::share()
    }

    /// The in-memory transport (`MemVolume`): everything except xattr, symlinks, locks and
    /// notifications; a directory rename is carried.
    pub const fn memory() -> Self {
        Self {
            xattr: false,
            symlinks: false,
            locks: false,
            notifications: false,
            case_sensitive: true,
            rename_dirs: true,
            statfs: true,
        }
    }

    /// The capability set an adapter name declares (`fuse-t` / `fuse3` → the libfuse adapter;
    /// `fuse-t-fskit` → the libfuse adapter over FUSE-T's FSKit backend, which synthesizes
    /// `statfs`; `macfuse` / `fuser-nfs` → the `fuser` adapter, the same core over another
    /// transport — ORD-193).
    pub fn adapter(name: &str) -> Option<Self> {
        match name {
            "fuse-t" | "fuse3" => Some(Self::fuse_t()),
            "fuse-t-fskit" => Some(Self::fuse_t_fskit()),
            "macfuse" => Some(Self::fuser()),
            // `nfs` is the canonical driver name (T207): the kernel NFSv4.1 client against the
            // `fuser` NFS server; `fuser-nfs` stays the historical alias.
            "nfs" | "fuser-nfs" => Some(Self::fuser_nfs()),
            "fskit" | "memory" => Some(Self::memory()),
            _ => None,
        }
    }

    /// The names of the capabilities this transport does not carry.
    pub fn missing(&self) -> Vec<&'static str> {
        let mut out = Vec::new();
        if !self.xattr {
            out.push("xattr");
        }
        if !self.symlinks {
            out.push("symlinks");
        }
        if !self.locks {
            out.push("locks");
        }
        if !self.notifications {
            out.push("notifications");
        }
        if !self.case_sensitive {
            out.push("case_sensitive");
        }
        if !self.rename_dirs {
            out.push("rename_dirs");
        }
        if !self.statfs {
            out.push("statfs");
        }
        out
    }

    /// `E_UNSUPPORTED` for an extended-attribute operation this transport cannot carry, or `None`
    /// when it carries xattrs.
    pub fn require_xattr(&self, adapter: &str) -> Result<(), VfsError> {
        if self.xattr {
            Ok(())
        } else {
            Err(VfsError::Unsupported(format!(
                "the {adapter} transport carries no extended attributes"
            )))
        }
    }

    /// `E_UNSUPPORTED` for a directory rename this transport cannot carry, or `None` when it
    /// carries them.
    pub fn require_rename_dirs(&self, adapter: &str) -> Result<(), VfsError> {
        if self.rename_dirs {
            Ok(())
        } else {
            Err(VfsError::Unsupported(format!(
                "the {adapter} transport does not carry directory renames"
            )))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adapters_declare_what_they_carry_and_missing_names_the_gaps() {
        let fuse_t = Capabilities::fuse_t();
        let fuser_t = Capabilities::fuser();
        assert!(!fuse_t.xattr && fuse_t.case_sensitive && !fuse_t.rename_dirs);
        assert_eq!(
            fuse_t.missing(),
            vec!["xattr", "symlinks", "locks", "notifications", "rename_dirs"]
        );
        assert!(matches!(
            fuse_t.require_xattr("fuse-t"),
            Err(VfsError::Unsupported(_))
        ));
        assert!(Capabilities::memory().require_rename_dirs("memory").is_ok());
        assert!(matches!(
            Capabilities::share().require_rename_dirs("share"),
            Err(VfsError::Unsupported(_))
        ));
        assert_eq!(Capabilities::adapter("fuse-t"), Some(fuse_t));
        assert_eq!(
            Capabilities::adapter("fuse-t-fskit"),
            Some(Capabilities::fuse_t_fskit())
        );
        assert_eq!(Capabilities::adapter("macfuse"), Some(fuser_t));
        assert_eq!(
            Capabilities::adapter("fuser-nfs"),
            Some(Capabilities::fuser_nfs())
        );
        assert!(!Capabilities::adapter("fuser-nfs").expect("nfs").statfs);
        assert_eq!(
            Capabilities::adapter("nfs"),
            Some(Capabilities::fuser_nfs())
        );
        assert!(!Capabilities::adapter("macfuse").expect("macfuse").statfs);
        assert_eq!(Capabilities::adapter("nope"), None);
        assert!(!Capabilities::fuse_t_fskit().statfs);
        assert!(Capabilities::fuse_t_fskit().missing().contains(&"statfs"));
        let json = serde_json::to_value(fuse_t).expect("json");
        assert_eq!(json["xattr"], false);
        let back: Capabilities = serde_json::from_value(json).expect("back");
        assert_eq!(back, fuse_t);
    }
}
