# ORD-191 — T195: `codex-mountd` — the mount daemon, the local RPC, the capability model and the conformance suite

status: queued · milestone: M9.1 follow-on (the transport-neutral mount, 2-R100 §13) · refs: 2-R100 §13; §37.7, §37.9; ORD-190 (the `codex-vfs` core and the FUSE-T adapter this builds on)

**Scope note:** the semantics stay in `codex-vfs`; the transports become thin. No FSKit in this
order (ORD-193, needs the paid account).

## Goal

1. **`codex-mountd`** — a per-user daemon (a role of the codex daemon or its own binary) that owns
   the **volume set**: mounts on `home attach` / `mount`, unmounts on detach, restores on start,
   one local RPC endpoint per volume (Unix socket; length-delimited frames, versioned). The
   daemon does the FS work through `codex-vfs` + the netnode client + the gate + the audit.
2. **The RPC** — the transport-neutral op set (lookup, getattr, readdir, read, write, create,
   unlink, mkdir, rmdir, rename, truncate, statfs, xattr-optional) over the local socket;
   `codex-mount-fuse` becomes a **thin RPC client** (libfuse-t callbacks → RPC), so the FUSE
   helper no longer contains semantics.
3. **The capability model** — each adapter declares what its transport carries (xattr, symlinks,
   locks, notifications, case sensitivity); an op the transport cannot carry is a typed
   `E_UNSUPPORTED` at that adapter, never a silent difference.
4. **The conformance suite** — one test suite (`crates/codex-vfs/tests/conformance.rs` or
   `codex-cli/tests`) run against **every adapter** on a fixture volume: the same file ops, the
   same gate refusals, the same audit lines; a missing capability is asserted as
   `E_UNSUPPORTED` for that adapter. It must run against the FUSE-T adapter on this host and in
   the unit tests against an in-memory transport.
5. **The `home` source** — the workspace set as a volume (the `home attach` path), alongside the
   `share` source.
6. **Docs**: `docs/implementation/plans/MOUNT-CORE-RESULTS.md`, record `D0338`, `tests/MOUNT-CORE-EXIT.md`,
   `NEXT-STEPS.md`.

## Scope (allowed paths)

`crates/codex-vfs/**`, `crates/codex-mountd/**` (new), `crates/codex-mount-fuse/**`,
`crates/codex-cli/src/{mount_cmd.rs, home_cmd.rs, daemon_cmd.rs, …}`, `crates/codex-cli/tests/**`,
`Cargo.toml`, `docs/implementation/plans/MOUNT-CORE-RESULTS.md`, record `D0338`,
`tests/MOUNT-CORE-EXIT.md`, `docs/implementation/plans/NEXT-STEPS.md`.

## Acceptance

1. `codex mount <alias> --mountpoint <dir>` works through `codex-mountd` + the thin FUSE adapter
   on this host (the live test from ORD-190 still passes, now over RPC).
2. The RPC op set is complete for the share + home sources; a client library in `codex-vfs` is
   used by the adapter.
3. The capability model: an adapter's declared capability set is reported by `codex mount
   status --json`; an unsupported op returns `E_UNSUPPORTED` on that adapter.
4. The conformance suite runs green against the in-memory transport in CI and against the FUSE-T
   adapter on this host (recorded in the exit doc).
5. `cargo fmt --check`, `clippy --workspace --all-targets -- -D warnings`, `cargo test
   --workspace --no-fail-fast` green; exit doc; record D0338; `## ACK` / `## RESULT`; commit +
   push `main`.

Executor: **development** session (sequential, `main`); persona per `AGENTS.md`.

## ACK

## RESULT
