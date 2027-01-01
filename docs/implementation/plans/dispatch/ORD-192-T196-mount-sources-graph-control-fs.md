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

Accepted 2027-01-01 (development session, `main`, sequential). Read: `AGENTS.md`, this order,
`2-R100` §13.2 and §13.5, `crates/codex-vfs/**` (the T195 transport layer: `Volume`, `caps`,
`control`, `rpc`, `remote`, `conformance`, `mem`, `home`, `share`), `crates/codex-mountd/src/lib.rs`,
`crates/codex-cli/src/{mount_cmd.rs, home_cmd.rs, write.rs, addr.rs, literal.rs, cli.rs, main.rs}`,
`crates/codex-graph/src/{graph.rs, shell.rs, nix.rs, host.rs, resolver.rs}`,
`crates/codex-write/src/{lib.rs, state.rs, commit.rs}`, `crates/codex-journal/src/{catalog.rs,
writer.rs, store.rs}`, `crates/codex-ground/src/seed.rs`, `crates/codex-models/src/dir.rs`, and the
stores on disk (`data/claims/**`, `data/models/**`, `~/.local/state/codex/sessions`).
Scope taken as written: `crates/codex-vfs/**`, `crates/codex-mountd/**`,
`crates/codex-cli/src/**` + `crates/codex-cli/tests/**`, `Cargo.toml` / `Cargo.lock`, the docs
named in item 5 of the Goal, the 2-R100 §13.5 row, the ORD-192 file. Out of scope and untouched:
`crates/codex-graph/**` (so no `mounts.<alias>` domain — the spec book stands in), FSKit
(ORD-193), the 9p adapter (ORD-194), the adapter bake-off, `data/` (read only, never written),
the engine split. One cross-crate move: `addr.rs` and `literal.rs` moved from `codex-cli` to
`codex-vfs` (the CLI keeps re-export shims) — the write path must resolve the same address and
parse the same literal as `codex set`, and `codex-vfs` cannot depend on the CLI.

## RESULT

Delivered 2027-01-01; `tests/MOUNT-SOURCES-EXIT.md` is the acceptance record, the account is
`docs/implementation/plans/MOUNT-SOURCES-RESULTS.md`, record D339.

1. **`MountSpec`** (`codex-vfs::spec`): `{source, alias, prefix, read_only, grant, mountpoint?,
   audit_tag}`, `.writable()` = grant `codex-set`, `fsname()` `codex:<source>`, JSON round-trip,
   the spec book `<state>/mountd/specs.json` (key `source:alias:prefix`, replaced, sorted);
   `codex mount --source …` records the spec, the mount record and `mount status --json` carry it.
2. **The `graph` source** (`codex-vfs::graph`): the host graph rooted at a domain (or the whole
   graph), containers as directories, every cell with `<name>@value` (JSON — the §7.2 literal
   form), `@type`, `@kind`, `@desc`; percent-encoded segments; lookup by name then the
   `children()` walk (so unenumerated levels — `config` files, `shell.fish.*` — resolve).
3. **The write path is the gate** (`codex-vfs::gate`): a `--rw` `@value` write is `codex set` —
   `plan_write` (§24.8 refusals, W1–W7) then `commit_plan` (lock, snapshot, epoch, history line
   agent `codex-mountd[<audit_tag>]`, one re-plan on `E_CONFLICT`). Read-only by default (`--ro`);
   `EINVAL` on a bad literal, `EACCES` on a gate refusal, `EROFS` on a facet / a non-set cell /
   a read-only volume, the gate's `E_NOT_FOUND` (a new fish key — M1 creation unsupported).
   **The writable view is the `config` domain**: a `codex set` address is
   `config."<file>".<path>` and the graph's `config` domain cells are exactly that; the graph's
   `shell` domain spells `shell.config.<part>`, not a set address, so a write there is `EROFS`
   like every other non-set domain (nothing invented).
4. **The read-only sources** on a `RoTree` (`codex-vfs::ro`): `sessions` (one `<id>.session` per
   journal, the card first), `seed` (`version`, `built`, `refreshed`, `types.json`,
   `rules.json`), `models` (store files + `<file>.provenance.json`: name, path, store, size,
   mtime, sha256 from a `.sha256` sidecar when present — no hashing at mount), `claims` (the
   JSONL shards; `claims.db*` not presented); every mutation `EROFS`.
5. **Capabilities**: `Capabilities::source()` (= `share()`), reported by `mount status --json`
   per volume and per mount; `run_read_only` asserts `E_UNSUPPORTED` for xattr.
6. **`codex-mountd`** opens `Source::{Graph, Sessions, Seed, Models, Claims}` (roots from
   `--root` or `CODEX_SESSION_DIR` / `CODEX_MODEL_DIR` / `CODEX_CLAIMS_DIR`; sessions default
   `<state>/sessions`); serde-defaulted variants, old `volumes.json` still loads.
7. **Conformance**: `conformance::run_read_only` (root dir, sample read-back with offset/EOF/
   lookup, listing, error taxonomy, every mutation `EROFS`, xattr, statfs); `tests/sources.rs`
   6/6 over seed, models, claims, sessions and the graph view.
8. **`codex mount --source <name>`** (`--domain`, `--root`, `--rw`; `--rw`/`--ro` exclusive): no
   `--node`/`--addr` in the plan, `fsname`/`volname` carry the source (`codex:graph`), record and
   status carry `source`, `prefix`, `read_only`, `capabilities`.
9. **`addr.rs` + `literal.rs` moved to `codex-vfs`** (CLI shims): one resolver, one literal
   parser for `codex set` and the mount write path.
10. **Live evidence**: `codex mount --source graph --domain config --rw` → `fsname codex:graph`,
    `fuse-t:/codex graph on … (nfs, nodev, nosuid)`; read `GREETING@value` `["old"]`; write
    `["new"]` → the fish file `set -gx GREETING new`, history line `"agent":"codex-mountd[mount:
    graph]"`, `"op":"set"`, `"epoch":1`; the four read-only sources mounted, `ls`/`cat`-checked
    against their stores, `mount status --json` 4 volumes with source + capabilities, clean
    unmount (`volumes: []`, 0 mounts, mountd stopped, no runtime dir).
11. **Checks**: `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets --
    -D warnings` clean; `python3 tools/docs/build.py` rebuilt (D339, the results and exit docs
    indexed); `cargo test --workspace --no-fail-fast --offline` → **1342 passed, 0 failed, 2
    ignored** (216 binaries), exit 0.
12. **Carried**: the `mounts.<alias>` graph domain (needs `codex-graph`); the runtime dir is
    still `/tmp/codex-mountd-<hash>` (the spec's canonical runtime dir, commit 6883986, later
    order); the FUSE-T NFS front-end pads reads to the cached size after a shorter write; fish
    key creation stays the gate's `E_NOT_FOUND` (M1). Commit on `main` with explicit paths; **not
    pushed** (a push is the researcher's; the acceptance text says `commit + push main`).
