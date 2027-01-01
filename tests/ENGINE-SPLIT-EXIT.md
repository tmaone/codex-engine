# ENGINE-SPLIT-EXIT — the engine split, first cut: `codex-daemon` (`codexd`), `codex-client`, the protocol handshake (T199 / ORD-195)

Date: 2027-01-01 · Order: ORD-195 · Record: D342 ·
Results: `docs/implementation/plans/ENGINE-SPLIT-RESULTS.md` ·
Numbers: `benches/RELEASE.md` § T199 ·
Host: Apple M1 (arm64), macOS 27.3.1, rustc 1.101.0.

**Verdict: a first cut.** The engine runtime, the `codexd` binary and the client contract with the
protocol handshake are delivered and tested; the verb move, the dependency guard and the mount
adapters are carried (the order was split at the start — ORD-195 `## ACK`).

## Acceptance rows

| # | Criterion | Verdict | Evidence |
|---|---|---|---|
| 1 | `codexd run --socket <s> --state <d>` starts the engine (the control RPC + the roles it owns) and `codex daemon status --json` talks to it; `codex daemon run` still works (execs `codexd`) | **PASS** | `crates/codex-daemon/tests/engine_handshake.rs` (2 passed): `codexd run --socket --state-dir` (the binary via `CARGO_BIN_EXE_codexd`) serves `hello`, `ping` (pid = the child's pid), `status`, `lease.acquire`/`lease.release`/`lease.list` over `codex_client::Client`; `codexd status --json` reports the same pid; a raw client speaking protocol 99 gets `E_PROTOCOL_MISMATCH` with `client` 99 and `engine`/`min`/`max` 1. `crates/codex-cli/tests/engine_split.rs::daemon_run_execs_the_engine_and_the_socket_answers`: `codex daemon run --socket --state-dir` is the engine (its pid is the daemon's), `codex daemon status --json` → `live: true`, `running: true`, same pid. `daemon_cli` and `upgrade_cli` suites pass (the engine binary is the recorded `binary`, `prev_binary = codexd`). **Roles hosted in `codexd` in this cut**: the control socket server, the lease arbiter, the work/journal seam, the session journal stream, the vault slot, the cron scheduler thread, the single-instance lock. **Not yet**: the netnode serve, the models serve, the mount daemon, the index, the audit (carried). |
| 2 | The CLI dependency tree no longer contains the daemon-only crates (the guard passes); `codex get`/`codex tree`/the local graph reads still work with no engine running | **NOT MET (carried)** | Measured at the start of T199: `cargo tree -p codex-cli --edges normal` (1,831 lines) still contains iroh ×9, libp2p ×56, ort ×1, ratatui ×8, codex-netnode ×2, codex-models ×4, codex-index ×2, codex-jobs ×3, codex-cron ×1, codex-tui ×1 — the 18 daemon-verb modules (≈13,400 lines) remain in `codex-cli`. This cut removed the daemon runtime from `codex-cli` (it now depends on `codex-client`, which depends only on `codex-proto`, `codex-write`, `serde_json`). The guard test is not added because it cannot pass before the verb move; carried to T199-B. The local reads still work with no engine: the full workspace suite (including `get_cli`, `index_cli`, `m5_cli`, `ctx_cli`, `fixtures_golden`) is green. |
| 3 | A daemon-backed verb without an engine returns the typed `E_DAEMON_DOWN` with the hint; with the engine it behaves as today | **PARTIAL (carried)** | `codex daemon run` without the engine binary → `E_DAEMON_DOWN: …` + hint `build the engine: cargo build -p codex-daemon …` (`engine_split.rs::daemon_run_without_the_engine_binary_is_daemon_down_with_the_hint`, exit 1). `codex_client::ClientError::Down` carries `E_DAEMON_DOWN` with the `codex daemon run` hint (`codex-client/tests/handshake.rs::a_missing_socket_is_daemon_down_with_the_hint`). With the engine, `codex daemon lease` and `vault.get` work through the handshake. **Carried**: the other daemon-backed verbs (`net`, `models serve`, `mount`, `jobs`, `cron`, …) still run in-process in the CLI and do not yet answer `E_DAEMON_DOWN`. |
| 4 | The protocol handshake: a mismatched version is a typed error naming both versions | **PASS** | `codex-client/tests/handshake.rs` (7 passed): matching → calls through; engine out of the client's range → `E_PROTOCOL_MISMATCH` naming client 1 / engine 2 and the range, hint `codex daemon upgrade`; engine older than protocol 1 (`E_NOT_FOUND` to `hello`) → "client speaks engine protocol 1 … engine protocol unknown … older than protocol 1"; a refused handshake names the engine's version (3, range 3–4); missing socket → `E_DAEMON_DOWN`; `hello` via `call` refused; `ping` reads pid. Engine side: `engine_handshake.rs::a_client_from_another_protocol_is_refused_typed`. CLI: `engine_split.rs::a_mismatched_engine_is_a_typed_protocol_error_naming_both_versions` (a fake pre-handshake engine → `codex daemon lease` prints `E_PROTOCOL_MISMATCH: … client speaks engine protocol 1 … engine protocol unknown …` + hint). |
| 5 | Before/after numbers recorded: binary sizes (release) for `codex` and `codexd`, and the `codex get` cold-start p95 | **PASS (recorded)** | `benches/RELEASE.md` § T199, `ENGINE-SPLIT-RESULTS.md`: `codex` 81,604,224 → 81,324,192 B; `codexd` 3,567,440 B; `codex get` worst single-cell median 61.5 → 61.6 ms (PASS ≤ 80 ms); p95s 62.5→77.2 (`fs.cwd`), 63.5→62.7 (`fs`), 67.8→68.5 (`env.PATH`), 64.9→72.3 (`env.PATH --json`); `--version` 16.2→16.3 ms. Before built from f44481f (e640e2c is docs-only) in a detached worktree sharing the target dir. Flat by construction — the dependency tree did not change. |
| 6 | `cargo fmt --check`, `clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace --no-fail-fast` green; exit doc; record D0342; `## ACK` / `## RESULT`; commit + push `main` | **PASS (commit; push left to the researcher)** | § Checks and § Suite. |

## Checks

- `cargo fmt --all -- --check` → clean (`t199-fmt1.log`, exit 0).
- `cargo clippy --workspace --all-targets --offline -- -D warnings` → clean (`t199-clippy2.log`,
  exit 0).
- `python3 tools/docs/build.py` → `built: records 919 sections 507 edition 1177146 chars; unknown
  ids 1; dup []`; `check.py` → records 919, no duplicate ids, the only unresolved reference is the
  pre-existing `Q01`.
- `python3 benches/startup_bench.py --bin target/release/codex --runs 20` → PASS (worst single-cell
  get median 61.6 ms).

## Suite

- `cargo test --workspace --no-fail-fast --offline` → **1363 passed, 0 failed, 3 ignored**
  (230 test-result rows, exit 0; log `/Users/mds/.hermes/cache/scratch/t199-suite3.log`; the earlier
  run `t199-suite2.log` → 1361 / 0 / 3 before the two moved `state.rs` unit tests were restored).
- New tests (+12): `codex-client` 7 (`tests/handshake.rs`) + 2 unit (`state.rs`:
  `timestamps_are_rfc3339_utc`, `job_meta_and_handoff_parse` — moved from `daemon_cmd`); `codex-daemon`
  2 (`tests/engine_handshake.rs`); `codex-cli` 3 (`tests/engine_split.rs`).
- Changed tests: `upgrade_cli::two_successive_upgrades_bump_generation_twice` — `prev_binary` is
  the engine binary (`…/codexd`); `upgrade_cli` rollback tests now restart the previous daemon via
  `codexd run --adopt` (the recorded binary is the engine).
- Ignored (3): `m9_bench`, `adapters_bake_off`, `audit_append_cost` (plus the Linux-only
  `linux_v9fs_mounts_the_export`, compiled out on macOS).

## Notes

- **The engine fix the handshake exposed**: `handle_client` read with a timeout on a connection
  from a nonblocking listener (Rust's `accept` copies O_NONBLOCK onto the connection) — the read
  after the first reply returned `WouldBlock` at once, so one connection served one request (a
  pipelined second line only worked when already buffered). Now the connection is set back to
  blocking before the timeout; a connection serves its requests until idle for `CLIENT_TIMEOUT`
  (300 ms). `Client::call` also re-opens + re-handshakes once if the connection has gone.
- **`codex daemon run` is an exec**, so the pid a unit records is the engine's, signals go straight
  to the engine, and the exit status is the engine's. `$CODEXD` overrides the binary; the default is
  `codexd` beside the `codex` executable.
- **The upgrade restart**: `service_cmd::spawn_upgrade_daemon` spawns `codexd run --adopt` when the
  recorded binary's name starts with `codexd`, and `daemon run --adopt` for a `codex` front (a
  custom target binary keeps the front form).
- **Unit command**: unchanged (`ExecStart=<bin> daemon run` in the service template) — it works
  because `codex daemon run` execs `codexd run`; ORD-197 switches the unit to the libexec `codexd`.
- **Leftover processes after the parallel suites**: the pre-existing T195-era `codex-mountd`
  cleanup race left 3 daemons (one per suite run, 05:40 / 05:53 / 06:12; 4 `/tmp/codex-mountd-*`
  runtime dirs). One `codexd run --adopt` from the *first* suite (05:41) was the upgrade rollback
  restart spawning the pre-fix `codex daemon run --adopt`; after `spawn_upgrade_daemon` learned
  the engine binary (suites 2 and 3) no `codexd` remained. All stopped by explicit pid; the 4
  runtime dirs trashed. Host left: 0 `codexd`, 0 `codex-mountd`, 0 runtime dirs, 0 mounts. The
  `codex-mountd` race stays carried.
- `crates/codex-daemon/src/engine.rs` is 1,799 lines; `crates/codex-client/src/state.rs` 647;
  `crates/codex-cli/src/daemon_cmd.rs` 593 (was 2,839); `codex-client/src/client.rs` 223;
  `codex-client/src/protocol.rs` 138; `codex-daemon/src/main.rs` 212.
- Carried: see `ENGINE-SPLIT-RESULTS.md` § Carried (the rest of ORD-195) and NEXT-STEPS § T199.
