---
id: "R8"
type: "req"
title: "Reads are synchronous. A write is acknowledged before it is on disk (≤ 5 ms) and commits w"
status: "folded"
defined_in: "§B.3"
priority: "P0"
status_cell: "binding T4"
refs: ["9.2", "A", "D", "G.1", "G.2", "M.5"]
---

Reads are synchronous. A write is acknowledged before it is on disk (≤ 5 ms) and commits within a bounded delay (§24.7). After acknowledgement the writing client reads its own write
