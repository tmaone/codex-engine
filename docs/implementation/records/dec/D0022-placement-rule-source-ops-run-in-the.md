---
id: "D22"
type: "dec"
title: "Placement rule: source ops run in the session worker, value ops and display at the endpoin"
status: "agreed"
defined_in: "§E.1"
status_cell: "agreed (design round)"
reason: "C5: a pure client-server split would add latency on large sets and strip scripting from the endpoints. The data-flow line keeps the truth in one place and the computation where the data is"
reversal: "If endpoints prove unable to share the evaluator (a surface in another language), expose a \"pipeline in the daemon\" mode for that surface only"
refs: []
---

Placement rule: source ops run in the session worker, value ops and display at the endpoint; one `codex-lang` crate in both; large sets move as `StreamHandle` pages; glue/provider policy at the endpoint
