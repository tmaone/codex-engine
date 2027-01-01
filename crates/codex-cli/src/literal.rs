//! The `set` value input (§7.2's value grammar) — owned by `codex-vfs` since T196 (ORD-192); the
//! CLI re-exports it (`codex set` and the graph source's write path parse the same literals).
pub(crate) use codex_vfs::literal::parse_value;
