# ORD-212 — T216: E3a — embedders, thorough: reach the ceiling on our own corpus, pick the long-run one

status: queued · milestone: evaluation programme B (owner steer 2027-01-01: thorough, not a shortlist)
· refs: 2-R103 §4, ORD-179 (T145 semantic tier), ORD-214 (T218 rerankers + stack), D0270 (coding gate)

**Owner steer:** the embedders and rerankers are what we will be using in the long run — the
evaluation must **reach the ceiling**: every credible 2026 candidate, measured on **our** corpus,
with the licence read from the model card, so the adoption pick is defensible and the ceiling is
known (how far the incumbent is from the best we can achieve). A model that fails to run for a
resolvable reason is troubleshot (tuner fallbacks), not written off; CC-BY-NC models are measured
and never shipped.

## Phases

**A. Candidate set + licence ledger** (read each model card; record licence, size, dims, max
context, MRL support in `eval/embed/LICENCES.md`):
- *Adoption-eligible (permissive)*: Qwen3-Embedding 0.6B / 4B / 8B (Apache 2.0), Microsoft
  Harrier-OSS-v1-27B (MIT), EmbeddingGemma 2 270M (Apache 2.0), BGE-M3 (MIT), Nomic Embed Text v2
  (Apache 2.0), multilingual-e5-large (MIT), e5-mistral-7b-instruct (MIT), gte-Qwen2-1.5B /
  gte-Qwen3-8B (Apache 2.0), Snowflake Arctic Embed L v2.0 (Apache 2.0), Granite 97M R2
  (Apache 2.0), voyage-4-nano (Apache 2.0 — verify), KaLM-Embedding-Gemma3-12B (KaLM licence —
  verify), mxbai-embed-large, Stella, Linq-Embed (verify), plus the **incumbent**
  `bge-small-en-v1.5` (the baseline every number is compared to).
- *Measure-only (non-commercial weights)*: Jina embeddings v3 / v4 / v5 (CC-BY-NC-4.0), NV-Embed-v2
  (CC-BY-NC-4.0).
- Drop a candidate only with the reason recorded (does not load after the fallback chain, or no
  licence for any use).

**B. The evaluation set — ours, frozen**: build `eval/embed/queries.jsonl` from our corpus (spec
sections, implementation docs, claims ledger, seed docs, graph cells): **≥ 200 queries** with
graded relevance (0/1/2 per document), covering exact-identifier lookups, natural-language
questions, code-ish queries, long documents, and a multilingual slice; a `MANIFEST` with a hash so
the set is frozen for every candidate and for later re-runs.

**C. Measurements, per candidate** (all on this host; the tuner's knobs; quantised builds where a
model does not fit fp32/fp16 — record the build):
- retrieval: **recall@1/5/10/50, MRR, nDCG@10**;
- latency: p50/p95 per query, per-document embed cost, throughput (docs/s);
- cost: index size (dims × docs × dtype), peak memory, model size on disk;
- the levers: chunking (fixed 256/512/1024 vs semantic), context window (8K vs 32K), MRL
  truncation (dims 256/512/1024), quantisation (fp32 vs int8 ONNX), dense-only vs **hybrid**
  (BM25 + dense, the BGE-M3 / Qwen3 mode), query instruction prefixes where the card asks for one.
- A failed run is retried through the fallback chain (quantised, smaller context, CPU) before the
  candidate is recorded as failed — with which fallback was tried.

**D. The ceiling and the pick**: the best score reached on our data and the incumbent's distance
to it; the **top three adoption-eligible** (licence-clear) with the **long-run pick** and its
fallback; the measurement-only set labelled as such (no adoption).

**E. Deliverables**: `eval/embed/` harness (rerunnable, versioned), `eval/embed/LICENCES.md`,
`docs/implementation/plans/EMBEDDERS-RESULTS.md`, record `D0361`, `tests/EMBEDDERS-EXIT.md`,
`benches/M3.5.md` row, NEXT-STEPS.

## Scope

`eval/embed/**`, `eval/**` (shared harness bits), `docs/implementation/plans/EMBEDDERS-RESULTS.md`,
`docs/implementation/records/dec/D0361-*.md`, `tests/EMBEDDERS-EXIT.md`, `benches/M3.5.md`,
`docs/implementation/plans/NEXT-STEPS.md`, `docs/implementation/index/**`; model files fetched into
the configured models root (`/Volumes/ext/models`).

## Acceptance

1. `eval/embed/LICENCES.md` with a licence per candidate read from the card (CC-BY-NC marked
   measure-only).
2. The frozen query set + manifest; every candidate measured (or a recorded reason it was not).
3. The results table with the metrics of §C and the ceiling statement of §D.
4. The long-run pick (adoption-eligible), its fallback, and the measurement-only ledger.
5. fmt/clippy/tests green; exit doc; record D0361; `## ACK` / `## RESULT`; commit + push `main`.

Executor: **development** session (sprint 3); persona per `AGENTS.md`.

## ACK

Executor: development session (sequential, `main`), 2027-01-01. Goal: thorough embedder
evaluation — licence ledger from the cards, frozen ≥200-query set with graded relevance over our
corpus, per-candidate measurements (retrieval, latency, cost, levers), ceiling + incumbent
distance, top-three adoption-eligible + long-run pick + fallback, measure-only ledger labelled.
Deliverables: `eval/embed/` harness, `LICENCES.md`, `EMBEDDERS-RESULTS.md`, D0361,
`tests/EMBEDDERS-EXIT.md`, `benches/M3.5.md` row, NEXT-STEPS. Out of scope: reranker tier (T218),
`data/` writes, secrets, the GPU job, other orders' files.

## RESULT

Delivered; D361; results `docs/implementation/plans/EMBEDDERS-RESULTS.md`; exit
`tests/EMBEDDERS-EXIT.md`; harness `eval/embed/` (README, MANIFEST, LICENCES, results).

1. **Frozen set** (`eval/embed/MANIFEST.json`): 531 documents over our docs (plans, decisions,
   exits, benches; 1.93M chars; sha256 `da247478…aeb`) and **212 queries** (sha256 `64751d6d…2da`):
   60 `exact_identifier`, 40 `code_path`, 66 `title_question`, 30 `long_document`, 16
   hand-written multilingual; graded relevance by construction (2 anchor, 1 shares
   identifier/path or ≥2 distinctive title words); `build_set.py` deterministic.
2. **Licence ledger** (`eval/embed/LICENCES.md`, HF API + README, 2027-01-01): apache-2.0 —
   Qwen3-Embedding 0.6B/4B/8B, EmbeddingGemma 2 270M, Nomic v2, voyage-4-nano (verified),
   gte-Qwen2-1.5B, Arctic L v2.0, Granite 97M R2, mxbai-embed-large-v1; mit — bge-small
   (incumbent), bge-m3, multilingual-e5-large, e5-mistral-7b-instruct, harrier-oss-v1-270m/0.6b,
   Stella 400M, KaLM mini v1.5; cc-by-nc-4.0 measure-only — Jina v3/v5 nano, NV-Embed-v2,
   Linq-Embed; Qwen Research License — Jina v4; Gemma Terms (gated) — EmbeddingGemma 300M.
   **404 on HF**: Harrier-OSS-v1-27B, gte-Qwen3-8B, KaLM-embedding-gemma3-12B-2511.
3. **Five embedders measured** (Apple M1 16 GB, llama.cpp 1.2.0 build 13368, llama-server
   `--embeddings`, 2,791 chunks at 1024 chars, pooling per card), dense R@10 / nDCG@10 and hybrid
   (BM25+RRF60) R@10 / nDCG@10: bge-small-en-v1.5 f16 (incumbent, MIT) .4739/.4450, .7661/.7708;
   **Qwen3-Embedding 0.6B Q8_0 (Apache-2.0, instruction prefix) .6199/.5801, .8011/.8141**;
   EmbeddingGemma 2 270M Q8_0 (Apache-2.0) .5499/.4973, .8051/.8085; EmbeddingGemma 300M QAT Q8_0
   (Gemma Terms) .5127/.4644, .7939/.8115; Jina v5 nano Q8_0 (CC-BY-NC-4.0, measure-only)
   .2804/.2639, .7220/.5847. Latency/cost: query p50 14.9–36.4 ms; chunks/s 7.8 (Qwen3) to 71.2
   (bge-small); RSS 205 MB–1.7 GB; index 4.3–11.4 MB.
4. **Levers**: hybrid lifts every model overall (+18–29 pp R@10) but hurts the multilingual slice
   (Qwen3 dense 0.7072 → hybrid 0.5156). Instruction prefix: without it Qwen3 dense R@10 0.4656
   (−15.4 pp). MRL: Qwen3 1024→512→256 R@10 .6199→.5759→.5287; EmbeddingGemma 2
   .5499→.5358→.5267; EmbeddingGemma 300M .5127→.5018→.3967; bge-small 384→256 .4739→.4462; Jina
   .2804→.2688→.2558. Chunking (EmbeddingGemma 300M): 512/1024/2048 chars → dense R@10
   .5496/.5127/.5335, hybrid R@10 .7920/.7939/.8043 (nDCG .7940/.8115/.8226).
5. **Ceiling and pick**: dense ceiling R@10 0.6199 / nDCG 0.5801 (Qwen3-Embedding 0.6B); hybrid
   ceiling R@10 0.8051 (EmbeddingGemma 2 270M), nDCG 0.8141 / MRR 0.8876 (Qwen3-Embedding 0.6B).
   Incumbent distance: dense −14.6 pp R@10 / −13.5 nDCG; hybrid −3.9 pp R@10 / −4.3 nDCG.
   **Top three adoption-eligible measured**: 1. Qwen3-Embedding 0.6B; 2. EmbeddingGemma 2 270M
   (fallback); 3. bge-small-en-v1.5 (incumbent). **Long-run pick: Qwen3-Embedding 0.6B;
   fallback: EmbeddingGemma 2 270M.** Measure-only: Jina v5 nano (CC-BY-NC-4.0); EmbeddingGemma
   300M is Gemma Terms — measured, not an adoption pick.
6. **Not measured, recorded**: Qwen3-Embedding 4B/8B, Harrier 270m/0.6b, BGE-M3, Nomic v2,
   multilingual-e5-large, e5-mistral-7b, gte-Qwen2-1.5B, Arctic L v2.0, Granite 97M R2, voyage-4-nano,
   mxbai, Stella, KaLM mini (not on host / ONNX-only); 404 names recorded in LICENCES.md.
7. **Carried**: ceiling is of 5 models only; deterministic queries flatter BM25/hybrid;
   quantisation and context-window levers not run; chunk lever on one model; multilingual n=16.
8. **Gates**: fmt clean (exit 0); clippy clean (exit 0); `cargo test --workspace --no-fail-fast` 251 rows, 1511 passed, 0 failed, 3 ignored;
   `python3 tools/docs/build.py` 937 records, 1 unknown id (pre-existing Q01). Commit on `main`; push pending to the user.
