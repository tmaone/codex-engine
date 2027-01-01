# ORD-197 — T201: the engine's autonomy — the unit runs `codexd`, socket activation, roles, reload, idle policy, upgrade

status: queued · milestone: M9.5 (process model, 2-R101 §2 §3.5) · refs: 2-R101 §3.5; spec §18.2 (units), §18.5 (the upgrade handoff), §6.2 (round-14: mmap of shared weights/T0, idle unload); ORD-195 (`codexd`)

## Goal

1. **The unit runs the engine** — the launchd plist (`dev.codex.engine.daemon`) and the systemd
   unit (`codex-daemon.service`) invoke `codex daemon run` (the compat entry that execs `codexd`)
   or `codexd run` directly; `daemon install` writes the chosen command; the unit survives a
   reboot (`RunAtLoad`/`KeepAlive`; `Restart=always`); the system scope carries the installing
   user's identity as today. **`daemon install` proposes the system scope first**
   (`/Library/LaunchDaemons`, `/etc/systemd/system`; consent through the elevated path), and
   falls back to the user scope (`~/Library/LaunchAgents`, `systemctl --user`) on refusal;
   `--user`/`--system` override (2-R101 §8.1). **The locked-keychain boot**: a LaunchDaemon starts
   before login, the login keychain is locked — the engine starts anyway, reports
   `keystore: locked`, and unlocks lazily when the session is up (it never refuses to start for
   the keystore).
2. **Socket activation / on-demand start** — the first client that finds no engine starts it
   (auto-spawn with backoff, §6.2) rather than failing; a launchd `Sockets`/systemd socket unit
   variant is considered and recorded (either implemented or a typed decision).
3. **Roles on `daemon status --json`** — the engine reports each role: node (iroh/libp2p up,
   peers), models (loaded/not, quotas), mounts (volumes attached, adapter), scheduler (jobs
   queued/running), arbiter (leases), index (ready) — one "engine" view instead of separate
   commands' statuses.
4. **`SIGHUP` config reload, log rotation to the journal, idle policy** (`models` scratchpad
   unloaded after 30 s idle per round-14; the number recorded) and **a clean SIGTERM** (unmount
   the volumes, persist the lease table, close the socket) — crash-only on top.
5. **The upgrade handoff against the separate binary** — `codex daemon upgrade` stops the engine,
   swaps `codexd`, restarts, verifies, rolls back on failure (§18.5), with the unit unchanged.
6. **Docs**: `docs/implementation/plans/ENGINE-AUTONOMY-RESULTS.md`, record `D0344`,
   `tests/ENGINE-AUTONOMY-EXIT.md`, `NEXT-STEPS.md`.

## Scope (allowed paths)

`crates/codex-daemon/**`, `crates/codex-cli/src/{daemon_cmd.rs, service_cmd.rs, …}`,
`crates/codex-cli/tests/**`, `docs/implementation/plans/ENGINE-AUTONOMY-RESULTS.md`, record
`D0344`, `tests/ENGINE-AUTONOMY-EXIT.md`, `docs/implementation/plans/NEXT-STEPS.md`.

## Acceptance

1. A fixture unit installs and starts the engine; `daemon status --json` shows the roles; a
   client with no engine starts it (auto-spawn) within the backoff.
2. `SIGHUP` reloads config; `SIGTERM` unmounts volumes and persists leases; idle policy recorded.
3. `daemon upgrade` handoff verified with the separate `codexd` binary (fixture), rollback on a
   bad binary.
4. `cargo fmt --check`, `clippy --workspace --all-targets -- -D warnings`, `cargo test
   --workspace --no-fail-fast` green; exit doc; record D0344; `## ACK` / `## RESULT`; commit +
   push `main`.

Executor: **development** session (sequential, `main`); persona per `AGENTS.md`.

## ACK

## RESULT
