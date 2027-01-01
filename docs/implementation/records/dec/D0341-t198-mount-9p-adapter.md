---
id: "D341"
type: "dec"
title: "T198 (ORD-194) the 9P2000.L export adapter — `codex-9p`: a 9P2000.L server over one `codex-vfs` Volume (codex-mountd RPC), Linux errno mapping, a pure-Rust client and `P9Volume` so the conformance suite runs through 9P; the Linux v9fs mount leg gated to CI (best-effort)"
status: "agreed"
defined_in: "37.7 remote filesystem access (the 9P sentence); 2-R100 §14.2 9P as an adapter, §14.4 roadmap"
reason: "ORD-194 (T198) delivered; tests/MOUNT-9P-EXIT.md; results docs/implementation/plans/MOUNT-9P-RESULTS.md"
refs: ["37.7", "2-R100"]
---

ORD-194 delivered; `tests/MOUNT-9P-EXIT.md` is the acceptance record, the account is
`docs/implementation/plans/MOUNT-9P-RESULTS.md`.

1. **9P is an export adapter of the same core, not a second implementation.** The new crate
   `codex-9p` serves a 9P2000.L server over one `Volume`: the binary `codex-9p --socket
   <codex-mountd volume endpoint> --listen <unix socket> [--tcp <loopback addr>]` connects to
   the daemon's RPC endpoint as a `RemoteVolume` and answers each 9P message with a `Volume`
   call — the same gate, conflict rule, epoch and audit line as the FUSE adapters.
2. **The served set** is 9P2000.L: `Tversion` (negotiates `9P2000.L`, clamps `msize`), `Tauth`
   (refused), `Tattach`, `Twalk` (`..`, partial walks, no newfid on a failed walk), `Tlopen`
   (`EROFS` on a read-only volume, `O_TRUNC`, `O_DIRECTORY`), `Tlcreate`, `Tread`, `Twrite`,
   `Tclunk` (flushes a written fid), `Tremove`, `Tgetattr`, `Tsetattr` (size via `truncate`),
   `Treaddir` (`.`/`..`, offset-based), `Tmkdir`, `Trenameat` (+ the 9P2000 `Trename`),
   `Tunlinkat` (`AT_REMOVEDIR` → `rmdir`), `Tfsync`, `Tflush`, `Tstatfs`, `Txattrwalk` (a buffer
   fid serving the name list or a value), `Txattrcreate` (refused). `Tsymlink`/`Tmknod`/`Tlink`/
   `Tlock`/`Tgetlock`/`Txattrcreate` → `EOPNOTSUPP`; an unknown type → `ENOSYS`; an unknown fid →
   `EBADF`; a message before `Tversion` → `EIO`. 9P2000.L carries stat/wstat as
   getattr/setattr.
3. **Errors are Linux errno numbers.** `VfsError` is macOS-numbered at the FUSE edge;
   `codex_9p::linux_errno` maps `ENOTEMPTY` 66 → 39 and `ENOTSUP` 45 → `EOPNOTSUPP` 95 for the
   `Rlerror` on the wire, and `vfs_error` maps back for the pure-Rust client.
4. **The acceptance client is pure Rust** (`P9Client` + `P9Volume`, a `Volume` over the client):
   the conformance suite runs through 9P on any host; the Linux `v9fs` mount
   (`mount -t 9p -o trans=unix,version=9p2000.L,uname=<user>,access=any,port=<socket>`) is an
   ignored test and a best-effort CI step on `ubuntu-24.04` that does not fail the build when
   the runner cannot mount. **Not verified in this session** (macOS host; CI not run here).
5. **The gate is the core's**: a grant-denied write answers `Rlerror` 13 (`EACCES`) — the typed
   `PermissionDenied` in the client — and leaves `SHARE_PUT` `deny` in the peer's outbound
   audit (measured through the exported share volume and the shipped `codex-9p` binary).
6. **macOS read path**: `9pfuse` (plan9port) over FUSE-T/macFUSE reaches the same export; the
   macOS default stays the native FUSE adapters (ORD-190, ORD-193). Not exercised here.
7. **§37.7**: the "9P interop optional / read-only courtesy" sentence becomes "the export
   adapter exists" — the spec source is outside this order's paths, so the change is carried
   (folded in `MOUNT-9P-RESULTS.md`).
