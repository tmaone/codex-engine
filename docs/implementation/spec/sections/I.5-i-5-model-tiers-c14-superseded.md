### I.5 Model tiers (C14) — **superseded by §26.8 / §30.6 / D125 / D134** (round 14–15)

The note wants the best available model *and* a fallback that a 200–300 MB machine budget can
carry. Both are policy, and the policy is a tier:

| Tier | Model | RAM target | Disk | When |
|---|---|---|---|---|
| `full` | the latest/best jina embedding model available at build time (v0.2 baseline: `jina-embeddings-v2-base-code`, 768d; upgraded as jina releases) | uncapped by policy; must still load lazily and unload idle | as published | default on a workstation |
| `lite` | the quantised 161M encoder at int8/1-bit (`jina-embeddings-v2-base-code` q, 768d) plus the 1-bit index | **≤ 300 MB RSS** | ≤ 300 MB | default on a laptop under memory pressure, and the CI target |

- A tier is a *named pair* `(model_id, dim, quant)` in the index namespace (D14) — switching tiers
  does not corrupt the other index, and `status()` reports which is loaded and how much it costs.
- `lite` is a hard gate, not an aspiration: if it exceeds 300 MB, the model does not ship as lite
  (it falls back to the next smaller jina encoder, or to BM25-only with `@semantic = "unavailable"`).
- The `full` tier exists so the "no compromises" statement (T6) has a place to live without
  contradicting T7's refusal of an 8 GB model: no compromise *inside the declared budget*, and the
  budget is a tier the user picks.
- Reranker stays optional in both tiers (§I.3's 1.1 GB line is why).
