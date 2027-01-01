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

T199 (ORD-195) acknowledged and delivered as a **first cut** — scope split at the start, the
remainder carried (below). Measured before starting: `codex-cli` is 27,096 lines / 43 modules;
`cargo tree -p codex-cli --edges normal` is 1,831 lines and contains iroh ×9, libp2p ×56, ort ×1,
ratatui ×8, codex-cron ×1, codex-index ×2, codex-jobs ×3, codex-models ×4, codex-netnode ×2,
codex-tui ×1; the daemon-verb modules are ≈13,400 lines; 63 of 64 CLI test files run the `codex`
binary and 53 of them exercise a daemon-backed verb (no engine). The guard (acceptance 2) cannot go
green before those verbs move, and the fixture migration is ORD-196's subject ("the surfaces on
`codex-client`"), so this run delivered the engine and the client contract and carried the verb
move, the guard and the mount adapters to T199-B. Mode: Principal Rust Architect.

## RESULT

Delivered (see `docs/implementation/plans/ENGINE-SPLIT-RESULTS.md`, D342,
`tests/ENGINE-SPLIT-EXIT.md`):

1. `crates/codex-daemon` (bin `codexd`) — the engine runtime moved out of `codex-cli`:
   `engine::run_daemon`, the control socket server (the existing ops + `hello`), the lease
   arbiter, the work/journal seam, the session journal stream, the vault slot, the cron thread,
   the single-instance lock, `spawn_detached`; `codexd run [--socket] [--state-dir] [--adopt]
   [--detach]`, `codexd status [--json]`, `codexd --version`. **PASS** — `codex daemon status
   --json` talks to `codexd run`, its pid is the engine's; `codex daemon run` execs `codexd run`
   with the same args (`crates/codex-cli/tests/engine_split.rs::daemon_run_execs_the_engine_and_the_socket_answers`,
   `crates/codex-daemon/tests/engine_handshake.rs::the_engine_answers_the_handshake_and_the_control_ops`).
2. `crates/codex-client` — the protocol handshake (`PROTOCOL_VERSION/MIN/MAX = 1`, `hello`), the
   RPC client (`Client`, handshake in `connect`, reconnect once), the typed errors (`Down` →
   `E_DAEMON_DOWN` + `codex daemon run` hint, `Protocol` → `E_PROTOCOL_MISMATCH` naming both
   versions + `codex daemon upgrade` hint), the shared state-file contract (`state`).
   **PASS** — `crates/codex-client/tests/handshake.rs` (7): matching, out-of-range engine, engine
   older than protocol 1 (`E_NOT_FOUND` → "engine protocol unknown"), refused handshake, missing
   socket; `crates/codex-cli/tests/engine_split.rs::a_mismatched_engine_is_a_typed_protocol_error_naming_both_versions`
   (through `codex daemon lease`).
3. The CLI speaks the handshake on its socket calls (`daemon lease`, `vault.get`); `codex daemon
   run` without the engine binary is the typed `E_DAEMON_DOWN` with the hint.
   **PASS** — `engine_split.rs::daemon_run_without_the_engine_binary_is_daemon_down_with_the_hint`.
4. The dependency guard (acceptance 2) is **NOT met in this cut**: the verbs still live in
   `codex-cli`, so its tree still contains the daemon-only crates (iroh, libp2p, ort, ratatui,
   codex-netnode/models/index/jobs/cron/tui); the guard is carried with the verb move. `codex
   get`/`codex tree`/local graph reads still work with no engine (suite green).
5. Numbers (release, M1, 2027-01-01; before = e640e2c built from f44481f): `codex` 81,604,224 →
   81,324,192 B; `codexd` 3,567,440 B; `codex get` worst single-cell median 61.5 → 61.6 ms, p95
   `env.PATH --json` 64.9 → 72.3 ms (all PASS ≤ 80 ms). Flat — the dep tree is unchanged.
   **PASS (recorded)**.
6. Gates: `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets --offline
   -- -D warnings` exit 0; `cargo test --workspace --no-fail-fast --offline` **1363 passed, 0
   failed, 3 ignored** (exit 0, `t199-suite3.log`); `python3 tools/docs/build.py` see the exit doc.
   Commit on `main` (not pushed — the researcher pushes).
7. Also fixed while there: `handle_client` now clears the nonblocking flag copied by `accept`
   (the read timeout is what bounds an idle connection — a connection previously served a single
   request); `service_cmd::spawn_upgrade_daemon` spawns `codexd run --adopt` when the recorded
   binary is the engine; `upgrade_cli` expects the engine binary as `prev_binary`.
8. Carried (T199-B / ORD-196): the 18 daemon-verb modules → `codex-daemon` + CLI forwards with
   typed `E_DAEMON_DOWN`; the CI dependency guard; the 53 daemon-verb CLI test fixtures get an
   engine; the mount adapters as `codexd` hidden subcommands (`codex-elevated` stays separate);
   the engine hosts netnode serve, models serve, mountd, index, audit; ORD-197 switches the unit
   to the libexec `codexd` path (today's unit command `daemon run` is unchanged and works).


**Sign-off (researcher, 2026-12-31).** Pass 1 verified: fmt clean, clippy `-D warnings` clean,
1363 passed / 0 failed; `codex-daemon`/`codexd` + `codex-client` + the versioned handshake + the
`daemon run` exec landed (`75e2d99`); D0342. Not met and carried to **ORD-200** (T204): the
dependency guard (the daemon-verb modules still in `codex-cli`), `E_DAEMON_DOWN` on all
daemon-backed verbs, the mount adapters as `codexd` subcommands. Pass 2 (the same session) stopped
after measuring without changing code — the guard needs the exec hand-off design recorded in
ORD-200.
