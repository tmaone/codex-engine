# Models — what we searched, considered, measured, and rejected

*The research record behind [models.md](models.md), written for a human reader. Every claim
points to the dossier that measured it (`docs/design/research/2-RNN-*.md`). Failures are kept
because they are why the roster looks the way it does. Numbers live in
[benchmarks.md](benchmarks.md).*

## 1. What the engine needs models for

The engine is deterministic at its core: a typed graph, a write gate, a small language, a
four-tier capability field (`fn.*` formal, specs, profiles, conventions) and binary-backed
capability records (recipes, catalogs). A model is always an **optional accelerator** on top of
that — never a dependency of correctness, never trusted for a name. The five places a model is
asked to help (spec §30.9):

1. **language → typed frame**: a sentence to an `IntentFrame` / `Contract<Skeleton>` with spans;
   the resolver fills the slots, the model never invents a value;
2. **slot filling / clarification** phrased from typed candidates;
3. **card and description drafting** (build time or a background job): man/help text to
   structured fields under a schema;
4. **companionship**: explain a cell, describe a diff, answer "why did this change?" — text
   only, commands go through the gate;
5. **output interpretation → summaries**, never into verified facts.

Deliberately not asked: ranking, retrieval (that is lexical + fuzzy + embeddings, §26), value
lookup (the graph), deciding what is valid (the gate).

## 2. The engine: which runtime, which knobs

- **Engine choice (2-R3)**: `ort` 2.0.0-rc.15 (ONNX Runtime 1.31.0) for embed/rerank/classify,
  `llama-cpp-2` 0.1.161 for GGUF decoders, both statically linked into the multicall binary,
  pinned with `=`. `mistral.rs` was a fallback candidate, not adopted; ONNX Runtime GenAI is a
  secondary backend. ONNX encoder model load is CPU-first with optional CoreML.
- **Build features (2-R37)**: `common, metal, llguidance` (+ `openmp` on Linux hosts only).
  `sampler` is an empty feature in the crate (no-op); `openmp` builds but is inert on macOS
  (AppleClang has no OpenMP — measured identical binary); `dynamic-backends` **does not build**
  (sys crate hard-links into a nonexistent `deps/` directory; `install_name_tool` fails on
  `libllama-common`); `vulkan`, `mkl`, `opencl`, `cuda`, `rocm` left off.
- **Runtime knobs (2-R37)**: `n_ctx` 8192 extraction / 4096 runtime (4096 saves 47 MiB, latency
  flat); `n_threads` 4 (Metal is GPU-bound: 2/6/8 identical; CPU-only 4 = 6 at 157.7 tok/s, 8
  −4.5 %, 2 −38 %); `n_batch` 4096; `n_ubatch` default 512 (`4096` is +5.6 % and +162 MiB);
  flash attention `auto` (== on; off is identical on 20/20 docs, +2.4 % slower). Sampling is
  pinned by the caller (`temperature 0`, seed, max tokens), grammar from the JSON schema.

## 3. The models: what we searched and what happened

### 3.1 Tier RSS, first (2-R1)

Measured on the 16 GB M1 with llama.cpp 1.2.0: Qwen3.5 **0.8B / 2B / 4B Q4_K_M** cost
**0.83 / 1.56 / 3.15 GB** resident at 4K, 0.88 / 1.63 / 3.32 at 8K, 0.98 / 1.73 / 3.59 at 16K —
1.2–1.9× the GGUF file, because weights are not the only thing resident. Lesson recorded there:
measure `ri_resident_size` on macOS, not `phys_footprint` (which overstated the 0.8B process
5.9×: 1,532 vs 260 MB).

### 3.2 The extraction task: what the small models actually do (2-R25, 2-R26, 2-R27)

- 2-R25 (60 docs): **2B is the model floor** for option extraction; 0.8B is not usable for
  option lists (the 20-17 exit criterion died there). The deterministic regex baseline already
  has 100 % recall by construction; the model adds a narrow set of verified names.
- 2-R26 (150 docs, grammar-capped): 2B returned valid JSON on 100 % of documents with the
  recommended **P2 preamble** and 0 % truncation; recall in the high 70s low-80s depending on
  prompt; 10.2 % invented names — but that was **five option-less documents plus one fill
  event**, not a size problem; a substring/distractor check is the right control. Measured gains
  ranked by gain/cost: **P2 preamble (+31.8 recall, free)**, **post-filter gate (invented → 0,
  free)**, **fill flag** (`len == maxItems`, free), `ws` bound ≥ 8.
- 2-R27: Qwen3.5-2B Q4_K_M is **compute-bound at ~31 generated tok/s and ~500 prompt tok/s**,
  flat across context sizes and threads above 4, **no gain from batching** (4 concurrent
  requests: aggregate 10.5 vs 8.9 tok/s).

### 3.3 The sub-4B screen (2-R36) — nothing adopted, no light tier

Fourteen candidates verified against source; twelve measured on the identical 150-doc harness.
**Nothing was adopted.** Incumbents reproduced exactly (2B 80.4 % / 87.0 % recall, 17.8 %
invented, 9.94 s median; 4B 83.0 % / 88.7 %). The ultra-light candidates were closed:
**LFM2.5-1.2B** was schema-valid 100 %, dash 99.3 %, invented-after-gate 0 and **half** the
latency (4.65 s vs 9.28 s, 943 MB RSS vs 1,642 MB) — but **recall 58.5 %** against the 2B's
80.4 %. The gates held across every model (closed-world post-filter took every invented rate to
0.0 %). Lesson: latency is not the problem; recall is, and it does not track size linearly.

### 3.4 The ultra tier: Qwen4-35B-A3B on the 16 GB M1 (2-R42) — fits, runs, no gain

ISTA-DASLab GSQ-RCO **IQ2_S** (13.39 GB) + **Q8_0 n-gram table** (21.76 GB) = 35.15 GB on disk,
sha256 equal to the hub's LFS oids, loads in 8.1 s on llama.cpp 1.2.0 (arch `qwen4exp`, `--ple`).
The published recipe OOMs Metal on the default wired limit; **without sudo** the working
configuration is `-c 16384 -b 512 -ub 256 -ncmoe 8` (experts of the first 8 layers on CPU,
freeing ~2.2 GB GPU) → **14.2 gen tok/s / 120 prompt tok/s**, ~9.8 GB RSS, 12.4 / 55.6 median in
the eval. `-fa on` is silently disabled for this arch in 1.2.0; the pinned `llama-cpp-2` 0.1.161
cannot load `qwen4exp`, so the run is on llama-server with the GBNF grammar.
**Quality on the extraction task: no gain** — recall **82.1 % all / 87.0 % long** against the
2B 80.4 / 87.0 and the 4B 83.0 / 88.7 (inside noise at n=50), at **2.9× the 2B's latency**
(29.16 s vs 9.94 s). **Verdict: an oracle for free text and descriptions, not the production
extractor.** This is the evidence behind "the ladder is closed at 2B/4B".

### 3.5 Card description production at scale (2-R40, R342, cards run)

The deterministic card builder covers the corpus: 9,502 cards, all schema-valid, zero
quarantined, 337 s wall; the extractive description reaches the 400–1,000-word band on only
**2,516 cards (26.5 %)**, median 139 words — so description synthesis was modelled with the 4B
(and the ultra as oracle): 4B `card.description` measured 3.54 s/card median with sentence-boundary
cuts at the cap (30 % → 60 % band); the ultra driver measured **106.4 s/card** for 3,539 eligible
cards (≈ 104.6 h, 9/10 passes). This is the "cards linguistic extraction" job; it is why the
build-time seeding model is 4B and the ultra is optional.

### 3.6 Adapters: two no-gos (2-R32, 2-R38)

- **Options-field adapter (2-R32)**: 2B MLX LoRA (r 8, 5.61 M params, 300 steps on grounded
  silver pairs from 7 Linux families) scored 78.7 % pooled option recall on the held-out family
  set; it beats the *same prompt without the adapter* (+3.0 pp holdout, CI −2.0…+8.4; +6.6 pp
  in-family) but not the incumbent; the doc-kind holdout fails outright (a man-only adapter
  collapses to empty options on 150/150 docs); training is memory-bound to ~1,024-token
  sequences on the 16 GB host. **Do not adopt.**
- **Runtime intent adapter (2-R38)**: 71-case holdout, **−24.1 pp** on the answerable end-to-end
  metric (46.3 % vs 70.4 %); operation accuracy 57.4 vs 77.8, slots 48.1 vs 72.2; latency pass
  (1.01×; KV reuse 0.44× because it emits 13 tokens vs 38). **No-go.** It fixed the two failure
  modes its templates carried and broke 19 of 31 cases the baseline got right.

### 3.7 Constrained decoding and the repair ladder (2-R4, 2-R33)

Schema validity at 0.5–2B went from **78.6–92.9 % native to 100 %** under Outlines/XGrammar
across five models and 14 tasks. Grammar constrains structure, not meaning: the engine still
validates semantically and applies the deterministic repair ladder (field-scoped re-ask maximum
one, never a free-form retry loop).

### 3.8 Embeddings and reranking (2-R47) — the layer that was studied, not assumed

- **bge-small int8 stays the control** for the query-time tier: 200k units ≈ 1.0 h (17.9 ms/unit)
  on one M1; the 2026 small encoders (Harrier-OSS-v1 270M/0.6B, granite-embedding-97m-multilingual-r2,
  EmbeddingGemma-300m, Qwen3-Embedding-0.6B) beat it on MMTEB but cost 2.9–17.8 h to index;
  4B/8B "ultra" embedders are 120–226 h locally (a hosted API pass would cost $7–12 — not a
  local-first answer).
- **Licence**: everything BAAI/Qwen/IBM/Microsoft/mixedbread/nomic is MIT or Apache-2.0; the whole
  **Jina v3/v4/v5 and jina-reranker-v3 line is non-commercial** → out of the product shortlist
  (jina v2 base code is the planned M3 embedder and is permitted).
- **Reranker**: the only measured reranker (bge-reranker-v2-m3) is 933 ms / 10 candidates — fine
  behind a flag on the shortlist, never the corpus.
- The 2026 field note: dense retrieval is not cpu-cheap because of model size but because of
  **index build time on one machine**; that is why the semantic tier is built on a contract and
  a blue-green namespace (§26.6) and not on "pick the top model".

### 3.9 The broader landscape reviewed (2-R98 window, December 2026)

- **Qwen3.5** family (Aug 2026; 0.8B/2B/4B/9B, 35B-A3B, 27B, 122B-A10B, 397B-A17B; 256K ctx;
  thinking + non-thinking; agentic coding, vision, chat) — the family our adopted small models
  and the 35B come from.
- **Qwen4-35B-A3B** (2026-12): MoE with a large n-gram (engram) table that can live on SSD;
  **Unsloth Dynamic v3.5** GGUFs (2026-12-28) — per-tensor mixed dynamic quant with an agentic
  imatrix calibration; claims strongest on Terminal Bench 4.1, near-BF16 recovery (third-party:
  up to 97.1 % of FP8 at 4-bit), 10–20 % less reasoning tokens; "3-bit runs on 18 GB RAM with
  the 11.5 GB engram on SSD". llama.cpp's MoE cache (`--moe-cache-mib`, `--moe-cache-host-mib`,
  `--moe-cache-cpu-share`, `--n-cpu-moe`, `--fit`) is the mechanism.
- **Status**: candidate only (D265). The claim is the vendor's; our pipeline has not measured it.
  The plan (2-R98): UD-Q3_K_XL and UD-Q4_K_XL against the adopted 35B variant on the extraction
  ladder, the semantic subset and the coding/terminal set; tok/s, RSS, SSD behaviour, thinking
  length; after the GPU lease.

### 3.10 The capability layer and the model's place in it (2-R79, 2-R40, 2-R43, 2-R44)

The runtime's capability layer is queryable deterministically (195 capability records, no model).
Lingual floors are per kind and soft (2-R43); the card parser fix recovered **11,932 option
records** in the rebuilt corpus (94,569 → 106,501, 2-R44). These are the reasons the model is
used where it is used: the graph and the records answer *what exists*; the model writes the
prose and the structured frames.

## 4. What we did **not** adopt, and why (the counter-examples)

| considered | measured | why not |
|---|---|---|
| LFM2.5-1.2B and the other ultra-light decoders | recall 58.5 % vs 80.4 % on the 150-doc harness | a `light` tier was closed; the 2B stays the floor (2-R36) |
| Qwen4-35B-A3B as the production extractor | 82.1 vs 83.0 (4B), 2.9× latency | oracle only (2-R42) |
| options-field LoRA on 2B | 78.7 % held-out pooled recall; doc-kind holdout collapses | no-go (2-R32) |
| runtime intent LoRA on 2B | −24.1 pp e2e (answerable) | no-go (2-R38) |
| Jina v3/v4/v5 embedders & rerankers | — | non-commercial licences (2-R47) |
| 4B/8B embedders locally | 120–226 h index build per 200k units | not runnable locally (2-R47) |
| `sampler` / `dynamic-backends` build features | no-op / fails to build | pinned out (2-R37) |
| a third-party hosted model API as a target **before the first release** | — | D269: local + codex nodes until the first release; a few providers out of the box after it |

## 5. What is still open

- **The coding gate** (Q126 → D270): `eval/coding/` is a **codex-proficiency** gate — the model is
  scored on working inside codex (functions, capabilities, mappings, tool calls and typed
  arguments, graph subsets, semantic alignments and correspondences, try-outs, chains routed
  through codex to deliver) plus code/terminal quality against tests and safety invariants;
  thresholds in `eval/coding/GATE.md`. **The harness is built (T190, 2026-12-31)** and runs in CI
  against the scripted stub; the first measure of a real model is M3.5 part 2 (GPU lease).
- The **Unsloth Dynamic v3.5** candidate measurement (D265) after the GPU lease.
- The embedding challenger measurement on our own six jobs (2-R47 part 2) and the rerank lift on
  top-50 pools.
- **M3** semantic tier end-to-end once the GPU is free; **M3.5** the model domain itself.
- **External providers** (D269): a post-first-release mandate — not designed further now.

## 6. The harnesses, built (2026-12-31, T190 / M3.5 part 2a)

The pipeline is now machinery with a known, asserted stub score; every measured row is part 2.

| harness | where | what it does today | status |
|---|---|---|---|
| coding gate (D270) | `eval/coding/{GATE.md,tasks.jsonl,scorer.py,stub.py,run.py}` | 8 committed tasks, 5 dimensions, frozen thresholds; scripted `stub` → 1.00 all dims / gate pass, `stub-bad` → 0.75/0.75/0.75/0.50/0.50 overall 0.65 / gate fail (`eval/coding/tests/test_scorer.py`, 14 tests) | **built**; first real measure = part 2 |
| characterisation pipeline (task G) | `codex models bench` (`crates/codex-models/src/bench.rs`), `eval/models/{README.md,characterisation.schema.json}` | five suites (`verify`, `compat`, `speed`, `quality`, `combo`), record to `state/models/bench/<id>.json`, `bench` audit line, `--combo minimal|standard|full` binding set; `stub` runs every probe to a fixed answer, a real model without weights is typed `E_MODEL_UNAVAILABLE` | **built**; real numbers = part 2 |

The stub's `skip` rows are the record of what part 2 still has to measure: weights hash, loader,
load time, tok/s, RSS, and the two quality gates.


## 7. The runner and the pipeline, built (2026-12-31, T193 / M3.5 part 2b prep)

| piece | where | what it does today | status |
|---|---|---|---|
| transcript runner | `codex models run <id> --task <t> [--transcript <file>]` (`crates/codex-models/src/gate.rs`) | composes the prompt (task, graph subset, allowed paths, tool vocabulary, expected chain), answers through the scripted stub (`stub` / `stub-bad`), writes transcript JSONL; a real id is `E_MODEL_UNAVAILABLE` | **built**; a generation path for a real model is part 2b |
| coding-gate pipeline | `codex models gate <id> [--transcripts <file>]` | runner → transcript → `eval/coding/run.py` (Python scorer = oracle) → thresholds checked against `GATE.md` → `state/eval/coding/<id>.json` + one `state/eval/audit.jsonl` line; exit 1 on gate fail | **built**; the first real measure is part 2b |
| the task set | `eval/coding/tasks.jsonl` | 16 tasks (was 8): facets (`@providers`, `@capabilities`), an alignment, rollback chains, confirm (`--yes`), a path escape, two `from_graph` values; `patch` and `fault` live in the task (one source of truth for `stub.py` and the Rust runner) | **built**; 16 tasks is a harness, not a sample |

Scores with the 16-task set (oracle `eval/coding/run.py`): `stub` 1.00 across all five dimensions
(gate pass); `stub-bad` 0.6875 / 0.75 / 0.75 / 0.625 / 0.625, overall 0.6875 (gate fail, every
planted fault named). Thresholds unchanged; the 8-task scores in §6 were superseded by this set.
