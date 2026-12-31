---
id: "D310"
type: "dec"
title: "T176 (ORD-172) the daemon domain — unit names dev.codex.engine.daemon / codex-daemon.service / codex-daemon, the everyday four (install uninstall status run), system scope runs as the installing user (UserName/Group, User=, state stays the user's, elevation only for the unit write and the system manager call), daemon.mode user|system (CODEX_DAEMON_MODE, --system)"
status: "agreed"
defined_in: "18.2 The operations — one verb set, mapped per manager"
reason: "ORD-172 (T176) delivered; tests/DAEMON-DOMAIN-EXIT.md"
refs: ["18.2", "18.4", "17.6", "21.7.2"]
---

ORD-172 delivered; `tests/DAEMON-DOMAIN-EXIT.md`.

- Unit names: launchd `dev.codex.engine.daemon` (plist of that name in LaunchAgents /
  LaunchDaemons — same label in both scopes), systemd `codex-daemon.service`, OpenRC
  `codex-daemon` (`/etc/init.d/codex-daemon`, `/etc/conf.d/codex-daemon`, `/run/codex-daemon.pid`).
  `dev.codex.engine.agent`, `codex.service`, `/etc/init.d/codex` are gone.
- The everyday four: `daemon install [--system] [--print]`, `uninstall [--system]`,
  `status [--json]`, `run [--detach]`; ADVANCED `start stop restart upgrade unit load unload check
  segment sessions journal`; SCHEDULES `job …`, `cron …`. `daemon run --detach` spawns the
  foreground loop detached and prints its pid.
- System scope: the unit carries the installing user — plist `UserName`/`GroupName`, systemd
  `User=`/`Group=`, OpenRC `command_user`; user scope carries none. Installing user = `$SUDO_USER`
  when under sudo, else the effective user (`$UID`/`$HOME` owner via `/etc/passwd`, `$USER`/
  `$LOGNAME`, `id -un`), primary group via `/etc/group` or `id -gn`; `root`/undeterminable →
  `E_VALIDATION` refusal.
- State dir/socket resolve to the user's own locations in both scopes (system paths
  `/run/codex/daemon.sock`, `/var/lib/codex`, `/Library/Application Support/codex` dropped);
  unit env is CODEX_STATE_DIR + CODEX_SOCKET only.
- Elevation: `PlanStep.elevated`; system scope marks every step except reads; launchd install has
  exactly two elevated steps (plist write, `launchctl bootstrap system`); JSON steps carry
  `"elevated": true` when set; execution behind the live gate routes through
  `codex_elevated::ElevatedServer::execute` (WriteFile / Launchctl / Systemctl / Custom).
- Config: palette `[daemon] mode = user|system` (default `user`) → `CODEX_DAEMON_MODE`; precedence
  flag > env > config > default (`scope_from`). `daemon.autostart`, `daemon.socket`,
  `daemon.idle_stop_s`, `daemon.journal_flush_lines` unchanged.
- Aliases: `service install --print` ≡ `daemon install --print`; `job list` ≡ `daemon job list`;
  `cron list` ≡ `daemon cron list`; `daemon status --json` output shape unchanged.
- `upgrade` in the system scope: `E_UNSUPPORTED` (re-install with `daemon install --system`).
- Spec §18.2 rewritten (unit names in the table, four primary verbs, the system-scope paragraph);
  §18.4 label line updated.
