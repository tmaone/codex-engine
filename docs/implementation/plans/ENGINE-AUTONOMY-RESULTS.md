# ENGINE-AUTONOMY-RESULTS — T201: the engine's autonomy (ORD-197)

Date: 2027-01-01 · Order: ORD-197 · Record: D344 · Exit: `tests/ENGINE-AUTONOMY-EXIT.md` ·
Host: Apple M1 (arm64), macOS 27.3.1, rustc 1.101.0.

**Verdict.** The engine is autonomous in the ways this order asks: the installed unit runs the
engine binary (`codexd run`) and survives a reboot; `daemon install` proposes the system scope and
falls back to the user scope on refusal; the engine starts with a locked login keychain, reports
`keystore: locked` and unlocks lazily; the first client that finds no engine starts it
(auto-spawn with backoff); `daemon status --json` reports the roles from one engine view; SIGHUP
reloads the config, the idle policy stops the engine (default idle stop off; models scratchpad 30 s
recorded), and a clean SIGTERM unmounts the tracked volumes and persists the lease table. **Not
implemented (typed decision, D344 §7):** OS-level socket activation — launchd `Sockets` /
systemd `codex-daemon.socket`; the auto-spawn gives the on-demand start, and the inherited-fd
bind path is deferred to the libexec packaging in ORD-200.

## 1. The unit runs the engine

- `crates/codex-cli/src/service_cmd.rs`: `engine_command(binary)` → `$CODEXD` → the `codexd`
  beside the `codex` being installed → the compat entry `<codex> daemon run`. The three templates
  render `{{ENGINE}}` + its args (`ExecStart=<codexd> run`, plist `ProgramArguments` =
  `[<codexd>, run]`, OpenRC `command="<codexd>" command_args="run"`); the unit JSON carries
  `engine` and `engine_args`.
- Reboot survival: launchd keeps `RunAtLoad` + `KeepAlive`/`SuccessfulExit=false`; systemd is now
  `Restart=always` (`RestartSec=2`); the system scope carries the installing user's identity as
  before (`UserName`/`GroupName`, `User=`/`Group=`, `command_user=`).
- `crates/codex-cli/tests/engine_autonomy.rs::the_unit_runs_the_engine_binary_and_restarts_always`
  (all three managers + `$CODEXD`), `...::without_an_engine_binary_the_unit_names_the_compat_entry`
  (a `codex` copy with no `codexd` beside it renders `<codex> daemon run`).

## 2. The scope proposal: system first, user on refusal

- `scope_from(system_flag, user_flag, env, config) -> (Scope, proposed)`:
  `--user`/`--system` (exclusive: a validation error together) → env `CODEX_DAEMON_MODE` → config
  `daemon.mode` → **proposed: system** (`proposed = true`). `daemon.mode` gains the value `auto`
  (the palette default) as the spelling of the proposal; `user|system` stay explicit — a deviation
  from the two-value enum spec §18.2 shows, required by 2-R101 §8.1 (D344 §2).
- A live `install`/`load` on the proposed system scope that is refused
  (`E_NEEDS_ELEVATION` — the elevated path is not set up; `E_GRANT_DENIED`/`E_FORBIDDEN` — consent
  withheld) re-plans the **user** scope and runs it, with the note
  `system scope refused (<error>); the user scope was installed instead`. `elevated config
  unavailable` became `E_NEEDS_ELEVATION` (was `E_VALIDATION`) so the refusal is classifiable.
- Tests: `engine_autonomy.rs::install_proposes_the_system_scope_and_falls_back_to_the_user_scope_on_refusal`
  (default plan = system + elevated steps; `--user` = user, nothing elevated; `--system --user` =
  error; a live install with no elevated config falls back and writes the user plist);
  `service_cli.rs::scope_precedence_flag_beats_env_beats_config_beats_user` (explicit values
  unaffected; its user-scope fixtures now pin `--user`).

## 3. Locked-keychain boot (2-R101 §8.1)

- `crates/codex-daemon/src/engine.rs`: `VaultSlot` records `present` and `via`
  (`keychain|prompt|env|lazy`). Start: no vault file → `state=absent`; a locked file → the engine
  starts anyway and logs `vault state=locked at_start=true lazy=on`. `keystore_json` reports
  `{state: absent|locked|unlocked, present, via, entries}` on the `status` reply.
- Lazy unlock: `vault_lazy_unlock` retries the OS credential store on the first client call
  (`status`, `vault.status`, `vault.get`), throttled to one attempt a second; success logs
  `keystore state=unlocked via=lazy`. The tty prompt and `CODEX_SECRET_PASSWORD` stay start-time
  only (a daemon has no tty; the environment does not change).
- Test: `engine_autonomy.rs::a_locked_keystore_at_boot_starts_locked_and_unlocks_lazily` (vault +
  `secret unlock --remember` on the file seam, the `.locked` marker, engine starts,
  `daemon status --json` → `keystore.state = locked` / text `keystore: locked`; marker removed →
  the next calls → `unlocked`, `via = lazy`, `entries = 1`, log line).

## 4. Roles on `daemon status --json`

- `roles_json(shared)`: `node`, `models`, `mounts`, `scheduler`, `arbiter`, `index`, `idle`.
  Honest where the role is not hosted by `codexd` yet: `node` (`hosted: false`, peers 0),
  `models` (`hosted: false`, `loaded: 0`, `idle_unload_s: 30`), `mounts` (`hosted: false`,
  `attached: […]`), `index` (`hosted: false`, `ready: false`) — each with its `detail` naming
  ORD-200 as where it lands. `scheduler` = `cron: running|stopped` (the scheduler thread's own
  flag), `jobs_running`, `jobs_queued`; `arbiter` = `leases` (live), `next_token`; `idle` =
  `idle_s`, `idle_stop_s`.
- The mounts role has a real registry: `mount.attach {volume, adapter}` (absolute path, else
  `E_VALIDATION`), `mount.detach {volume}`, `mount.list`; the adapter itself is the mount daemon's
  (ORD-200). `DaemonStatus` (`daemon_cmd.rs`) gains `keystore` + `roles`, `status_output`
  (`service_cmd.rs`) prints `keystore:` and `roles:` and carries both in the JSON.
- Test: `engine_autonomy.rs::status_json_reports_the_roles_and_the_keystore`.

## 5. SIGHUP, the idle policy, the clean SIGTERM

- **SIGHUP** (`engine.rs run_daemon`): `reload_config()` now also reads `[daemon]` settings
  (`DaemonSettings::load`: `idle_stop_s`, `models_idle_unload_s`; missing file or bad value is the
  default, never a failed start); the reload log carries both (`reload reloads=1 config=… found=…
  bytes=… idle_stop_s=2 models_idle_unload_s=1`) and the settings are replaced live.
- **Idle policy** (`idle_tick`, called on every accept wake; `respond` calls `shared.touch()` on
  every valid request): at `idle >= daemon.models_idle_unload_s` (default **30 s**, round-14 §6.2)
  the sweep logs `idle models_loaded=0 scratchpad=unloaded idle_s=… threshold_s=30` once per idle
  window — the models role is not hosted yet (ORD-200), so no scratchpad is freed today and the
  number + timer are the policy it inherits; at `idle >= daemon.idle_stop_s` (default 0 = never)
  with no live lease and no running job the engine logs `idle stop idle_s=… stop_after_s=… leases=0
  jobs=0` and exits 0 through the normal shutdown.
- **Clean SIGTERM** (`run_daemon` shutdown, also taken by the idle stop): unmount every tracked
  volume (`unmount volume=… adapter=…`, or `unmount volumes=0`), persist the lease table to
  `leases.json` (`leases persisted=N live=N next_token=T`), zeroize the vault (`vault
  state=zeroized`), remove the socket, mark `daemon.json` stopped, log `shutdown pid=… status=0`,
  exit 0. Crash-only on top: the same files are what a SIGKILL leaves, and the next start re-reads
  them (the fencing token never goes back).
- Tests: `engine_autonomy.rs::sighup_reloads_the_config_and_the_idle_policy_stops_the_engine`,
  `...::sigterm_unmounts_the_volumes_and_persists_the_lease_table`.

## 6. Auto-spawn and the socket-activation decision

- `crates/codex-cli/src/daemon_cmd.rs`: `socket_try` (and `socket_call`) now start the engine when
  none answers: `autospawn_engine` runs `codexd run --detach --socket <path> --state-dir <dir>`
  (the client's own resolved paths) and waits for `ping` with backoff 30 → 60 → 120 → 240 → 400 ms
  (capped, ≤ 2.5 s). No `codexd` → `E_DAEMON_DOWN` + `cargo build -p codex-daemon` hint; a started
  engine that never answers → `E_DAEMON_DOWN` + the log hint. `daemon status` (`probe_daemon`)
  never spawns.
- Tests: `engine_autonomy.rs::a_client_with_no_engine_starts_it_within_the_backoff` (lease
  auto-spawns; the engine is a `codexd run` process; stopped cleanly),
  `...::with_no_engine_and_no_engine_binary_the_client_is_daemon_down`;
  `convergence_f.rs::lease_without_a_daemon_starts_the_engine_or_is_daemon_down` (replaces the old
  "no daemon is a typed error" expectation for the same reason).
- **Decision (D344 §7)**: no OS socket activation — launchd `Sockets` / systemd
  `codex-daemon.socket` are not installed; the socket stays the engine's own 0600 file under the
  user's state/runtime dir with its directory + length rules, and the auto-spawn covers
  on-demand start. Revisit with the libexec packaging (ORD-200).

## 7. Upgrade handoff

`daemon upgrade` (§18.5) is unchanged by this order and stays green against the separate binary:
`upgrade_cli.rs::failing_target_check_rolls_back_without_touching_state`,
`...::failing_new_daemon_health_rolls_back_and_resumes_job`,
`...::clean_drain_upgrades_generation_and_preserves_output`,
`...::two_successive_upgrades_bump_generation_twice`,
`convergence_f.rs::service_upgrade_system_scope_runs_the_handoff_and_reports_the_system_unit`.
The unit now names `codexd run`, so the handoff's restart re-reads the engine command the unit
carries; the swap target is still `<codex>.with_file_name("codexd")` until ORD-200 moves it to
`libexec/codex/codexd`.

## 8. Checks

- `cargo fmt --all -- --check` → clean.
- `cargo clippy --workspace --all-targets -- -D warnings` → clean (only the pre-existing
  future-incompat note for `nom` / `proc-macro-error2`).
- `cargo test --workspace --no-fail-fast` → **1385 passed, 0 failed, 3 ignored** (235 rows).
- `python3 tools/docs/build.py` → `built: records 921 sections 507 edition 1177146 chars;
  unknown ids 1; dup []`.

## 9. Carried

- OS socket activation (decision above) and the libexec layout (`codexd` under
  `libexec/codex/`): ORD-200.
- The roles `node`, `models`, `mounts` (the daemon + adapters), `index`: hosted in `codexd` by
  ORD-200; the models scratchpad unload takes effect when the models role lands (30 s recorded
  here).
- The daemon-verb crates in `codex-cli`'s normal tree and the full `tools/guard/cli-deps.sh`
  (ORD-200).

**Sign-off (2026-12-31).** Verified by the researcher: fmt clean, clippy `-D warnings` clean,
`cargo test --workspace --no-fail-fast` **1385 passed / 0 failed** (1376 + 9 net), no mount or
`codex-mountd` left behind, `tests/ENGINE-AUTONOMY-EXIT.md` rows 1–4 PASS (system-first install
default, user on refusal, locked-keychain boot, SIGHUP reload + idle policy, upgrade handoff
verified green). Commit `443b436`. Closed; next ORD-198 (the REPL ergonomics).
