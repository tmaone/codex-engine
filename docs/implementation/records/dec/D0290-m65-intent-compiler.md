---
id: "D290"
type: "dec"
title: "M6.5 decisions: intent is an `intent.<id>` cell with six grounded fields (goal, objects, destination, constraints, success, report); the dry-run names every enumerated set and is both tool preview and the engine's own diff; capability registry keeps licence as a column (never a filter) and turns a missing tool into an `ensure` step; the plan DAG compiles onto the M8.5 contract executor; verification against authoritative counts (Photos library via its sqlite `ZASSET`); undo reverses the DAG; agent surface `intent.plan/run/verify/report` bounded to 20 evidence items"
status: "agreed"
defined_in: "Annex D"
reason: "M6.5 sign-off (ORD-152, T156)"
refs: ["15.1", "15.2", "15.3", "15.4", "15.5", "15.6", "15.8", "15.9", "13.6"]
---

M6.5 closed 2026-12-30: 938 tests; `tests/M6.5-EXIT.md`. An intent is a cell registered before
execution; enumeration is a graph query (metadata-only, provenance), never an LLM list; the
ensure chain is present → package manager → cannot (on-demand runners carried); a plan is a
typed DAG executed through the M8.5 contract executor; verification uses the authority (the
Photos library count from its database); undo reverses the DAG. Carried: §8 `intent.*`
builtins in `codex-lang`, intent facet variants in `codex-proto`, on-demand runner execution,
lease arbitration inside `intent.run`.
