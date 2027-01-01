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
        }
    }

    /// The capability set an adapter name declares (`fuse-t` / `fuse3` → the libfuse adapter).
    pub fn adapter(name: &str) -> Option<Self> {
        match name {
            "fuse-t" | "fuse3" => Some(Self::fuse_t()),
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
        assert_eq!(Capabilities::adapter("nope"), None);
        let json = serde_json::to_value(fuse_t).expect("json");
        assert_eq!(json["xattr"], false);
        let back: Capabilities = serde_json::from_value(json).expect("back");
        assert_eq!(back, fuse_t);
    }
}
