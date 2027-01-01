---
id: "D344"
type: "dec"
title: "T201 (ORD-197) the engine's autonomy — the unit runs `codexd run`, install proposes the system scope (falls back to the user scope on refusal), the engine starts with a locked keystore and unlocks lazily, `status` reports the roles, SIGHUP reloads the config, the idle policy stops the engine, a clean SIGTERM unmounts the volumes and persists the lease table, auto-spawn on first client miss (no OS socket activation)"
status: "agreed"
defined_in: "2-R101 §8.1 (the daemon's hook-up: scope default and the keychain caveat)"
reason: "ORD-197 (T201) delivered; tests/ENGINE-AUTONOMY-EXIT.md; results docs/implementation/plans/ENGINE-AUTONOMY-RESULTS.md"
refs: ["2-R101", "D343", "18.2", "18.5", "6.2"]
---

ORD-197 delivered; `tests/ENGINE-AUTONOMY-EXIT.md` is the acceptance record and
`docs/implementation/plans/ENGINE-AUTONOMY-RESULTS.md` the account.

1. **The unit runs the engine binary.** `daemon unit` renders `codexd run` (not `codex daemon
   run`): `engine_command()` resolves `$CODEXD` → the `codexd` beside the `codex` being installed →
   the compat entry `<codex> daemon run` when no engine binary is there. launchd keeps
   `RunAtLoad` + `KeepAlive` (`SuccessfulExit=false`), systemd becomes `Restart=always`
   (`RestartSec=2`), OpenRC prints `command="<codexd>" command_args="run"`. The unit JSON carries
   `engine` + `engine_args`.
2. **The scope proposal.** `daemon install` with no flag, no env and no explicit config proposes
   the **system** scope (elevated: `E_NEEDS_ELEVATION`/`E_GRANT_DENIED`/`E_FORBIDDEN`) and falls
   back to the **user** scope on refusal, saying so in a note (`system scope refused (…); the user
   scope was installed instead`). `--user` / `--system` (exclusive) override; env
   `CODEX_DAEMON_MODE` and config `daemon.mode` (`auto|user|system`) sit between. `auto` is the
   palette's new default spelling of the proposal — a deviation from the `user|system` pair spec
   §18.2 lists, required by 2-R101 §8.1 (the order's direction): `config get daemon.mode` must
   not claim `user` while `install` proposes `system`. `elevated config unavailable` is now
   `E_NEEDS_ELEVATION` (was `E_VALIDATION`) so the fallback can recognise the refusal.
3. **Locked keystore at boot** (2-R101 §8.1): the engine starts regardless — `keystore` is
   `absent` (no vault file), `locked` (the file is there, the DEK is not) or `unlocked` (with
   `via`: `keychain|prompt|env|lazy`). The unlock is retried lazily on the first client call
   after boot (throttled to one attempt a second); the tty prompt and `CODEX_SECRET_PASSWORD`
   remain start-time only. Log: `vault state=locked at_start=true lazy=on`, then
   `keystore state=unlocked via=lazy`.
4. **Roles on `daemon status --json`** (`status` reply → `roles`): `node`, `models`, `mounts`,
   `scheduler`, `arbiter`, `index`, `idle`. A role `codexd` does not host yet reports
   `hosted: false` with its `detail` (node/models/mounts/index land with ORD-200) instead of
   pretending to be up; `scheduler` (`cron`, `jobs_running`, `jobs_queued`) and `arbiter`
   (`leases`, `next_token`) are the engine's own.
5. **Mounts registry + clean SIGTERM.** `mount.attach`/`mount.detach`/`mount.list` track the
   attached volumes (`{volume, adapter}`; the adapter itself is the mount daemon's, hosted later).
   SIGTERM/SIGINT stop: unmount every tracked volume (logged), persist the lease
   table (`leases.json`, logged `leases persisted=N live=N next_token=T`), zeroize the vault,
   remove the socket, mark `daemon.json` stopped, exit 0. The idle stop takes the same path.
   Crash-only on top: a SIGKILL leaves the same files the next start re-reads.
6. **SIGHUP** re-reads `config.toml` and the `[daemon]` settings it carries (`idle_stop_s`,
   `models_idle_unload_s`), logs `reload reloads=N … idle_stop_s=… models_idle_unload_s=…`.
   **Idle policy**: `daemon.idle_stop_s` (default 0 = never) exits 0 when idle that long with no
   live lease and no running job; `daemon.models_idle_unload_s` defaults to **30 s** (round-14,
   §6.2) and the sweep logs `idle models_loaded=0 scratchpad=unloaded idle_s=… threshold_s=30`
   once per idle window — the models role is not hosted by `codexd` yet (ORD-200), so the sweep
   is a logged no-op today and the number + timer are the policy it inherits.
7. **Auto-spawn, no OS socket activation.** The §6.2 auto-spawn is the implemented mechanism: a
   client that finds no engine (`socket_try`/`socket_call` — `daemon lease`, `secret get
   --via-daemon`) starts `codexd run --detach` with its own socket/state dir and waits for `ping`
   with backoff (30 ms doubling to 400 ms, ≤ 2.5 s); no `codexd` → `E_DAEMON_DOWN` + build hint.
   `daemon status` never spawns. **Decision on socket activation**: launchd `Sockets` /
   systemd `codex-daemon.socket` (`LISTEN_FDS`) are *not* installed — the socket is per-user
   0600 under the user's state/runtime dir, created by the engine with its own directory and
   length rules, and an inherited descriptor would change the bind path and the single-instance
   lock for a benefit the auto-spawn already gives; revisit with the libexec packaging (ORD-200)
   when the unit is installed from `libexec/codex/`.
8. **Upgrade handoff** (§18.5) against the separate binary unchanged by this order: `daemon
   upgrade` stops the engine, swaps `codexd`, restarts, verifies and rolls back on failure with
   the unit untouched (existing `upgrade_cli.rs` coverage; `engine_autonomy.rs` adds the unit
   command assertion). Carry: the `codexd` swap target is still `<codex>.with_file_name("codexd")`
   — ORD-200 moves it to `libexec/codex/codexd`.
