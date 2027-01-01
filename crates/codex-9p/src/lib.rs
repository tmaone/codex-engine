//! `codex-9p` — the 9P2000.L export adapter over `codex-vfs` (2-R100 §14.2; ORD-194 / T198).
//!
//! 9P is an **export adapter** of the same core (like `codex-mount-fuse` and `codex-mount-fuser`),
//! not a second semantics implementation: the server answers each 9P message with a [`Volume`]
//! call — the volume is the `codex-mountd` endpoint (`RemoteVolume`), so every write goes through
//! the same gate, conflict and audit rules as the FUSE adapters. The Linux `v9fs` client is the
//! primary consumer (`mount -t 9p -o trans=unix,version=9p2000.L,uname=<user>,access=any
//! aname=<alias>`); the crate carries a pure-Rust client for tests and a `9PVolume` (a [`Volume`]
//! over the client) so the conformance suite runs against the adapter everywhere.
//!
//! The served set is 9P2000.L: `Tversion`, `Tauth` (refused — no auth), `Tattach`, `Twalk`,
//! `Tlopen`, `Tlcreate`, `Tread`, `Twrite`, `Tclunk`, `Tremove`, `Tgetattr`, `Tsetattr`,
//! `Treaddir`, `Tmkdir`, `Trmdir`, `Trenameat`, `Tunlinkat`, `Tfsync`, `Tflush`, `Tstatfs`,
//! `Txattrwalk`, `Txattrcreate`. (9P2000.L carries stat/wstat as getattr/setattr.) Operations the
//! transport cannot carry answer `EOPNOTSUPP` (9P `Rlerror` 95) — the capability model's
//! `E_UNSUPPORTED`; symbolic links, `mknod`, hard links and locks are refused the same way.

#![allow(clippy::module_name_repetitions)]

pub mod client;
pub mod proto;
pub mod run;
pub mod server;

pub use client::{P9Client, P9Volume};
pub use proto::{QTDIR, QTFILE, Qid};
pub use server::{Server, ServerOptions};

/// The 9P2000.L errno for a [`codex_vfs::VfsError`] — **Linux** errno numbers, because the 9P
/// client is Linux (`v9fs`): `VfsError::errno` carries macOS numbers (ENOTSUP 45, ENOTEMPTY 66).
pub fn linux_errno(error: &codex_vfs::VfsError) -> u32 {
    use codex_vfs::VfsError;
    match error {
        VfsError::NotFound => 2,             // ENOENT
        VfsError::Io(_) => 5,                // EIO
        VfsError::PermissionDenied(_) => 13, // EACCES
        VfsError::Exists => 17,              // EEXIST
        VfsError::NotDir => 20,              // ENOTDIR
        VfsError::IsDir => 21,               // EISDIR
        VfsError::Invalid(_) => 22,          // EINVAL
        VfsError::ReadOnly => 30,            // EROFS
        VfsError::NotEmpty => 39,            // ENOTEMPTY (Linux; macOS 66)
        VfsError::Unsupported(_) => 95,      // EOPNOTSUPP (Linux; macOS ENOTSUP 45)
    }
}

/// The [`codex_vfs::VfsError`] for a Linux errno a 9P `Rlerror` carried.
pub fn vfs_error(errno: u32) -> codex_vfs::VfsError {
    use codex_vfs::VfsError;
    match errno {
        2 => VfsError::NotFound,
        13 => VfsError::PermissionDenied("the 9P server refused the request".to_string()),
        17 => VfsError::Exists,
        20 => VfsError::NotDir,
        21 => VfsError::IsDir,
        22 => VfsError::Invalid("the 9P server answered EINVAL".to_string()),
        30 => VfsError::ReadOnly,
        39 | 66 => VfsError::NotEmpty,
        45 | 95 | 38 => {
            VfsError::Unsupported("the 9P server does not carry this operation".to_string())
        }
        other => VfsError::Io(format!("9P error {other}")),
    }
}
