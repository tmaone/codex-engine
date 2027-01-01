# ENGINE-AUTONOMY-EXIT — T201: the engine's autonomy (ORD-197)

Date: 2027-01-01 · Order: ORD-197 · Record: D344 ·
Results: `docs/implementation/plans/ENGINE-AUTONOMY-RESULTS.md` ·
Host: Apple M1 (arm64), macOS 27.3.1, rustc 1.101.0.

**Verdict.** Rows 1–4 pass. Row 2's socket-activation half is a recorded typed decision (D344 §7):
the on-demand start is the client auto-spawn (§6.2), and OS-level socket activation is deferred
to the libexec packaging (ORD-200).

## Acceptance rows

| # | Criterion | Verdict | Evidence |
|---|---|---|---|
| 1 | A fixture unit installs and starts the engine; `daemon status --json` shows the roles; a client with no engine starts it (auto-spawn) within the backoff | **PASS** | **Unit**: `daemon unit --print --json` carries `engine` = the sibling `codexd` + `engine_args` = `["run"]`; systemd `ExecStart=<codexd> run` + `Restart=always`, launchd `ProgramArguments` = `[<codexd>, run]` + `RunAtLoad`/`KeepAlive`, OpenRC `command=<codexd> command_args=run` (`engine_autonomy.rs::the_unit_runs_the_engine_binary_and_restarts_always`); a `codex` copy with no `codexd` beside it renders the compat `<codex> daemon run` (`...::without_an_engine_binary_the_unit_names_the_compat_entry`). Install: no flag/env/config → system scope (elevated steps), `--user` → user, `--system --user` → validation error, live refusal (`E_NEEDS_ELEVATION`) → user scope + note (`...::install_proposes_the_system_scope_and_falls_back_to_the_user_scope_on_refusal`). The installed unit's command starts the engine: the same `codex daemon run` / `codexd run` path the existing daemon tests start (`convergence_f.rs`, `config_secrets.rs::daemon_holds_the_dek_unlocks_from_the_store_and_zeroizes_on_stop`). **Roles**: `daemon status --json` → `roles` = `node`, `models`, `mounts`, `scheduler`, `arbiter`, `index`, `idle`; `hosted: false` for node/models/mounts/index; `scheduler.cron = "running"`, `arbiter.leases` tracks a live lease, `mounts.attached` tracks `mount.attach`/`mount.detach` (`engine_autonomy.rs::status_json_reports_the_roles_and_the_keystore`). **Auto-spawn**: `codex daemon lease …` with no engine spawns `codexd run --detach` and acquires the lease in < 6 s (`engine_autonomy.rs::a_client_with_no_engine_starts_it_within_the_backoff`, backoff 30→400 ms, ≤ 2.5 s; the spawned engine is a `codexd run` process and stops cleanly); `convergence_f.rs::lease_without_a_daemon_starts_the_engine_or_is_daemon_down`; with no `codexd` → `E_DAEMON_DOWN` + hint (`engine_autonomy.rs::with_no_engine_and_no_engine_binary_the_client_is_daemon_down`). |
| 2 | `SIGHUP` reloads config; `SIGTERM` unmounts volumes and persists leases; idle policy recorded | **PASS** | `engine_autonomy.rs::sighup_reloads_the_config_and_the_idle_policy_stops_the_engine`: `kill -HUP` → log `reload reloads=1 … idle_stop_s=2 models_idle_unload_s=1`; the idle sweep `idle models_loaded=0 scratchpad=unloaded … threshold_s=1`; `idle stop idle_s=… stop_after_s=2 leases=0 jobs=0`; exit 0, socket removed, `daemon.json` `running: false`. `engine_autonomy.rs::sigterm_unmounts_the_volumes_and_persists_the_lease_table`: `mount.attach /tmp/codex-sigterm fuse` + a 300 s lease, `kill -TERM` → `signal signal=SIGTERM`, `unmount volume=/tmp/codex-sigterm adapter=fuse`, `leases persisted=1`, exit 0, socket removed, `leases.json` holds the lease key and the fence. **Idle policy recorded**: `daemon.idle_stop_s` (default 0 = never) and `daemon.models_idle_unload_s` (default **30 s**, round-14 §6.2) in `DaemonSettings` (`engine.rs`), reported in `roles.idle.idle_stop_s` / `roles.models.idle_unload_s`; the models sweep is a logged no-op until the models role is hosted (ORD-200). |
| 3 | `daemon upgrade` handoff verified with the separate `codexd` binary (fixture), rollback on a bad binary | **PASS (unchanged by this order; verified green)** | `upgrade_cli.rs` (5 tests): `clean_drain_upgrades_generation_and_preserves_output`, `checkpoint_at_drain_budget_resumes_every_line_exactly_once`, `failing_target_check_rolls_back_without_touching_state`, `failing_new_daemon_health_rolls_back_and_resumes_job`, `two_successive_upgrades_bump_generation_twice`, `print_touches_nothing` — against the separate `codexd` (`engine_bin()` = the sibling of `codex`). System scope: `convergence_f.rs::service_upgrade_system_scope_runs_the_handoff_and_reports_the_system_unit`. The handoff's restart re-reads the unit, which now names `codexd run` (`engine_autonomy.rs::the_unit_runs_the_engine_binary_and_restarts_always`). |
| 4 | `cargo fmt --check`, `clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace --no-fail-fast` green; exit doc; record D0344; `## ACK` / `## RESULT`; commit + push `main` | **PASS (commit; push left to the researcher, as the sprint prompt says)** | § Checks. |

## Checks

- `cargo fmt --all -- --check` → clean (exit 0).
- `cargo clippy --workspace --all-targets -- -D warnings` → clean (exit 0; only the pre-existing
  future-incompat note for `nom` / `proc-macro-error2`).
- `cargo test --workspace --no-fail-fast` → **1385 passed, 0 failed, 3 ignored** (235 test-result
  rows, exit 0; log `/tmp/t201-workspace-test.log`).
- `python3 tools/docs/build.py` → `built: records 921 sections 507 edition 1177146 chars;
  unknown ids 1; dup []`; `check.py` → records 921, no duplicate ids, the only unresolved
  reference is the pre-existing `Q01` (D344 indexed).

## Suite

- `cargo test --workspace --no-fail-fast` → 1385 passed, 0 failed, 3 ignored (was 1376 passed at
  T200 sign-off: +9 net).
- New (+9): `crates/codex-cli/tests/engine_autonomy.rs` (9 tests: unit engine command + restart
  policy, compat entry, system-first scope + refusal fallback, auto-spawn, auto-spawn `E_DAEMON_DOWN`,
  roles + keystore, SIGHUP + idle stop, SIGTERM unmount + lease persistence, locked keystore →
  lazy unlock).
- Changed: `service_cli.rs` (the user-scope fixtures now pin `--user`; the unit tests assert
  `codexd run` / `Restart=always` / `command_args="run"`), `convergence_f.rs`
  (`lease_without_a_daemon_is_a_typed_error` → `lease_without_a_daemon_starts_the_engine_or_is_daemon_down`).
- Ignored (3, unchanged): `m9_bench`, `adapters_bake_off`, `audit_append_cost`.

## Notes

- **`daemon.mode` gains `auto`** (default) — the explicit spelling of the system-first proposal;
  `user`/`system` stay explicit overrides (D344 §2, a deviation from the two-value enum spec §18.2
  shows, required by 2-R101 §8.1).
- **`E_NEEDS_ELEVATION`** replaces `E_VALIDATION` for "elevated config unavailable" so a refused
  system scope is classifiable; the fallback also accepts `E_GRANT_DENIED` / `E_FORBIDDEN`.
- **Keystore fields**: the `status` reply gains `keystore {state, present, via, entries}`; `vault`
  gains `via`/`present`. `codex daemon status` text gains `keystore:` and `roles:` lines.
- **Carried to ORD-200**: OS socket activation (decision), the libexec `codexd` path, the
  node/models/mounts/index roles in `codexd` (and the 30 s models scratchpad unload taking effect),
  the daemon-verb crates + full `tools/guard/cli-deps.sh`.
