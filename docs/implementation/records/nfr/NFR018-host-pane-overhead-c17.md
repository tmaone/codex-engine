---
id: "NFR18"
type: "nfr"
title: "Host pane overhead (C17)"
status: "agreed"
defined_in: "§C"
target: "keystroke → child write ≤ 2 ms p95; pty parse + render ≤ 8 ms p95 per frame; startup overhead over running the tool in a bare terminal ≤ 150 ms; emulator model ≤ 4 MB per pane at 2,000 lines of scrollback"
measured_at: "bench, 80×24 and 200×50 panes"
refs: ["M.5", "M.6"]
---

Host pane overhead (C17) — keystroke → child write ≤ 2 ms p95; pty parse + render ≤ 8 ms p95 per frame; startup overhead over running the tool in a bare terminal ≤ 150 ms; emulator model ≤ 4 MB per pane at 2,000 lines of scrollback
