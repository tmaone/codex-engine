---
id: "R298"
type: "req"
title: "Prefix state reuse by `state_seq_get`/`state_seq_set` on the one long-lived context is man"
status: "folded"
defined_in: "§B.6"
priority: "P0"
status_cell: "2-R37"
refs: []
---

Prefix state reuse by `state_seq_get`/`state_seq_set` on the one long-lived context is mandatory on the runtime path; the state is cached with `state_seq_save_file` keyed by prefix hash + KV type + `n_ctx`; `kv_cache_seq_rm` is not usable on the Qwen3.5 hybrid (§30.7, NFR82)
