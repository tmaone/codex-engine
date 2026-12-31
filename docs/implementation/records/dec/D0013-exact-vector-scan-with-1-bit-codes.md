---
id: "D13"
type: "dec"
title: "Exact vector scan with 1-bit codes + int8 rescore; no ANN/HNSW in v1"
status: "agreed"
defined_in: "§E.0"
status_cell: "agreed (design round)"
reason: "V49: 100k f32 scan is 10.5 ms on an M1; 1-bit cuts bytes 32×; ANN adds tuning and drift for a corpus this size"
reversal: "Corpus > 500k chunks, or p95 > 100 ms → add HNSW"
refs: ["25.5", "26.6", "H", "M.5"]
---

Exact vector scan with 1-bit codes + int8 rescore; no ANN/HNSW in v1
