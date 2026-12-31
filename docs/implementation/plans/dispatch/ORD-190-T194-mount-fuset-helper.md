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

## RESULT
