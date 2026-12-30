# ORD-137 — T137: `codex service` — the verb set, the shipped unit templates, `--print`, launchd + systemd (+ OpenRC print)

status: queued for the development session · milestone: M7.0 · refs: M7.0-DoR D1/D2/D3/D8; spec
§18.1 (what we attach to), §18.2 (the operations table, one verb set mapped per manager; `--print`),
§18.3 (default locations, user vs `--system`, the socket path rule), §18.6 (status and
inspection), §17.3 (error envelope), §17.1 (`--json`); R132–R147 (the service rows)

## Goal
`codex service unit --print [--manager launchd|systemd|openrc]` prints the shipped templates; the
verbs `install`, `load`, `start`, `status`, `stop`, `unload`, `uninstall`, `restart` each map per
§18.2 to launchd (macOS) or `systemctl --user` (Linux), support `--print` (show the exact
commands and write nothing), and `--json`; `install` writes the one unit file (0600) and loads it.
`upgrade` is T139 — in this task it prints "not yet (T139)" and exits non-zero (record). No
daemon logic yet (`daemon run` is T138; the unit points at `codex daemon run`).

## Scope (allowed paths)
`crates/codex-cli/src/{service_cmd.rs (new), cli.rs, main.rs}`, `crates/codex-service/**` only if
you choose a small lib crate (prefer the CLI module + a `templates.rs`; record),
`crates/codex-cli/tests/service_cli.rs` (new), `crates/codex-cli/templates/` (or inline consts —
record), this order file, one line in `plans/NEXT-STEPS.md`, `README.md` (service section, short).
No `unsafe`; no `unwrap`/`expect` in library code; no network.

## What to build

- **Templates (shipped by the binary).** `codex service unit --print [--manager …]`:
  - **launchd plist** (`dev.codex.engine.agent.plist`): `Label dev.codex.engine.agent`,
    `ProgramArguments` = `[<codex binary path>, "daemon", "run"]`, `RunAtLoad true`,
    `KeepAlive { SuccessfulExit: false }`, `StandardOutPath`/`StandardErrorPath` under the state
    dir (`logs/daemon.out`, `logs/daemon.err`), `ProcessType Background` (optional). Valid XML
    plist; the binary path is the current executable (record how it is resolved: `current_exe`,
    fallback recorded).
  - **systemd user unit** (`codex.service`): `[Unit]` Description; `[Service]`
    `ExecStart=<bin> daemon run`, `Restart=on-failure`, `ExecReload=`? (none), state dir env if
    needed; `[Install] WantedBy=default.target`.
  - **OpenRC script** (`/etc/init.d/codex`) print-only in this milestone unless a Linux host is
    present (best effort; record).
  - The templates are the same the packages will ship (§18.2): one source of truth in the binary.
- **Verbs.** `codex service <op> [--print] [--json] [--system]`:
  - `install` — user scope: write `~/Library/LaunchAgents/dev.codex.engine.agent.plist` on macOS
    (0600) or `$XDG_CONFIG_HOME/systemd/user/codex.service` (fallback `~/.config/systemd/user/`)
    on Linux, then load: launchd `launchctl bootstrap gui/$UID <plist>`; systemd `systemctl --user
    daemon-reload` + `enable --now codex`. `--system` in this task: prints the plan and refuses
    with `E_GRANT_DENIED`/recorded message unless elevation is available (elevation is M6 —
    record; print the system paths: `/Library/LaunchDaemons/…`, `/etc/systemd/system/codex.service`,
    `/etc/init.d/codex`).
  - `load`/`unload` — launchd `bootstrap`/`bootout` (never legacy `load`/`unload`); systemd
    `enable`/`disable` (+ `daemon-reload`). **Changing a unit needs `bootout` then `bootstrap`** —
    if the file differs from the installed one, `load` re-installs it (record).
  - `start`/`stop`/`restart` — launchd `kickstart gui/$UID/dev.codex.engine.agent`,
    `kill SIGTERM` (parks: `KeepAlive.SuccessfulExit=false`), `kickstart -k`; systemd `start`,
    `stop`, `restart`.
  - `status [--json]` — installed (unit path, exists), loaded, running (pid from `launchctl print`
    / `systemctl --user show -p MainPID`), manager name, and `{"installed":…,"loaded":…,
    "running":…,"pid":…,"unit":…,"manager":…}` in `--json`; fields `null`/`unknown` where the
    manager is not present (e.g. in CI) — never a panic.
  - `uninstall` — `bootout`/`disable --now` + remove the unit file (the one file we write).
  - **`--print` on every op** prints the exact commands and paths in order and executes nothing
    (the §15.5 plan/dry-run discipline); the plan is the same list the real run executes.
  - **Manager seam**: a `Manager` trait/enum (`Launchd`, `Systemd`, `Openrc`, `None`) + a
    `runner` abstraction so tests exercise the **plan** and the **parsers** without touching a
    real manager; live-manager integration is gated behind `CODEX_SERVICE_LIVE=1` (not in CI) —
    record. `--print` must work on any host.
- **Socket/state path rule** (§18.3): record the resolved state dir and the runtime socket path
  the unit will use (`$XDG_RUNTIME_DIR/codex/daemon.sock` on Linux; macOS under the user's
  Library path, never `$TMPDIR`; under the `sun_path` limit) — placeholders in the unit/template
  as T138 needs (record what T138 must implement).
- **Tests** (no live manager): `codex service unit --print --manager launchd --json` and
  `--manager systemd` render expected keys (`Label`, `ProgramArguments` with `daemon run`,
  `KeepAlive.SuccessfulExit=false`, `StandardOutPath`; `ExecStart=… daemon run`,
  `Restart=on-failure`, `WantedBy=default.target`); XML well-formedness check of the plist (a
  `plist` parse or a strict string check — record); each verb's `--print` plan for launchd and
  systemd (exact commands in order); `install --print` writes nothing (temp HOME has no file);
  `status --json` shape on a host with no unit (`installed:false, loaded:false, running:false`);
  `upgrade` non-zero "T139"; `--system` refusal message; a parsed-sample test for `launchctl
  print` / `systemctl show` text → pid/loaded (fixtures string, no manager).

## Acceptance
`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`
green (757 prior tests unchanged); no `unsafe`; no literal secret-shaped strings; `## ACK` /
`## RESULT` (template locations, binary-path resolution, state/socket paths recorded, manager
seam, live-test gate, `--system` behaviour); commit + push `main`.

Executor: the **development** session (sequential, `main`); persona per `AGENTS.md`.
Env: host macOS arm64, cargo 1.101; repo `main` at `41a4300` — 757 tests green; CLI verbs:
get/tree/run/write/index/recall/mcp/audit/agents/fn/cd/pushd/popd/import/context/switches; no
`daemon` or `service` subcommand yet; state dir via `codex-write`; CI runs ubuntu + macOS + docs
(no systemd/launchd guarantees there — keep tests manager-free).

## ACK

Mode: **Principal Rust Architect / Principal AI Developer** (per `AGENTS.md`).

- (a) Goal as understood: add `codex service` with shipped unit templates (`unit --print` for
  launchd, systemd, OpenRC), one verb set mapped per manager (`install`, `load`, `start`,
  `status`, `stop`, `unload`, `uninstall`, `restart`, `upgrade`), `--print` exact plans that
  execute nothing, `--json`, `--system` refusal pending M6, a manager seam/runner and manager-free
  tests; `unit` points at `codex daemon run` (T138) and `upgrade` reports "not yet (T139)".
- (b) Out of scope: T138 daemon logic, T139 upgrade handoff, M6 elevation (`codex-elevated`),
  live-manager integration in CI, and any path outside the order's allowed list.

## RESULT

**Implemented (T137, M7.0).**

- **Templates — inline constants in `crates/codex-cli/src/service_cmd.rs`** (one source of truth
  shipped by the binary; no `codex-service` crate and no separate template files):
  - launchd `dev.codex.engine.agent.plist`: `Label`, `ProgramArguments =
    [<current_exe>, "daemon", "run"]`, `RunAtLoad true`, `KeepAlive { SuccessfulExit: false }`,
    `StandardOutPath`/`StandardErrorPath` under the state dir (`logs/daemon.out`,
    `logs/daemon.err`), `ProcessType Background`, `EnvironmentVariables` with `CODEX_STATE_DIR`
    and `CODEX_SOCKET`; XML-escaped and valid plist XML.
  - systemd `codex.service`: `[Unit]` Description/After; `[Service]` `ExecStart=<bin> daemon run`,
    `Restart=on-failure`, `RestartSec=2`, `Environment=CODEX_STATE_DIR=…`,
    `Environment=CODEX_SOCKET=…`; `[Install] WantedBy=default.target`.
  - OpenRC `/etc/init.d/codex` (`#!/sbin/openrc-run`, `command="<bin>"`,
    `command_args="daemon run"`, `command_background="yes"`, logs under state, exported
    `CODEX_STATE_DIR`/`CODEX_SOCKET`) plus `/etc/conf.d/codex`; **print-only in M7.0** (unit
    templates/plans print; non-print mutating OpenRC ops refuse with `E_GRANT_DENIED`).
- **Binary path resolution:** `std::env::current_exe()` (absolute path of the running `codex`),
  fallback `argv[0]` when non-empty, fallback literal `codex`; recorded in the templates and in
  `unit --json` as `binary`.
- **State and socket paths (§18.3):**
  - State dir: `CODEX_STATE_DIR`, else `$XDG_STATE_HOME/codex`, else platform default via
    `codex_write::StateDir::resolve` (`~/Library/Application Support/codex` on macOS,
    `~/.local/state/codex` on Linux). System scope: `/Library/Application Support/codex` on macOS,
    `/var/lib/codex` on Linux.
  - User runtime socket: Linux `$XDG_RUNTIME_DIR/codex/daemon.sock` (fallback
    `<state>/run/daemon.sock`, then `/tmp/codex-<uid>/daemon.sock` only over the `sun_path`
    limit); macOS `~/Library/Runtime/codex/daemon.sock` (never `$TMPDIR`; fallback
    `/tmp/codex-<uid>/daemon.sock` only over 103 bytes); system scope `/run/codex/daemon.sock`.
    Both are exported in the units as `CODEX_SOCKET`/`CODEX_STATE_DIR`.
  - **T138 must implement:** the daemon reads `CODEX_STATE_DIR` and `CODEX_SOCKET` from its unit
    environment, creates the state/log dirs (0700) and the runtime socket at that path (binding
    under the `sun_path` limit), writes logs to `<state>/logs/daemon.{out,err}`, and runs in the
    foreground when `codex daemon run` is invoked outside a unit.
- **Manager seam and plans:** `ManagerKind { Launchd, Systemd, Openrc, None }` with a `Manager`
  trait (template + plan per op) and `Runner`/`ProcessRunner` abstraction; `--manager` overrides
  host detection (`launchctl` on macOS; `systemctl`, `rc-service`/`/sbin/openrc-run` on
  Linux; else `None`). Plan steps are typed (`write`/`remove`/`read`/`run`), JSON `steps` plus a
  `commands` array, and the same steps execute when `--print` is absent:
  - launchd: install = write 0600 + `launchctl bootstrap gui/<uid> <plist>`; load = re-write when
    the file is missing/differs (bootout first if an existing file differs) + bootstrap; unload =
    `bootout`; start = `kickstart gui/<uid>/dev.codex.engine.agent`; stop = `kill SIGTERM …`;
    restart = `kickstart -k …`; uninstall = bootout + remove; status = read + `launchctl print …`.
    Legacy `launchctl load`/`unload` are never emitted.
  - systemd: install = write 0600 + `systemctl --user daemon-reload` + `systemctl --user enable
    --now codex`; load = re-write if missing/differs + daemon-reload + `enable codex`; unload =
    `disable codex` + daemon-reload; start/stop/restart = `systemctl --user … codex`; uninstall =
    `disable --now codex` + remove; status plan = read + `systemctl --user status codex` +
    `systemctl --user show -p LoadState -p ActiveState -p MainPID codex` (system scope drops
    `--user`).
  - OpenRC: install/load = write `/etc/init.d/codex` (0755) + `/etc/conf.d/codex` (0644) +
    `rc-update add codex default`; unload = `rc-update del codex`; start/stop/restart/status =
    `rc-service codex …`; uninstall = stop + del + remove both files.
  - `None`: empty plan for `--print`; non-print mutating ops return `E_UNSUPPORTED` with the
    foreground `codex daemon run` hint; status returns the shape with `manager: "none"`.
- **Live gate:** `CODEX_SERVICE_LIVE=1` lets `ProcessRunner` spawn manager commands; without it
  manager commands are skipped with a `note: skipped …` line while non-print `install`/`load`
  still write the unit file and ensure `<state>/logs` (0700). `--print` never executes anything
  (verified by a marker-writing fake `launchctl` with live=1). Tests are manager-free; the
  parser sample test uses fake `launchctl`/`systemctl` scripts under the live gate.
- **`--system` behaviour (D3):** `unit --print --system` renders the system-scope template/path
  (no elevation needed); `status --system` is read-only; every mutating op (including `--print`)
  returns `E_GRANT_DENIED` with all system paths in the message — `/Library/LaunchDaemons/
  dev.codex.engine.agent.plist`, `/etc/systemd/system/codex.service`, `/etc/init.d/codex`
  (+ `/etc/conf.d/codex`) — plus the plan, and executes nothing. Full elevation stays M6.
- **`upgrade`:** returns `E_VALIDATION: codex service upgrade: not yet (T139)`, exit 1 (recorded
  for T139 handoff).
- **`status --json` shape:** exactly `{"installed":bool,"loaded":bool,"running":bool,
  "pid":number|null,"unit":path|null,"manager":string}`. `installed` is the unit file's
  existence; without a live manager (or with no live gate) `loaded`/`running` are `false` and
  `pid` is `null` (never a panic). With `CODEX_SERVICE_LIVE=1` the parsers read `pid = N` /
  `state = running` from `launchctl print` and `LoadState`/`ActiveState`/`MainPID` from
  `systemctl show` (unit tests plus fake-manager status tests).
- **Install writes:** unit file 0600 for launchd/systemd (parent dirs created); `install --print`
  writes nothing (temp HOME has no `Library/` or `systemd/` files); OpenRC files are plan-only.
- **Tests:** `crates/codex-cli/tests/service_cli.rs` (10 manager-free tests: launchd plist keys +
  strict XML tag-balance well-formedness, systemd/OpenRC templates, exact ordered plans for every
  verb for launchd and systemd, install --print no-write + real install 0600, status shape for
  launchd/systemd/openrc/none, upgrade T139, --system refusal for all managers, fake-manager
  status parsing under `CODEX_SERVICE_LIVE=1`, marker plan executes nothing, current_exe in
  templates) plus 2 unit tests in `service_cmd.rs` for the `launchctl print` / `systemctl show`
  parsers. README service section added; one NEXT-STEPS line.
- **Verification:** `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets
  -- -D warnings` exit 0; `cargo test --workspace` → **769 passed, 0 failed** (757 prior + 12 new:
  10 CLI + 2 unit). No `unsafe`; no `unwrap`/`expect` in library code; no literal secret-shaped
  strings. Docs build/check: `records 852 sections 507 edition 1165329 chars`, `check.py` only
  the pre-existing `Q01` baseline after edits.
- Commit `feat(service): add codex service verbs and shipped unit templates (T137)` created;
  `git push origin main` remains blocked by the unattended remote-write guard and is left for
  the user.
