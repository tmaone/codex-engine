---
id: "R350"
type: "req"
title: "Dynamic quantisation schemes and MoE/engram offload are first-class variant properties (loads_bytes not file_bytes); dynamic-quant candidates tested against the adopted variants before adoption"
status: "folded"
defined_in: "§30.14"
priority: "P0"
status_cell: "SR-16"
refs: ['30.14', '30.16']
---

A variant names its quantisation scheme (e.g. Unsloth Dynamic v3.5 per-tensor mixed quant on Qwen4-35B-A3B) and its offload (`engram` on SSD, experts on CPU with `n_cpu_moe` and GPU/host caches); fit is judged by `loads_bytes`, not `file_bytes`. A dynamic-quant candidate is measured against the adopted variant on the class gates (language ladder, semantic subset, coding/terminal set) with tok/s, RSS and SSD behaviour recorded (2-R98) before adoption.
