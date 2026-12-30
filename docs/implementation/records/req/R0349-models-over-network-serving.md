---
id: "R349"
type: "req"
title: "Model serving over the codex network: `models.serve` grant, MODEL_CAPS/INFER/EMBED/RERANK ops, remote bindings, both-sides audit, local fallback; the parse hot path stays local by default"
status: "folded"
defined_in: "§30.17"
priority: "P0"
status_cell: "SR-16"
refs: ['30.17', '37.2', '37.4']
---

A node with the `models.serve` grant (`{classes, max_concurrent, ctx_max, allow_remote_context}`) serves an enlisted model on the op protocol: `MODEL_CAPS`, `MODEL_INFER` (stream, schema/grammar), `MODEL_EMBED`, `MODEL_RERANK` — DRISL, grant-gated, audited both sides. `node.<alias>.models.<class>[.<function>]` is a bindable target; unavailable/refused → local fallback (`degraded`) or `E_MODEL_UNAVAILABLE`. The parse hot path stays local by default; a third-party hosted API is not a target (Q125).
