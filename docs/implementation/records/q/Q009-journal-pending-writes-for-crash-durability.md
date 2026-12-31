---
id: "Q9"
type: "q"
title: "Journal pending writes for crash durability?"
status: "closed"
decides: "closed — D317 (researcher triage, owner delegation 2026-12-31)"
defined_in: "§F"
status_cell: "no journal in v1; flush on idle and on shutdown"
default: "no journal in v1; flush on idle and on shutdown"
decides: "user"
refs: []
---

Journal pending writes for crash durability?

**Answer.** Closed by D317 — yes — an intent record before commit, resolved on next start..
