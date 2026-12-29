---
id: "R299"
type: "req"
title: "A `ProgramCard` is thirteen field records plus `undocumented_candidates[]`, each an envelo"
status: "folded"
defined_in: "§B.6"
priority: "P0"
status_cell: "23 §3"
refs: []
---

A `ProgramCard` is thirteen field records plus `undocumented_candidates[]`, each an envelope `{value, provenance}` with `record_id` = sha256 of `{field, depends_on, versions, value}` and an append-only `provenance.jsonl`; the schema is additive within 1.x (§32.7)
