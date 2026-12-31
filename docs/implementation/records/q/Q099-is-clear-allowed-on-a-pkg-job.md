---
id: "Q99"
type: "q"
title: "Is `@clear` allowed on a `pkg`/`job` call that needs `PATH`?"
status: "closed"
decides: "closed — D322 (researcher triage, owner delegation 2026-12-31)"
defined_in: "§F"
status_cell: "open — `@clear` plus explicit `PATH` only"
default: "open — `@clear` plus explicit `PATH` only"
decides: "clearing PATH breaks the child silently"
refs: ["T.2"]
---

Is `@clear` allowed on a `pkg`/`job` call that needs `PATH`?

**Answer.** Closed by D322 — no — refuse..
