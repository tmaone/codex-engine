---
id: "R33"
type: "req"
title: "Every callable exposes a typed switch schema (`@switches` + `@help`): name, type, arity, d"
status: "folded"
defined_in: "§B.6"
priority: "P0"
status_cell: "C10"
refs: ["D", "G.1"]
---

Every callable exposes a typed switch schema (`@switches` + `@help`): name, type, arity, default, help string. Arguments are type-checked at call time. Tools with no recipe are usable without the user or agent ever reading `--help` (§8.6)
