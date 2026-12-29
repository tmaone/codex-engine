---
id: "NFR3"
type: "nfr"
title: "Write latency"
status: "agreed"
defined_in: "§C"
target: "plan+validate ≤ 5 ms p99 · synchronous `committed` ≤ 50 ms p50 / ≤ 250 ms p99 · `accepted` ack ≤ 5 ms"
measured_at: "ack = tool reply; commit = rename complete"
refs: ["24.2", "G.1", "M.5", "M.6", "M.7"]
---

Write latency — plan+validate ≤ 5 ms p99 · synchronous `committed` ≤ 50 ms p50 / ≤ 250 ms p99 · `accepted` ack ≤ 5 ms
