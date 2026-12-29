---
id: "D189"
type: "dec"
title: "The decoder engine is `llama-cpp-2 =0.1.161` (`common`, `metal`, `llguidance`; `+openmp` o"
status: "agreed"
defined_in: "§E.1"
status_cell: "agreed (v3.6)"
reason: "2-R33"
reversal: "If a model needs an architecture the crate cannot load, `llama-cpp-4` is the escape hatch; re-run `maskcheck`/`tokcheck` on any bump"
refs: ["30.5", "S.3", "T.1", "T.11", "T.2"]
---

The decoder engine is `llama-cpp-2 =0.1.161` (`common`, `metal`, `llguidance`; `+openmp` on Linux) with `llguidance 1.11.0` / `toktrie 1.11.0`; the JSON Schema is compiled by LLGuidance per turn; GBNF is a fallback only; `mistral.rs`, `candle`, `mlx-rs` and `ort`-as-decoder rejected (supersedes the broad-build clause of D188)
