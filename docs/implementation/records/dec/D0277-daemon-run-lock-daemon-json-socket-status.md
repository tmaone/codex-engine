---
id: "D277"
type: "dec"
title: "`codex daemon run`: lock `<state>/daemon.lock`, atomic `daemon.json`, socket (CODEX_SOCKET else macOS ~/Library/Runtime/codex/daemon.sock, Linux $XDG_RUNTIME_DIR/codex/daemon.sock; sun_path checked), `ping`/`status` ops, signal-hook SIGTERM/SIGINT → exit 0, SIGHUP reload, log; `service status` merges manager + daemon + live socket"
status: "agreed"
defined_in: "§18.6"
reason: "M7.0-RESULTS.md (ORD-138)"
refs: ["18.3", "18.4", "18.6"]
---

Single instance via lock file 0600 (second instance `E_CONFLICT` naming the pid); stale socket
removed only after a failed ping, live ping refuses with the pid. `daemon.json` {pid, version,
started_at, state_dir, socket, epoch, workers, queue_depth, last_restart}. Runtime dir 0700,
socket 0600; when the default overflows the sun_path limit → `/tmp/codex-<uid>/daemon.sock`.
`signal-hook` 0.3 (forwarding thread, 50 ms drain loop). Idle: blocking accept, no busy-spin, no
redraw. `service status --json` adds pid, uptime_s, version, socket, workers, queue_depth,
last_restart, reloads, segment, live; missing pieces null. Log `state/logs/daemon.log` (no
rotation).