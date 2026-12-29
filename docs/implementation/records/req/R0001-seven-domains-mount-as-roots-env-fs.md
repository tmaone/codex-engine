---
id: "R1"
type: "req"
title: "Seven domains mount as roots: `env`, `fs`, `bin`, `config`, `shell`, `pkg`, `fn` (plus `jo"
status: "folded"
defined_in: "§B.1"
priority: "P0"
status_cell: "binding T2/T3/T6"
refs: ["B.0", "D", "G.1", "G.2", "M.3", "M.6"]
---

Seven domains mount as roots: `env`, `fs`, `bin`, `config`, `shell`, `pkg`, `fn` (plus `jobs`, R23). Each has a resolver; a domain with no provider on this machine exists and reports `@status = "absent"` rather than failing
