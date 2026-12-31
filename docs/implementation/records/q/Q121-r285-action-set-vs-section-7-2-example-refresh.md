---
id: "Q121"
type: "q"
title: "R285 closed action set vs §7.2 example `bin.rg.env~refresh` — missing action or illustrative example?"
status: "closed"
decides: "closed — D325 (researcher triage, owner delegation 2026-12-31)"
defined_in: "§7.2"
refs: ["7.4"]
---

`ActionKind` is the closed R285 action set `{verify, on_fail, dry_run, undo}`, but §7.2 prose uses `bin.rg.env~refresh`, which the parser rejects as an unknown action (`E_PARSE`). Either the example is illustrative or the closed set misses an action. Raised by T5 (ORD-005 RESULT note 2) and repeated in M0-RESULTS §6.2.

**Answer.** Closed by D325 — reword the example to a real action (`~verify`) — the closed set stands..
