---
id: "R293"
type: "req"
title: "`job(…)` is a pure value; `.dispatch()` returns `Handle{id, unit, submitted_at}` with `sta"
status: "folded"
defined_in: "§B.6"
priority: "P1"
status_cell: "V325"
refs: []
---

`job(…)` is a pure value; `.dispatch()` returns `Handle{id, unit, submitted_at}` with `status`, `wait`, `cancel`, `logs`; re-dispatch = new handle, old kept (§8.12)
