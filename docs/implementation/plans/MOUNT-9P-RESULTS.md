# MOUNT-9P-RESULTS — the 9P2000.L export adapter: the codex namespace over 9P (Linux `v9fs`, no FUSE) (T198 / ORD-194)

Date: 2027-01-01 · Record: D341 · Exit: `tests/MOUNT-9P-EXIT.md` · Host: Apple M1, macOS 27.3.1,
rustc 1.101.0 (the server and the pure-Rust client build and run on macOS; the Linux `v9fs`
mount leg is CI-only and not run in this session).

## What was built

`crates/codex-9p` — an **export adapter** of the same `codex-vfs` core (like the FUSE adapters,
not a second semantics implementation): a 9P2000.L server that answers each message with a
`Volume` call.

- `src/proto.rs` — the 9P2000.L wire codec: framing (`size[4] type[1] tag[2] body`),
  little-endian primitives, the 9P2000.L message types, qid, the `P9_DOTL_*` open flags, the
  `P9_GETATTR_*` masks, the `P9_ATTR_*` setattr bits.
- `src/server.rs` — `Server` over `Arc<dyn Volume>`: per-connection fid table and inode (qid)
  table, every message dispatched to the `Volume` calls. Served set: `Tversion` (negotiates
  `9P2000.L`, clamps the client's `msize`), `Tauth` (refused, `EOPNOTSUPP`), `Tattach`,
  `Twalk` (with `..`, partial walks, no newfid on a failed walk), `Tlopen` (access mode → `EROFS`
  on a read-only volume, `O_TRUNC` → `truncate`, `O_DIRECTORY` → `ENOTDIR`), `Tlcreate`, `Tread`,
  `Twrite`, `Tclunk` (flushes a written fid), `Tremove`, `Tgetattr` (the `P9_STATS_*` field set),
  `Tsetattr` (size via `truncate`), `Treaddir` (`.`/`..` + entries, offset-based, counts
  bounded), `Tmkdir`, `Trenameat` (+ the 9P2000 `Trename`), `Tunlinkat` (`AT_REMOVEDIR` →
  `rmdir`), `Tfsync` (flushes), `Tflush` (answered — the server is synchronous), `Tstatfs`,
  `Txattrwalk` (a buffer fid for the name list or a value), `Txattrcreate`. Refused typed:
  `Tsymlink`/`Tmknod`/`Tlink`/`Tlock`/`Tgetlock`/`Txattrcreate` → `EOPNOTSUPP` (95); an unknown
  message type → `ENOSYS`; an unknown fid → `EBADF`; a message before `Tversion` → `EIO`.
  `serve_unix(path)` (`trans=unix`) and `serve_tcp(addr)` (loopback, opt-in).
- `src/client.rs` — the pure-Rust 9P2000.L client (`P9Client`: version, attach, walk, lopen,
  lcreate, read, write, clunk, remove, getattr, setattr_size, readdir, mkdir, renameat,
  unlinkat, fsync, flush, statfs, xattrwalk, xattrcreate) and `P9Volume`: a `Volume` over the
  client, so the conformance suite runs against the adapter on any host.
- `src/main.rs` — the `codex-9p` binary: `codex-9p --socket <codex-mountd volume endpoint>
  --listen <unix socket> [--tcp 127.0.0.1:564] [--msize <n>]`. It connects to the volume's RPC
  endpoint as a `RemoteVolume` (the daemon owns the sources; every write goes through the gate
  and the audit) and serves 9P2000.L on the socket.
- Linux usage (documented, not run here):
  `mount -t 9p -o trans=unix,version=9p2000.L,uname=<user>,access=any,port=<unix socket> codex <dir>`.
- macOS read path: `9pfuse` (plan9port) over FUSE-T/macFUSE reaches the same export; the macOS
  default stays the native FUSE adapters (ORD-190, ORD-193).

## The semantics are the core's

A write is `Volume::write` (buffered) flushed on `Tclunk`/`Tfsync`/`Tremove` — the same
`codex-mountd` RPC the FUSE adapters use, so the gate, the conflict rule, the epoch and the
audit line are unchanged. A grant-denied write answers the 9P `Rlerror` 13 (`EACCES`) and leaves
`SHARE_PUT` `deny` in the peer's outbound audit (measured: `mount_conformance.rs::
the_nine_p_export_refuses_a_grant_denied_write_with_the_error_and_the_audit_line`). The
capability model: xattr → `EOPNOTSUPP` (a source with none); directory rename follows the
volume (`MemVolume` carries it, the share model does not); `statfs` is forwarded.

## Errors are Linux errno numbers

`VfsError` carries macOS numbers at the FUSE edge; a 9P `Rlerror` carries **Linux** errnos
(the client is Linux `v9fs`): `codex_9p::linux_errno` maps `ENOTEMPTY` 66 → 39 and `ENOTSUP` 45
→ `EOPNOTSUPP` 95, and the client maps back (`vfs_error`).

## Verification on this host

- `crates/codex-9p/tests/conformance.rs` (4 tests): the conformance suite through a `P9Volume`
  over a Unix socket (`root_is_a_dir`, `root_readdir`, `mkdir_and_dir_getattr`,
  `create_write_flush_read_lookup`, `read_slice_and_eof`, `readdir`, `truncate_down_and_up`,
  `statfs`, `rename_and_unlink`, `rmdir_empty_and_not_empty`, `error_taxonomy`,
  `xattr_unsupported`, `rename_dir_carried`); a client walk/read/write/fsync/create/remove/
  mkdir/renameat/rmdir/readdir/getattr/setattr/xattr/statfs pass; the wire exchange (unknown
  version → "unknown" and the connection stays un-negotiated, msize clamp, unknown fid → EBADF,
  unknown type → ENOSYS, flush, partial walk → ENOENT, walk through a file → the volume's error,
  a create then walk ENOTDIR-or-volume-error); a read-only volume answers `EROFS` (30) for a
  write-mode open and a create, and a read still works.
- `crates/codex-cli/tests/mount_conformance.rs::
  the_nine_p_export_refuses_a_grant_denied_write_with_the_error_and_the_audit_line`: a share
  volume (alice → bob, the netnode fixture), exported over 9P in-process and through the shipped
  `codex-9p` binary (`--socket ... --listen ...`): a read reaches the peer's file, a write goes
  through the gate (`"v2 notes\n"` lands on alice), the grant is revoked, the next write is the
  typed `PermissionDenied` error, alice's file is unchanged, and the audit line carries
  `SHARE_PUT` `deny`.
- The Linux `mount -t 9p` leg (`crates/codex-9p/tests/v9fs_mount.rs`, `#[ignore]`, compiled only
  on Linux; the CI step `9P v9fs mount (Linux kernel client, best-effort)` runs it on
  `ubuntu-24.04` and does not fail the build when the runner cannot mount — a pure-Rust client
  test is the acceptance). **Not run in this session** (macOS host, CI not executed here).

## Carried

- The Linux `v9fs` mount leg (CI ubuntu) is unverified until the workflow runs.
- §37.7's 9P sentence ("9P interop optional", read-only courtesy) is now: the export adapter
  exists — the spec source is outside this order's allowed paths, folded in the results doc and
  carried to the next spec rebuild.
- `9pfuse` (plan9port) on macOS was not exercised.
- `Tlock`/`Tgetlock` are refused (`EOPNOTSUPP`) — the share model carries no locks yet
  (capability model: locks false).

**Sign-off (2026-12-31).** Verified by the researcher: fmt clean, clippy `-D warnings` clean,
`cargo test --workspace --no-fail-fast` **1351 passed / 0 failed** (1345 + 6 net), no mount left
behind, `tests/MOUNT-9P-EXIT.md` rows 1–4 PASS (row 2's limitation recorded: the Linux `mount -t
9p` leg is CI-only; the pure-Rust 9P client is the acceptance on this host). Commit `f44481f`.
Same leftover-mountd test nit as T196/T197 (pid 70488 killed). Closed; the mount series is
complete — next is ORD-195 (the engine split: `codex-daemon` + `codexd`).
