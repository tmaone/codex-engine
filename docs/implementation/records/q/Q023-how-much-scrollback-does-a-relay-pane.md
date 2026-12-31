---
id: "Q23"
type: "q"
title: "How much scrollback does a relay pane keep?"
status: "closed"
decides: "closed — D319 (researcher triage, owner delegation 2026-12-31)"
defined_in: "§F"
status_cell: "2,000 lines per pane by default (`--host-scrollback`), halved when more than four host panes are open; alt-screen programs have no scrollback by definition"
default: "2,000 lines per pane by default (`--host-scrollback`), halved when more than four host panes are open; alt-screen programs have no scrollback by definition"
decides: "implementer"
refs: ["21.5"]
---

How much scrollback does a relay pane keep?

**Answer.** Closed by D319 — a 10,000-line ring per relay pane..
