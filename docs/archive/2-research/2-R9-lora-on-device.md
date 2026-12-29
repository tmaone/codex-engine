# 2-R9 — LoRA on-device: adapter size, eval gain, training cost, deletion path (`R-IMPL-9`)

| Field | Value |
|---|---|
| Item | `R-IMPL-9` → `2-R9` |
| Roadmap § | `docs/3-implementation/20-codex-engine-implementation-research.md` §6 row R-IMPL-9, §5 rounds 20-17 / 20-19 |
| Feeds | round 20-19 exit ("§31 in code, proved end to end"; "LoRA feasibility on 0.8B/2B"); the D139 decision (adapter = shipped feature or research switch); §31.6 figures ("r ≤ 16, 20–100 MB, ≈ 4–45 min, 3 GB peak") |
| Date | 2026-12-22 |
| Status | complete for 0.8B on MLX; 2B, llama.cpp/GGUF serving and in-engine eval are not measured (blocked, §6.1) |
| Evidence grade | strong for size, cost and the end-to-end mechanics (two training runs + three 12-iteration probes + seven 30-row evals + fuse + load timings, all artefacts on disk) · moderate for the eval gain (n = 30, one seed, one synthetic task) · thin for 2B and for the shipping engine (llama.cpp adapter path) |
| Fan-out | providers used: brave, exa, parallel, keenable, tavily, firecrawl, donsetch (7) · queries: 7 angles · results: 813 · unique URLs: 117 recorded (top-3 per call; of 813 returned) · pages read: 14 published + 6 mlx-lm source files |
| Host probes | 23 executions (install, model fetch, 2 OOM configs, 3 stability probes, 2 training runs, 7 evals, fuse, 4 load timings); blocked: 2B run, GGUF round-trip, unsloth (§6.1) · artefacts `data/R9-*.{json,txt,jsonl,py}` |

## 1. Verdict

An r=16 LoRA on Qwen3.5-0.8B-4bit is **28.9 MB of F32 weights (7.22 M trainable parameters, 0.96 % of the model)** and trains on this M1/16 GB host in **6.4 min wall clock for 100 single-example steps**, at **2.37 GB peak RSS / 3.80 GB peak memory footprint** — inside §31.6's stated envelope, with the qualifier that the "4–45 min" figure only holds for runs of a few hundred examples: 3k rows × 2 epochs is modelled at **≈ 5.7 h** at this batch/sequence setting. On a 30-row held-out set for a codex-engine-shaped task (NL → `IntentFrame` over a 12-key schema, trained on 200 rows) the adapter lifted exact match **3/30 → 13/30 (+33.3 pp, McNemar p = 0.013)** against the strongest baseline I could build (greedy, no-think, same prompt), with key accuracy 0.433 → 0.733 but **scope regressing 0.767 → 0.600** — a real gain and a real regression in the same run, at n = 30 with wide intervals. Deletion is clean **only because the adapter is a self-contained two-file directory on top of an untouched, content-addressed base** (measured: base weights digest unchanged; fuse produces an independent 424 MB copy that must be cascaded or it revives the effect); what cannot be deleted is what is *copied*: LoRA adapters are membership-inference-vulnerable (published AUC 0.775) and their capacity (2–3 bits/param) exceeds a 200-row corpus by 30–40×, so a forgotten adapter must be **destroyed, not unlearned**. **Recommendation: D139 stays a research switch for v1** — the mechanism works and the gain is real, but the spec's shipping engine is llama.cpp/GGUF, and llama.cpp's Qwen3.5 LoRA conversion is *open-buggy for exactly the target modules mlx-lm chooses* (#33843, opened 2026-12-05), while the gain has not been shown to exceed the few-shot/retrieval baseline the engine already ships.

## 2. The research question

### 2.1 As posed by the roadmap

> **LoRA on-device**: 0.8B/2B, r16, 200–3k rows, mlx-lm/unsloth; adapter size, eval gain, deletion path | whether D139 ships as a feature or a research switch

### 2.2 What the question involves

| Sub-question | What answers it | Decision it moves |
|---|---|---|
| `Q9.a` Adapter size and shape at r16 on a 0.8B hybrid: bytes, parameters, which modules get hit? | one real `mlx_lm lora` run; safetensors header parse; 2B projection | §31.6 "r ≤ 16, 20–100 MB"; §30.2 manifest fields; storage budget (NFR69 sits on `learn.db`, adapter is a §30 asset) |
| `Q9.b` Eval gain at 200 rows on a task of ours — and how much of it is format vs semantics? | 30-row held-out set, greedy, base vs adapted, per-field + paired test | 20-19 exit criterion; R-IMPL-6 comparison; whether §31.6's "eval gate" can ever be met |
| `Q9.c` Training cost on this host (wall, RSS, footprint, per-step) and what it implies at 3k rows / 2B | `/usr/bin/time -l` + log timings; extrapolation | §31.6 "≈ 4–45 min, 3 GB peak"; `max`-tier idle-CPU budget (§28.1), NFR69 |
| `Q9.d` Deletion path: what does removing an adapter mean, what residual remains? | code read of `load_adapters`; base digest; fuse; literature on MIA/extraction/capacity | D138/§31.8, R-IMPL-7, GDPR direction |
| `Q9.e` Can an adapter actually be *served* by the chosen runtime (llama.cpp GGUF, §30.5)? | llama.cpp adapter issues + conversion path for Qwen3.5 | D140/D139; §31.6 vs §30.5; round 20-17 engine choice |
| `Q9.f` Ship in v1 or keep as a research switch? | q9.a–e | D139, §31.6 status line, roadmap risk row |

### 2.3 Scope

In scope: one 0.8B 4-bit MLX model, r16, 16/24 layers, all-linear targets, 200 train rows, one seed, one synthetic task; adapter serving in MLX; merge (`fuse`) behaviour; llama.cpp readiness from the tracker. Out of scope: 2B (owner approval was for one 0.8B run), DoRA/full fine-tuning, unsloth, real (non-synthetic) corpus data, QLoRA-4-bit vs bf16 base comparison, `ort`/engine changes.

## 3. Background

### 3.1 What the specification commits to

§31.6 makes LoRA *optional, offline, opt-in*: "Qwen3.5-0.8B/2B, r ≤ 16, 20–100 MB; the round-12 measurements: ≈ 4–45 min on Apple Silicon, 3 GB peak, 20–30 MB adapters — UNVERIFIED for our task"; trained from the same redacted cases, never secrets; the adapter is an **asset under §30** with its own manifest, `params_hash` and deletion lineage; **loaded only on top of its base asset and never merged in place**; an eval gate ("the same held-out set, plus a counterfactual replay") must show a gain and no regression; base manifest + adapter version journalled per call; tier-`max` feature by budget. §31.8 adds that `learn forget` "invalidates … adapters trained on it" and that "deletion of an adapter deletes its files and its manifest". D139 allows research-only status if eval gates cannot show a gain. §30.5 fixes the *runtime* decoder as **llama.cpp GGUF** (D140) with grammar-constrained JSON; §30.1/§30.5 forbid Python at runtime, so **training may be Python (offline) but serving may not be MLX-Python**. NFR69 caps `learn.db` at 150 MB per user — the adapter lives under §30 assets, not in that cap.

### 3.2 State of the field

- **When LoRA matches full fine-tuning.** Biderman et al., *LoRA Learns Less and Forgets Less* (arXiv 2405.09673, TMLR 08/2024): on 100K-pair instruction tuning of Llama-2-7B, r=16/64 underperform (HumanEval 0.358 / 0.417 at epoch 4) while r=256 matches full FT (0.498 vs 0.497); under continued pretraining (20B tokens) the gap *grows* with data; recommendations: instruction tuning not CPT, target **all** modules (MLP drives the gain), **α = 2r**, sweep LR 5e-5…5e-4, take the highest stable. Thinking Machines, *LoRA Without Regret* (2025-09-29), finds the opposite for *post-training* sizes: with all layers (MLP/MoE especially) LoRA matches FullFT on small-to-medium SFT sets; optimal LoRA LR is **≈10× the FullFT LR and rank-invariant**; LoRA is less tolerant of large batches; attention-only underperforms at matched parameters. *Illusion of Equivalence* (arXiv 2410.21228): LoRA's "intruder dimensions" drive forgetting, α=2r reduces them, and at **high LR LoRA can forget more than full FT**.
- **Small models.** *How Small Can You Go?* (arXiv 2607.25583, T5-small 60 M, WikiSQL) finds r=16 on {q,v} Pareto-optimal (59.6 % exact vs 71.2 % full FT; r=32 adds 0.8 pp) — rank saturates at 16. *How Small Can You Go? 270M–8B* (arXiv 2606.08051, merchant extraction) reports Qwen3.5-0.8B LoRA at 94.75 F1 vs 4B 96.60, with matched no-adapter baselines trailing by **20.8–92.1 F1 points**, and r=8 within 0.20 F1 of r=32. *When Does Fine-Tuning Overtake Prompting?* (arXiv 2612.05231, Qwen3 0.6B/1.7B/4B, 17 narrow tasks): **≈50 labelled samples** suffice for LoRA to overtake all in-context-learning strategies on average, earlier on 0.6B; under *dynamic* adapter serving LoRA's per-query cost roughly doubles, while with merged adapters data availability (not volume) picks the method.
- **Serving.** S-LoRA (arXiv 2311.03285; LMSYS 2023-11-15) batches across 2,000 adapters with unified paging and custom CUDA kernels (4× vLLM-packed, 30× PEFT) — no counterpart in llama.cpp, whose tracker shows per-request swap as a scaling hack (#10374), hot-swap WIP (PR #8857) and concurrent multi-adapter crashes (#18050, #18193, #18466).
- **Deletion, leakage, capacity.** LoRA-Leak (arXiv 2507.18302): membership inference on LoRA fine-tunes reaches **0.775 AUC** under conservative settings; dropout and layer exclusion mitigate. *How Many Bits Can an Adapter Write?* (arXiv 2607.21351): **≈2–3 bits per trainable parameter**, capacity depends on placement (MLP ≈2× attention), leakage rises with bits written, and **SFT keeps writing after it has learned the task**; a corpus smaller than capacity is in the "treat the file as carrying its training data" regime. *Unlearned but Not Forgotten* (arXiv 2505.24379): even **exact** unlearning leaves data extractable by comparing pre/post checkpoints (LoRA-Phi-1.5/TOFU: A-ESR@0.9 0.160 vs 0.010).

## 4. Fan-out method and yield

| Provider | Calls | Results | Zero-result calls | Errors | Median latency |
|---|---|---|---|---|---|
| brave | 7 | 134 | 0 | 0 | 685 ms |
| exa | 6 | 120 | 0 | 0 | 467 ms |
| parallel | 6 | 120 | 0 | 0 | 630 ms |
| keenable | 6 | 60 | 0 | 0 | 467 ms |
| tavily | 6 | 120 | 0 | 0 | 716 ms |
| firecrawl | 5 | 41 | 2 | 2 | 5583 ms |
| fused (`mode=research`) | 7 | 140 | 0 | 0 | 2528 ms |
| donsetch (`paper` ×6, `code` ×1) | 7 | 78 | 0 | 0 | – |
| **total** | **50** | **813** | 2 | 2 | – |

Angles: A1 LoRA/QLoRA hyperparameters for small models (rank, targets, LR, data volume); A2 "LoRA Learns Less and Forgets Less" and its follow-ups; A3 MLX / mlx-lm LoRA on Apple Silicon (docs, memory, time); A4 multi-LoRA serving, adapter size, load cost, merge vs hot-swap; A5 adapter deletion, unlearning, membership inference and extraction; A6 eval gains and negative results at 0.5–1B; A7 llama.cpp GGUF LoRA conversion/serving for Qwen3.5. Fallbacks and degradation: firecrawl was rate-limited on A4 and A5 (recorded as errors, not substituted) and skipped on A6; every arXiv PDF was read through the **HTML** view (no PDF fetch needed); `donsetch_fetch` on six GitHub issue/PR/discussion URLs returned usable content; two pages were only partially read (focus view). Field thinness: there is **no published on-device LoRA measurement for codex-engine's task class** — the closest measurements are 60 M T5/(4) and 270 M–8 B extraction studies, none on MLX with a hybrid Qwen3.5; the mlx-lm docs are how-to, not measurements. Records: `R9-fanout.jsonl` (50 rows), `R9-fanout-summary.json`.

## 5. Findings

### 5.1 `Q9.a` — Adapter size and shape (measured)

Final run `lora-config-v2.yaml`, mlx-lm 0.32.2 / mlx 0.33.0 in a uv venv (CPython 3.12.16), model `mlx-community/Qwen3.5-0.8B-4bit` @ `da28692b`, apache-2.0, 751,894,528 params, 596.3 MB weights file.

| Quantity | Value | Basis |
|---|---|---|
| Adapter files | `adapters.safetensors` 28,891,680 B + `adapter_config.json` 991 B | measured, `R9-adapter-size.txt` |
| Adapter total | **28.89 MB** (F32, exactly 4.00 B/param); bf16 would be 14.4 MB | measured |
| Trainable parameters | **7,215,104** = 0.959 % of 752.392 M | measured (mlx-lm print + safetensors header) |
| Tensors | 248 = 124 (A,B) pairs; layers **8–23** of 24 | measured |
| Target modules | `linear_attn.{in_proj_a,in_proj_b,in_proj_qkv,in_proj_z,out_proj}`, `mlp.{gate,up,down}_proj`, `self_attn.{q,k,v,o}_proj` | measured (names in the file) |
| 2B projection at same recipe | ~28.9 M params, **~115 MB F32 / ~58 MB bf16** | modeled (hidden 1024→2048 doubles both dims of every adapted matrix; 24 layers, 16 adapted) |

Consequences: the spec's "20–100 MB" holds comfortably at 0.8B and F32, and a 2B adapter at r16 all-linear **exceeds 100 MB in F32** — store in bf16 or cap `num_layers`. Note also that mlx-lm's default `num_layers: 16` on a 24-layer hybrid with "all linear" attaches **120 of the 248 tensors to GatedDeltaNet projections** (`in_proj_*`, `out_proj`), which are exactly the tensors llama.cpp's merged GGUF bases do not have (§5.5).

### 5.2 `Q9.b` — Eval gain on a task of ours, and what it is made of (measured)

Task: 12 canonical keys over 4 targets, prompt states the schema and key list, answer is a 5-field `IntentFrame`; 200 train rows over surface aliases 0–2, **30 held-out rows on alias 3** (never seen in train/valid); greedy, `temp 0`, identical prompt, `max_tokens 400`. Dataset generator `R9-dataset.py` (seed 20261222).

| Condition (n = 30) | JSON valid | exact | 95 % CI on exact | intent | target | key | scope | value |
|---|---|---|---|---|---|---|---|---|
| base, no-think prompt (fair baseline) | 30/30 | **3** (10.0 %) | 3.5–25.6 % | 0.767 | 0.700 | 0.433 | 0.767 | 0.467 |
| **adapted**, no-think prompt | 30/30 | **13** (43.3 %) | 27.4–60.8 % | 1.000 | 0.833 | 0.733 | 0.600 | 1.000 |
| base, default (think) template | 12/30 | 0 | – | 0.100 | 0.033 | 0.000 | 0.067 | 0.033 |
| adapted, default (think) template | 29/30 | 13 | – | 0.967 | 0.833 | 0.733 | 0.567 | 0.967 |

Paired test on the fair baseline: discordant pairs 2 (base-only) / 12 (adapted-only), exact McNemar **p = 0.0129**; +33.3 pp exact, +30.0 pp key, +53.3 pp value, +23.3 pp intent, **−16.7 pp scope**. Honest confidence: n = 30 gives a CI 27–61 % on the adapted score — the direction is solid (p ≈ 0.01) but the magnitude is one seed, one task, one recipe; a replicate seed or a 3× larger set is missing. Two interpretive caveats: (a) half the distance from "base" to "adapted" on the *think* template is the adapter acting as a "skip the reasoning trace" instruction (base 0/30 valid → 13/30), so the no-think row is the only one that measures semantics; (b) the base is not weak on this task — its teacher-forced loss on gold completions was already ~1.0 at iteration 1, and thinking-off exact was 3/30 mostly because of key/scope confusion, exactly the "vocabulary" §31.6 promises to internalise (+30 pp key). Whether a 50-shot prompt or case retrieval (R-IMPL-6) reaches 13/30 is **not tested here** and arXiv 2612.05231 says ICL saturates at 25–50 examples — this is the comparator that decides a feature.

### 5.3 `Q9.c` — Training cost on this host (measured; extrapolations modeled)

| Metric | Run 2 (reported) | Basis |
|---|---|---|
| Config | r16, scale 2.0 (= α/r 2), 16/24 layers, lr 1e-4 AdamW, batch 1, seq 256, `mask_prompt`, `grad_checkpoint`, 100 iters, seed 20261222 | measured |
| Wall clock | **385.4 s** (3.37 s/iter, incl. 30-row test pass) → **6.4 min** | measured, `R9-train-log.txt` |
| Peak RSS (`ru_maxrss`) | **2,367,455,232 B = 2.37 GB** | measured |
| Peak memory footprint | **3,795,454,664 B = 3.80 GB** | measured |
| Losses | masked train 1.08 → 0.50 (it 10) → 0.082 (it 100); val 1.087 / 0.154 / 0.108 at it 1/50/100; **test loss 0.141, ppl 1.151** | measured |
| Samples seen | 100 (0.5 epoch of 200 rows) — mlx-lm sorts by length, so this is the **100 shortest** rows | measured (trainer source, `R9-train-log.txt`) |
| 3k rows × 2 epochs, same batch/seq | **≈ 5.7 h** (6,000 steps × 3.37 s) | modeled |
| 2B at same recipe | step ~2.5×, memory ~2× (RSS ~4.5–5 GB, footprint ~7–8 GB) → **>12 h** for 3k×2 | modeled, UNVERIFIED |

So §31.6's "≈ 4–45 min, 3 GB peak, 20–30 MB" is right for the *demo* scale it was written for and wrong as a planning figure for "200–3k rows": at 3k rows this is an overnight maintenance job (which §31.6 already scopes to `max`/idle CPU), and on an 8 GB machine the 3.8 GB footprint plus the served model will not fit with anything else loaded. `grad_checkpoint` is not optional: batch 2 at seq 512, and batch 2 at seq 256, both died with `[METAL] Command buffer execution failed: Insufficient Memory` at 13.4 GB footprint; batch 1 / seq 256 / checkpointed peaks at 3.8 GB (9.7 GB without the flag).

### 5.4 `Q9.d` — Deletion path (measured structure + published residual)

Structurally the adapter is two files: `load_adapters` reads `adapter_config.json`, rebuilds the LoRA layers, and requires `adapters.safetensors`; a missing directory raises `FileNotFoundError`; mlx-lm keeps no registry, no optimizer state (with `save_every` it wrote a second 28.9 MB copy inside the same directory). The base is a content-addressed blob whose SHA-256 (`f5a0d9dd…c5dd9e`) still equals its registered blob id after training and fuse — **training and serving never write the base**. Therefore "delete the adapter" = delete the directory/blob, drop the manifest row, tombstone the id, emit a receipt — and §31.8's "deletion of an adapter deletes its files and its manifest" is literally achievable.

What survives a naive delete (residual risk, each with a basis):

1. **Derived full copies.** `mlx_lm.fuse` produced an independent 424,027,392 B model in **3.04 s** — and it did *not* behave like base+adapter (8/30 exact vs 13/30) because it dequantises, adds the delta, and re-quantises. Any fused copy is a second, much larger carrier of the same update; deletion lineage must carry `fused_into[]` edges or `forget` is defeated (basis: measured; §31.6 already forbids merging in place).
2. **Copies outside the store.** Exports/imports (§31.8), backups, APFS/Time Machine snapshots, and the HF-style content-addressed blob cache: if the asset store is a blob store, `gc` must be tombstone-aware or a snapshot restore re-materialises the adapter (basis: structural; §30.8 `remove` "refuses a pinned or active asset").
3. **The data is still in the file you just deleted.** 7.22 M trainable parameters at 2–3 bits/param is 14–22 Mbit of capacity (modeled from arXiv 2607.21351), against a 200-row corpus of ≈10 k tokens ≈ 0.5 Mbit — a 30–40× margin, i.e. the "treat the file as carrying its training data" regime. Add LoRA-Leak's 0.775 MIA AUC: a *retained* adapter leaks membership; so the only defensible forget semantics is **destroy and retrain-from-scratch if needed**, never "unlearn in place" (arXiv 2505.24379: extraction still succeeds after exact unlearning).
4. **Not a residual:** the base model. No effect persists in it (measured digest unchanged), so a forget receipt needs no claim about the base — which is the strongest argument for §31.6's "never merged in place".

### 5.5 `Q9.e` — Can the chosen runtime serve it? (tracker evidence; not measured here)

The spec's decoder runtime is llama.cpp over GGUF (§30.5, D140); mlx-lm cannot be the runtime (Python, §30.1). So a trained adapter must be converted (`convert_lora_to_gguf.py`) and loaded by llama.cpp — and on the Qwen3.5 family that path is currently broken for the target set mlx-lm picks:

- **#33843 (open, opened 2026-12-05, u/Norhiro)**: `convert_lora_to_gguf.py` writes unmerged `attn_qkv`/`attn_gate` and `ssm_beta`/`ssm_alpha` while merged base GGUFs contain only `attn_qkv_gate` / `ssm_beta_alpha`, so llama.cpp fails with "LoRA tensor 'blk.0.attn_gate.weight' does not exist in base model". The reporter notes their own LoRA that targets q/k/v/o + MLP and **no `in_proj_*`** converts and loads fine — and our measured adapter targets `in_proj_a/b/qkv/z` (96 of 248 tensors; 120 including `out_proj`). PR **#33869** ("merge LoRA halves of shared-input tensors for Qwen linear attention") is open, with a reviewer comment of 2026-12-08 saying the merge is still skipped for some bases.
- **#21125** (opened 2026-03-28, closed): `convert_lora_to_gguf.py` → `LoraTorchTensor.reshape()` `NotImplementedError` for a Qwen3.5 LoRA; a closed bug of the same class.
- **Multi-adapter serving**: llama.cpp #10374 (per-request switching only via a global scaling hack), PR #8857 (hot-swap endpoint WIP), #18050 (memory-pool assert with concurrent adapters), #18193/#18466 (load failures/aborts with two adapters) — a single hot-swappable adapter per process is defensible, per-request multi-adapter is not.
- MLX itself is fine: 4-bit base + adapter load **1.09–1.11 s vs 1.13–1.15 s** (four loads) — a **~40 ms** adapter cost for 28.9 MB; generation with adapter showed no decoding slowdown (0.49 s vs 0.42 s median per row at ≤400 tokens, i.e. noise at this sample size).

### 5.6 `Q9.f` — Feature or research switch?

Evidence for a feature: size and cost inside the envelope; a statistically credible gain over the *zero-shot* baseline with a semantic component (key accuracy); clean, small, self-contained artefacts; the spec's own guardrails (opt-in, offline, never merged, eval-gated) are implementable.

Evidence against shipping in v1: (i) the shipping engine cannot load the adapter that this trainer produces on this model family until #33869 lands or targets are restricted — a hard blocker, and §30.1 forbids the Python alternative; (ii) the comparator that matters is not zero-shot but §31.3–§31.5's own non-parametric learning (cases/recipes/retrieval, few-shot), which this probe did not test and which arXiv 2612.05231 suggests reaches parity at ~25–50 examples; (iii) the measured regressions (scope −16.7 pp) mean the §31.6 "gain and no regression" gate will fail on a narrow n=30 set; (iv) an adapter needs a real eval gate at n ≥ 200 with counterfactual replay before promotion — i.e. the cost of the *gate* is larger than the cost of the *training* at this scale; (v) deletion has a modelling artefact (fused copies, blob gc, MIA) that belongs with R-IMPL-7, not with a first release.

## 6. Try-outs and evaluation

| # | Try-out | Method | Result | Verdict | Artifact |
|---|---|---|---|---|---|
| 1 | uv venv + `mlx-lm 0.32.2` (mlx 0.33.0) in scratch | uv, CPython 3.12.16; no system install | 408 MB venv, no repo change | ok | `/Users/mds/.hermes/cache/scratch/codex-research-R9/.venv` |
| 2 | Model fetch `mlx-community/Qwen3.5-0.8B-4bit` @ `da28692b` | `mlx_lm.generate` smoke | 626 MB snapshot (596.3 MB weights), 0.479 GB peak for 8-token decode, 111 tok/s | adopted; HF cache kept | `~/.hermes/cache/huggingface/hub/…` |
| 3 | Batch 2, seq 512 (and 256) | `mlx_lm.lora` | `Insufficient Memory` at 13.4 GB footprint ×2 | blocked config; batch 1 + `grad_checkpoint` | `R9-eval.json:blocked_probe` |
| 4 | Run 1: scale 32, lr 2e-4, 100 it | `mlx_lm.lora -c lora-config.yaml` | 389.1 s; train loss 1.08→12.7 (it 10); val 1.087→2.235; test 2.290; output repeats `nullvalue` | **negative** (β-scale/LR mis-set) | `R9-train-log.txt` appendix |
| 5 | Probe: scale 32, lr 1e-4, 12 it | same, 12 it | val 1.087→**9.518** → still diverges | isolates `scale` as the culprit | `R9-train-log.txt` |
| 6 | Probe: scale 2, lr 1e-4, 12 it | same | val 1.087→0.376 | stable → adopt | `R9-train-log.txt` |
| 7 | **Run 2 (reported)** | 100 it, batch 1, seq 256, r16, scale 2, lr 1e-4 | 385.4 s, 2.37 GB RSS / 3.80 GB footprint, test ppl 1.151, adapter 28.89 MB | adopted numbers | `R9-eval.json`, `R9-adapter-size.txt` |
| 8 | Eval ×4 conditions | `R9-eval.py`, greedy, n=30 | 3→13 exact (no-think); 0→13 (think) | +33.3 pp, p=0.013 | `R9-eval.json:evaluations/comparison` |
| 9 | Fuse to GGUF-able MLX model | `mlx_lm.fuse` | 3.04 s, 424 MB, scores 8/30 (vs 13/30) | merge is lossy → keep "never merged" | `R9-train-log.txt` (fuse) |
| 10 | Load cost | `mlx_lm.load` ×2 each | 1.09–1.11 s base; 1.13–1.15 s +adapter | ~40 ms | `R9-eval.json:load_times_secs` |

### 6.1 Blocked probes

- **2B run** — owner approval covered one 0.8B run; 2B cost and ceiling remain modeled. Command to repeat: same config with `model: mlx-community/Qwen3.5-2B-4bit` (weights ≈ 1.4 GB) and `batch_size 1`; expected 2.5× wall and ×2 memory.
- **Serving in the spec's engine** — llama.cpp CLI 1.2.0 is on the host but there is no `mlx_lm`→PEFT→GGUF converter chain installed and no approval to install one; the round-trip (train → `convert_lora_to_gguf.py` → `llama-server --lora`) is untested. Given #33843, the expected outcome for an `in_proj_*`-targeting adapter is a refusal to load.
- **Unsloth / bf16-base LoRA** — not installed; the 4-bit QLoRA path was the approved one.
- Two configurations were rejected on memory (batch 2 at seq 512 and seq 256); both are recorded, not retried.

## 7. Observations

1. **mlx-lm's `scale` is α/r, not α.** The default (`rank 8, scale 20`) is 10× the α = 2r convention that Biderman and the intruder-dimension paper recommend, and mlx-lm's own default LR is 1e-5. Following a "community" 2e-4 with the default scale collapsed the adapter in ten steps on a 4-bit 0.8B (train loss 1.08 → 12.7; output degenerated to `nullvalue…`). Read the scale semantics before trusting any LoRA recipe; the correct pair here is `scale 2, lr 1e-4`.
2. **The eval protocol changes the answer more than the adapter does.** With the model's default thinking template and a 400-token budget the base scored **0/30 valid** (it reasons instead of answering); with `enable_thinking=false` it scored 3/30 exact and 30/30 valid. A LoRA trained on empty-think targets "fixes" that by learning to close the trace — which is a prompt/template fix, not knowledge. Any future adapter claim needs the no-think baseline or it will report a formatting effect as learning.
3. **`mask_prompt` + mlx-lm length-sorted batches** means a 100-iteration, batch-1 run over 200 rows trains on the 100 shortest sequences once. Small-run numbers in the wild (and ours) are effectively a biased subset; the loss curves are still valid, the eval delta is still real, but the recipe is doing less than "200 rows" sounds like.
4. **An adapter on a hybrid model is not an attention adapter.** 120 of 248 tensors sit on GatedDeltaNet projections, which is both where llama.cpp's converter breaks and where LoRA's capacity-per-module question (arXiv 2607.21351: MLP ≈ 2× attention) becomes interesting — untested split here.
5. **Merging through 4-bit re-quantisation costs 5/30 exact.** Any workflow that "just fuses" for simplicity (many blog recipes do) silently gives back a third of the gain, and leaves a 424 MB derivative that deletion must chase.
6. **Loss and loss are not the same number.** Masked train loss, the unmasked evaluation loss mlx-lm prints, and teacher-forced NLL on the completion differ by ~3× here; the log's `val` and `Test loss` are computed by the same masked path as training, so they are comparable to the train column — but not to any published perplexity.

## 8. Suggestions

1. **S1 — Keep D139 as a research switch for v1, with named exit conditions** (effort <1 h) — implies §31.6: add "research only until (a) GGUF round-trip in the shipping runtime, (b) paired eval n ≥ 200 vs the §31.3–§31.5 retrieval baseline, (c) no field regression"; roadmap 20-19 exit criterion stops implying adapters.
2. **S2 — Restrict targets and pin the scale convention in the trainer** (effort <1 h) — implies §31.6/`codex-learn` config: `targets ⊆ {q,k,v,o,gate,up,down}` on Qwen3.5 hybrids until llama.cpp #33869 lands; store `scale` as α/r and record `alpha`, `r`, `lr` and the LR sweep range (1e-5…2e-4) with rejection of runs that diverge in 10 steps.
3. **S3 — Store adapters in bf16 and cap `num_layers`** (effort <1 h) — implies §30.2 manifest (`safetensors_dtype`, `num_layers`, `params_hash`): 28.9 MB F32 / 14.4 MB bf16 at 0.8B; the 2B F32 projection is 115 MB, outside §31.6's 20–100 MB band.
4. **S4 — Define deletion as destroy-and-cascade, with a `fused_into[]` edge** (effort days) — implies §31.8/D138 and R-IMPL-7: forget removes adapter files + manifest row, tombstones, invalidates any fused derivative, and the receipt states that exported copies are untracked; `gc` must refuse to restore tombstoned adapter blobs.
5. **S5 — Write the cost model honestly into §31.6** (effort <1 h) — implies §31.6: replace "4–45 min, 3 GB peak" with "≈6 min for 100 steps at 0.8B/batch 1/seq 256 (2.4 GB RSS, 3.8 GB footprint); 3k rows × 2 epochs ≈ 6 h modeled; batch 2 OOMs on 16 GB".
6. **S6 — Make the eval gate the deliverable, not the trainer** (effort week+) — implies §31.9/round 20-19: a 200-row frozen adapter eval with counterfactual replay, per-field regression thresholds (scope regressed here), and an explicit few-shot/retrieval comparator; without it no adapter should be promotable.
7. **S7 — Record the no-think requirement** (effort <1 h) — implies §30.7/§30.9 prompt presets: `enable_thinking=false` is part of the parsing preset (temperature 0); thinking-mode output must never be parsed without a trace-strip, and eval baselines must use the same preset.
8. **S8 — Close the engine round-trip in 20-17/20-19** (effort days) — implies round 20-17 exit: add "one trained adapter converted to GGUF and loaded by llama-server on Qwen3.5-0.8B" as a named blocker alongside R-IMPL-1's three.

## 9. Summary

- **Adapter**: 7,215,104 trainable params (0.959 %), **28.89 MB** F32 (14.4 MB bf16), 248 tensors over layers 8–23, targets include GatedDeltaNet `in_proj_*`; 2B projection ~115 MB F32 (modeled).
- **Gain**: 3/30 → **13/30** exact match on 30 held-out rows, p = 0.013, key accuracy 0.433 → 0.733, **scope regressed** 0.767 → 0.600; the think-template comparison (0 → 13 exact) is mostly a formatting effect.
- **Cost**: 100 steps = 385 s, **2.37 GB peak RSS / 3.80 GB footprint**, 3.37 s/step; 3k rows × 2 epochs ≈ 5.7 h (modeled); batch 2 is OOM on 16 GB.
- **Deletion**: two files on top of an untouched content-addressed base (digest verified); fuse makes a 424 MB lossy copy that deletion must cascade; capacity (2–3 bits/param) and MIA (0.775 AUC published) say destroy-and-retrain, not unlearn.
- **Engine**: llama.cpp's Qwen3.5 LoRA conversion is open-buggy for `in_proj_*` targets (#33843, 2026-12-05) and multi-adapter serving is unstable — the feature cannot ship on the spec'd runtime today.
- **Verdict**: D139 stays a research switch; the trainer is worth keeping behind a config flag, the eval gate and the GGUF round-trip are the real work.

## 10. Conclusion

The on-device LoRA path is mechanically and economically real on a 16 GB M1: tens of megabytes, minutes of training, a measurable and statistically supported gain on a task shaped like ours, and a deletion story that is clean precisely because the base is never touched. It is not yet a feature: one 30-row synthetic eval cannot support the "gain and no regression" gate the spec sets, the gain is not measured against the retrieval/few-shot path the engine actually ships, and the runtime the spec chose cannot load this adapter family until llama.cpp's Qwen3.5 LoRA merge fix lands. Confidence: high on size, cost and mechanics; moderate on the gain's magnitude; low on 2B and on GGUF serving. What would change the position: a GGUF round-trip that loads and scores within noise of 13/30 (unblocks the feature), a 200-row paired eval showing the adapter beats 50-shot/retrieval by ≥10 pp with no field regression (makes it a default), or the opposite (retires §31.6 from the spec to a research note).

## 11. Sources

**Primary — specification, roadmap, local code (read 2026-12-22)**
- `docs/1-specification/codex-engine-spec-v2.6.md` §30.1–§30.9, §31.6–§31.10, D136–D140, NFR69, R244–R246.
- `docs/3-implementation/20-codex-engine-implementation-research.md` §5 (20-17, 20-19), §6 R-IMPL-9.
- `docs/1-specification/02-research/learning-and-model-runtime.md` (round-15), `docs/2-research/2-R1-tier-rss.md` (tier RSS, sampling metric).
- mlx-lm 0.32.2 installed source: `mlx_lm/LORA.md`, `lora.py`, `tuner/{lora,utils,datasets,trainer}.py`, `generate.py`, `tokenizer_utils.py` (defaults: rank 8, scale 20, num_layers 16, lr 1e-5; `load_adapters`; length-sorted batches; `maybe_set_recommended_wired_limit`).

**Primary — papers and model docs (dates as published)**
- Biderman et al., *LoRA Learns Less and Forgets Less*, arXiv 2405.09673v2 (2024-09-20), TMLR 08/2024 — §4.1, §4.7, tables S1–S7.
- *LoRA vs Full Fine-tuning: An Illusion of Equivalence*, arXiv 2410.21228v3 (2024-10-28) — intruder dimensions, α=2r, LR-dependent forgetting.
- Thinking Machines Lab, *LoRA Without Regret* (2025-09-29) — all-layer targets, 10× LR, rank invariance, batch-size penalty.
- *How Small Can You Go? … 60M-Parameter Model*, arXiv 2607.25583 (2026) — rank saturation at r16, {q,v} Pareto, 59.6 % vs 71.2 % full FT.
- *How Small Can You Go? LoRA Fine-Tuning 270M–8B Models…*, arXiv 2606.08051v3 (2026-06-06) — Qwen3.5-0.8B 94.75 F1, no-adapter baselines 20.8–92.1 F1 behind, r8 vs r32.
- *When Does Fine-Tuning Overtake Prompting?*, arXiv 2612.05231v1 (2026-12-03) — ≈50 samples, 0.6B crossover, dynamic adapter serving doubles per-query cost.
- LoRA-Leak, arXiv 2507.18302 (2025-07-24) — 0.775 AUC MIA; dropout/layer-exclusion defences.
- *How Many Bits Can an Adapter Write?*, arXiv 2607.21351v1 — 2–3 bits/param, placement matters, SFT keeps writing.
- *Unlearned but Not Forgotten*, arXiv 2505.24379v3 — extraction after exact unlearning (LoRA-Phi-1.5, TOFU).
- S-LoRA, arXiv 2311.03285 / LMSYS blog (2023-11-15) — 2,000 adapters, unified paging, 4×/30× throughput vs vLLM-packed/PEFT.
- `mlx-community/Qwen3.5-0.8B-4bit` model card + repo tree (revision `da28692b`, apache-2.0, 751,894,528 params, lastModified 2026-03-02).

**Primary — issue tracker (2026)**
- ggml-org/llama.cpp #33843 (open, opened 2026-12-05) — unmerged `attn_qkv`/`ssm_beta` LoRA tensors for Qwen3.5/4; #21125 (opened 2026-03-28, closed); PR #33869 (open; review comment 2026-12-08); #10374, PR #8857, #18050, #18193, #18466 — adapter hot-swap/multi-adapter state.

**Secondary (used only for context, not for numbers in tables)**
- Unsloth LoRA hyperparameters guide (vendor docs, 2026-03-04); datasetfinder.co (2026-09-07); Thinking Machines/Unsloth/many 2026 blog posts on mlx-lm recipes (the "scale 32, lr 2e-4" recipe family that failed here).

**This item's artefacts**
- `data/R9-fanout.jsonl` (50 calls), `R9-fanout-summary.json`, `R9-dataset.py`, `R9-eval.py`, `R9-eval.json`, `R9-train-log.txt`, `R9-adapter-size.txt`.

## 12. Proposed change list

| Target | Change |
|---|---|
| spec §31.6 | status line: adapter path is **research only** in v1 pending GGUF round-trip + n ≥ 200 paired eval vs the retrieval baseline; replace "4–45 min, 3 GB peak, 20–30 MB" with the measured envelope (28.9 MB F32 / 14.4 MB bf16 at 0.8B; 6.4 min per 100 steps; 2.37 GB RSS, 3.80 GB footprint; 3k×2 epochs ≈ 5.7 h modeled) |
| spec §31.6 (hyperparameters) | r ≤ 16, target set `{q,k,v,o,gate,up,down}` (exclude `in_proj_*` on Qwen3.5 hybrids until llama.cpp #33869 lands); α/r recorded explicitly; LR swept in 1e-5…2e-4; bf16 storage; `num_layers` capped so 2B stays ≤ 100 MB |
| spec §31.8 / D138 | deletion = destroy-and-cascade: delete adapter files + manifest, tombstone, invalidate `fused_into[]` derivatives, tombstone-aware `gc`, receipt notes untracked exports; no claim of in-place unlearning |
| spec §31.9 | eval gate wording: adapter promotion requires a 200-row frozen paired eval, per-field no-regression thresholds, and a few-shot/retrieval counterfactual — not just "gain vs base" |
| spec §30.7 / prompt presets | record `enable_thinking=false` as part of the parsing preset; thinking-trace output is not parseable without stripping |
| roadmap §6 R-IMPL-9 | closed with this report; the 2B leg and the GGUF round-trip carried forward as blocked probes |
| roadmap 20-19 exit | add "one adapter converted to GGUF and served by llama.cpp on Qwen3.5-0.8B" (currently not achievable) and "adapter eval on 200 held-out rows with no field regression" |
| roadmap §7 risk row "Learning stores are ignored or harmful" | add the measured row: +33.3 pp exact / −16.7 pp scope at n = 30; the adapter gain does not yet beat a few-shot baseline |
| register R244 / D139 | annotate: D139 remains research-only; promote when S6 + S8 pass |

---

## 13. Close-out probe update — P6 (n = 200 eval and the GGUF round-trip, 2026-12-22)

`data/closeout/P6-lora-scaleup.md`. The two questions this report could not answer at n = 30 are
now measured at the frozen 200-prompt IntentFrame set (r16, scale 2.0, lr 1e-4, 16 layers,
`mask_prompt`, seq 384; 1,500 train rows from the P2 generator at a new seed, zero prompt overlap
with the eval set; adapted = step-150, val loss 0.559 → 0.001).

| Metric (n = 200, greedy, no-think) | base | adapted |
|---|---|---|
| exact match | 21/200 = 10.5 % (CI 6.5–15.0) | **180/200 = 90.0 %** (CI 85.5–94.0) |
| McNemar | 0 base-only / **159 adapted-only** (p < 1e-47) | bootstrap delta CI **74.0–85.0 pp** |
| per-field | intent .540, source .710, destination .550, pattern .915, mode .905, ckey .405, cvalue .635, limit .940 | intent 1.000, source .955, destination .980, pattern .945, mode 1.000, ckey 1.000, cvalue 1.000, limit 1.000 |
| cost | — | 1,833 s wall (30.5 min), 2.36 GB RSS / 7.07 GB footprint, adapter 28.89 MB (7.22 M params, 0.959 %) |

- **No field regressed** — the n=30 scope regression was a small-sample artefact. The 20 misses
  are 11 unobservable gold slots (P2's T8 template never prints `pattern`; ceiling 188/200, the
  adapted model reaches 179/188 = 95.2 %), 5 `codex-engine` → `codex-engine-engine` rewrites and 4
  restore inversions.
- **GGUF round-trip works on unmerged-name bases.** mlx → PEFT → `convert_lora_to_gguf.py`
  (1.2.0 and HEAD, byte-identical output) → `llama-server 1.2.0 --lora` on the unsloth Q4_K_M base
  scores **176/200 exact (88.0 %), 200/200 valid** — 4 rows below MLX, outputs visibly changed on
  every prompt. On a base converted today from Qwen/Qwen3.5-0.8B BF16 (merged `attn_qkv_gate` /
  `ssm_beta_alpha` names) it **fails**: `LoRA tensor 'blk.10.attn_gate.weight' does not exist in
  base model` (#33843 open, PR #33869 unmerged). Both published bases checked (unsloth Q4_K_M,
  ggml-org Q4_0) are unmerged.
- Grammar on/off on the base GGUF: 24 vs 25/200 exact — the grammar does not change semantics; on
  the adapted model the grammar cuts latency 1,997 → 1,216 ms.

**What this changes.** D139's "the engine cannot load it" was too strong for published GGUFs and
exactly right for self-converted merged bases: the round-trip works on the unmerged-name bases we
ship. The adapter path now has **+79.5 pp at n = 200 with no regression** and a verified GGUF
serving path. Still missing before "ship": a comparator against retrieval/few-shot on the same 200,
counterfactual replay, 2B, and a held-out template. D139 stays a research switch with the gate
narrowed to those four items rather than the runtime.

