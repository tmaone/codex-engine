# ORD-192 — T196: the mountable sources — graph (the control filesystem), sessions, seed, models, claims; `MountSpec` in the graph

status: queued · milestone: M9.1 follow-on (the unlocks of 2-R100 §13.2) · refs: 2-R100 §13.2; §37.7; §37.9; ORD-191 (the daemon, the RPC, the capability model)

**Scope note:** read-only sources first; the `graph` source's write path is the gate
(`codex set` semantics) — no new privilege, no bypass of the gate or the audit.

## Goal

1. **`MountSpec`** — a mount is declared as a spec in the graph/config: `{source, alias, prefix,
   read_only, grant, mountpoint?, audit_tag}`; `codex mount --source graph --domain env` and
   `codex mount --source sessions|seed|models|claims` create the volume through `codex-mountd`.
   The volume name/`fsname` carries the source (`codex:graph`, `codex:sessions`, …).
2. **The `graph` source — the control filesystem.** The graph as a directory tree:
   `<domain>/<name>@<facet>` as files (value as JSON/text); **a write to a value file is a
   `codex set` through the gate and the audit** — a refused set is `EACCES`/`EINVAL`; a write to
   a read-only facet/cell is `EROFS`; the same rules as the address layer, nothing bypassed.
   Read-only mode (`--ro`) is the default for `graph`; `--rw` opts into the gate-written path.
3. **The read-only sources** — `sessions` (the session journals: the card as the first line,
   one file per session), `seed` (the seed pack: types/schema/rules), `models` (the model store
   with the provenance JSON next to the weights), `claims` (the claim ledger as JSONL shards).
   Each is a `codex-vfs` source over the existing store; each mounts read-only.
4. **Capability reporting** — the sources' capability sets (xattr: no; symlinks: as supported;
   locks: no) reported through the same model as ORD-191; the conformance suite extended to the
   new sources.
5. **Docs**: `docs/implementation/plans/MOUNT-SOURCES-RESULTS.md`, record `D0339`,
   `tests/MOUNT-SOURCES-EXIT.md`, `NEXT-STEPS.md`; 2-R100 §13.5 row updated.

## Scope (allowed paths)

`crates/codex-vfs/**`, `crates/codex-mountd/**`, `crates/codex-cli/src/{mount_cmd.rs, …}`,
`crates/codex-cli/tests/**`, `docs/implementation/plans/MOUNT-SOURCES-RESULTS.md`, record `D0339`,
`tests/MOUNT-SOURCES-EXIT.md`, `docs/implementation/plans/NEXT-STEPS.md`,
`docs/design/research/2-R100-macos-filesystem-transports.md` (§13.5 row only).

## Acceptance

1. `codex mount --source graph --domain <d> --mountpoint <dir>` mounts a graph view; reading a
   value file returns the cell's value; writing a value file changes the cell through the gate
   and the audit (and a refused write fails); a read-only facet write is `EROFS`.
2. `sessions`, `seed`, `models`, `claims` sources mount read-only and their files match the
   stores (`ls`, `cat` spot-checks in the exit doc).
3. `MountSpec` round-trips in the graph/config; `codex mount status --json` lists the source and
   capabilities per volume.
4. The conformance suite covers the new sources (in-memory transport in CI).
5. `cargo fmt --check`, `clippy --workspace --all-targets -- -D warnings`, `cargo test
   --workspace --no-fail-fast` green; exit doc; record D0339; `## ACK` / `## RESULT`; commit +
   push `main`.

Executor: **development** session (sequential, `main`); persona per `AGENTS.md`.

## ACK

## RESULT
