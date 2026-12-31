# ORD-172 — T176: The daemon domain — the unit named as the daemon, the simple four, `--system` with the installing user, `daemon.mode`

status: queued · milestone: CLI & help restructure (owner design, 2026-12-31) · refs: §18 (service attachment), §18.2 (the operations table → amend), §21.7.2 (the daemon segment); D0276 (the service verbs); owner decision in `dispatch/INDEX.md` § "CLI & help restructure — owner-accepted (2026-12-31)"; deliverable `tests/DAEMON-DOMAIN-EXIT.md`

## Goal
One term — **daemon** — for the process, its unit and its lifecycle; the unit is named for what it
is (the codex-engine daemon) on every manager; the hook-up is four verbs; the system scope runs
the daemon **as the installing user**, never as a root resident.

### 1. Unit names (rename; amend §18.2)
- **launchd**: label **`dev.codex.engine.daemon`** — `dev.codex.engine.daemon.plist` in
  `~/Library/LaunchAgents` (user scope) or `/Library/LaunchDaemons` (system scope). The same
  label in both scopes — it is the same daemon unit.
- **systemd**: **`codex-daemon.service`** — `~/.config/systemd/user/` (user) or
  `/etc/systemd/system/` (system).
- **OpenRC**: **`codex-daemon`** (`/etc/init.d/codex-daemon`, `/etc/conf.d/codex-daemon`).
- The old names (`dev.codex.engine.agent`, `codex.service`, `codex`) go away (uninstall of an old
  install may mention them; tests use the new names).

### 2. The verbs
PRIMARY (the everyday four):
- `codex daemon install [--system] [--print]` — write the unit and load/start it (the "optional
  arguments" `--system` selects the system scope, `--print` shows commands and paths and executes
  nothing — keep `--print` on all four).
- `codex daemon uninstall [--system]` — stop, unload and remove the unit.
- `codex daemon status [--json]` — running, since when, socket, jobs, last errors.
- `codex daemon run [--detach]` — the loop in the foreground (this is what the unit runs).
ADVANCED: `start`, `stop`, `restart`, `upgrade`, `unit`, `load`, `unload`, `check`, `segment`,
`sessions`, `journal` — the existing `service` verbs keep their names inside the domain
(`codex service status` → `codex daemon status`, `codex service unit` → `codex daemon unit`, …;
`daemon check|segment|sessions|journal` unchanged).
SCHEDULES: `daemon job list|run|status|enable|disable`, `daemon cron list|next|run`.
The domain's help page (ORD-171 renderer) shows PRIMARY, ADVANCED, SCHEDULES and the
`CONFIGURATION` block.

### 3. The system scope on macOS — elevated unit, user identity
When `--system` (or `daemon.mode = system`) is used on macOS:
- the LaunchDaemon plist written to `/Library/LaunchDaemons/dev.codex.engine.daemon.plist`
  carries **`UserName`** = the user who ran the install (and `GroupName` = that user's primary
  group), so launchd starts the daemon at boot **as that user**, not as root;
- therefore no file anywhere in the user's home, config home or state root is ever created
  `root:wheel`; the daemon's state, journal, socket and audit directories stay the user's own;
- elevation is used **only** for writing the plist into `/Library/LaunchDaemons` and the
  `launchctl bootstrap system` / `bootout` calls — through the existing elevated path (consent,
  grant, audit). `daemon install --print --system` prints exactly those elevated commands and
  nothing else; the daemon never runs elevated resident;
- on Linux the system unit gets `User=<the installing user>` (and its group) the same way;
- the unit environment stays the state dir and socket only — no secrets (the vault password still
  comes from the OS credential store or a tty);
- how the installing user is determined: the effective user if not root; `$SUDO_USER` when the
  installer itself ran under sudo; refusal with a typed error when it cannot be determined.
- `--system` is the per-call flag; the default is the config key **`daemon.mode` = `user|system`**
  (new key in the daemon section of the palette; the palette convention gives
  `CODEX_DAEMON_MODE` for free); `daemon.autostart`, `daemon.socket`, `daemon.idle_stop_s`,
  `daemon.journal_flush_lines` stay. Precedence: flag > env > config > default `user`.

### 4. Tests and doc
- Tests use the existing Manager seam and `--print` (no real launchd/systemd): assert the plist
  text (label, `UserName`, `GroupName`, `RunAtLoad`, `KeepAlive`, env), the systemd unit text
  (`User=`), the printed command plans for user and system scopes, the new label/unit names in
  every rendered plan, and the mode precedence.
- Spec §18.2: the operations table re-labelled with the new unit names and the four primary verbs
  (ADVANCED verbs listed after); a sentence on `--system` = LaunchDaemon/service with the
  installing user's `UserName`/`User=`. Record D0310.

## Scope (allowed paths)
`crates/codex-cli/src/{service_cmd.rs,daemon_cmd.rs,cli.rs,config_cmd.rs}` (the `daemon` domain
verbs + `daemon.mode`), `crates/codex-cli/tests/*` (`service_cli.rs`, `daemon_cli.rs` updated),
`docs/implementation/spec/sections/18.2-18-2-the-operations-one-verb.md` (+ any §18 sentence naming
the old label), new record D0310, `tests/DAEMON-DOMAIN-EXIT.md`, this order, `plans/NEXT-STEPS.md`.
No `unsafe`; no `unwrap`/`expect` in library code; temp fixtures only; never write to
`/Library/LaunchDaemons` or a live manager in tests.

## Acceptance
1. unit names: launchd label `dev.codex.engine.daemon`, systemd unit `codex-daemon.service`,
   OpenRC service `codex-daemon`, in every rendered template, path and printed plan; no
   `dev.codex.engine.agent`, `codex.service` or bare `codex` unit name remains in the CLI text.
2. `codex daemon install --print` (user) and `--print --system` print the full command sequence
   with the new names; `--system` shows the two elevated steps (plist write, `launchctl bootstrap
   system`) and nothing else elevated.
3. the system-scope plist contains `UserName`/`GroupName` for the installing user; the systemd
   unit contains `User=`; a unit test proves the rendered plist runs as that user, not root.
4. `codex daemon status --json` shape unchanged from `codex service status --json` (the old alias
   works); `daemon install|uninstall|status|run` are the primary verbs on the domain page;
   `daemon start|stop|restart|upgrade|unit|load|unload|check|segment|sessions|journal` work.
5. `daemon.mode` is in the config palette (`user|system`, default `user`), `CODEX_DAEMON_MODE`
   overrides it, `--system` overrides both; a test covers the precedence.
6. old aliases: `codex service install --print` → `codex daemon install --print`; `codex job list`
   → `codex daemon job list`; `codex cron list` → `codex daemon cron list`.
7. `cargo fmt --check`, `clippy --workspace --all-targets -- -D warnings`, `cargo test
   --workspace --no-fail-fast` green; exit doc; record D0310; `## ACK` / `## RESULT`; commit +
   push `main`.

Executor: **development** session (sequential, `main`); persona per `AGENTS.md`.

## ACK

ACK — ORD-172 (T176) taken: unit names (`dev.codex.engine.daemon`, `codex-daemon.service`,
`codex-daemon`), the everyday four, the system scope as the installing user, `daemon.mode`;
scope `service_cmd.rs` / `daemon_cmd.rs` / `cli.rs` / `config_cmd.rs`, `tests/service_cli.rs`,
§18.2 (+ §18.4 label line), record D310, exit doc, NEXT-STEPS.

## RESULT

Delivered on `main`; `tests/DAEMON-DOMAIN-EXIT.md`; record D310; spec §18.2 rewritten; §18.4 label
line updated; NEXT-STEPS entry added.

- Unit names: launchd `dev.codex.engine.daemon` (`dev.codex.engine.daemon.plist`, same label in
  LaunchAgents and LaunchDaemons), systemd `codex-daemon.service`, OpenRC `codex-daemon`
  (`/etc/init.d/codex-daemon`, `/etc/conf.d/codex-daemon`, `/run/codex-daemon.pid`); the old names
  are gone from the CLI source, the templates and the printed plans.
- The everyday four: `daemon install [--system] [--print]`, `uninstall [--system]`,
  `status [--json]`, `run [--detach]` (detach spawns the foreground loop and prints its pid);
  ADVANCED `start stop restart upgrade unit load unload check segment sessions journal`;
  SCHEDULES `job …`, `cron …`. Domain page: PRIMARY then ADVANCED then SCHEDULES + CONFIGURATION
  (`daemon.mode`, `daemon.autostart`, `daemon.idle_stop_s`, `daemon.socket`, `--system`).
- System scope runs the daemon as the installing user: plist `UserName`/`GroupName`, systemd
  `User=`/`Group=`, OpenRC `command_user`; identity = `$SUDO_USER` (under sudo) else effective
  user (`$UID`/`$HOME` owner, `$USER`/`$LOGNAME`, `id -un`), group via `/etc/group` or `id -gn`;
  `root` or undeterminable → `E_VALIDATION` refusal. State dir, logs, audit and socket stay the
  user's own in both scopes (`/run/codex/daemon.sock`, `/var/lib/codex`,
  `/Library/Application Support/codex` removed); unit env = CODEX_STATE_DIR + CODEX_SOCKET only.
- Elevation: `PlanStep.elevated`; system-scope install has exactly two elevated steps (plist write,
  `launchctl bootstrap system <plist>`), reads stay plain; JSON steps carry `"elevated": true` when
  set; live execution routes elevated steps through `codex_elevated::ElevatedServer::execute`.
- `daemon.mode` in the palette (`user|system`, default `"user"`) → `CODEX_DAEMON_MODE`; precedence
  flag > env > config > default. `upgrade` in the system scope → `E_UNSUPPORTED` (re-install).
- Aliases: `service install --print` ≡ `daemon install --print`; `job list` ≡ `daemon job list`;
  `cron list` ≡ `daemon cron list`; `daemon status --json` shape unchanged.
- Tests: `service_cli.rs` 16 (was 10): renamed units, system plans and elevated steps, the
  installing-user plist/unit proof, scope precedence, alias equality, domain page order, root
  refusal. `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D
  warnings` clean; `cargo test --workspace --no-fail-fast` **1183 passed, 0 failed**.
- Commit on `main`; push blocked by the approval guard.

