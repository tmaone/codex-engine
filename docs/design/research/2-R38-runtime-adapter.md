# 2-R38 — Runtime adapter trial: 2B LoRA for intent → {program, operation, args} (hooks `H-runtime-adapter` / `H-neg`)

| Field | Value |
|---|---|
| **Status** | complete — measured; **verdict: no-go**; hooks `H-runtime-adapter` and `H-neg` closed with a negative result and numbers |
| **Question** | Does a LoRA adapter on 2B, trained on graph-generated (program, operation, slot) pairs with hard-negative candidate sets and permission-boundary negatives, beat the 2-R35 runtime baseline (2B Q4_K_M + per-turn llguidance grammar + P2-style prompt, **e2e 53.5 % all / 70.4 % answerable**) on the 71-case RUNTIME holdout, and at what cost? Pre-set criteria: **e2e (answerable) +≥ 5 pp**, **false-ok not worse**, **latency ≤ 1.25×**, **survives the 71-case holdout** (the real cases are never trained on). |
| **Basis** | 2-R35 baseline reproduced here by rescoring the same request files (`base grammar_n0`: 0.535 / 0.704 / slot 0.722 / false-ok 0.941 / 0 illegal); F1 graph `data/graph/graph.db`; pinned engine `probes/engine-matrix` (llama-cpp-2 0.1.161 + llguidance, 2-R33) with a small adapter path added (`EM_LORA`); model `Qwen3.5-2B-Q4_K_M.gguf` (sha256 `aaf42c8b…699223`); training on `mlx-community/Qwen3.5-2B-bf16` (snapshot `fb270110…`); host macOS 27.3.1 arm64 M1 16 GB |
| **Artifacts** | code `probes/runtime-adapter/` (`gen_data.py`, `convert.py`, `eval.py`, `analyze.py`, `width_ablation.py`, `width_ablation_restricted.py`, `README.md`) + engine plumbing `probes/engine-matrix/src/{runtime.rs,knobs.rs}` (`lora_from_env`, `lora_scale_from_env`, `EM_LORA`/`EM_LORA_SCALE`); results `docs/2-research/data/program-surface/RTADAPT-*.json` + `RTADAPT-results.jsonl`; adapter copies `data/adapters/qwen35-2b-runtime-r8-s200-*.gguf` (git-ignored, sha256 in `RTADAPT-adapter.json`); work dir `data/adapt-rt/` (git-ignored) |
| **Feeds** | 2-R32 (E-adapter no-go and its three revisit conditions), 2-R35 (baseline, scorer, holdout), 2-R37 (KV/state reuse, pinned engine), 2-R34 (F1 graph), hooks `H-runtime-adapter` / `H-neg` |

## 1. Verdict

**No-go.** On the 71-case holdout the adapter **loses 24.1 pp on the answerable subset** of the
e2e metric: **46.3 % vs the baseline's 70.4 %** (e2e all 36.6 % vs 53.5 %, −16.9 pp); operation
accuracy 57.4 % vs 77.8 %, slots 48.1 % vs 72.2 %, program 79.6 % vs 83.3 %. False-ok is
unchanged at 94.1 % (neither model ever emits the error branch: 0.0 % of 17 unavailable/refuse
cases in both), grammar-illegal emissions stay 0, and latency passes trivially (turn total
**1.01×** on the holdout — 5,356 ms vs 5,322 ms; turnbench replicas: cold 5,355 vs 5,612 ms,
with KV state reuse 615 vs 1,407 ms, **0.44×**, because the adapter emits **13 tokens vs 38**).
The required +5 pp gain is
not reached; the point estimate is **−24.1 pp** on the one metric that matters. **Criteria:
gain fail, false-ok pass (parity), latency pass, holdout survival fail.**

The adapter is not noise: it does exactly what its data says. It **fixes the two failure modes
its templates carried** — `simple` cases (0/7 → 5/7: it learned `"operation": null`) and one
refusal (R04) — **and breaks 19 of the 31 cases the baseline got right**: in 12 the request
paraphrases the option instead of naming its label and the adapter answers `"operation": null`
or the wrong candidate; in 4 it copies the slot value as a word (`"comma"`, `"colon"`,
`"leading directory components"`) instead of the literal (`","`, `":"`, `"1"`); in 3 it picks
another candidate program. The training intents named the label verbatim and always
carried the slot value literally (generator templates), so the adapter learned "find the label
named in the request; copy the token next to it" — an overfit to the templates, not a skill.

Two controlled checks separate the causes:

- **Not the window, mainly.** It is true that training saw prompts of **745 tokens** (k=5 cards,
  ≤5 shown labels, no card description; 2,931 chars) while the holdout shows **1,959 tokens**
  (58 labels, 64 branches, 26.7 KB schema; 8,185 chars) — the same kind of mismatch 2-R32
  reported (3.4k vs 12k chars), and it cannot be removed here: at 816-token sequences the
  2B bf16 trainer already peaks at **20.9 GB** on a 16 GB M1 and dies (2× Metal
  `Insufficient Memory`), so 1,959-token sequences are out of reach. **But re-rendering the same
  71 cases at training width** (k=5, m=5, no description, 846 tokens median) does not rescue it:
  base **61.1 % / 49.3 %** vs adapter **37.0 % / 31.0 %** (e2e answerable / all); restricted to
  the 57 cases whose gold label survives the narrowing, base 75.0 % vs adapter 45.5 %. The gap is
  the **intent distribution**, not the prompt width.
- **Not the candidate set.** Without the grammar (`json_n0`) the adapter emits **19 labels that
  are not in the shown candidate set** (base: 1) and scores 37.0 % vs 53.7 % e2e answerable. It did
  not learn to stay inside the candidate list; the grammar is what keeps it legal (0 illegal in
  `grammar_n0`), against a base that almost never needs it.

This is the runtime-task repeat of 2-R32's finding with the same shape: a 2B LoRA trained on
silver data from the graph fits the synthetic distribution (validation e2e answerable **34.8 % →
67.4 %**) and does not transfer to authored requests (**70.4 % → 46.3 %**); the prompt + per-turn
grammar is still the better buy; and the binding constraint is again the **trainer window +
trainer throughput on this host** (23.3 s/step at 816 tokens, 2 h 3 min for 280 steps, 2 OOM
restarts needed).

**Recommendation:** do not adopt. Close `H-runtime-adapter` and `H-neg`. Conditions for any
revisit, all three measured here: (i) train on **paraphrased intents with non-literal slot values**
(label-naming templates are the failure mode); (ii) train at the **deployment prompt width** —
infeasible on this host for a 1,959-token prompt (needs a GPU or a smaller eval prompt, e.g. the
3-card capped prompt of 2-R35 §8.4); (iii) **over-sample negatives** and add an explicit
"cannot answer" decision — 234 unavailable + 75 refuse pairs in 1,000 were not enough to make
the error branch appear even once on the holdout (0/17).

## 2. Question and criteria

| Criterion (pre-set) | Threshold | Measured (holdout, 71 cases, `grammar_n0`, greedy) | Result |
|---|---|---|---|
| e2e, answerable subset | **+≥ 5 pp** vs baseline | 46.3 % vs 70.4 % = **−24.1 pp** | **fail** |
| false-ok on unavailable+refuse | not worse | 94.1 % vs 94.1 % (0.0 % unavailable emitted in both) | pass (parity) |
| Latency | ≤ 1.25× | holdout median 5,356 ms vs 5,322 ms = **1.006×**; turnbench cold 0.954×, with state reuse 0.437× | pass |
| Holdout survival (71 real cases) | not train on them; must beat baseline | −24.1 pp | **fail** |
| (e2e, all 71) | — | 36.6 % vs 53.5 % = **−16.9 pp** | — |
| (slot / operation / program) | — | 48.1 / 57.4 / 79.6 vs 72.2 / 77.8 / 83.3 | — |
| (grammar-illegal, invalid) | — | 0 / 0.0 % vs 0 / 1.4 % | — |

## 3. Method

### 3.1 Training data (`probes/runtime-adapter/gen_data.py`, seed 20261238)

- **Source**: the F1 ProgramGraph (`data/graph/graph.db`) and the real bge-small retriever of
  2-R35 (`probes/runtime/retrieve.py`), 4 hosts (macos-27.3 30 %, ubuntu-26.04 28 %,
  alpine-3.24 24 %, fedora-45 18 %), 476 cards / 1,758 operations.
- **Classes** (weights in `gen_stats.json`; 1,000 train / 200 valid): `option` 289, `value` 209,
  `simple` 142, `hostsplit` 134, `refuse` 75, `permission` 60, `history` 51, `hostsplit_value` 40;
  gold status `ok` 691, `unavailable` 234, `refuse` 75. Templates: 12 per class for option, 11 for
  value, 10 for simple, 14 for refuse, 7 for history, 8 for host-split / permission.
  - **permission-boundary negatives**: session line `read-only inside the working directory …
    no file writes`, target operation needs `fs-write` → gold `{"error":"unavailable","reason":
    "this session is read-only and <prog> needs write access"}`;
  - **host-split negatives**: operation exists in the graph but not on this host (label taken from
    another host's card) → gold `{"error":"unavailable","reason":"<prog> on this host has no
    operation labelled '<label>'"}`; `hostsplit_value` is the same with a value slot;
  - **ambiguity/refuse**: label-less vague intents ("fix it", "sort it out") → gold unavailable
    with `too ambiguous` reason;
  - **history**: a 2-turn follow-up with the prior turn (gold prior turn) in the prompt.
- **Candidate sets (hard negatives, H-neg)**: k=5 cards from the real retriever; the gold card is
  forced present; **the gold label is stripped from every distractor card** and the remaining
  labels randomised, so exactly one candidate admits the requested operation; card/label display
  order randomised; labels per card capped at m ≤ 5, descriptions truncated / dropped by level.
- **Row-level token fitting**: each row is rendered at the first of 8 truncation levels that fits
  **800 tokens including the answer** under the engine tokenizer; 0 rows dropped.
  Train tokens median **745** (p90 788, max 800); valid median 750 (max 800). Prompt format is the
  2-R35 system+user prompt (`<|im_start|>` chat template, F1 card block).
- **Holdout** = the 71 authored 2-R35 cases (`RUNTIME-set.jsonl`), never included in training or
  validation (the generator only draws from the graph, not the authored intents; no intent
  template overlaps a holdout intent).

### 3.2 Training (`mlx_lm.lora`, `data/adapt-rt/lora-rt*.yaml`)

- **Base**: `mlx-community/Qwen3.5-2B-bf16` (snapshot `fb270110…`, `model.safetensors` 4.43 GB).
  4-bit QLoRA was tried first and **OOMs on Metal at 1,008-token sequences**
  (`[METAL] Command buffer execution failed: Insufficient Memory`), so bf16 + LoRA it is.
- **Hyper-parameters** (kept identical to 2-R32/E for comparability): LoRA **r 8**, 16 layers
  (all linear projections incl. the DeltaNet `linear_attn.*` and `mlp.*`), **scale 2.0**
  (α = 16), dropout 0, AdamW lr 1e-4 constant, batch 1, `mask_prompt`, `grad_checkpoint`,
  `max_seq_length 816`. 5,606,400 trainable params (0.298 % of the 2B).
- **Cost and crashes**: 23.3 s/step in the resumed run at 816 tokens (probe: 30.7 s/step at 880
  tokens); the 360-step run died at **1,798.9 s** (Metal OOM, peak footprint **20.97 GB**) after
  saving its step-40 checkpoint; the 240-step run resumed from that checkpoint (seed 20261239)
  completed, peak 20.81 GB, t = 93 min. Total **280 optimizer steps, 2 h 3 min** (26.4 s/step
  overall). The host cannot train longer sequences: the evaluation prompt is 2.6× the
  816-token cap.
- **Val loss (record only)**: 1.342 (step 1) → 0.135 (40) → 0.374 (80) → 0.090 (120) → 0.206 (160)
  → **0.018 (200)** → 0.042 (240) → 0.254 (280) — noisy (4 batches) and, like 2-R32, lowest in
  the region that is *not* best on the task.

### 3.3 Checkpoint choice — by task eval, never val loss

Converted every 40-step checkpoint from 120 to 280 steps and scored an 84-row class-stratified
subset of the generated validation set (the real task, same scorer, same short prompts):

| checkpt (steps) | e2e all | e2e answerable | program | operation | slot | false-ok |
|---|---|---|---|---|---|---|
| base, no adapter | .214 | .348 | .957 | .522 | .413 | .921 |
| s120 | .310 | .565 | 1.000 | .761 | .652 | 1.000 |
| s160 | .310 | .565 | 1.000 | .739 | .652 | 1.000 |
| **s200 (chosen)** | **.381** | **.674** | 1.000 | .783 | .761 | .974 |
| s240 | .369 | .630 | 1.000 | .761 | .717 | .947 |
| s280 | .298 | .543 | 1.000 | .609 | .609 | 1.000 |

`s200` = `data/adapt-rt/ck2/0000160_adapters.safetensors` is the best on e2e, slot and operation.
All validation scores are **synthetic-template** scores and above the base by construction —
they did not predict the holdout (s280 shows the same late-step collapse 2-R32 saw at step 400).

### 3.4 Conversion → GGUF

`ADAPT-src/ADAPT-mlx-to-peft.py` (transpose, `lora_alpha = 16`, 248 tensors) →
`convert_lora_to_gguf.py --base base-config --outtype f16 | q8_0` (llama.cpp HEAD, the 2-R32
chain). `s200`:

| file | bytes | sha256 |
|---|---|---|
| `data/adapters/qwen35-2b-runtime-r8-s200-f16.gguf` | 11,230,208 | `5a52d9ec939ca9bcf9190315d8101093cfc04a47e1415755b094e353b9e9b717` |
| `data/adapters/qwen35-2b-runtime-r8-s200-q8_0.gguf` | 8,833,952 | `93873c7f4fdae4da9e591a2f4ec5143b1a42b1a81f3f5178171d3d37a51a1bf8` |
| `data/adapters/qwen35-2b-runtime-r8-s200.safetensors` (MLX ckpt) | 22,456,552 | `e3399ce01ee2154376908a944c80bd9b8ffd253e18f97e3ead61f6952214b85b` |

### 3.5 Evaluation (same scorer, same requests as 2-R35)

- **Holdout**: `eval.py holdout` replays the *exact* 2-R35 request files
  (`data/runtime/req_grammar_n0.jsonl` / `req_json_n0.jsonl`, same prompts, same per-turn
  schemas, n_predict 96, greedy) through the pinned engine with `EM_LORA` set and scores with
  `runtime_eval.score_one` / `agg` **unchanged**. Baseline numbers were **reproduced** first by
  rescoring the existing 2-R35 outputs (0.535 / 0.704, slot 0.722, 0 illegal — identical).
- **Adapter path**: `runtime.rs::lora_from_env` → `llama_adapter_init` + `llama_adapter_set`
  (llama-cpp-2 0.1.161), applied in `turnbench` and `runtime` subcommands; the PEFT α/r = 16/8
  gives the trained scale 2.0 at `EM_LORA_SCALE=1.0`, the same effective scale as
  `llama-server --lora`. Adapter active on both the runtime and the turnbench path (outputs
  change; n_out 38 → 13).
- **No-grammar ablation**: `json_n0` with the adapter (the candidate set learned?).
- **Latency**: 2-R37 `turnbench` replicas (`data/knobs/turn-cases.jsonl`, 6 cases), `cold` and
  `state1` (KV/prefix state reuse) × base/adapt, plus the per-turn timers inside the holdout.
- **Width ablation**: the same 71 cases re-rendered at training width (k=5, m=5, syn 60,
  ldesc 45, no description) + per-turn grammar → `width_ablation.py`, rescored on the 57 cases
  whose gold label survives → `RTADAPT-width-ablation-restricted.json`.

## 4. Results

### 4.1 Holdout, with the per-turn grammar (`grammar_n0`, 71 cases, 54 answerable)

| metric | 2B + grammar (baseline) | 2B + adapter + grammar | Δ |
|---|---|---|---|
| **e2e all** | **53.5 %** (38/71) | **36.6 %** (26/71) | **−16.9 pp** |
| **e2e answerable** | **70.4 %** (38/54) | **46.3 %** (25/54) | **−24.1 pp** |
| program accuracy | 83.3 % | 79.6 % | −3.7 pp |
| operation accuracy | 77.8 % | 57.4 % | −20.4 pp |
| slot accuracy (normalised) | 72.2 % | 48.1 % | −24.1 pp |
| false-ok on unavailable+refuse | 94.1 % | 94.1 % | 0 |
| unavailable emitted | 0.0 % | 0.0 % | 0 |
| grammar-illegal emissions | 0 | 0 | 0 |
| invalid emission | 1.4 % | 0.0 % | −1.4 pp |
| truncated by n_predict cap | 1 | 0 | — |
| latency total median | 5,322 ms | 5,356 ms | 1.006× |
| — prefill median | 3,223 ms | 3,820 ms | 1.185× |
| — generation median | 1,827 ms | 1,244 ms | 0.681× |

By category (e2e all, baseline → adapter): option 23/26 → 14/26; value 11/13 → 3/13;
simple 0/7 → **5/7**; history 4/8 → 3/8; hostsplit 0/13 → 0/13; refuse 0/4 → **1/4**.

### 4.2 Without the grammar (`json_n0`) — did the adapter learn the candidate set?

| metric | 2B (baseline) | 2B + adapter |
|---|---|---|
| e2e all / answerable | 40.8 % / 53.7 % | 29.6 % / 37.0 % |
| slot | 55.6 % | 37.0 % |
| grammar-illegal emissions | 1 | **19** |
| invalid emission | 1.4 % | 1.4 % |
| latency total median | 5,537 ms | 5,437 ms |

No. With the mask removed the adapter emits a `(program, operation)` outside the shown candidate
set **19 times in 71** (base 1). The base loses 16.7 pp of e2e answerable without the mask, the
adapter 9.3 pp — but it pays for that with 19 illegal labels: it is *more* dependent on the mask
than the base, not less.

### 4.3 Latency (2-R37 turn replicas, 6 cases, median per turn)

| mode | base | adapter | ratio |
|---|---|---|---|
| `cold` (per-turn prefill) | 5,611.5 ms (prefill 3,348.5, gen 2,248.1) | 5,355.2 ms (prefill 3,807.1, gen 1,519.0) | **0.954×** |
| `state1` (prefill + KV state saved once per host) | 1,406.9 ms (restore 4.2, gen 1,390.0) | 615.2 ms (restore 4.0, gen 564.0) | **0.437×** |

Adapter overhead on prefill is **+13.7 %** (3,348 → 3,807 ms; same 43.8 MB state both conditions);
the apparent speed-up is entirely **shorter emissions** (median n_out 38 → 13 tokens, because the
adapter writes `"operation":null` / short args). Per-token decode is unchanged.

### 4.4 What the adapter fixed and what it broke (per-case taxonomy, 71 cases)

`analyze.py` (`RTADAPT-taxonomy-adapt-vs-base.json`): **fixed 7, broke 19, still-hit 19,
still-miss 26** (net −12 cases = e2e −16.9 pp).

- **Fixed (7)**: 5 of the 7 `simple` cases (S01, S03, S04, S05, S06) — the adapter learned the
  `"operation": null` default the baseline never gave; 1 history (M02), 1 refusal (R04 —
  the only time either model emits the error branch, on a template-like vague intent).
- **Broke (19)**:
  - **null-operation attractor (12 cases)**: M04, M09, O05, O08, O20, O26, O28, O29, V02, V10,
    V11, V14 — the intent paraphrases the option ("sort the file and drop duplicate lines",
    "list all files including hidden ones", "show 30 lines") and the adapter answers
    `"operation": null` where the baseline picked the label;
  - **slot value normalisation (4 cases)**: V03 `","` → `"comma"`, V12 `":"` → `"colon"`,
    V15 `after-context 2` → `context 2`, V21 `"1"` → `"leading directory components"`; the
    training intents wrote the value literally ("set the field separator to ,") so the adapter
    copies words instead of literals;
  - **candidate choice (3)**: O50, O51, O53 (picked `cpio`/`gzip` short-<x> placeholders from
    another candidate's card over the gold `tar`).
- **Still miss (26)**: all 13 `hostsplit` (unavailable), 3 `refuse`, 3 `history`, 3 `option`,
  2 `simple`, 2 `value` — the negative cases remain unreachable for both models.
- On the generated validation set (same templates as training) the pattern is the mirror image
  and the adapter wins (e2e answerable 34.8 % → 67.4 %); its remaining failures there are also
  the negatives (0/26 unavailable, 1/12 refuse).

### 4.5 Width ablation — same 71 cases at training width

| prompt | base e2e all / answerable | adapter e2e all / answerable |
|---|---|---|
| 2-R35 (1,959 tokens, 58 labels, schema 64 branches / 26.7 KB) | 53.5 % / 70.4 % | 36.6 % / 46.3 % |
| narrowed (846 tokens, ≤25 labels, 5 cards, no description) | 49.3 % / 61.1 % | 31.0 % / 37.0 % |
| narrowed, 57 cases whose gold label survives | 59.6 % / 75.0 % | 35.1 % / 45.5 % |

Narrowing costs the baseline 9.3 pp (14 cases lose the gold label from the shown card set) and
does **not** help the adapter; the gap is still −24 pp on all 71 cases (−30 pp on the 57 that
remain answerable). So the 745 vs 1,959-token window mismatch is real but **not the
explanation** — the intent/template mismatch is (§5.1).

## 5. Findings

### 5.1 The adapter learned the generator's templates, not the task

Training intents are built from templates that name the label in humanised form
(`use the <label> option of <prog>`, `run <prog> with <hl> set to <val>`) and always carry the
slot value as a literal token. Authored holdout intents paraphrase ("list all files including
hidden ones", "use a comma as the field separator") and never put the label string in the
request. The adapter's decision rule — verbatim label match, else `operation: null`; copy the
value token — fits the first distribution perfectly (validation 34.8 → 67.4 % e2e answerable)
and fails the second (−24.1 pp holdout). Every broke case is explained by that rule (§4.4).
This is the runtime analogue of 2-R32's empty-list attractor: the adapter inherits and
amplifies the most frequent degenerate answer in the silver data.

### 5.2 The negatives (H-neg) are present in the data but not learned

234 `unavailable` + 75 `refuse` of 1,000 training pairs (permission 60, hostsplit 134,
hostsplit_value 40, refuse 75) — 31 % of the data, with explicit reasons and the `fs-write`
session line. The adapter still emits the error branch on **0 %** of the holdout's 17
non-answerable cases (13 hostsplit + 4 refuse; 1/12 refuse and 0/26 unavailable on validation),
false-ok 94.1 % (identical to the baseline). With grammar the error branch is in the mask and
0 % of turns pick it; without grammar, still 0 %. H-neg is **closed as not activated**: the
"unavailable" decision needs a dedicated head / a candidate-less or `abstain` field (2-R35 §8.5),
not more examples in the same format.

### 5.3 The grammar is still what keeps the adapter inside the candidate set

`grammar_n0` 46.3 % vs `json_n0` 37.0 %; illegal labels 0 vs 19. The adapter does not
"learn the candidate set": without the mask it emits 19 illegal labels in 71 (base 1) while
losing only 9.3 pp of e2e answerable (base −16.7 pp).

### 5.4 Cost is unchanged by an adapter, and the host is still the binding constraint

- adapter adds +13.7 % prefill in turnbench cold (3.35 → 3.81 s) and 0.0 % to restore in state1;
  no measurable cost on the holdout turn median (1.006×); the apparent win is token-count, not
  compute. Shipping a runtime adapter would not change the 2-R37 picture: prefill dominates,
  and KV/state reuse remains the lever (cold → state1: base 5,611 → 1,407 ms = 0.25×, adapter
  5,355 → 615 ms = 0.11×).
- Training: **2 h 3 min for 280 steps** at 816 tokens, 23.3 s/step, **2 Metal OOM crashes**
  (4-bit QLoRA at 1,008 tokens and the full-length run at 816 tokens, peak footprint 20.9–21.0 GB
  on 16 GB). The holdout prompt (1,959 tokens) is 2.4× the training window; the width ablation
  (§4.5) says a wider window would help the evaluation but not fix the template gap — a
  re-train at deployment width and with paraphrased data is ~4–6 h and would still need the
  data-generator rewrite.
- Adapter size: 11.23 MB f16, 8.83 MB q8_0, 22.46 MB f32 — same as E (5.61 M params, 248
  tensors); fits any ship budget, but the metric says no.

### 5.5 Failure taxonomy summary (what the baseline misses vs what the adapter fixes/breaks)

| failure mode | cases | baseline | adapter | note |
|---|---|---|---|---|
| simple request over-selected an option | 7 | 0 / 7 | **5 / 7** | adapter learned `operation: null` |
| ambiguous — but refusal by error branch | 4 | 0 / 4 | **1 / 4** | R04 only; 1 template refusal |
| option paraphrased (not label-named) | 26 | 23 / 26 | 14 / 26 | adapter: null (10) or wrong candidate (2) |
| value slot (literal vs word) | 13 | 11 / 13 | 3 / 13 | words copied instead of literal |
| host-split unavailable | 13 | 0 / 13 | 0 / 13 | never emits error |
| history follow-up | 8 | 4 / 8 | 3 / 8 | M02 fixed, M04/M09 broken |
| **total** | 71 | **38** | **26** | 7 fixed / 19 broke |

## 6. Hooks

| Hook | Status | Measured |
|---|---|---|
| **H-runtime-adapter** | **closed — no-go** | 2B + LoRA r8 (16 layers, scale 2.0, 200 steps, 5.61 M params, 11.23 MB f16 / 8.83 MB q8_0) on 71-case holdout: e2e 36.6 % all / 46.3 % answerable vs baseline 53.5 % / 70.4 % (−16.9 / −24.1 pp); slot 48.1 vs 72.2; operation 57.4 vs 77.8; false-ok 94.1 vs 94.1; illegal 0; latency 1.006× holdout (turnbench cold 0.954×, state1 0.437×, n_out 13 vs 38). Pre-set +5 pp bar missed by 29 pp |
| **H-neg** | **closed — data present, not learned** | 309 hard-negative pairs in 1,000 train (hostsplit 174, permission 60, refuse 75; gold status unavailable 234 + refuse 75); 0.0 % unavailable emitted on the holdout (0/17), false-ok 94.1 % both; 0/26 unavailable + 1/12 refuse on validation. Negative-boundary decisions are not reachable by prompt tokens in this format (2-R35 §8.5) |
| **H-grammar** (from 2-R35) | unchanged | 0 illegal both modes with grammar; without grammar the adapter is *worse* (19 illegal vs 1) |

## 7. Limits

- **One checkpoint, one data design, one seed pair** (20261238 / 20261239): the verdict rests on
  s200, best of 5 checkpoints by task eval on 84 validation rows; no multi-seed CI. ±1 case =
  ±1.4 pp of the 71 (the −24.1 pp gap on the answerable subset is 13 cases) — far outside noise.
- **Validation set is synthetic** (same templates/retriever as training) and therefore biased in
  the adapter's favour; it is used for checkpoint selection only, and its ordering (s200 best)
  did carry over in the sense that s280 collapsed on both.
- **Train/eval window mismatch is unresolved** (745 vs 1,959 tokens; 15 vs 58 shown labels; 2.9k
  vs 8.2k chars). The width ablation shows the mismatch is not the main cause but does not prove
  a wider-window adapter would fail the same way; training at 1,959 tokens is out of reach on
  this host (OOM at 816).
- **Prompt used at training is the 2-R35 system+user prompt** (same text, same card block) but
  with the generator's truncations; no P2 preamble difference to control for.
- **No-grammar numbers** use the same `json_n0` request files; the adapter's 19 illegal labels
  are outside the shown candidate set by the scorer's check, not validated as "hallucinated hosts".
- The recipe/quantisation knobs are unchanged from E (r8/16 layers/scale 2.0, Q4_K_M base,
  llama-cpp-2 0.1.161, greedy, Metal, 4 threads); 4B and a GPU-scale training run are not
  measured here.

## 8. Files

| File | Content |
|---|---|
| `probes/runtime-adapter/gen_data.py` | deterministic graph-driven generator: 8 classes, templates, hard-negative candidate sets, permission/host-split/refuse negatives, token fitting → `data/adapt-rt/{train,valid}.jsonl` + meta + stats |
| `probes/runtime-adapter/convert.py` | MLX ckpt → PEFT → GGUF f16/q8_0 + sha256 |
| `probes/runtime-adapter/eval.py` | `valid`, `holdout` (2-R35 request files, same scorer), `latency` (turnbench cold/state1), `summarize` |
| `probes/runtime-adapter/analyze.py` | per-case fixed/broke/still-hit/still-miss taxonomy |
| `probes/runtime-adapter/width_ablation.py` | same 71 cases at training width (k=5, m=5, no description), base vs adapter |
| `probes/runtime-adapter/width_ablation_restricted.py` | rescore on the 57 gold-surviving cases |
| `probes/runtime-adapter/README.md` | reproduce recipe |
| `probes/engine-matrix/src/runtime.rs`, `knobs.rs` | `lora_from_env` / `lora_scale_from_env` (`EM_LORA`, `EM_LORA_SCALE`), applied in `runtime` and `turnbench` |
| `docs/2-research/data/program-surface/RTADAPT-adapter.json` | manifest: adapter/base hashes, sizes, configs, seeds, data stats, result table |
| `…/RTADAPT-results.jsonl` | scored per-case rows for all holdout runs (`base`, `adapt`, `adapt_json`) |
| `…/RTADAPT-holdout-*.json`, `RTADAPT-holdout-summary.json` | full aggregates per condition |
| `…/RTADAPT-valid-*.json` | checkpoint curve on the validation subset (base, s120, s160, s200, s240, s280) |
| `…/RTADAPT-taxonomy-adapt-vs-base.json` | fixed / broke / still-miss case lists |
| `…/RTADAPT-latency-adapt.json` | turnbench cold/state1 base vs adapter |
| `…/RTADAPT-width-ablation.json`, `…-restricted.json` | narrowed-prompt diagnostic |
| `data/adapters/qwen35-2b-runtime-r8-s200-{f16,q8_0}.gguf`, `…-s200.safetensors` | adapter copies (git-ignored; sha256 above) |
