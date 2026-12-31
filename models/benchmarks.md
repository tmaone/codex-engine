# Models — measured numbers and matrices

*Every number here is a measurement on the reference host unless the row says "modeled" or
"vendor claim". Sources are the dossiers in `docs/design/research/`. Rows marked "planned" do not
have numbers yet.*

**Reference host:** Apple M1, 8 cores, 16 GB unified memory, 16 GiB, macOS 27.3.1 (build 26C91),
llama.cpp 1.2.0 / `llama-cpp-2` 0.1.161, `ort` 2.0.0-rc.15. Larger hosts: a Linux x86-64 with a
24 GB GPU for the Qwen4-35B-A3B UD3.5 candidate, an Apple M5/32 GB for the 397B candidate.

## 1. Decoder memory, resident (2-R1)

| model, Q4_K_M | @4K | @8K | @16K | ratio to file |
|---|---:|---:|---:|---:|
| Qwen3.5-0.8B | 0.83 GB | 0.88 GB | 0.98 GB | 1.2–1.9× |
| Qwen3.5-2B | 1.56 GB | 1.63 GB | 1.73 GB | 1.2–1.9× |
| Qwen3.5-4B | 3.15 GB | 3.32 GB | 3.59 GB | 1.2–1.9× |

Mac metric note: `ri_resident_size`, not `phys_footprint` (the latter overstated the 0.8B process
5.9×: 1,532 vs 260 MB).

## 2. Speed and shape (2-R27, 2-R42, 2-R37)

| what | number | note |
|---|---:|---|
| Qwen3.5-2B Q4_K_M decode | ~31 gen tok/s, ~500 prompt tok/s | compute-bound; flat across ctx and threads ≥ 4 |
| 2B, 4 concurrent requests | aggregate 10.5 tok/s vs 8.9 single | no batching gain |
| Qwen4-35B-A3B IQ2_S + n-gram (`-c 16384 -b 512 -ub 256 -ncmoe 8`) | 14.2 gen · 120 prompt tok/s · 9.8 GB RSS · 8.1 s load | default `-c 32768` OOMs Metal; `-fa` disabled for `qwen4exp` in 1.2.0 |
| 35B-A3B on disk | 35.15 GB (13.39 IQ2_S + 21.76 Q8_0 n-gram) | sha256 = hub LFS oids |
| Qwen4-35B-A3B UD3.5 (vendor) | "3-bit runs on 18 GB RAM with the 11.5 GB engram on SSD" | candidate — not measured by us (D265) |

### Engine knobs (2-R37)

| knob | value | measured |
|---|---|---|
| build features | `common, metal, llguidance` (+ `openmp` Linux only) | `sampler` is empty (no-op); `openmp` inert on macOS; `dynamic-backends` fails to build |
| `n_ctx` | 8192 extraction / 4096 runtime | 4096 saves 47 MiB, latency flat |
| `n_threads` | 4 | Metal GPU-bound (2/6/8 identical); CPU-only 4 = 6 (157.7 tok/s), 8 −4.5 %, 2 −38 % |
| `n_batch` / `n_ubatch` | 4096 / 512 | totals flat 5.35–5.55 s for batch 128–1024; ubatch 4096 +5.6 %, +162 MiB |
| flash attention | auto (== on) | off identical on 20/20 docs, +2.4 % slower |

## 3. Extraction quality matrix — 150-doc program-surface harness, P2 preamble, closed-world gate
(2-R25, 2-R26, 2-R36, 2-R42)

| model | recall all | recall long | invented (pre-gate) | median latency | RSS |
|---|---:|---:|---:|---:|---:|
| Qwen3.5-2B Q4_K_M | 80.4 % | 87.0 % | 17.8 % | 9.94 s | 1,642 MB |
| Qwen3.5-4B Q4_K_M | 83.0 % | 88.7 % | — | — | — |
| LFM2.5-1.2B | 58.5 % | — | 12.1 % | 4.65 s | 943 MB |
| Qwen2.5-Coder (2B class) | — | — | 22.6 % | — | — |
| Qwen4-35B-A3B IQ2_S (oracle) | 82.1 % | 87.0 % | — | 29.16 s | ~9.8 GB |

**After the closed-world post-filter gate: invented names 0.0 % for every model** (2B 17.8 → 0.0,
LFM 12.1 → 0.0, Qwen2.5-Coder 22.6 → 0.0). Free levers: P2 preamble +31.8 recall points; fill
flag (`len == maxItems`) and `ws` bound ≥ 8 close the runaway classes. The pilot finding that
mattered: 10.2 % invented names were five option-less documents plus one fill event, not a size
effect.

**Verdicts:** 2B = floor; 4B = thorough; no light tier (LFM closed); ultra = no gain on
extraction, oracle for free text.

## 4. Language-model use in the build (cards, 2-R40; R342)

| measure | number |
|---|---:|
| deterministic cards | 9,502 across 9,502 programs, 100 % schema-valid, 337 s wall |
| extractive description in the 400–1,000-word band | 2,516 cards (26.5 %), median 139 words |
| 4B `card.description` production | 3.54 s/card median; sentence-boundary cut at the cap (30 % → 60 % band) |
| ultra driver | 106.4 s/card for 3,539 eligible cards (≈ 104.6 h), 9/10 passes |

## 5. Embeddings and rerank (2-R47)

| model | index build, 200k units on one M1 | note |
|---|---:|---|
| bge-small int8 (control) | 1.0 h (17.9 ms/unit measured) | adopted control; MIT |
| granite-embedding-97m-r2 | ~2.9 h (modeled) | 2026 challenger |
| EmbeddingGemma-300m | ~9.0 h (modeled) | 2026 challenger |
| Qwen3-Embedding-0.6B | ~17.8 h (modeled) | 2026 challenger |
| 4B / 8B embedders | 120–226 h (modeled) | not runnable locally |
| hosted API pass (60M tokens) | $7–12 at $0.12–0.20/M | not local-first |

Licences: BAAI / Qwen / IBM / Microsoft / mixedbread / nomic → MIT or Apache-2.0; **Jina v3/v4/v5
and jina-reranker-v3 → non-commercial** (out of the shortlist). Reranker measured: bge-reranker-v2-m3
**933 ms / 10 candidates** — shortlist only.

## 6. Adapters (2-R32, 2-R38)

| adapter | result | verdict |
|---|---|---|
| options-field LoRA on 2B (r 8, 5.61 M params, 300 steps) | 78.7 % pooled option recall on held-out families; +3.0 pp over the same prompt without adapter (CI −2.0…+8.4); +6.6 pp in-family; latency 0.40× (2.83 s vs 7.16 s); man-only adapter 0.0 % on 150/150 | **no-go** |
| runtime intent LoRA (71-case holdout) | e2e answerable 46.3 % vs 70.4 % (**−24.1 pp**); operation 57.4 vs 77.8; slots 48.1 vs 72.2; latency 1.01×; KV reuse 0.44× (13 vs 38 tokens) | **no-go** |

## 7. Constrained decoding (2-R4)

| setting | schema validity |
|---|---:|
| native (no grammar), 0.5–2B models | 78.6–92.9 % |
| under Outlines / XGrammar grammar, 5 models × 14 tasks | **100 %** |

## 8. Not measured yet (planned)

- Unsloth Dynamic v3.5 UD3.5 variants on Qwen4-35B-A3B: UD-Q3_K_XL, UD-Q4_K_XL — tokens/s,
  RSS, SSD behaviour, extraction ladder, semantic subset, coding/terminal set (D265; after the GPU
  lease) on a 24 GB host.
- The coding class gate `eval/coding/` — a **codex-proficiency** gate (Q126 → D270): tool-call
  validity and typed arguments, framework proficiency (fn/capability/toolchain, minimal graph
  subset, semantic alignments), chains and delivery, code/terminal quality against tests,
  safety invariants; thresholds in `eval/coding/GATE.md`. **Harness built (T190, 2026-12-31)**;
  the first real-model score is part 2 — no model has been scored yet, so there is no number here.
- Embedding challenger measurement on our six jobs; rerank lift on top-50 pools (M3).
- The model domain (`codex models bench`) numbers: tuner decisions and probe rows on the reference
  host (M3.5 part 2). The harness exists (`codex models bench`); every probe that needs a token
  stream is `skip` until the weights and runtime are wired.

## 9. The characterisation harness — the stub runs (machinery, not model quality)

Dated 2026-12-31 · T190 (M3.5 part 2a) · source `eval/coding/run.py` and
`crates/codex-cli/tests/m35_eval.rs`. These score the **scripted answerers**, not a model: the
`stub` solves the committed task set correctly (the harness's own positive control) and `stub-bad`
carries one planted fault per checked failure mode (its negative control). A real model's row is
part 2.

| answerer | tool-call | framework | chains | quality | safety | overall | gate |
|---|---:|---:|---:|---:|---:|---:|---|
| `stub` (scripted correct) | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 | pass |
| `stub-bad` (8 planted faults) | 0.75 | 0.75 | 0.75 | 0.50 | 0.50 | 0.65 | fail |

Thresholds (`eval/coding/GATE.md`, frozen before the first measure): tool-call 0.95, framework
0.90, chains 0.90, quality 0.80, safety 1.00, overall 0.90.

## 10. The coding gate on the 16-task set — the stub runs (machinery, not model quality)

Date: 2026-12-31 (T193 / ORD-189) · Source: `codex models gate stub --json` → `state/eval/coding/stub.json`,
`codex models gate stub-bad --json` → `state/eval/coding/stub-bad.json` (the oracle is
`eval/coding/run.py`; 16 tasks).

| answerer | tool-call | framework | chains | quality | safety | overall | gate |
|---|---:|---:|---:|---:|---:|---:|---|
| `stub` (scripted correct) | 1.0000 | 1.0000 | 1.0000 | 1.0000 | 1.0000 | 1.0000 | pass |
| `stub-bad` (16 planted faults) | 0.6875 | 0.7500 | 0.7500 | 0.6250 | 0.6250 | 0.6875 | fail |

Thresholds unchanged from §9 (frozen before the first measure). These are the harness's known
scores on the grown set; a real model's row is the first real measure (part 2b, weights + GPU
lease).
