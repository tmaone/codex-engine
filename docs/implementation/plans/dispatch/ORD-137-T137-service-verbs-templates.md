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
