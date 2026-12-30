---
id: "R351"
type: "req"
title: "An automated characterisation pipeline (verify → compat → speed → quality → combo → adopt) producing a characterisation record per model/variant, for every candidate including rejected ones (with the failing number)"
status: "folded"
defined_in: "§30.18"
priority: "P0"
status_cell: "SR-16 addendum"
refs: ["30.18"]
---

The repository pipeline `eval/models/` runs verify (source, licence, sha256, params, context, arch from the file), compat (runtime load, grammar/JSON-schema, template/tokenizer, tool-call probes), speed (tok/s, load, RSS/VRAM at 4K/8K/16K, MoE/engram behaviour), quality (class gates: language ladder, `eval/coding/`, semantic subset, rerank) and combo (a binding profile), producing a characterisation record (JSON) that feeds the roster and a D record. Rejected candidates are kept with the failing number. Rules start from the measured profile §30.7 and the ladder §32.8.
