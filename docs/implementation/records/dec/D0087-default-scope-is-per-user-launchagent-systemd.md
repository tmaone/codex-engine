---
id: "D87"
type: "dec"
title: "Default scope is per-user (LaunchAgent / systemd --user / runtime dir); system scope only "
status: "agreed"
defined_in: "§E.1"
status_cell: "agreed (design round)"
reason: "C53"
reversal: "If systemd user + linger is unavailable, `codex service install` reports and offers system scope"
refs: []
---

Default scope is per-user (LaunchAgent / systemd --user / runtime dir); system scope only with `--system`; OpenRC has no user manager so Alpine is system or foreground
