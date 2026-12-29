# Daemon lifecycle and OS service managers

Round-8 annex, 2026-12-21. macOS 27.3 (26C62), brew 7.0.21, Nix 2.36.1. Evidence: man
pages (`launchd.plist(5)`, `launchctl(1)`, `launch(3)`, `open(2)`, `unix(4)`), upstream docs, probes. **UNVERIFIED** = not source-confirmed

## 1. launchd (macOS)

**Scopes.** `/Library/LaunchDaemons` → `system/`: root, boot, no GUI session, no user keychain.
`~/Library/LaunchAgents` (user-owned) and `/Library/LaunchAgents` (root-owned) → agents in
`gui/<uid>`, created at GUI login; `user/<uid>` "may exist independently of a logged-in user".
Headless Macs lack `gui/<uid>`, so agent bootstrap fails (home-manager #9629). Per-user plists must be owned by that user, daemons'
by root, and "must disallow group and world writes", since writability "allows one to specify
which executable will be launched".

**Keys** (launchd.plist(5)): `Label` (`<Label>.plist`); `ProgramArguments`; `RunAtLoad` ("should
be avoided"; implied by `KeepAlive`); `KeepAlive` bool or OR-ed dict — `SuccessfulExit`,
`Crashed`, `PathState`, `OtherJobEnabled` (`NetworkState` unimplemented); `WatchPaths`/`PathState`
"highly discouraged" (lossy); `MachServices` (XPC check-in); `Sockets` — launchd creates *and
owns* the socket; the job fetches fds via `launch_activate_socket(name, &fds, &cnt)` (launch(3));
keys `SockPathName`, `SockPathOwner/Group/Mode` (decimal), `SockType`, `SockPassive`;
`StandardOutPath`/`StandardErrorPath`; `EnvironmentVariables` (default env only `PATH=/usr/bin:
/bin:/usr/sbin:/sbin`); `ProcessType` = `Background|Standard|Adaptive|Interactive`;
`ThrottleInterval` — default **10 s** between spawns; `ExitTimeOut` — SIGTERM→SIGKILL grace, 0 =
infinity; `LimitLoadToSessionType` agent-only. Jobs must not fork/daemon(3); exit on SIGTERM.

**Commands** (`load`/`unload` are LEGACY; "Recommended alternative subcommands: bootstrap |
bootout | enable | disable"): `launchctl bootstrap gui/$UID <plist>` · `bootout gui/$UID/<label>`
(or `system/…`) · `enable|disable` — "state persists across boots", so uninstall must undo it ·
`kickstart -k [-p]` · `print` · `print-disabled gui/$UID` · `blame` · `kill SIGTERM <target>` ·
legacy `list`, `stop`, `start`.

**SMAppService** (macOS 13+): helpers "that live inside an app's main bundle";
`agent(plistName:)`, `daemon(plistName:)`, `register()`/`unregister()`, "subject to user
approval". Unusable from a CLI tarball.

**Call:** personal → agent in `~/Library/LaunchAgents`; machine → `/Library/LaunchDaemons` daemon
as `_codex`, plus a per-user worker in each `gui/<uid>`.

## 2. systemd

**Scope.** `/usr/lib/systemd/system` (packages) < `/run/systemd/system` < `/etc/systemd/system`;
user units in `~/.config/systemd/user`, one manager per user started at login;
`loginctl enable-linger $USER` starts it at boot and keeps it after logout; `--user` needs
`XDG_RUNTIME_DIR`.

**Contract.** `Type=notify` starts only on `sd_notify("READY=1")`; also `STATUS=`, `STOPPING=1`
(final), `RELOADING=1`+`MONOTONIC_USEC=`. `Type=notify-reload` beats `ExecReload=`: SIGHUP, then
`READY=1`. `WatchdogSec=` exports `WATCHDOG_USEC`; a late `WATCHDOG=1` → SIGABRT →
`Restart=on-failure|on-watchdog|always`. `RestartSec=` 100 ms default, `RestartSteps=`/
`RestartMaxDelaySec=` backoff, limit 5 starts per 10 s. `RuntimeDirectory=` → `/run/<name>`,
innermost subdirs removed at stop; `StateDirectory=` → `/var/lib/<name>`, kept.
`ExecReload`/`ExecStop` must wait synchronously; `TimeoutStopSec=` (90 s) then SIGKILL. Socket
activation: `.socket` (`ListenStream=`, `FileDescriptorName=`), `.service` `Sockets=`,
`LISTEN_FDS`/`LISTEN_FDNAMES` via `sd_listen_fds(3)`; systemd holds the socket across restarts,
and `FDSTORE=1` + `FileDescriptorStoreMax=` keeps fds across restarts.

**Commands**: `systemctl --user enable --now codexd` · `daemon-reload` ·
`show -p ActiveState,SubState,MainPID,NRestarts` · `systemd-analyze verify codexd.service` ·
`journalctl -u codexd -o json`.

## 3. OpenRC (Alpine, Gentoo)

`/etc/init.d/<name>` runs under `openrc-run(8)`; vars in `/etc/conf.d/<name>`, then
`/etc/rc.conf`. `depend() { need net; use logger; after …; provide … }` (`need` hard, `use` soft
if in runlevel, `want` start if installed, `after` ordering only). Upstream: "Don't write your own
start/stop functions" — declare `command=`, `command_args=`, `pidfile=`, `command_background=true`,
`output_log`/`error_log`,
`supervisor=supervise-daemon`, `respawn_delay=`, hooks `start_pre`/`stop_post`.
`rc-service codexd start|stop|status|restart` · `rc-update add codexd default` · `rc-status`. No
per-user manager (UNVERIFIED for Alpine/Gentoo): run `supervise-daemon` as the user.

## 4. runit, s6, SysV

runit: per-service dir with `./run` (`exec`, no fork) and optional `./finish`; `runsv` restarts
`./run`, and "if ./run or ./finish exit immediately, runsv waits a second"; `runsvdir` scans a dir;
Void symlinks `/etc/sv/x → /var/service/x`; per-user `runsvdir ~/service`; `sv
start|stop|status`. s6: `s6-svscan` → one `s6-supervise` per service dir, `s6-svc -u|-d|-r`,
`s6-svstat`; per-user trees are normal. SysV: LSB-header `/etc/init.d` + `update-rc.d`, no
supervision or readiness protocol — the fallback.

## 5. Upgrade without downtime

The only portable way to keep an endpoint across a restart is for someone else to own the socket:
launchd `Sockets` (retrieved by `launch_activate_socket`), systemd `.socket`/fd store, or an
SCM_RIGHTS handoff (`unix(4)`: payload an int array of descriptors). `SO_REUSEPORT` (Linux since
3.9, socket(7)) lets a second listener bind and the kernel hash connections; macOS semantics are
undocumented on this host — **UNVERIFIED**, don't rely on it there.

Replacing the binary: Linux `open(2)` documents `ETXTBSY` for write access to an executing image,
so in-place `cp` fails: write `gen/<n>/codexd.tmp`, fsync, `rename(2)`, exec the new path. Probe
(macOS 27.3 arm64, ad-hoc-signed binary): in-place overwrite succeeded (no ETXTBSY), the process
survived ≥0.6 s, and rename-over kept the old inode alive — convention, not enforcement. Nix
store objects are "immutable file system data" under `/nix/store`: upgrade = new path + switch;
the running inode survives, the old path can be collected. Homebrew's plist runs `opt/<name>`:
the upgrade lands at next start. Use generations:
`<prefix>/gen/<n>/codexd`, `current` swapped by rename, last two kept.

Reload vs restart: in-process reload (SIGHUP) only when code is unchanged; new code needs
`execve` (inherited fds without `FD_CLOEXEC`). Prefer a durable store (SQLite/WAL) so restart is
stateless; else hand off descriptors and cursors over a socketpair with SCM_RIGHTS, exiting only
after the new process acknowledges.

## 6. Client-state continuity

Clients assume one stable UDS path owned by the supervisor, retry with backoff (100 ms → 5 s cap) and treat EOF/`ECONNREFUSED` as reconnect, not failure. Sessions carry a monotonic event
cursor; `subscribe(since=cursor)` replays from the journal; the resume token is
`(protocol_version, session_id, daemon_generation, cursor)`. A generation mismatch triggers one
re-handshake (`hello` → version, instance id) and re-subscribe. Mutations
carry a client idempotency key, deduped against a recent-keys table, so a retry across the restart
applies once. Prior art: LSP clients
re-send `initialize`+`didOpen` (state in the client); tmux/ssh-agent hold state in the server and
clients re-attach; dbus reloads in place (`busctl call … ReloadConfig`); `systemctl --user daemon-reexec` keeps state.

## 7. Install locations and packaging

Packages: `/usr/bin` + `/usr/lib/systemd/system`; Debian `dh_installsystemd` installs units and
writes preinst/postinst/prerm via `deb-systemd-helper`, stops then starts on upgrade unless
`--restart-after-upgrade`, and `--no-enable`/`--no-start` leave enabling to the user. Arch uses
`/usr/lib/systemd/system`, admins `/etc/systemd/system` (UNVERIFIED: a written "do not enable" policy). OpenRC: `/etc/init.d` + `/etc/conf.d`. Locally built: `/usr/local`, or `/opt` for a
versioned drop (`/opt/homebrew` on arm64 macOS). Self-install: `~/.local/bin/codexd` →
`…/gen/<n>/codexd`, state `~/.local/state/codex-engine`, config `~/.config/codex-engine`, unit in
`~/.config/systemd/user` or `~/Library/LaunchAgents`. Homebrew `brew services`: no sudo →
`~/Library/LaunchAgents` or `~/.config/systemd/user`; sudo → `/Library/LaunchDaemons` or
`/usr/lib/systemd/system`; plist `sh.brew.<formula>.plist` (7.0.21). Formula DSL: `run`,
`keep_alive`, `run_type`, `restart_delay`, `stop_timeout`, `throttle_interval`, `sockets`,
`process_type`, `environment_variables`, `log_path`. Nix: home-manager `launchd.agents.<name>`
(activates into `gui/$UID`) and `systemd.user.services.<name>`; nix-darwin `launchd.daemons.<name>`
/ `launchd.user.agents.<name>` (`serviceConfig`); switch, then restart. The upgrade is a daemon command
(`codex daemon upgrade`).

## (a) Capability matrix

|Manager|install|enable / load|start|inspect|stop|unload|uninstall|
|---|---|---|---|---|---|---|---|
|launchd agent `gui/$UID` \| daemon `system` |plist → `~/Library/LaunchAgents/` or `/Library/LaunchDaemons/` (root:wheel 0644)|`launchctl bootstrap gui/$UID <plist>`|`launchctl kickstart -k gui/$UID/<label>`|`launchctl print gui/$UID/<label>`; `blame`; `list`|`launchctl kill SIGTERM gui/$UID/<label>`|`launchctl bootout gui/$UID/<label>`|bootout, rm plist, `enable` (clear disabled bit)|
|systemd system \| `--user`|unit → `/etc/systemd/system/` or `~/.config/systemd/user/`|`systemctl [--user] daemon-reload; enable codexd`|`systemctl [--user] start codexd`|`systemctl [--user] show -p …`; `journalctl -u`|`systemctl [--user] stop codexd`|`systemctl [--user] disable`|`disable --now`, rm, `daemon-reload`, `reset-failed`|
|OpenRC|`/etc/init.d/codexd`, `/etc/conf.d/codexd`|`rc-update add codexd default`|`rc-service codexd start`|`rc-service codexd status`; `rc-status`|`rc-service codexd stop`|`rc-update del codexd default`|stop, del, rm both files|
|runit|`/etc/sv/codexd/{run,finish}`|`ln -s /etc/sv/codexd /var/service/`|`sv start /var/service/codexd`|`sv status`|`sv stop`|`rm /var/service/codexd`|rm service dir|
|s6|service dir with `run`|`s6-svscanctl -a <scan dir>`|`s6-svc -u <svdir>`|`s6-svstat <svdir>`|`s6-svc -d <svdir>`|remove link|rm dir|
|fallback|binary only|—|`codexd --supervised`|status socket/json|SIGTERM|—|rm binary, state|

## (b) Layout and templates

Agent `~/Library/LaunchAgents/ai.codex.daemon.plist` (daemon: same dict in
`/Library/LaunchDaemons`, plus `UserName` `_codex`):

```xml
<key>Label</key><string>ai.codex.daemon</string>
<key>ProgramArguments</key><array><string>/Users/me/.local/bin/codexd</string><string>--foreground</string></array>
<key>KeepAlive</key><dict><key>SuccessfulExit</key><false/></dict>
<key>ThrottleInterval</key><integer>10</integer>
<key>ExitTimeOut</key><integer>30</integer>
<key>ProcessType</key><string>Background</string>
<key>Sockets</key><dict><key>Listeners</key><dict>
  <key>SockPathName</key><string>/Users/me/.local/state/codex-engine/daemon.sock</string>
  <key>SockPathMode</key><integer>384</integer></dict></dict>
<key>StandardOutPath</key><string>/Users/me/.local/state/codex-engine/log/daemon.log</string>
```

systemd `codexd.socket` + `codexd.service` (system; `--user` drops `RuntimeDirectory`):

```ini
[Socket]
ListenStream=/run/codex-engine/daemon.sock
SocketMode=0660
[Install]
WantedBy=sockets.target
```
```ini
[Unit]
Requires=codexd.socket
[Service]
Type=notify
ExecStart=/usr/lib/codex-engine/gen/3/codexd --foreground
Restart=on-failure
RestartSec=2
WatchdogSec=30
TimeoutStopSec=30
RuntimeDirectory=codex-engine
StateDirectory=codex-engine
FileDescriptorStoreMax=8
```

OpenRC `/etc/init.d/codexd`: `#!/usr/sbin/openrc-run`; `command=/usr/lib/codex-engine/current/codexd`;
`command_background=true`; `pidfile=/run/codexd.pid`; `supervisor=supervise-daemon`;
`respawn_delay=2`; `output_log=/var/log/codexd.log`; `depend() { need localmount; after logger }`.

## (c) Upgrade protocol

1. **Prepare** — verify artifact, unpack into `gen/<n>/` (temp, fsync, rename); record path,
   sha256, version in the manifest.
2. **Quiesce** — new write jobs get `RETRY` + `Retry-After: 1`; wait for the job ledger to empty
   or `T_drain = 60 s`, then checkpoint the running job.
3. **Handoff** — `sd_notify("STOPPING=1")`, stop accepting, flush the journal. Supervisor-owned
   socket: exit 0 and let the manager respawn into `current`. Self-owned: `sendmsg` listeners plus
   `{generation, cursors}`, wait for `ack`, `_exit(0)`.
4. **Verify** — `READY=1` (systemd) or connect-back; `getpeereid`/`SO_PEERCRED`, journal replay,
   `health`, epoch ≥ prior. Bound 10 s to ready, 5 s to health; fail → 5.
5. **Commit or roll back** — flip `current` (done at handoff; rollback flips it back),
   keep two generations; on failure re-exec the prior generation, which replays the same journal;
   clients ride it out on the retry loop (≤30 s). Delete generation n−2.
6. **Uninstall** — bootout/disable, rm plist/unit, clear the `launchctl enable` bit, rm dirs, keep
   state unless `--purge`.

## (d) Pitfalls

- `load`/`unload` are legacy; `bootstrap` twice fails (bootout first); `disable` persists across boots.
- The 10 s throttle turns a crash loop slow: use `KeepAlive.SuccessfulExit=false`,
  `ThrottleInterval` ≥10.
- Agents do not run before login; daemons cannot see the user's keychain or `gui` session.
- systemd: missing `daemon-reload` runs the old unit; async `ExecStop`/`ExecReload` is killed
  mid-flight; default `KillMode` signals only the main process.
- Supervisor-owned socket paths must not be unlinked on shutdown; a self-bound UDS left by a
  crash is stale and must be removed *before* bind.
- Linux `cp` over a running binary is ETXTBSY: always write-through-rename.
- `sun_path` ≤104 B (macOS) / 108 (Linux): keep runtime paths short.
- Nix: restart before GC. `sudo brew services` runs as root and trusts the prefix owner; journald
  rate-limits long lines; launchd stdout files grow unbounded — rotate.

## Sources (checked 2026-12-21)

`launchd.plist(5)`, `launchctl(1)`, `launch(3)`, `open(2)`, `unix(4)` (macOS 27.3 host) ·
developer.apple.com/documentation/servicemanagement/smappservice ·
freedesktop.org/software/systemd/man/latest/{sd_notify,systemd.service,systemd.exec,systemd.socket,
sd_listen_fds,systemctl,loginctl,systemd-analyze}.html (2026-12-17) ·
man7.org/linux/man-pages/man7/socket.7.html · manpages.debian.org/unstable/openrc/openrc-run.8.en.html
(2026-12-05) · github.com/OpenRC/openrc service-script-guide.md · smarden.org/runit/{runsv,runsvdir}.8.html ·
skarnet.org/software/s6/s6-supervise.html (2026-10-19) · docs.brew.sh/Manpage + Formula-Cookbook (2026-12-21) ·
wiki.archlinux.org/title/Systemd (2026-12-21) ·
manpages.debian.org/unstable/debhelper/dh_installsystemd.1.en.html (2026-10-13) ·
nix.dev/manual/nix/2.36/store/ · nix-darwin manual `launchd.daemons` · home-manager `launchd.agents`
module + issue #9629.
