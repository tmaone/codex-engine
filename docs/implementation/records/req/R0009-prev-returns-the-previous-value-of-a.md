---
id: "R9"
type: "req"
title: "`@prev` returns the previous value of a cell (a ring of depth 8 in memory, spilled to the "
status: "folded"
defined_in: "§B.3"
priority: "P1"
status_cell: "binding T4"
refs: ["D", "G.1", "G.2", "M.5"]
---

`@prev` returns the previous value of a cell (a ring of depth 8 in memory, spilled to the history file); `rollback` restores a value. Rollback is *re-application*, not byte reversion (D20)
