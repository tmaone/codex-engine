---
id: "Q62"
type: "q"
title: "When does `gc` remove an artifact?"
status: "closed"
decides: "closed — D323 (researcher triage, owner delegation 2026-12-31)"
defined_in: "§F"
status_cell: "when no enabled extension requires it and it has not been used for 30 days"
default: "when no enabled extension requires it and it has not been used for 30 days"
decides: "user"
refs: ["1.11"]
---

When does `gc` remove an artifact?

**Answer.** Closed by D323 — when unreferenced by any lock/workspace and older than the retention window; never a referenced one..
