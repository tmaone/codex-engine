---
id: "R219"
type: "req"
title: "Dry-run is the engine's pure diff: `mv`, `cp`, `rm`, `fdupes`, `jdupes` carry `dry_run: nu"
status: "folded"
defined_in: "§B.6"
priority: "P0"
status_cell: "C87-6"
refs: []
---

Dry-run is the engine's pure diff: `mv`, `cp`, `rm`, `fdupes`, `jdupes` carry `dry_run: null`; `iterate` writes per-item compensation entries; every op has a `CompensationClass` (§15.5, §24.6, §27.5)
