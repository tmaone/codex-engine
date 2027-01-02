# EVAL-COMPLETION-EXIT — T220 (ORD-216) — exit (PARTIAL delivery, 2027-01-02)

Order: ORD-216 (T220) · Record: D0367 · Engine results:
`docs/implementation/plans/EVAL-ENGINES-RESULTS.md` · Landscape update:
`EVAL-LANDSCAPE-2027.md` §8 · Roster: `crates/codex-model-domain/data/roster.json`
(2027-01-02.1).

## Acceptance (ORD-216) — Table A

| # | Criterion | Verdict | Evidence |
|---|---|---|---|
| 1 | Inkling-2-Mini measured (tuner, speed, memory, gate subset) with adopt/candidate verdict and the owner request recorded | **PASS (earlier sitting, committed)** | `EVAL-LANDSCAPE-2027.md` §7: ISTA IQ3_S 11.43 GB loads on 16 GB; tuner 11.2 tok/s @4K / 10.5 @8K; gate FAIL 0.55 (16 tasks; 84 findings); candidate, not adopted; UD-IQ1_S 7.76 GB: 15.4 tok/s all-CPU, same-5-task subset 0.1625 vs 0.2000; owner request quoted in 2-R103 §9 |
| 2 | Every embedder and reranker listed in §2–§3 measured, or a recorded reason after the fallback chain; consolidated tables with ceiling and picks + fallbacks | **OPEN — NOT DONE** | measured already: wave-1/2 embedders (bge-small incumbent, Qwen3-Emb 0.6B/4B, EmbeddingGemma, bge-m3, e5-large, gte-Qwen2-1.5B, nomic-v2-moe, voyage-4-nano, mxbai, arctic-l, granite-97m, harrier, kalm) + deep dive (D0368); rerankers Qwen3-Reranker 0.6B (pick), ms-marco-MiniLM (degraded), bge-reranker-v2-m3 caveat. **Unmeasured**: Qwen3-Embedding 8B, pplx-embed-v2-late-9b, granite-embedding-small-english-r2, Qwen3-VL-Embedding-8B, EmbeddingGemma-biomed, Param2-Embedding-1.4B, WeMM-Embedding-Omni-0.9B, Bilge-embedding-1B; gte-reranker-modernbert-base, zerank-2, Qwen3-Reranker 4B/8B, Nemotron-3.5-Rerank-1B/8B, mxbai-rerank base/large v2, hs-rerank-1 — entered as `enlisted`, no number invented |
| 3 | LLM wave-3 candidates measured or recorded enlist-only | **PARTIAL** | gemma-4-E2B/E4B-it, qwen3.5-9b, qwen3.6-35b-a3b, qwen3.6-27b, gemma-4-26b-a4b-it, gemma-4-31b-it, nemotron-3-nano-30b-a3b/4b, lfm2.5-1.2b-instruct, smollm3-3b, minicpm4-0.5b, minicpm4.1-8b, inkling-2-small all entered `enlisted` with the card as provenance; none measured this sitting |
| 4 | The roster lists the enlisted models (`ELIGIBLE`/`ENLISTED` states, no unmeasured adoption) | **PASS** | roster 2027-01-02.1: 38 models, 32 `enlisted`, `inkling-2-mini` `candidate` (measured), no adoption changed; `codex models list` shows them |
| 5 | fmt/clippy/tests green; exit doc; record D0367; ACK/RESULT; commit + push `main` | **PASS for this sitting's changes (push pending)** | fmt ✓, clippy ✓, tests ✓ (see commit), docs build ✓; record `D0367`; dispatch ACK/RESULT; commit on `main`; push refused by the guard |
| 8 | Engine evaluation (Strata + Splash, llama.cpp baseline) on Qwen4-35B-A3B and Inkling-2-Mini — usability, tuning, thinking, speed, memory, gate, licence | **PARTIAL** | measured: **Splash 1.9.3 refuses on M1** (`apple_gpu_family_9_required`: M3+ / macOS 26.4+ needed) — headless CLI exists, cannot run here; **Strata 0.1.101** installs (signed install.sh), `scan` → Inkling "can start", headless `launch --no-tui --yes --tune skip` serves Inkling at ctx 4096: 128-token completion 24.99 s → ≈5.1 t/s end-to-end, marginal decode ≈7.6 t/s — on par with llama.cpp llama-bench tg128 **7.49 t/s** (pp512 69.04) on the same IQ3_S file; a 15-token request reads ≈1.5 t/s due to ~8 s fixed overhead; engine RSS 11.5–27.6 MB, VSZ 517 GB (mmap); Qwen4-35B-A3B scans "ready to start" — **not served**. Not done: Strata Qwen4 serve/speed/memory/gate, thinking on/off, 8K, tuning, gate subset on Strata |
| 9 | Inkling variants from other labs measured the same way; best variant adopted or reason | **PARTIAL** | unsloth UD-IQ1_S measured (tuner 15.4 tok/s all-CPU = +37% vs IQ3_S 11.2; same-5-task gate subset 0.1625 vs 0.2000; commit `1f0aa17`); variant survey committed; **not measured**: ISTA IQ2_S, Q2_K_XL, Xylolabs IQ2_XXS, lmstudio MLX 4/6/8-bit. Inkling-2-Small (594B/17B) enlisted with the reason |

## Table B — open (carried to NEXT-STEPS, no numbers invented)

| item | state | reason |
|---|---|---|
| unmeasured embedders (8) | **CLOSED (D0370, continuation A)** | 6 measured on the frozen set: granite-small-r2 0.5631/0.8077, EmbeddingGemma-biomed 0.4705/0.7952, Bilge-1B 0.3534/0.6870, WeMM-Omni-0.9B 0.5135/0.8052, Qwen3-Embedding-8B Q4 0.5750/0.8331, Qwen3-VL-Embedding-8B Q4 0.5607/0.8092 — none beats voyage-4-nano (0.6085/0.8362); 2 recorded: pplx-embed-v2-late-9b (no GGUF for late-9b, llama.cpp has no `pplx` arch), Param2-1.4B (no GGUF; custom modeling code) |
| unmeasured rerankers (8) | **PARTIAL (D0370, continuation A)** | measured: gte-reranker-modernbert-base → **new pick** (qwen3 0.6371 vs 0.6235, bge 0.6042 vs 0.5697, 4.3× faster, Apache-2.0, Q8 161 MB); mxbai-base-v2 degraded (0.0663/0.0639, prompt-template class, recorded). Queued (GGUFs fetched, driver sequential): mxbai-large-v2, Nemotron-3.5-Rerank 1B, Qwen3-Reranker 4B, zerank-2, Nemotron-3.5-Rerank 8B rank, Qwen3-Reranker 8B. hs-rerank-1: ONNX int8 only, no GGUF, no python onnxruntime — recorded not measured |
| LLM wave-3 and 35B-class peers | open | entered `enlisted`; not downloaded/run this sitting |
| Strata on Qwen4-35B-A3B + tuning/thinking/8K/gate | open | scan says ready to start; server run not done |
| Inkling variants IQ2_S / Q2_K_XL / IQ2_XXS / MLX | open | only UD-IQ1_S measured |
| Splash on this host | blocked by hardware | Apple GPU family 9 (M3+) required; cannot enter the slot on the M1 |
