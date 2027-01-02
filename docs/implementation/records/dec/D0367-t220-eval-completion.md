---
id: "D367"
type: "dec"
title: "T220 (ORD-216) evaluation completion wave — PARTIAL: roster enlistment ledger entered (32 enlisted, Inkling-2-Mini candidate; roster 2027-01-02.1); engine check measured on this M1 — Splash 1.9.3 refuses (Apple GPU family 9 / M3+ required), Strata 0.1.101 serves Inkling-2-Mini headless at ≈7.6 t/s marginal decode (≈5.1 t/s end-to-end) — on par with llama.cpp tg128 7.49 t/s — and scans Qwen4-35B-A3B ready-to-start; embedder/reranker/LLM wave-3 measurements and Strata/Qwen4 run remain open"
status: "agreed"
defined_in: "ORD-216 (T220); D0366 (evaluation protocol); EVAL-LANDSCAPE-2027 §§1–5, §8; ORD-212/214/215; owner engine request 2027-01-01/02"
reason: "ORD-216 (T220) partially delivered this sitting: roster enlistment code change (crates/codex-model-domain/data/roster.json, 38 models: 5 adopted/candidate + 32 enlisted, inkling-2-mini candidate), engine results EVAL-ENGINES-RESULTS.md (Splash blocked on M1, Strata measured serving Inkling-2-Mini, Qwen4 scan pending), docs/tests/EXIT tables record the open items honestly"
refs: ["D366", "D364", "D365", "D363", "D368"]
---

T220 (ORD-216) — evaluation completion wave, delivery state 2027-01-02.

1. **Roster enlistment (item 6) — DONE.** `crates/codex-model-domain/data/roster.json`
   (`roster_version` `2027-01-02.1`): 38 models = the 5 kept + `inkling-2-mini` (state
   `candidate`, measured: EVAL-LANDSCAPE §7 — tuner 11.2 tok/s, gate FAIL 0.55; variants
   IQ3_S / UD-IQ1_S) + **32 `enlisted`** entries from the §5 ledger and the order's lists
   (gemma-4-e2b/e4b/26b-a4b/31b-it, qwen3.5-9b, qwen3.6-35b-a3b, qwen3.6-27b,
   nemotron-3-nano-30b-a3b/4b, lfm2.5-1.2b-instruct, smollm3-3b, minicpm4-0.5b, minicpm4.1-8b,
   inkling-2-small (594B/17B active — not runnable on 16 GB), qwen3-embedding-8b,
   pplx-embed-v2-late-9b, qwen3-vl-embedding-8b, embeddinggemma-biomed, bilge-embedding-1b,
   param2-embedding-1.4b, wemm-embedding-omni-0.9b, granite-embedding-small-english-r2,
   gte-reranker-modernbert-base, nemotron-3.5-rerank-1b/8b, zerank-2-reranker,
   qwen3-reranker-4b/8b, mxbai-rerank-base/large-v2, hs-rerank-1, colbertv2). Provenance on each is
   the card — **no measured number, never adopted**. `codex models list` prints the states
   (32 enlisted, 1 new candidate).
2. **Engine check (item 8) — PARTIAL, measured on this host** (`EVAL-ENGINES-RESULTS.md`,
   `EVAL-LANDSCAPE-2027.md` §8 update): **Splash 1.9.3** (Homebrew incoai/tap) installs with a
   headless CLI (`splash serve --model ID --model-dir PATH`) but refuses to start on this M1:
   "Splash needs Apple GPU family 9 or newer (M3 or later) … this Mac has Apple M1 (Apple GPU
   family 7)" — not measurable here. **Strata LLM Terminal 0.1.101** installs via the signed
   install.sh (`~/.local/bin/strata`): `scan` reads Inkling-2-Mini IQ3_S "can start"; headless
   `launch --no-tui --yes --tune skip --context 4096` serves it (`/health` ok, family inkling2);
   a 128-token completion took 24.99 s → ≈5.1 t/s end-to-end, marginal decode ≈7.6 t/s — **on par
   with llama.cpp's llama-bench tg128 7.49 t/s** on the same IQ3_S file (a short 15-token request
   reads ≈1.5 t/s because ~8 s fixed overhead dominates; the tuner's 11.2 number is prompt
   processing `-p 8 -n 0`, not generation); engine RSS 11.5–27.6 MB, VSZ 517 GB (mmap'd
   weights); `scan` reads Qwen4-35B-A3B (shards + n-gram) "ready to start" — not served yet.
   (Corrected after the 128-token timing; the earlier ≈1.5-vs-11.2 comparison is void.)
3. **Already delivered before this sitting** (committed in `f0d7201` / `1f0aa17`): Inkling-2-Mini
   measured (tuner 11.2 tok/s @4K, gate FAIL 0.55; UD-IQ1_S 15.4 tok/s, subset 0.1625), Inkling
   variant survey, wave-2 embedders + deep dive, Qwen4-35B unblocked/measured (52.2 tok/s, gate
   0.65), rerankers (Qwen3-Reranker 0.6B pick, ms-marco degraded), EVAL-LANDSCAPE-2027, D0366.
4. **OPEN in this order** (see `tests/EVAL-COMPLETION-EXIT.md` Table B): the unmeasured embedders
   (Qwen3-Embedding 8B, pplx-embed-v2-late-9b, granite-small-r2, Qwen3-VL-Embedding-8B,
   EmbeddingGemma-biomed, Param2-1.4B, WeMM-0.9B, Bilge-1B), the unmeasured rerankers
   (gte-reranker-modernbert-base, zerank-2, Qwen3-Reranker 4B/8B, Nemotron-3.5-Rerank-1B/8B,
   mxbai-rerank base/large v2, hs-rerank-1), the LLM wave-3 set (gemma-4-E2B/E4B-it, Qwen3.5-9B,
   LFM2.5-1.2B, SmolLM3-3B, MiniCPM4-0.5B/4.1-8B, Nemotron-3-Nano-4B), the 35B-class peers
   (Qwen3.6-35B-A3B, gemma-4-26B-A4B, Nemotron-3-Nano-30B-A3B, Qwen3.6-27B), Strata on
   Qwen4-35B-A3B + tuning/thinking/gate on both models, Inkling variants IQ2_S/Q2_K_XL/MLX. No
   number was invented and no threshold or adoption changed.
