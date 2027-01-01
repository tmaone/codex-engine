---
id: "D337"
type: "dec"
title: "T194 (ORD-190) the FUSE-T mount helper — `codex-vfs` (the transport-neutral Volume core + ShareSource over the netnode share through the gate and audit), `codex-mount-fuse` (the thin libfuse-t adapter, stub without FUSE-T), `codex mount` live (background helper, status, unmount), the live round-trip test"
status: "agreed"
defined_in: "37.7 remote filesystem access; 37.9 the network-resident home; 2-R100 §13 the transport-neutral mount architecture"
reason: "ORD-190 (T194) delivered; tests/MOUNT-EXIT.md; results docs/implementation/plans/MOUNT-FUSET-RESULTS.md"
refs: ["37.7", "37.9", "2-R100"]
---

ORD-190 delivered; `tests/MOUNT-EXIT.md` is the acceptance record, the account is
`docs/implementation/plans/MOUNT-FUSET-RESULTS.md`.

1. **`crates/codex-vfs` is the filesystem core and holds no FUSE types** (2-R100 §13.1). `Volume`
   (`getattr`, `readdir`, `read`, `write`, `flush`, `create`, `unlink`, `mkdir`, `rmdir`,
   `rename`, `truncate`, `statfs`, `read_only`) with `VfsError` carrying a POSIX errno and one
   typed gap (`Unsupported` → `E_UNSUPPORTED`, used for a directory rename, which the share
   model does not carry). `lookup` is folded into `getattr`; `xattr` is not carried
   (`getxattr` → `-ENOTSUP`). `share::ShareSource` serves one netnode share over the op-protocol
   client: reads `SHARE_GET` + `BLOB_GET` (block id verified, `share::root_of` checked against
   the entry hash, `share::decrypt` for confidential shares), writes `SHARE_PUT` of the manifest
   with the new entries and tombstones then `BLOB_PUT` of the `wanted` blocks — the same path
   `codex net share push` takes, so the peer's grant gate answers and every decision is appended
   to this node's `net/audit-out.jsonl` (`grants::append_detached`). A stale manifest is
   refreshed after 1 s or on a lookup miss.
2. **`crates/codex-mount-fuse` is a thin adapter.** Every libfuse type stays in
   `csrc/fuset_adapter.c` (libfuse 2.9, `FUSE_USE_VERSION 26`, as FUSE-T ships it; options
   `fsname=codex:<alias>`, `volname=codex <alias>`, `subtype=codex-<driver>`,
   `default_permissions`, `backend=nfs`, `ro` when read-only); `src/main.rs` exposes
   `codex_fs_*` callbacks over plain C values answered from the `Volume`. `build.rs` probes
   `fuse/fuse.h` and `libfuse-t.dylib` (env override, `/usr/local`, `/opt/homebrew`); absent,
   the binary is a stub that prints `E_MOUNT_NO_DRIVER` and exits 2. It is the workspace's only
   `unsafe_code = "allow"` and repeats the workspace lints in its own `Cargo.toml` (cargo refuses
   `lints.workspace = true` beside an override).
3. **The mount serves the peer's share**, named `--share` (default = the alias), rooted at
   `--prefix`. `codex mount <alias>[:<prefix>] [--mountpoint <dir>] [--share <name>] [--ro]
   [--json]` spawns the helper in the background (log `state/mounts/<alias>.log`), polls
   `/sbin/mount` (both the given and the canonicalised mountpoint: `/var` is `/private/var`) for
   up to 15 s, and records the helper pid. `codex mount status [--json]` reports platform,
   driver, candidates, `mounted`, and each mount with `mounted_now`. `codex unmount` sends
   SIGTERM (5 s), then SIGKILL (3 s), then `umount`; `codex home attach` mounts through the same
   `mount_via_plan` (share = the set name). `plan_for` now takes a `MountRequest` (nine
   parameters hit the workspace clippy `too_many_arguments`).
4. **The driver on this host is `fuse-t`** (probe: `fskit` helper absent, `/Library/Application
   Support/fuse-t` present); `E_MOUNT_NO_DRIVER` is no longer hit here. The preference order and
   the address layer are unchanged.
5. **A grant-denied write is refused but the syscall may not see the errno.** FUSE-T's NFS
   backend acknowledges a write before the FUSE flush; `flush` returns `-EACCES` to the FUSE
   layer but the kernel has already told the writer it succeeded. What holds and is asserted: the
   manifest never reaches the peer, the peer's share directory never gets the file, the outbound
   audit records `{"op":"SHARE_PUT","decision":"deny"}`, the refused buffer is dropped (the mount
   shows the peer's state again, no phantom file), and a readdir once the read grant is gone does
   surface `EACCES` to the syscall.
6. **AppleDouble side files stay local.** The macOS NFS client writes `._<name>` beside a file;
   `ShareSource` keeps `._*` in a shadow map (served, never listed, never pushed), so the share
   on the peer stays clean.
7. **The live test is `crates/codex-cli/tests/mount_live.rs`** —
   `live_mount_round_trips_through_fuse_t_and_a_grant_denied_write_fails` (two daemons on
   loopback, the round trip both ways, the denied write, status, unmount) runs where FUSE-T is
   installed and returns early elsewhere; two plain tests check the plan/driver branch and the
   helper's typed refusals. The order's "readable via `codex net get` / `codex net put`" is
   read against the real CLI: `net get` is the config store and `net put` the bundle verb; the
   share round trip is shown through the share holder's directory and `codex net share push`.
8. **Not in this order**: FSKit (2-R100 §10 Phase 3, `codex-mount-fskit`), a Linux fuse3 shim
   (the helper builds as the stub there), `xattr` (not carried).
9. **Two test-side fixes that the live driver forced.** (a) `crates/codex-cli/tests/m91b.rs`'s
   home-attach test assumed no driver (`state != "mounted"`) and never unmounted: with FUSE-T
   present `home attach` mounts for real and the temp-tree cleanup hung. It now accepts the
   mounted state (driver, mountpoint), asserts `detach` unmounts, and detaches at the end;
   `home attach` unmounts an earlier view before mounting a new one and `home detach` unmounts
   through `mount_cmd::unmount_mountpoint` (TERM → KILL → `umount`, registry row dropped).
   (b) `crates/codex-cli/tests/tui_wiring_a.rs`'s pty SIGKILL leg waited on `session show --json`
   every 25 ms (a fork storm that starved the TUI's journal writer under the suite load): the wait
   now polls the session file directly and re-sends Enter while the line sits in the prompt.
