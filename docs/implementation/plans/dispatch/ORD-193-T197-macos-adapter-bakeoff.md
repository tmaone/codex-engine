# ORD-193 — T197: the macOS adapter bake-off — FUSE-T (nfs, fskit), `fuser` + macFUSE FSKit, `fuser` macos-nfs

status: queued · milestone: M9.1 follow-on (2-R100 §14.3; the transport strategy without an Apple account) · refs: 2-R100 §13–§14; ORD-190 (`codex-vfs`, the thin FUSE-T adapter), ORD-191 (`codex-mountd`, the capability model, the conformance suite)

**Scope note:** a *measurement and selection* order: four macOS adapters over the same
`codex-vfs` core, measured with the M9 bench harness; the default is chosen by what the host
provides; nothing is rewritten because the semantics are already transport-neutral. No Apple
Developer account is involved.

Host prerequisites (present 2026-12-31): FUSE-T 1.2.9 (extension enabled), macFUSE 5.5+ enabled.

## Goal

1. **Four adapters, one core.** Add the adapters behind `codex mountd`/`codex-vfs`:
   - `fuse-t` `backend=nfs` (ORD-190's) and `fuse-t` `backend=fskit` (a mount option; FUSE-T's
     own FSKit module — the "FSKit proxy");
   - `fuser` 0.21 with the macFUSE 5.5 **FSKit backend** (a `fuser::Filesystem` adapter over the
     same `Volume`/RPC);
   - `fuser` `experimental-macos-nfs` (no third party; no xattrs → `E_UNSUPPORTED` on that
     adapter).
   The driver probe in `mount_cmd.rs` picks the default from what is present, in an order the
   measurement sets; `codex mount status --json` names the adapter and its capability set.
2. **The bake-off numbers** — the same fixture volume and the same suite on every adapter:
   traversal of N files/dirs, small-file read, large-file read throughput, write create/append,
   metadata ops (stat/rename/unlink), attribute-cache behaviour under `find`, the mount time and
   the clean unmount. Numbers into `benches/M9.md` with host/commit/date and the caveats (load,
   caches), and a short verdict table.
3. **The capability matrix** — per adapter: xattr, symlinks, locks, notifications, rename
   semantics — expressed through the capability model (ORD-191), with the conformance suite run
   against each adapter on this host (recorded).
4. **The licence notes** — FUSE-T (free non-commercial, not bundled by us), macFUSE/fuser (MIT +
   BSD, no question): recorded so a future distribution decision is informed.
5. **Docs**: `docs/implementation/plans/MOUNT-ADAPTERS-RESULTS.md`, record `D0340`, `tests/MOUNT-ADAPTERS-EXIT.md`, `NEXT-STEPS.md`; 2-R100 §14.4 table updated.

## Scope (allowed paths)

`crates/codex-vfs/**`, `crates/codex-mountd/**`, `crates/codex-mount-fuse/**`,
`crates/codex-mount-fuser/**` (new if it is a separate binary), `crates/codex-cli/src/{mount_cmd.rs, …}`,
`crates/codex-cli/tests/**`, `benches/M9.md`, `docs/implementation/plans/MOUNT-ADAPTERS-RESULTS.md`,
record, `tests/MOUNT-ADAPTERS-EXIT.md`, `docs/implementation/plans/NEXT-STEPS.md`,
`docs/design/research/2-R100-macos-filesystem-transports.md` (§14.4 table only).

## Acceptance

1. Each present adapter mounts the fixture volume on this host and passes the conformance suite
   (or reports the capability as `E_UNSUPPORTED` where the transport cannot carry it).
2. The bake-off table in `benches/M9.md`: numbers per adapter, host/commit/date, caveats, and a
   verdict naming the default order (and why).
3. `codex mount status --json` names the adapter and its capabilities; a host with only some
   adapters installs picks the first present.
4. `cargo fmt --check`, `clippy --workspace --all-targets -- -D warnings`, `cargo test
   --workspace --no-fail-fast` green; exit doc; record; `## ACK` / `## RESULT`; commit + push
   `main`.

Executor: **development** session (sequential, `main`); persona per `AGENTS.md`.

## ACK

## RESULT
