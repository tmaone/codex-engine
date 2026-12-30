---
id: "R345"
type: "req"
title: "Adopted roster entries carry state (adopted|candidate|retired), classes/functions/roles, variants (quant scheme, file/loads bytes, min ram/vram, offload, measured tps and quality, sha256), per-class gates and evidence; adoption needs the class gate, budgets and safety"
status: "folded"
defined_in: "§30.14"
priority: "P0"
status_cell: "SR-16"
refs: ['30.14', '30.10', '32.8']
---

Each `models.adopted.<id>` record has `state` ∈ {adopted, candidate, retired}, family/params/context/licence, `classes[]`/`functions[]`/`roles[]`, `runtime`, `variants.<quant>` (scheme, format, file_bytes, loads_bytes, min_ram_mb, min_vram_mb, offload{engram,explorers…}, tokens_per_sec, quality scores, sha256), `gates.<class>`, `evidence`, `record`, `fit`. Adoption requires the gate for each class claimed, the tier budgets and safety; a failing candidate stays `candidate` with the failing number, never dropped.
