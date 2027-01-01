# ORD-195 — T199: the engine split — `codexd`, the `codex-daemon` crate, the dependency guard, the protocol handshake

status: queued · milestone: M9.5 (process model, 2-R101) · refs: 2-R101 §2–§5; spec §6.2 (per-user daemon, round-14), §18.2 (the unit), §18.5 (the upgrade handoff); D21 (amended), D308, D309

**Placement (2-R101 §9.2):** `bin/codex` (the REPL + domains) and `bin/codex-workspace` are the
PATH names; `libexec/codex/` holds `codexd`, the adapters and `codex-elevated` (not on PATH; the
unit's command path is the libexec one).

**Scope note:** this order splits the binary and the dependency graph, not the semantics. The
code that runs the roles (the socket control RPC, the netnode serve, the model service, the mount
daemon, the scheduler, the arbiter) moves into `crates/codex-daemon` and the `codexd` binary;
the CLI keeps the local graph reads and the command surface and talks to the engine over the
socket.

## Goal

1. **`crates/codex-daemon`** — the engine runtime: the control socket server (the existing
   `daemon_cmd` request/reply), the lease arbiter, the scheduler (jobs/cron), the node serve
   (iroh/libp2p via `codex-netnode`), the model service (`codex-models` serve + embedder),
   the mount daemon role (`codex-vfs`/`codex-mountd` from ORD-190–191), the audit, the index
   (`codex-index`) — the same functions, moved; and the **mount adapters as hidden subcommands**
   of `codexd` (`codexd mount-fuse --driver fuse-t|fuse3 …` — the `codex-mount-fuse` crate's code
   moves here; `codex-mount-fuse` the binary is no longer installed), spawned as child processes by
   the engine. `codex-elevated` **stays a separate tiny binary** (setuid/sudoers; a setuid engine
   or front would be a surface — the reason is recorded in the record).
2. **The `codexd` binary** — `crates/codex-daemon` bin `codexd`: `codexd run` (the engine in the
   foreground, what the unit runs), `codexd status` (the existing shape), `--socket`, `--state`.
   `codex daemon run` keeps working as a compatibility entry that execs `codexd run` with the
   same args (or runs the same code path in-process when `codexd` is absent).
3. **The CLI becomes a client** — `crates/codex-cli` depends only on the front crates (clap,
   `codex-graph`, `codex-proto`, `codex-client`), the local read path and the command surface;
   the daemon-only dependencies (`codex-netnode`, `codex-models`, `codex-index`, `codex-jobs`,
   `codex-cron`, `codex-mount*`, `codex-tui`, `codex-secrets` if it is engine-only) leave its
   dependency tree. Where a CLI verb is daemon-backed (`net`, `models serve`, `mount`, `jobs`,
   `daemon`), it sends the request over the socket; no engine → typed `E_DAEMON_DOWN` with the
   hint (auto-spawn is ORD-197).
4. **`crates/codex-client`** — the client crate between them: the engine RPC client + the types
   of the request/reply contract, with the **protocol handshake** (`protocol` version; min/max
   supported; a mismatch is a typed error naming both versions and the upgrade command).
5. **The CI dependency guard** — a test/script that fails when `cargo tree -p codex-cli --edges
   normal` contains the daemon-only crates (`iroh`, `libp2p`, `ort`, `tantivy`, `ratatui`,
   `codex-netnode`, `codex-models`, `codex-index`, `codex-jobs`, `codex-cron`, `codex-tui`).
6. **Measure before/after** — the `codex` and `codexd` binary sizes (release profile) and the
   `codex get` cold-start p95 (the Annex I harness), recorded in `benches/RELEASE.md` (or the
   existing bench doc) with host/commit/date.
7. **Docs**: `docs/implementation/plans/ENGINE-SPLIT-RESULTS.md`, record `D0342`,
   `tests/ENGINE-SPLIT-EXIT.md`, `NEXT-STEPS.md`; 2-R101 §5 row updated; §18.2 note that the unit
   runs `codexd` (the command the unit sets stays `codex daemon run` until ORD-197, or switches
   here if the unit template is touched — record which).

## Scope (allowed paths)

`crates/codex-daemon/**` (new), `crates/codex-client/**` (new), `crates/codex-cli/**`,
`Cargo.toml`, `Cargo.lock`, `.github/workflows/ci.yml` (the guard), `benches/**`,
`docs/implementation/plans/ENGINE-SPLIT-RESULTS.md`, record `D0342`,
`tests/ENGINE-SPLIT-EXIT.md`, `docs/implementation/plans/NEXT-STEPS.md`,
`docs/design/research/2-R101-process-model-and-binary-decomposition.md` (§5 row only).

## Acceptance

1. `codexd run --socket <s> --state <d>` starts the engine (control RPC + the roles it owns) and
   `codex daemon status --json` talks to it; `codex daemon run` still works (execs `codexd`).
2. The CLI dependency tree no longer contains the daemon-only crates (the guard passes); `codex
   get`/`codex tree`/the local graph reads still work with no engine running.
3. A daemon-backed verb without an engine returns the typed `E_DAEMON_DOWN` with the hint; with
   the engine it behaves as today.
4. The protocol handshake: a mismatched version is a typed error naming both versions.
5. Before/after numbers recorded: binary sizes (release) for `codex` and `codexd`, and the
   `codex get` cold-start p95.
6. `cargo fmt --check`, `clippy --workspace --all-targets -- -D warnings`, `cargo test
   --workspace --no-fail-fast` green; exit doc; record D0342; `## ACK` / `## RESULT`; commit +
   push `main`.

Executor: **development** session (sequential, `main`); persona per `AGENTS.md`.

## ACK

## RESULT
