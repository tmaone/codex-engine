---
id: "D161"
type: "dec"
title: "D161 — 2B host requirements (M1 16 GB, llama.cpp 1.2.0, Q4_K_M, ctx 8192, -ngl 99): RSS 1."
status: "agreed"
defined_in: "§R"
status_cell: "agreed"
refs: []
---

**D161 — 2B host requirements** (M1 16 GB, llama.cpp 1.2.0, Q4_K_M, ctx 8192, `-ngl 99`): RSS
1.67 GB; ~500 prompt tok/s and ~31 gen tok/s; TTFT 5.4 s at a 12k-char document (2,758 tokens);
4 threads best; 4-slot batching gives +18 % aggregate for 3.4× latency (only for batches);
greedy output byte-identical across runs; failures are loops (duplicate fill, whitespace
runaway), not malformed JSON.
