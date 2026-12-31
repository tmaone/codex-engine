# DAEMON DOMAIN — T176 / ORD-172 — exit

The daemon domain: one term (daemon) for the process, unit and lifecycle; new unit names; the
simple four; the system scope as the installing user; `daemon.mode`.

## What was built

| # | Piece | Where |
|---|---|---|
| 1 | **Unit names** — launchd `dev.codex.engine.daemon` (`dev.codex.engine.daemon.plist` in `~/Library/LaunchAgents` or `/Library/LaunchDaemons`), systemd `codex-daemon.service` (`~/.config/systemd/user/` or `/etc/systemd/system/`), OpenRC `codex-daemon` (`/etc/init.d/codex-daemon`, `/etc/conf.d/codex-daemon`, `/run/codex-daemon.pid`). `SYSTEMD_NAME = "codex-daemon.service"`; every plan, template, path and message uses them. | `crates/codex-cli/src/service_cmd.rs` |
| 2 | **The simple four** — `codex daemon install [--system] [--print]`, `uninstall [--system]`, `status [--json]`, `run [--detach]` are the PRIMARY verbs of the domain page (registry from T175); ADVANCED = `start stop restart upgrade unit load unload check segment sessions journal`; SCHEDULES = `job …`, `cron …`. `daemon run --detach` spawns the foreground loop detached and prints `daemon: detached (pid N)`. | `cli.rs`, `daemon_cmd.rs`, `help.rs` data |
| 3 | **System scope as the installing user** — a system-scope unit carries the user's identity: LaunchDaemon plist `<key>UserName</key>` + `<key>GroupName</key>`, systemd `User=` + `Group=`, OpenRC `command_user="user:group"`. The user scope's LaunchAgent/user unit carries none. Identity: `$SUDO_USER` when the installer ran under sudo, else the effective user (`$UID`/`$HOME` owner via `/etc/passwd`, `$USER`/`$LOGNAME`, `id -un`), primary group via `/etc/group` or `id -gn`; `root` or an undeterminable user is refused with `E_VALIDATION`. | `service_cmd::{installing_identity, effective_user, user_lines, render_unit}` |
| 4 | **State stays the user's** — `resolve_state_dir`/`resolve_socket` no longer switch on scope: both scopes keep state, logs, audit and socket under the user's own directories (`/run/codex/daemon.sock`, `/var/lib/codex`, `/Library/Application Support/codex` system paths removed); the unit environment is CODEX_STATE_DIR + CODEX_SOCKET only (no secrets). | `service_cmd.rs` |
| 5 | **Elevation only for the unit and the system manager** — `PlanStep.elevated`; in the system scope every step except reads is marked elevated: for launchd install exactly two — `elevated write /Library/LaunchDaemons/dev.codex.engine.daemon.plist (0600)` and `elevated run launchctl bootstrap system /Library/LaunchDaemons/dev.codex.engine.daemon.plist`; `launchctl print` (status) stays plain. `--print` renders the marker; JSON steps gain `"elevated": true` only when elevated; execution (live gate only) routes elevated steps through `codex_elevated::ElevatedServer::execute` (`WriteFile`, `Launchctl`, `Systemctl`, `Custom` for rm/rc-*) — the existing consent/grant/audit path. | `service_cmd::{render_plan_text, to_json, execute_elevated, is_read_command}` |
| 6 | **`daemon.mode`** — config palette `[daemon] mode = user|system` (default `"user"`, enum), which by the palette convention resolves `CODEX_DAEMON_MODE`; precedence `--system` flag > env > config > default `user` (`scope_from`). `daemon.autostart`, `daemon.socket`, `daemon.idle_stop_s`, `daemon.journal_flush_lines` unchanged. `upgrade` in the system scope is refused (`E_UNSUPPORTED`: re-install with `daemon install --system`). | `config_cmd.rs`, `service_cmd::resolve_scope` |
| 7 | **Old names and aliases** — `codex service install --print` ≡ `codex daemon install --print` (T175 alias layer), `codex job list` ≡ `codex daemon job list`, `codex cron list` ≡ `codex daemon cron list`; `codex service status --json` and `codex daemon status --json` are the same output. | `help.rs` registry, `service_cli.rs` |
| 8 | **Spec + docs** — §18.2 rewritten: new unit names in the table, the four primary verbs + ADVANCED list, the system-scope sentence (`UserName`/`User=`, installing user, elevation limited to the plist write + system manager); §18.4 label line; record D0310. | `docs/…/18.2-…md`, `18.4-…md`, `records/dec/D0310-…md` |

## Acceptance

| # | Acceptance | Verdict | Evidence |
|---|---|---|---|
| 1 | launchd `dev.codex.engine.daemon`, systemd `codex-daemon.service`, OpenRC `codex-daemon` in every template, path and printed plan; no `dev.codex.engine.agent`, `codex.service` or bare `codex` unit name remains in the CLI text | **PASS** (bare `codex` name: runtime binary name only) | `unit_launchd_is_a_well_formed_plist_with_required_keys` (label string, unit name, path), `unit_systemd_and_openrc_templates_have_required_keys` (`codex-daemon.service`, `/etc/init.d/codex-daemon`, `/etc/conf.d/codex-daemon`), `systemd_plans_are_exact_and_ordered` (every `systemctl --user … codex-daemon.service`), `launchd_plans_are_exact_and_ordered`, `daemon_domain_page_lists_the_four_primary_verbs_first`; grep of `crates/` `site/` `README.md` for the old names: the only hit is the negative assertion loop in `service_cli.rs` (`for old in ["dev.codex.engine.agent", "codex.service"] { assert!(!out.contains(old)) }`); historical records under `tests/M7-EXIT.md` and `tests/m7_live_check.sh` keep the old names by design |
| 2 | `daemon install --print` and `--print --system` print the full sequence with the new names; `--system` shows exactly the two elevated steps (plist write, `launchctl bootstrap system`) and nothing else elevated | **PASS** | `system_scope_plans_mark_the_launchd_elevated_steps_and_name_the_unit` (elevated lines == 2, their exact text; every write/run line in the plan is elevated; no old names) |
| 3 | system-scope plist has `UserName`/`GroupName` for the installing user; systemd unit has `User=`; a unit test proves the rendered plist runs as that user, not root | **PASS** | `system_scope_plist_and_systemd_unit_run_as_the_installing_user` (plist `UserName` value == the user; `GroupName` present; `User=<user>` + `Group=` in the system unit; user-scope agent/unit carry neither; state dir/socket in the unit are the user's own, no `/Library/Application Support`, `/var/lib`, `/run/`) |
| 4 | `daemon status --json` shape unchanged (old alias works); install/uninstall/status/run primary on the domain page; `start stop restart upgrade unit load unload check segment sessions journal` work | **PASS** | `status_shape_without_unit_and_managers`, `daemon_alias_paths_reach_the_same_plans`; `service_cli.rs` covers every verb's plan; `cli_help.rs` (domain page PRIMARY order; `help all` contains every advanced verb) — see suite numbers below |
| 5 | `daemon.mode` in the palette (`user|system`, default `user`), `CODEX_DAEMON_MODE` overrides it, `--system` overrides both; precedence tested | **PASS** | `scope_precedence_flag_beats_env_beats_config_beats_user` (config → system; env user beats config; flag beats env+config; `config list --all` shows `daemon.mode = "user"`) |
| 6 | `codex service install --print` ≡ `codex daemon install --print`; `codex job list` ≡ `codex daemon job list`; `codex cron list` ≡ `codex daemon cron list` | **PASS** | `daemon_alias_paths_reach_the_same_plans` (byte-equal outputs for all three pairs) |
| 7 | fmt, clippy, workspace suite green; exit doc; record D0310; ACK/RESULT; commit + push | **PASS** | `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo test --workspace --no-fail-fast` **1183 passed, 0 failed** (prior 1177 + 6 new `service_cli.rs` tests → 16 in that file); this doc; D310; `## RESULT`; commit `main`, push blocked by the approval guard |

## Notes and gaps

- **OpenRC install in the system scope stays print-only** (as in M7.0: `rc-update add codex-daemon
  default` is planned, never executed). Its unit still carries `command_user="user:group"` so a
  printed system OpenRC unit runs as the installing user.
- **Root refusal**: a system install run by root (or with `SUDO_USER=root`) is refused with
  `E_VALIDATION` (`a_root_install_without_a_sudo_user_is_refused`) — the daemon is never installed
  as a root resident; there is no override flag. Identity on macOS resolves through `id -un`/`id -gn`
  when `/etc/passwd` has no entry (macOS keeps accounts in the directory service).
- **`daemon run --detach`** spawns `codex daemon run` (same binary, `--socket`/`--state-dir`/
  `--adopt` forwarded, stdio detached) and prints the pid; the child is the plain foreground loop.
  Not exercised in the manager-free tests (it would start a live loop); the loop itself is covered
  by `daemon_cli.rs`.
- **Status scope**: `daemon status` follows `daemon.mode`/`CODEX_DAEMON_MODE` like every verb, so
  with `daemon.mode = system` it reads the system unit (`launchctl print system/<label>`,
  `systemctl status codex-daemon.service`).
- **Elevated execution** is behind the existing `CODEX_SERVICE_LIVE` gate: non-print system-scope
  execution calls `ElevatedServer::execute` (allowlist, consent, audit); without the gate the
  steps are listed as skipped notes. Tests never touch a real manager or `/Library/LaunchDaemons`.
