//! Write addresses (§7.5, §24.1) — owned by `codex-vfs` since T196 (ORD-192): the graph source's
//! write path is `codex set` through the same gate, so one resolver serves both. This module is
//! the CLI's re-export.
pub(crate) use codex_vfs::addr::{Address, AddressEnv, resolve};
