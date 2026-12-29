---
id: "R307"
type: "req"
title: "Operations are keyed `(name, label)` for labels held by ≥ 2 hosts; the label is the only c"
status: "folded"
defined_in: "§B.6"
priority: "P0"
status_cell: "2-R34"
refs: []
---

Operations are keyed `(name, label)` for labels held by ≥ 2 hosts; the label is the only cross-host join key, from a versioned `label-map`; `resolves_to` carries the host's class; the resolver returns the host's argv fragment or an explicit `program_not_installed` / `behaviour_unavailable_on_host` error — no substitution (§32.8)
