---
id: "D361"
type: "dec"
title: "T216 (ORD-212) — embedders, thorough: frozen 531-doc / 212-query set over our corpus (eval/embed/MANIFEST.json), five embedders measured on this host (dense + hybrid BM25 RRF, per subset, latency, cost), levers (instruction prefix −15.4 pp R@10 when omitted; MRL 1024→512→256 costs 4.4/9.1 pp at Qwen3; chunk 512/1024/2048 probe), licences read from the cards; ceiling: dense R@10 0.6199 / nDCG@10 0.5801 and hybrid R@10 0.8051 / nDCG@10 0.8141 (Qwen3-Embedding 0.6B), incumbent bge-small below by 14.6 pp dense / 3.9 pp hybrid R@10; pick: Qwen3-Embedding 0.6B (Apache-2.0), fallback EmbeddingGemma 2 270M (Apache-2.0); Jina v5 nano CC-BY-NC measure-only; larger embedders unmeasured"
status: "agreed"
defined_in: "ORD-212 (T216); owner steer 2027-01-01 (thorough); 2-R103 §4; ORD-179 (T145 semantic tier)"
reason: "ORD-212 (T216) delivered; tests/EMBEDDERS-EXIT.md; results docs/implementation/plans/EMBEDDERS-RESULTS.md; harness eval/embed/; bench row benches/M3.5.md"
refs: ["D0270", "D0358", "D0359", "D0360"]
---

The embedder evaluation of ORD-212 / T216.

1. **Frozen set** (`eval/embed/`, `MANIFEST.json`): 531 corpus documents (plans, decision records,
   exit docs, benches; 1.93M chars, sha256 `da247478…aeb`) and 212 queries (sha256
   `64751d6d…2da`): 60 `exact_identifier`, 40 `code_path`, 66 `title_question`, 30
   `long_document`, 16 hand-written multilingual (FR/DE/ES/IT/PT/NL); graded relevance by
   construction (2 anchor, 1 shares identifier/path or ≥ 2 distinctive title words);
   `build_set.py` is deterministic.
2. **Harness** (`eval/embed/measure.py`, `run_all.sh`, `mrl_from_vec.py`, `prefix_lever.py`,
   `summary.py`): llama-server `--embeddings --pooling <p>`, 1024-char paragraph chunks (2,791),
   document-level metrics (recall@1/5/10/50, MRR, nDCG@10 with gains 2^g−1), hybrid BM25 (k1 1.5,
   b 0.75) + RRF(60), per subset, query latency p50/p95, chunks/s, index bytes, server RSS;
   vectors sidecars saved (`.vec.npz`) so levers recompute without re-embedding.
3. **Five models measured** (host Apple M1 16 GB, llama.cpp 1.2.0 b13368, GGUF builds):
   bge-small-en-v1.5 f16 (incumbent, MIT): dense R@10 0.4739 / nDCG 0.4450, hybrid 0.7661 /
   0.7708; Qwen3-Embedding 0.6B Q8_0 (Apache-2.0, instruction prefix): dense 0.6199 / 0.5801,
   hybrid 0.8011 / 0.8141; EmbeddingGemma 2 270M Q8_0 (Apache-2.0): dense 0.5499 / 0.4973,
   hybrid 0.8051 / 0.8085; EmbeddingGemma 300M QAT Q8_0 (Gemma Terms, gated): dense 0.5127 /
   0.4644, hybrid 0.7939 / 0.8115; Jina v5 nano Q8_0 (CC-BY-NC-4.0, measure-only): dense 0.2804 /
   0.2639, hybrid 0.7220 / 0.5847.
4. **Levers**: hybrid lifts every model overall (+29.2 pp incumbent, +18.1 Qwen3, +25.5
   EmbeddingGemma 2 R@10) but hurts the multilingual slice (Qwen3 dense 0.7072 → hybrid 0.5156).
   Instruction prefix: without it Qwen3 dense R@10 0.4656 (−15.4 pp), nDCG 0.4429. MRL: Qwen3
   1024 → 512 → 256 R@10 0.6199 → 0.5759 → 0.5287; EmbeddingGemma 2 0.5499 → 0.5358 → 0.5267;
   EmbeddingGemma 300M 0.5127 → 0.5018 → 0.3967; bge-small 384 → 256 0.4739 → 0.4462; Jina
   0.2804 → 0.2688 → 0.2558. Chunk probe (EmbeddingGemma 300M) 512/1024/2048 in
   `results/gemma-300m-c512.json` / `-c2048.json`.
5. **Ceiling + pick**: ceiling dense R@10 0.6199 / nDCG 0.5801 (Qwen3-Embedding 0.6B); hybrid
   R@10 0.8051 (EmbeddingGemma 2), nDCG 0.8141 / MRR 0.8876 (Qwen3). Incumbent distance: dense
   −14.6 pp R@10 / −13.5 nDCG; hybrid −3.9 pp R@10 / −4.3 nDCG. **Pick Qwen3-Embedding 0.6B,
   fallback EmbeddingGemma 2 270M**; measure-only ledger: Jina v5 nano; EmbeddingGemma 300M not
   permissive (Gemma Terms).
6. **Licences** (`eval/embed/LICENCES.md`, HF API + README 2027-01-01): apache-2.0 — Qwen3-Embedding
   0.6B/4B/8B, EmbeddingGemma 2, Nomic v2, voyage-4-nano, gte-Qwen2-1.5B, Arctic L v2.0, Granite
   97M R2, mxbai-embed-large-v1; mit — bge-small, bge-m3, multilingual-e5-large,
   e5-mistral-7b-instruct, harrier-oss-v1-270m/0.6b, Stella 400M, KaLM mini v1.5; cc-by-nc-4.0
   measure-only — Jina v3, Jina v5, NV-Embed-v2, Linq-Embed; Qwen Research License — Jina v4;
   Gemma Terms (gated) — EmbeddingGemma 300M. Not found (404): Harrier-OSS-v1-27B, gte-Qwen3-8B,
   KaLM-embedding-gemma3-12B-2511.
7. **Carried**: only 5 models measured (the ceiling is theirs, not the list's); queries are
   deterministic constructions → hybrid flattered; one GGUF build per model (no fp32 vs int8);
   context-window and semantic-chunking levers not run; ONNX-only models not runnable through
   llama.cpp; multilingual slice n=16.
