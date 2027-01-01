# ORD-190 — T194: the FUSE-T mount helper — the live mount (Phase 1 of 2-R100)

status: queued · milestone: M9.1 follow-on (the mount gap, `E_MOUNT_NO_DRIVER` on this host) · refs: 2-R100 (the transport evaluation and recommendation), §37.7, §37.9; `crates/codex-cli/src/mount_cmd.rs` (the plan exists: `codex-mount-fuse --driver fuse-t|fuse3 --alias … --node … --addr … --prefix … --mountpoint …`); D297, D331

**Scope note:** FUSE-T 1.2.9 is installed on the host (`/usr/local/lib/libfuse-t.dylib`,
headers `/usr/local/include/fuse`, backends `/Library/Application Support/fuse-t`, packages
`org.fuse-t.core.1.2.9` / `org.fuse-t.fskit.1.2.9`). This order builds the missing helper and
closes the live-mount gap; it does not change the address layer or the driver preference
(`fskit → fuse-t` on macOS, `fuse3` on Linux). FSKit is Phase 3 (2-R100 §10) and not in scope.

## Goal

0. **Shape it transport-neutral from day one (2-R100 §13):** the filesystem operations live in a
   new **`crates/codex-vfs`** — a `Volume` trait (`getattr`, `lookup`, `readdir`, `read`, `write`,
   `create`, `unlink`, `mkdir`, `rmdir`, `rename`, `truncate`, `statfs`, optional `xattr`) and a
   `ShareSource` that serves a share over the netnode client through the grant gate and audit —
   **no FUSE types in it**. `codex-mount-fuse` is then a *thin adapter*: libfuse-t callbacks →
   `Volume` calls. The later FSKit module / NFS adapter / daemon (ORD-191) reuse the same core;
   nothing in this order is FUSE-T-specific except the adapter itself.
1. **`crates/codex-mount-fuse`** — the helper binary `mount_cmd.rs` already plans: takes
   `--driver fuse-t --alias <a> --node <id> --addr <addr> --prefix <p> --mountpoint <m>`, mounts
   through FUSE-T's libfuse ABI (`libfuse-t`), and serves the share over the existing netnode
   client (reads and writes through the grant gate and audit — the same path `codex net get/put`
   uses; a write without the grant → `EACCES`/`E_GRANT_DENIED` surfaced as a POSIX error).
   - Ops: `getattr`, `readdir`, `open`, `read`, `write`, `create`, `unlink`, `mkdir`, `rmdir`,
     `rename`, `truncate`, `statfs`, `xattr` (optional), `access` (if cheap).
   - Build: a `build.rs` probe for the FUSE-T headers/library on macOS; when absent (CI Linux,
     a Mac without FUSE-T) the binary builds as a stub that exits with the typed
     `E_MOUNT_NO_DRIVER` — the workspace stays buildable everywhere.
   - Mount options: the plan's (`fsname=codex:<alias>`, `volname=codex <alias>`,
     `subtype=codex-fuse-t`, `default_permissions`); `-o backend=nfs` default; `-o ro` when the
     share is read-only or the mount is `--ro`.
2. **`codex mount` / `codex home attach` live** — the driver probe now finds `fuse-t` on this
   host; `codex mount <alias> --mountpoint <dir>` mounts; `codex mount status` reports the
   driver and the mount; unmounting on exit (FUSE-T unmounts when the process dies) and
   `codex unmount`.
3. **The live test** — on this host: mount a local two-node share, write a file through the
   mount point and read it back through `codex net get`, and the reverse; a grant-denied write
   fails; unmount is clean. Evidence (commands + output) in `tests/MOUNT-EXIT.md`. In CI the
   live test is `#[ignore]`/skipped (no FUSE-T).
4. **Docs**: `docs/implementation/plans/MOUNT-FUSET-RESULTS.md`, record `D0337` (`status: agreed`,
   `defined_in` §37.7), `tests/MOUNT-EXIT.md`, `NEXT-STEPS.md`, and a note in 2-R100 §10 that
   Phase 1 landed.

## Scope (allowed paths)

`crates/codex-vfs/**` (new — the transport-neutral core), `crates/codex-mount-fuse/**` (new — the thin libfuse-t adapter), `crates/codex-cli/src/{mount_cmd.rs, home_cmd.rs, cli.rs, …}`,
`crates/codex-cli/tests/**`, `Cargo.toml` (workspace member), `docs/implementation/plans/MOUNT-FUSET-RESULTS.md`,
record `D0337`, `tests/MOUNT-EXIT.md`, `docs/implementation/plans/NEXT-STEPS.md`,
`docs/design/research/2-R100-macos-filesystem-transports.md` (§10 note only).

## Acceptance

1. The helper builds on macOS with FUSE-T present and builds (stub) where it is absent;
   `cargo test --workspace` green on both paths.
2. `codex mount <alias> --mountpoint <dir>` on this host → the mount is visible (`mount | grep
   codex`), a file written through the mount is readable via `codex net get`, and a file put via
   `codex net put` is readable through the mount; a write without the grant fails.
3. `codex unmount` / process exit leaves no mount; `codex mount status` reports driver `fuse-t`.
4. `cargo fmt --check`, `clippy --workspace --all-targets -- -D warnings`, `cargo test
   --workspace --no-fail-fast` green; exit doc; record D0337; `## ACK` / `## RESULT`; commit +
   push `main`.

Executor: **development** session (sequential, `main`); persona per `AGENTS.md`.

## ACK

Accepted 2026-12-31 (development session, `main`, sequential). Read: `AGENTS.md`, this order,
`2-R100` §10 + §13, §37.7 / §37.9, `mount_cmd.rs`, `home_cmd.rs`, `crates/codex-netnode/src/{share,
identity, state, catalog, server, grants,client}.rs`, `m90b.rs` / `m91b.rs` / `m90c.rs`.
Scope taken as written: `crates/codex-vfs/**` (new), `crates/codex-mount-fuse/**` (new),
`crates/codex-cli/src/{mount_cmd.rs, home_cmd.rs, cli.rs, main.rs, help.rs}`,
`crates/codex-cli/tests/**` (`mount_live.rs` new, `m91b.rs` driver-aware), `Cargo.toml` /
`Cargo.lock`, `MOUNT-FUSET-RESULTS.md`, record D0337, `tests/MOUNT-EXIT.md`, `NEXT-STEPS.md`,
2-R100 §10 note. Out of scope and untouched: the address layer, the driver preference, FSKit,
the Linux fuse3 shim, `data/`.

## RESULT

Delivered 2026-12-31 on `main` (not pushed — the researcher pushes). Account:
`docs/implementation/plans/MOUNT-FUSET-RESULTS.md`; acceptance: `tests/MOUNT-EXIT.md`; record:
`docs/implementation/records/dec/D0337-t194-fuse-t-mount-helper-codex-vfs-core-libfuse-t-adapter-live-mount.md`;
`NEXT-STEPS.md` entry; 2-R100 §10 note ("Landed (T194 / ORD-190)").

1. **`crates/codex-vfs` (new, transport-neutral, no FUSE types)** — `Volume` trait (`getattr`,
   `readdir`, `read`, `write`, `flush`, `create`, `unlink`, `mkdir`, `rmdir`, `rename`,
   `truncate`, `statfs`, `read_only`); `VfsError` with POSIX errno + `Unsupported`
   (`E_UNSUPPORTED`, a directory rename); `share::ShareSource` serving one netnode share over
   the op-protocol client (reads `SHARE_GET` + `BLOB_GET` with block id and root verification and
   `share::decrypt` for confidential shares; writes `SHARE_PUT` of the manifest with the new
   entries and tombstones, then `BLOB_PUT` of the `wanted` blocks) — through the peer's grant
   gate (`share.read`/`blob.read`/`share.write`/`blob.write`) with every decision appended to
   this node's `net/audit-out.jsonl`. AppleDouble `._*` side files are kept in a local shadow map
   (served, never listed, never pushed). A refused write drops the buffer (no phantom file).
2. **`crates/codex-mount-fuse` (new, thin adapter)** — `csrc/fuset_adapter.{c,h}` (libfuse 2.9 /
   `FUSE_USE_VERSION 26` as FUSE-T ships it, `backend=nfs`, `subtype=codex-<driver>`, `ro` when
   read-only or the share cannot publish; `getxattr` → `-ENOTSUP`), `src/main.rs` `codex_fs_*`
   callbacks over plain C values answered from the `Volume`, `build.rs` probe for `fuse/fuse.h` +
   `libfuse-t.dylib` (env override, `/usr/local`, `/opt/homebrew`) — absent: the stub prints
   `E_MOUNT_NO_DRIVER` and exits 2, so the workspace builds and tests everywhere. The crate is the
   workspace's only `unsafe_code = "allow"`.
3. **`codex mount` live** — `codex mount <alias>[:<prefix>] --mountpoint <dir> [--share <name>]
   [--ro] [--json]`: helper spawned in the background (log `state/mounts/<alias>.log`), poll of
   `/sbin/mount` (both the given and the canonicalised path) up to 15 s, helper pid recorded;
   `codex mount status [--json]` reports platform, driver (`fuse-t` here), candidates, `mounted`
   and each mount's `mounted_now`; `codex unmount` SIGTERM → SIGKILL → `umount`; `codex home
   attach` mounts through the same `mount_via_plan` (share = the set), `codex home detach` and a
   re-attach unmount the view (`mount_cmd::unmount_mountpoint`).
4. **The live test** — `crates/codex-cli/tests/mount_live.rs` (3 tests): the round trip on two
   loopback daemons (mount → read → write through the mount → alice's share dir; alice `net share
   push` → read through the mount), the grant-denied write (never lands; `SHARE_PUT deny` in the
   outbound audit; no phantom file; reads keep working), `mount status`, clean `unmount` (helper
   gone). Runs on a FUSE-T host, returns early elsewhere; a `Cleanup` guard unmounts on panic too,
   and each run leaves 0 mounts and 0 daemons. `m91b`'s home-attach test is now driver-aware
   (accepts a real mount and unmounts) — the suite hung on it once FUSE-T was really used.
   `m91b`, `m90c` and `mount_live` all pass in the workspace suite.
5. **Order wording vs the real CLI** — `codex net get` is the config-store verb and `codex net put`
   the bundle verb, neither reads share files; the round trip is shown through the share holder's
   directory and `codex net share push` (recorded in D337 item 7).
6. **A grant-denied write is refused but the syscall may return success**: FUSE-T's NFS backend
   acknowledges the write before the FUSE flush; the flush answers `-EACCES`, the peer never gets
   the manifest or the file, the audit records the deny (D337 item 5).
7. **Flake fixed in the same class**: `tui_wiring_a`'s pty SIGKILL leg failed twice inside the
   workspace suite (60 s wait on `session show`) while passing standalone; the wait now polls the
   journal file itself (no `session show` fork per tick) and re-sends Enter while the line sits in
   the prompt. 3/3 standalone and in the suite.
8. **Checks**: `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets --
   -D warnings` clean; `python3 tools/docs/build.py` → 913 records / 507 sections (D337 indexed);
   `cargo test --workspace --no-fail-fast --offline` → **1302 passed, 0 failed, 2 ignored**
   (ignored: `m9_bench`, `audit_append_cost`), run twice (run 3 and run 4 of this session; the two
   earlier runs failed only `tui_wiring_a`'s pty leg, which item 7 fixes).
9. **Carried**: FSKit (2-R100 §10 Phase 3 / ORD-193), a Linux fuse3 shim (the helper is the stub
   there), `xattr` (not carried), ORD-191 (`codex-mountd` + local RPC + conformance suite, the
   other sources).
10. **Commit** on `main` with explicit staged paths; not pushed (development-session protocol).
