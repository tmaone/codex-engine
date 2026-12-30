---
id: "R348"
type: "req"
title: "A derived, explainable, versioned, overridable tuning profile per (model, variant, host): variant choice that fits, ctx/threads/batch/GPU layers, MoE expert placement and caches, engram ssd|ram; `codex models tune --measure` pins a measured profile"
status: "folded"
defined_in: "§30.16"
priority: "P0"
status_cell: "SR-16"
refs: ['30.16', '30.7', '30.6']
---

For each enlisted (model, variant, host) the engine derives `models.tuning.<id>` from `models.host.*` and the variant fit record: largest fitting variant, `ctx`, `n_threads`, `n_batch`, `n_ubatch`, `n_gpu_layers`, MoE `n_cpu_moe` / `moe_cache_mib` / `moe_cache_host_mib` / `moe_cache_cpu_share`, `engram` ssd|ram, `mmap`, `estimated_rss_mb`, `source` derived|measured|user, `tuning_version`. Explainable (`models why`), cached in `state/models/tuning.json`, audited on change, overridable `[models.tuning.<id>]`; `--measure` pins the fastest in-budget profile.
