---
id: "D190"
type: "dec"
title: "The runtime profile is measured and pinned (8192/4096 ctx, 4 threads, batch 4096, default "
status: "agreed"
defined_in: "§E.1"
status_cell: "agreed (v3.6)"
reason: "2-R37"
reversal: "A knob returns only with a 20-doc quality run and a turn-total measurement"
refs: ["30.7", "S.3", "T.11", "T.2", "T.4"]
---

The runtime profile is measured and pinned (8192/4096 ctx, 4 threads, batch 4096, default ubatch, flash auto, KV f16, mmap on, mlock off, `-ngl 99`, one context per process); prefix/KV state reuse by `state_seq_get`/`state_seq_set` is mandatory on the runtime path
