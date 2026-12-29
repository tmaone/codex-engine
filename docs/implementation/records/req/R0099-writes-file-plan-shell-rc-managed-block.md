---
id: "R99"
type: "req"
title: "Writes: file plan (shell rc managed block, `environment.d`, codex config, agent profile) o"
status: "folded"
defined_in: "§B.6"
priority: "P0"
status_cell: "C45"
refs: ["G.1", "M.7"]
---

Writes: file plan (shell rc managed block, `environment.d`, codex config, agent profile) or consented API (`launchctl setenv` in the `gui/<uid>` domain, LaunchAgent plist); never `/etc`; effective at next `exec` (§10.4)
