### I.6 Runtime memory tiers (round 15, D134)

Soft targets for the whole resident working set (weights + runtime arenas + KV cache at the
configured context + resident index pages), sampled after 5 minutes of use; never a hard limit.

| Tier | Soft target | Composition | Degrade order on pressure |
|---|---|---|---|
| `slim` | **400–700 MB** | small int8 embedder (32–162 MB) + optional slim LLM (0.35–0.5 GB) | LLM off → embedder only |
| `standard` (default) | **2.0–2.5 GB** | code embedder 162 MB + lazy reranker 80–150 MB + 0.8B/2B Q4 LLM (0.5–1.3 GB) | reranker off → LLM to 0.8B → LLM off |
| `max` | **4–5 GB upper soft bound** | EmbeddingGemma-2 Q8 (~0.3 GB) + bge-reranker-v2-m3 int8 (0.57 GB) + 2B/4B Q4 LLM or 0.8B + LoRA (1.3–2.7 GB) + runtime | LLM 4B → 2B → 0.8B → off; reranker last |

- The numbers are **targets with hysteresis**: crossing a target emits `model.degraded` and
  applies the next degrade step; falling below 90 % for 60 s restores it. `status` and
  `eng.metrics.models` report the tier, the sampled working set and the target.
- The **max tier may become the default** when the NL/NLI fidelity of the local model justifies it
  (§30.9, D134); the tier is a configuration, not a statement about the machine.
- The base daemon without a model still obeys NFR5 (≤ 60 MB idle), which is therefore not the
  runtime tier figure.
