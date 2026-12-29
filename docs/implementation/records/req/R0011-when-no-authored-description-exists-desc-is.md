---
id: "R11"
type: "req"
title: "When no authored description exists, `@desc` is generated from (domain, kind, type, source"
status: "folded"
defined_in: "§B.2"
priority: "P1"
status_cell: "binding T4"
refs: ["G.1", "G.2"]
---

When no authored description exists, `@desc` is generated from (domain, kind, type, source comments, adapter) — e.g. "config value: integer, 1–128, NGINX worker process count" — and marked `@desc_origin = "generated"`. Authored descriptions override and are marked `"authored"`
