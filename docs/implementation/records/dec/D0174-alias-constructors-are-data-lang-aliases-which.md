---
id: "D174"
type: "dec"
title: "Alias constructors are data (`lang.aliases`) which lowering maps onto `fs`, `env`, `pkg`, "
status: "agreed"
defined_in: "§E.1"
status_cell: "agreed (r20)"
reason: "D-1"
reversal: "A user alias that collides with a prelude verb is refused"
refs: []
---

Alias constructors are data (`lang.aliases`) which lowering maps onto `fs`, `env`, `pkg`, `jobs` — they never rename an existing path
