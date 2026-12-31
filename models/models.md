# Models in codex-engine — the model domain in practice

*One page. What models the engine uses, how they are chosen, what they cost on the machines we
measure, and what we suggest you run for which job. This page describes the model domain of the
specification (SR-16 → §30.13–§30.18) **as it stands after milestone M3.5** — the commands and
outputs below are the intended practice, mocked today and verified as the milestones land.*

Companion pages in this folder: **[findings.md](findings.md)** (what we searched, considered,
measured and rejected — including what did not work), **[benchmarks.md](benchmarks.md)** (the
measured numbers and matrices behind this page).

---

## The idea in one paragraph

A model is not a file and not a model name: it is a **classed, versioned, measured candidate**.
The engine carries a small **adopted roster** — models we have tested to work, with their variants,
gates, licences and fit — you **enlist** what your machine can hold, and you **bind** a model to
each function you care about. A binding is a local model variant (`qwen3.5-4b@Q4_K_M`) or a model
served by another node in your codex network (`node.titan.models.coding`) or `none`. The engine
**tunes** the knobs it owns for your host and tells you why. Nothing is hidden, nothing is
switched silently, and everything degrades with a stated reason.

## Classes — what a model is asked to do

| class | functions | asked to do |
|---|---|---|
| `models.language` | `parse`, `companion`, `classify` | understand and write natural language: typed intent frames, slot filling, summaries, explanations, the companion surface |
| `models.coding` | `code`, `terminal` | write, edit and reason about code and terminal workflows **inside codex** — the coding model is a member of the codex process: proficient with the functions, capabilities and mappings, the tool calls and their typed arguments, graph subsets, semantic alignments and correspondences, try-outs and chains routed through codex; output is a contract/patch through the write gate, never run blind |
| `models.embedding` | `embed.code`, `embed.text` | vectors for the semantic retrieval tier |
| `models.rerank` | `shortlist` | reorder the shortlist before fusion |

Quality is the **rung** (`standard` / `thorough` / `ultra`), not a class. `models.vision` and
`models.audio` are reserved names for later.

## The roster, today (adopted and candidates)

| id | class · rung | variant | resident (measured) | licence | status |
|---|---|---|---|---|---|
| `qwen3.5-2b` (2.27B) | language · standard (floor) | Q4_K_M | 0.83 GB @4K · 0.88 @8K · 0.98 @16K | Apache-2.0 (Qwen family) | **adopted** |
| `qwen3.5-4b` (4.66B) | language · thorough | Q4_K_M | 3.15 GB @4K · 3.32 @8K · 3.59 @16K | Apache-2.0 (Qwen family) | **adopted** |
| `qwen4-35b-a3b` (MoE) | language · ultra (oracle) | ISTA-DASLab GSQ-RCO IQ2_S + Q8_0 n-gram table | ~9.8 GB RSS with 8 layers on CPU (`-ncmoe 8`) · 35.15 GB on disk (13.39 + 21.76) | (see roster manifest) | **adopted, oracle only** |
| `qwen4-35b-a3b` (MoE) | language · ultra | Unsloth Dynamic v3.5 `UD-Q3_K_XL` / `UD-Q4_K_XL` | reported to run in 18 GB RAM (11.5 GB engram on SSD) | — | **candidate** (D265, 2-R98) — test after the GPU lease |
| `bge-small-en-v1.5` | embedding (control) | int8 ONNX | small (slim tier budget 400–700 MB) | MIT | **adopted** (control) |
| embedder for M3 | embedding | jina v2 base code int8 (planned) | budget 0.8–1.2 GB | Apache-2.0 (jina v2 line) | planned (M3) |
| reranker | rerank | bge-reranker-v2-m3 int8 (behind a flag) | 933 ms / 10 candidates | MIT | planned (M6) |

A `candidate` is never in the roster as usable: the pipeline (below) must measure it first.
Reading note: `loads` matters, not `disk` — resident memory runs 1.2–1.9× the GGUF file (2-R1),
and an MoE model with an SSD-resident n-gram table can be 35 GB on disk and ~10 GB in memory.
File sizes and hashes for every variant live in `models.adopted.<id>.variants` (`codex models list
--json`); the numbers above are the ones we measured.

## Your machine: what fits (assumptions and measurements)

The reference host of every number here is an **Apple M1, 8 cores, 16 GB unified memory,
macOS 27.3.1** (the "16 GB host"), running llama.cpp (`llama-cpp-2` 0.1.161 / llama.cpp 1.2.0).
The governor's soft memory tiers (§30.6) are `slim` 400–700 MB, `standard` 2.0–2.5 GB, `max`
4–5 GB; crossing one is not an error — the governor degrades in order (reranker off → LLM down →
LLM off → embedder only) and says so (`model.degraded { reason, tier, would_need_bytes }`).

| what | cost on the 16 GB host | note |
|---|---|---|
| `qwen3.5-2b` Q4_K_M | 0.83 GB @4K, 0.88 @8K, 0.98 @16K resident | 0.83/1.56/3.15 GB for 0.8B/2B/4B — 1.2–1.9× the file size |
| `qwen3.5-4b` Q4_K_M | 3.15 GB @4K, 3.32 @8K, 3.59 @16K resident | fits `max` with the embedder |
| Qwen3.5-2B speed | ~31 generated tok/s, ~500 prompt tok/s | compute-bound; flat across ctx and threads ≥ 4; no batching gain |
| Qwen4-35B-A3B IQ2_S + n-gram | 9.8 GB RSS, 8.1 s load, 14.2 gen tok/s, 120 prompt tok/s | needs `-c 16384 -b 512 -ub 256 -ncmoe 8` (the default recipe OOMs Metal); `-fa` silently disabled for this arch in 1.2.0 |
| embedding (200k units) | bge-small int8: 1.0 h (17.9 ms/unit); challengers 2.9–17.8 h | 4B/8B embedders: 120–226 h — not local; a hosted API pass costs $7–12 |

**Knobs the engine owns** (measured, §30.7): `n_ctx` 8192 extraction / 4096 runtime,
`n_threads` 4 (Metal is GPU-bound), `n_batch` 4096, `n_ubatch` 512, flash attention auto (= on).
**Build**: `common, metal, llguidance` (+ `openmp` on Linux only); `sampler` is a no-op feature
(empty in the crate), `dynamic-backends` does not build.

## What to run for what (suggested usage, on a 16 GB host)

| you want to… | enlist / bind | why |
|---|---|---|
| just work: recall, gates, edit config with no model fuss | `--profile minimal`: `language.parse = qwen3.5-2b@Q4_K_M` | 2B is the measured floor for the extraction task; 0.8B is not usable for option lists; semantic tier off, coverage says so |
| natural language → typed intent, summaries | `standard`: 2B `parse`, 4B `companion`, embeddings on | 4B is the thorough rung; semantic recall via the embedder |
| code and terminal workflows locally | `models.coding.default = qwen3.5-4b` (quality) or the 35B if you accept ~3× latency per call | 35B is an oracle-grade writer, not a fast worker; the coding gate (D270) scores proficiency inside codex, not just text |
| code and terminal workflows, bigger model elsewhere | `models.coding.default = node.titan.models.coding` | the node serves its model (SR-16 §30.17); the laptop can run 4B or nothing |
| the 35B as a check on a hard sentence or a description | keep it as `ultra`, call it explicitly | on extraction it gave **no gain** over 4B (82.1 vs 83.0 recall at 2.9× the latency, 2-R42) — as an oracle on free text it is worth it |
| embeddings | `bge-small int8` as control now; test a 2026 challenger (granite-97m, EmbeddingGemma-300m, Qwen3-0.6B, Harrier 270M) before switching | index build time on one M1 is the binding constraint, not MMTEB rank |

## How you use it (the commands)

```bash
# what is adopted, what this host has, what is bound
codex models list
codex models status

# enlist a profile or a single model
codex models enlist --profile minimal            # language parse only (semantic tier off)
codex models enlist --profile full               # + coding, rerank, thorough/ultra rungs
codex models enlist qwen3.5-4b@Q4_K_M

# bind functions
codex set models.language.parse.default   qwen3.5-2b@Q4_K_M
codex set models.local.default            qwen3.5-4b@Q4_K_M
codex set models.coding.default           node.titan.models.coding
codex get models.effective.coding.code
codex get models.coverage                   # what is ok / degraded / off, and why

# the tuner: what will run here, and why
codex models tune qwen4-35b-a3b
codex models why models.tuning.qwen4-35b-a3b
codex models tune qwen4-35b-a3b --measure   # benchmark a small matrix and pin the fastest in budget

# characterise a model or a combination on THIS host (the pipeline, engine side)
codex models bench qwen3.5-4b --suite verify --json       # one suite: verify|compat|speed|quality|combo
codex models bench qwen3.5-4b --combo minimal --json      # the binding set a combo names
codex models bench stub --json                            # the pipeline's own test path (no weights)
codex models bench --list --json                          # the records written so far

# serve a model to your other nodes (M9.0)
codex models serve qwen4-35b-a3b@UD-Q4_K_XL --class coding --grant peers:work
```

What the cells mean: `models.adopted.<id>` (the tested roster), `models.enlisted.<id>` (here),
`models.<class>.<function>.default` (the binding), `models.tuning.<id>` (the derived knobs),
`models.coverage.<function>` (`ok|degraded|off`), `models.effective.<class>.<function>` (what
actually resolves, and from where). Resolution: function → class → `models.local.default` →
`models.default`; a target not enlisted is `E_MODEL_NOT_ENLISTED` (never a silent substitute); a
node that is offline falls back to `models.local.default` (`degraded`) or `E_MODEL_UNAVAILABLE`.

## The pipeline behind every row above

Nothing enters the roster on a vendor's benchmark. A candidate goes through
**verify → compat → speed → quality → combo → adopt**:

1. **verify** — source, licence, sha256 against the publisher's record, parameter count, context,
   architecture (`qwen4exp`, `qwen35`, …) read from the file, not the page;
2. **compat** — the runtime loads it (pinned llama.cpp / ort), grammar/JSON-schema support
   (llguidance / ort), chat template and tokenizer, tool-call and structured-output probes;
3. **speed** — gen and prompt tok/s, load time, RSS/VRAM at 4K/8K/16K, MoE/engram behaviour
   (SSD hits), steady state;
4. **quality** — the gate for each class it claims: the language extraction ladder (150 docs,
   P2 preamble, closed-world gate), the coding gate (`eval/coding/`, Q126), the embedding
   semantic subset, the rerank shortlist;
5. **combo** — a binding profile, not one model: does `minimal`, `standard`, `full` or a custom
   binding resolve, what is its resident memory against the tier, what is the parse latency and
   the recall quality, what degrades when one piece is missing;
6. **adopt** — a characterisation record (JSON) + a roster entry + a decision record; a failing
   candidate stays `candidate` **with the failing number**.

The harnesses are committed: the probe set and the record schema in `eval/models/` (`README.md`;
`characterisation.schema.json`; the probe definitions in `crates/codex-models/src/bench.rs`) and
the codex-proficiency gate in `eval/coding/` (`GATE.md` with the frozen thresholds,
`tasks.jsonl`, `scorer.py`, `run.py`). The human-facing outcome is this folder. The engine runs
the same probes on your host (`codex models bench`), so the decision is grounded in your machine,
not in ours.

## What we already know (the short version of findings.md)

- **2B is the floor** for the structured extraction task; 0.8B is not usable for option lists
  (2-R25, 2-R36). The ladder is **2B standard / 4B thorough**, and there is no `light` tier:
  LFM2.5-1.2B had half the latency but 58.5 % recall against the 2B's 80.4 % (2-R36).
- **Gates beat parameters**: the closed-world post-filter took every model's invented names from
  12–22 % to **0.0 %**; the P2 preamble was worth **+31.8 recall points** for free (2-R26).
- **Constrained decoding removes structural failure**: schema validity 78.6–92.9 % native becomes
  **100 %** under a grammar across five models and 14 tasks (2-R4).
- **The 35B ultra is an oracle, not a gain** on extraction: 82.1 % vs the 4B's 83.0 % at 2.9×
  the latency (2-R42). Its value is free-text judgement and description, and as the "what would
  a much bigger model say" check.
- **Adapters did not pay** (two no-gos): the options-field LoRA lost to the incumbent on the
  held-out family set (2-R32), and the runtime intent adapter lost −24.1 pp end-to-end on the
  answerable subset (2-R38).
- **Small embedder now, challengers next**: bge-small int8 stays the control because index build
  time on one M1 is the real constraint; the whole Jina v3/v4/v5 encoder line is non-commercial
  (2-R47).
- **Dynamic quants and SSD offload are real and untested by us**: Unsloth Dynamic v3.5 on
  Qwen4-35B-A3B (2026-12-28) claims near-BF16 recovery and 10–20 % less reasoning; its 11.5 GB
  engram can live on SSD. Candidate only until our pipeline measures it (D265, 2-R98).

## Where the truth lives

Spec: §30.13–§30.18 (the domain in full), §30.6 tiers, §30.7 knobs, §32.8 ladder.
Records: SR-16, R343–R353, D258–D270, Q125–Q126 (both closed: D269 external APIs post-first-release; D270 the coding gate is a codex-proficiency gate). Research: 2-R1, 2-R3, 2-R4, 2-R25, 2-R26, 2-R27,
2-R32, 2-R36, 2-R37, 2-R38, 2-R40, 2-R42, 2-R43, 2-R44, 2-R47, 2-R79, 2-R98.

## External providers (post-first-release)

External model APIs are **not a target before the first release**: everything runs on local models
and codex network nodes (D269). A few providers out of the box are a post-first-release mandate;
the binding grammar leaves room for it (`api.<provider>.<model>`), but nothing is promised until
then.

## The generated roster (from `codex models list --json`)

<!-- generated from `codex models list --json` (roster 2026-12-31.1); source: SR-16; D258-D263, D265; §30.14; dossier 2-R98 -->

Regenerate with `python3 models/roster_table.py` (after a seed change); checked against the command by `crates/codex-cli/tests/m35_models.rs`.

| id | state | class | variants | gates | host fit (MB) | licence | evidence |
|---|---|---|---|---|---|---|---|
| `qwen3.5-2b` | adopted | language | Q4_K_M | language: pass | 2200 | Apache-2.0 | 2-R98 |
| `qwen3.5-4b` | adopted | language | Q4_K_M, Q8_0 | language: pass | 3400 | Apache-2.0 | 2-R98 |
| `qwen4-35b-a3b` | candidate | language, coding | UD-Q3_K_XL, UD-Q4_K_XL | coding: pending (M3.5 part 2); language: pending (2-R98, GPU lease) | 12288 | Apache-2.0 | 2-R98 |
| `embeddinggemma-2` | adopted | embedding | Q8_0 | embedding: pass | 900 | Gemma Terms of Use | §26.8 |
| `jina-code` | adopted | embedding | Q8_0 | embedding: pass | 400 | Apache-2.0 | D11 |

The host-fit column is §30.6 tier arithmetic (the variant's `min_ram_mb`); no measured tok/s or quality number is claimed here (M3.5 part 2). The tuner rules are §30.16: `codex models tune <id>` derives the profile, `codex models why <id>` prints each knob's rule → value → reason.
