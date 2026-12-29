---
id: "NFR17"
type: "nfr"
title: "Workspace responsiveness (C18, C22)"
status: "agreed"
defined_in: "§C"
target: "input → echo ≤ 16 ms p95 while a host pane streams; full redraw of 200×50 ≤ 4 ms; idle: no frame loop, ≤ 1% CPU, tick wakes only"
measured_at: "test rig with a synthetic 60 Hz pty producer"
refs: ["21.10", "21.7", "D", "G.1", "M.3", "M.6"]
---

Workspace responsiveness (C18, C22) — input → echo ≤ 16 ms p95 while a host pane streams; full redraw of 200×50 ≤ 4 ms; idle: no frame loop, ≤ 1% CPU, tick wakes only
