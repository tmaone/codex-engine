---
id: "D125"
type: "dec"
title: "Model stack as configurable tiers: ≈200 MB (int8 embedder only), ≈700 MB (int8 embedder + "
status: "agreed"
defined_in: "§E.1"
status_cell: "agreed (r12)"
reason: "V278–V285"
reversal: "If a smaller model matches on the eval set, step down"
refs: ["11.5", "26.8", "E.0", "I.5", "M.3", "M.7"]
---

Model stack as configurable tiers: ≈200 MB (int8 embedder only), ≈700 MB (int8 embedder + 0.8B Q4 parser + lazy reranker), ≈1.5 GB (300M Q8 + reranker int8 + 0.8B Q4); models not in fastembed get their own ONNX entries; build-time classification is a fine-tuned / embedding-kNN classifier over our labelled seed
