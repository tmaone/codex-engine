# T176 — The daemon domain: unit naming, the four verbs, system scope: sign-off (2026-12-31)

**Status:** closed · **Order:** ORD-172 (T176) · **Tests:** 1183 passing · **Exit:**
`tests/DAEMON-DOMAIN-EXIT.md` · **Decisions:** D0310 · commit `e61e8c0`

## What landed
- **Unit names** one per manager: launchd `dev.codex.engine.daemon` (`dev.codex.engine.daemon.plist`,
  LaunchAgents user / LaunchDaemons system), systemd `codex-daemon.service`, OpenRC
  `codex-daemon` (`/etc/init.d/codex-daemon`, `/etc/conf.d/codex-daemon`, `/run/codex-daemon.pid`).
  The old `dev.codex.engine.agent` / `codex.service` / bare `codex` are gone from the CLI source,
  templates and printed plans.
- **The simple four** are the primary verbs of the domain page: `codex daemon install [--system]
  [--print]`, `uninstall [--system]`, `status [--json]`, `run [--detach]`; ADVANCED `start stop
  restart upgrade unit load unload check segment sessions journal`; SCHEDULES `job …`, `cron …`.
- **System scope runs as the installing user**: plist `UserName`/`GroupName`, systemd `User=`/
  `Group=`, OpenRC `command_user`; identity = `$SUDO_USER` else the effective user; `root` or
  undeterminable → `E_VALIDATION`. State, logs, audit and socket stay the user's own in both
  scopes.
- **Elevation only for the unit and the system manager**: `PlanStep.elevated`; launchd install
  marks exactly the plist write and `launchctl bootstrap system` elevated, never the state writes.
- **`daemon.mode`** in the palette (`user|system`, default `user`) resolving `CODEX_DAEMON_MODE`;
  precedence `--system` > env > config > default, all four tested.
- **Aliases**: `codex service …` ≡ `codex daemon …`, `codex job …` ≡ `codex daemon job …`,
  `codex cron …` ≡ `codex daemon cron …`.
- Spec §18.2 rewritten (unit table, four primary verbs + advanced list, the system-scope sentence);
  §18.4 label line updated; NEXT-STEPS entry added.

## Verification
fmt clean, clippy `-D warnings` clean, **1183 passed / 0 failed** (1177 + 6 net: `service_cli.rs`
304 lines of additions, config palette + daemon precedence tests); exit doc rows 1–8 PASS.
`git status` clean; `e61e8c0` on `main` (pushed).

## Carried
- `daemon upgrade --system` returns `E_UNSUPPORTED` (re-install with `daemon install --system`):
  the handoff protocol is user-scope only (recorded in the exit doc).
- the brand pass: CLI help accent is still amber `#e8b16a` (T175) — a small follow-up once the
  palette settles (teal/lavender).

## Next
ORD-173 (T177): M3 T143 — the semantic index sidecar (1-bit + int8, contract namespace,
`E_INDEX_VERSION`, blue-green flip/rollback).
