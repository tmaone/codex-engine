# MOUNT-FUSET-RESULTS — the FUSE-T mount helper, the live mount (T194 / ORD-190)

Date: 2026-12-31 · Order: ORD-190 (T194) · Record: D337 · Exit: `tests/MOUNT-EXIT.md`
Host: macOS 27.3.1 arm64 (Apple M1), rustc 1.101.0; FUSE-T 1.2.9 installed
(`/usr/local/lib/libfuse-t.dylib`, `/usr/local/include/fuse`, packages
`org.fuse-t.core.1.2.9` / `org.fuse-t.fskit.1.2.9`).

## What landed

1. **`crates/codex-vfs` — the transport-neutral filesystem core (2-R100 §13.1).** A `Volume`
   trait in `src/lib.rs` — `getattr`, `readdir`, `read`, `write`, `flush`, `create`, `unlink`,
   `mkdir`, `rmdir`, `rename`, `truncate`, `statfs`, `read_only` — with `VfsError` carrying the
   POSIX errno (`errno()`) and one typed gap, `VfsError::Unsupported` (`E_UNSUPPORTED`) for
   operations the share model does not carry (a directory rename). `src/share.rs` is the
   `ShareSource`: it serves one netnode share over the op-protocol client.
   - **Reads**: `SHARE_GET` for the manifest (re-fetched when a lookup misses and refreshed after
     `REFRESH_WINDOW_SECS = 1 s`), `BLOB_GET` per block with `share::block_id` verification and
     `share::decrypt` for confidential shares, `share::root_of` checked against the entry hash.
   - **Writes**: the manifest with the new entries and tombstones goes to the peer (`SHARE_PUT`,
     epoch + 1), the peer answers `wanted`, those blocks are sent (`BLOB_PUT`, encrypted when the
     share is confidential). Every call is the same path `codex net share push` uses, so the
     peer's grant gate decides (`share.read`/`blob.read` for reads, `share.write`/`blob.write`
     for writes) and every decision is appended to this node's outbound audit log
     (`net/audit-out.jsonl`, `grants::append_detached`).
   - **No FUSE types**: nothing in `codex-vfs` names a driver, a mount, or a kernel call.
2. **`crates/codex-mount-fuse` — the thin libfuse-t adapter.** `csrc/fuset_adapter.c` (with
   `fuset_adapter.h`) holds every libfuse type: libfuse 2.9 as FUSE-T ships it
   (`FUSE_USE_VERSION 26`, `_FILE_OFFSET_BITS 64`), the `fuse_operations` table and
   `fuse_main_real` in the foreground (`-f`), options `fsname=codex:<alias>`,
   `volname=codex <alias>`, `subtype=codex-<driver>`, `default_permissions`, `backend=nfs`, and
   `ro` when the mount is read-only or the share cannot publish (mirror / downstream / read).
   `src/main.rs` exposes `codex_fs_*` callbacks that take plain C values and answer from the
   `Volume`. `build.rs` probes `fuse/fuse.h` + `libfuse-t.dylib` (`FUSE_T_INCLUDE` /
   `FUSE_T_LIB`, then `/usr/local`, then `/opt/homebrew`); when they are absent (CI Linux, a Mac
   without FUSE-T) the shim is not compiled and the binary is a stub that prints
   `E_MOUNT_NO_DRIVER` and exits 2 — the workspace stays buildable everywhere. This crate is the
   workspace's only `unsafe_code = "allow"`, and it spells its lints out in its own `Cargo.toml`
   because cargo refuses `lints.workspace = true` beside an override.
   - Ops carried: `getattr`, `readdir`, `open`, `read`, `write`, `flush`, `release`, `fsync`,
     `create`, `unlink`, `mkdir`, `rmdir`, `rename`, `truncate`, `statfs`, `access`; `getxattr`
     answers `-ENOTSUP` (the share model carries no extended attributes).
3. **`codex mount` live.** `codex mount <alias>[:<prefix>] --mountpoint <dir> [--share <name>]
   [--ro] [--json]` (the positional mountpoint still works; `--mountpoint` is the second
   spelling). The share name is `--share`, default = the alias; `--prefix` is the subpath of the
   share the mount shows. The helper is spawned in the background (stdout/stderr →
   `state/mounts/<alias>.log`); the command polls `/sbin/mount` until the mountpoint appears
   (canonicalised: `/var` is `/private/var`), records the helper pid in `state/mounts.json`, and
   reports `mounted`. `codex mount status [--json]` reports the platform, the driver (`fuse-t`
   on this host's probe: `fskit` absent, `fuse-t` present), the candidate list, `mounted`, and
   every mount with `mounted_now`. `codex unmount <mountpoint|alias>`: SIGTERM (5 s) → SIGKILL
   (3 s) → `umount` fallback; FUSE-T unmounts when the helper dies. `codex home attach` mounts
   through the same `mount_via_plan` (share = the set name).
4. **The live test** — `crates/codex-cli/tests/mount_live.rs`:

   | test | what it does | host with FUSE-T | CI without |
   |---|---|---|---|
   | `live_mount_round_trips_through_fuse_t_and_a_grant_denied_write_fails` | two daemons (alice the share holder, bob the mounter), a `sync`/`private` share `proj`; mount `a` → `proj`; read `notes.txt`; write `from-mount.txt` through the mount (alice's share directory receives it, no AppleDouble file); alice writes `from-peer.txt` and pushes it (`net share push proj --to bob`), bob's mount reads it; a write after the write grants are revoked never lands, bob's outbound audit records `SHARE_PUT deny`, reads still work and no phantom file stays in the mount; `mount status` reports driver `fuse-t` and `mounted_now`; `unmount` leaves no mount, the helper exits, `mounted` is false | runs | returns early (skipped) |
   | `mount_plan_names_the_helper_the_share_and_the_driver` | the plan carries `--driver/--alias/--node/--addr/--share/--prefix/--mountpoint/--ro`, `options` has `subtype=codex-fuse-t`; without a driver: `driver: null`, `available: false` and `E_MOUNT_NO_DRIVER` from a live mount | runs | asserts the no-driver branch |
   | `the_helper_without_a_state_dir_is_a_typed_error` | the helper with no node key: `no node key in the state directory` (or `E_MOUNT_NO_DRIVER` on a stub build) | runs | asserts the stub branch |

## Facts found live (and the decisions they led to)

1. **The grant-denied write surfaces as a lost write, not as an errno.** FUSE-T's NFS backend
   acknowledges a write before the FUSE `flush`/`release`; the `flush` returns `-EACCES` to the
   FUSE layer (the gate said `E_GRANT_DENIED`), but the kernel has already told the writer
   `write()` succeeded. What holds: the refused manifest never reaches the peer, the peer never
   writes the file, the outbound audit records `{"op":"SHARE_PUT","decision":"deny"}`, and the
   volume drops the refused buffer so the mount shows the peer's state again (no phantom file).
   A readdir after the read grant is also removed does surface `EACCES` to the syscall
   (`ls` → Permission denied). Recorded in D337 item 5.
2. **AppleDouble side files.** The macOS NFS client writes `._<name>` beside a file written
   through the mount. `ShareSource` keeps any `._*` path in a local shadow map: served
   (`getattr`/`read`/`write`, `unlink`), never listed by `readdir`, never pushed — the share
   stays clean (`._` never appears on the peer).
3. **Read-only mounts.** `--ro`, or a manifest that says `mirror`, `mode: downstream` or
   `mode: read`, sets `ro` in the libfuse options; `ShareSource` refuses `write`, `create`,
   `unlink`, `mkdir`, `rmdir`, `rename`, `truncate` with `VfsError::ReadOnly` (`EROFS`) and the
   adapter also returns `-EROFS` for a write-mode `open` and `-EACCES` for `W_OK` `access`.
4. **Mount-table paths.** `/sbin/mount` shows the resolved path (`/private/var/...`), so
   `is_mounted` checks both the given and the canonicalised mountpoint.
5. **Directory rename** is not carried by the share model: `ShareSource::rename` on a directory
   is `VfsError::Unsupported` (POSIX `ENOTSUP`, typed `E_UNSUPPORTED`).

## Where the order's wording is narrower than the CLI

The order says "a file written through the mount is readable via `codex net get`" and "a file
put via `codex net put` is readable through the mount". The real surfaces: `codex net get` and
`codex net put` are the **config store** verb (`net get <alias> <path>`) and the **bundle**
verb (`net put --to <alias> --dir <dir> --entry <file>`), not share files. The share round trip
is shown the way the share machinery offers it: the mounted write lands in the share holder's
share directory (and its manifest carries it), the reverse is `codex net share push <name> --to
<alias>` from the holder and the file appears through the mount. The address layer
(`node.<alias>.share.<name>.files.<relpath>`) is unchanged by this order.

## Not in this order (carried)

- **FSKit** (2-R100 §10 Phase 3, `codex-mount-fskit`): signing, the appex, the bridge daemon. The
  `Volume` core is what it will call.
- **Linux `fuse3`**: the adapter compiles its shim only with FUSE-T; on Linux the helper builds
  as the stub. The shim's libfuse calls are 2.9/26-shaped; a fuse3 header variant is future work.
- **`xattr`**: not carried by the share model (`getxattr` → `ENOTSUP`).
- **The address layer, the driver preference** (`fskit → fuse-t` on macOS, `fuse3` on Linux),
  and the workspace set model are untouched.

## Live evidence

See `tests/MOUNT-EXIT.md` for the commands and their output.

**Sign-off (2026-12-31).** Verified by the researcher after the watchdog-killed first pass was
resumed: fmt clean, clippy `-D warnings` clean, `cargo test --workspace --no-fail-fast` **1302
passed / 0 failed** (1295 + 7 net), no mount left behind (`codex-mounts` in `mount` = 0),
`tests/MOUNT-EXIT.md` rows 1–4 PASS. Recorded caveat: FUSE-T's NFS backend acknowledges a write
before the FUSE flush, so a grant-denied write is refused (audited, no phantom file) but the
syscall can still report success — kept in D0337. Commit `83cc062`. Closed; next is ORD-191
(`codex-mountd`, the RPC, the conformance suite).
