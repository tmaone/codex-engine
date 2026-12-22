# P6 — the two LoRA close-out probes: scale-up at n = 200 and the GGUF round-trip

| Field | Value |
|---|---|
| Probe | `P6` (close-out pass after the implementation-research round) |
| Closes | `2-R9` §6.1 blocked probes (i) "GGUF round-trip: train → `convert_lora_to_gguf.py` → `llama-server --lora` is untested" and (ii) the missing `n ≥ 200` paired eval named in `2-R9` §1, §5.2 and S6 |
| Feeds | `2-R9` §1 verdict, §5.2, §5.5, §5.6, S1/S2/S6/S8; D139; roadmap 20-19 exit criterion ("one adapter converted to GGUF and served by llama.cpp on Qwen3.5-0.8B"; "adapter eval on 200 held-out rows") |
| Date | 2026-12-22 |
| Host | macOS 27.3.1 arm64, Apple M1, 16 GB; shared with sibling close-out probes — 1-min load average logged every 20 s (`P6-src/P6-loadavg.log`): **2.36 / 3.44 / 5.57** (min / median / max, n = 69) over the training window, 2.2–2.8 over the llama.cpp eval window (the two batch/timing probes before it ran at load 4.9–15.8) |
| Runtime | MLX: `mlx-lm 0.32.2`, `mlx 0.33.0`, CPython 3.12.16 (R9's uv venv, reused) · llama.cpp **1.2.0** (build 13368, commit `7b923e60a`, 2026-12-16) at `/opt/homebrew/bin` · llama.cpp **HEAD `cbe12fc`** (2026-12-22) and `7b923e60a` worktree for the converters |
| Models | `mlx-community/Qwen3.5-0.8B-4bit` @ `da28692b` (train/eval, MLX) · `unsloth/Qwen3.5-0.8B-GGUF` Q4_K_M, 532,517,120 B (the base R1/P2 already use, GGUF serving) · `ggml-org/Qwen3.5-0.8B-GGUF` Q4_0 header (tensor-name check only) · `Qwen/Qwen3.5-0.8B` BF16 1,746,942,600 B converted to `base-merged-bf16.gguf` (1,557,660,256 B, merged tensor names) for the #33843 repro |
| Status | complete — both legs measured; GGUF round-trip loads and serves on unmerged-name bases, fails with the #33843 error on a merged-name base |
| Evidence grade | **measured** for every accuracy, timing, memory, size, tensor-name and error string (artefacts on disk); **published** for issue/PR state (GitHub API, read 2026-12-22); no modelled numbers |
| Artifacts | `P6-lora-scaleup.md`, `P6-probe.json`, `P6-analysis.json`, `P6-mlx-base-nothink.json`, `P6-mlx-adapted-nothink.json`, `P6-gguf-*.json`, `P6-adapter-size.json`, `P6-dataset-manifest.json`, `P6-merged-base-lora-error.log`, `P6-src/` (generator, configs, eval/analyze/convert scripts, GBNF, logs), scratch `/Users/mds/.hermes/cache/scratch/closeout-P6/` |

## 1. Verdict

**The n = 30 gain holds and grows at n = 200.** On the frozen P2 200-prompt set (8-slot `IntentFrame`, no-think template, greedy) the base scores **21/200 exact (10.5 %, 95 % CI 6.5–15.0)** and the adapted model **180/200 (90.0 %, CI 85.5–94.0)** — **+79.5 pp**, paired McNemar with **0 base-only / 159 adapted-only** discordant pairs (p < 1e-47), bootstrap CI on the difference **74.0–85.0 pp**; JSON validity is 200/200 in both. **No field regressed** (R9's −16.7 pp scope regression does not reproduce): ckey 0.405 → 1.000, intent 0.540 → 1.000, destination 0.550 → 0.980, cvalue 0.635 → 1.000, source 0.710 → 0.955, mode 0.905 → 1.000, limit 0.940 → 1.000, pattern 0.915 → 0.945. The cost is small and the gain arrives early: **150 optimizer steps (150 examples, 0.1 epoch of 1,500 rows) = 30.5 min wall** on the shared M1 at 2.36 GB peak RSS / 7.07 GB peak memory footprint, producing the same **28.89 MB F32 adapter** (7.22 M params, 0.959 %) R9 measured, with validation loss at 0.001 by step 150. Of the 20 misses, **11 are an unobservable gold slot** (T8's prompt text contains no `pattern`; ceiling 188/200 = 94.0 %, the adapter reaches 179/188 = 95.2 % of attainable) and 9 are real: 5 `codex-engine` → `codex-engine-engine` token doublings and 4 T16 restore-direction inversions. **The GGUF round-trip works on the bases that exist on this host and does not work on a base converted with the current converter.** mlx adapter → PEFT (transpose A/B, `lora_alpha = scale·r = 32`) → `convert_lora_to_gguf.py` (byte-identical output at 1.2.0 and at HEAD: 248 tensors, 28,877,696 B) → `llama-server --lora` on the unsloth Q4_K_M base (unmerged `attn_qkv` / `attn_gate` / `ssm_alpha` / `ssm_beta` names) **loads cleanly and scores 176/200 exact (88.0 %), 200/200 valid** — within 4 rows of MLX's 180/200 across two different 4-bit quantisations. The same adapter on a base converted today from `Qwen/Qwen3.5-0.8B` (BF16, **merged** `attn_qkv_gate` / `ssm_beta_alpha` names, produced by the current `convert_hf_to_gguf.py` per #32102) fails with the exact #33843 error: **`LoRA tensor 'blk.10.attn_gate.weight' does not exist in base model`**. #33843 is open, PR #33869 is open (not merged), and HEAD's `conversion/qwen.py` still skips the merge for LoRA tensors whenever the tensor is a `LoraTorchTensor` — so the blocker is real but **base-dependent**: today's shipped GGUFs (unsloth, ggml-org as of 2026-11-26/12-22) carry the unmerged halves and work; a self-converted merged base does not. D139's two exit conditions are therefore **half-met**: the n ≥ 200 paired-eval leg is satisfied on this task (still vs zero-shot, not vs the few-shot/retrieval comparator), the GGUF leg is satisfied only on unmerged-name bases.

## 2. What this closes and what it does not

`2-R9` §6.1 left two probes blocked: the **GGUF round-trip** ("no `mlx_lm`→PEFT→GGUF converter chain installed … the expected outcome for an `in_proj_*`-targeting adapter is a refusal to load") and, implicitly, the **n ≥ 200 paired eval** that §5.2 and S6 say any promotion requires (R9 measured n = 30, one seed). This probe runs both end to end.

It does **not** close: the comparator that decides a feature — a 50-shot or retrieval baseline (R-IMPL-6) on the same 200 prompts (`2-R9` S6); the 2B leg; a real (non-synthetic) corpus; `unsloth`/bf16-base LoRA; multi-adapter serving; counterfactual replay. It also does not test an adapter trained with the restricted target set S2 recommends (`targets ⊆ {q,k,v,o,gate,up,down}`) — but it makes the case for that restriction sharper: the failure is exactly on `in_proj_*`.

## 3. Method

### 3.1 Dataset (`P6-src/P6-dataset.py`)

Generator copied verbatim from `P2-src/P2-dataset.py` (same 16 templates T1–T16, same 8-slot gold `{intent, source, destination, pattern, mode, ckey, cvalue, limit}`, same vocabularies and seeded draws), with seed and row count as arguments. **Seed 77112231 → 1,500 train + 150 valid chat rows** (`messages`: system / user / assistant = compact gold JSON); **eval = the frozen P2 200 prompts** (`P2-dataset.jsonl`, seed 20261222). Held-out discipline: any generated prompt string identical to one of the 200 eval prompts was dropped — measured overlap **train∩eval = 0, valid∩eval = 0, train∩valid = 0** (`P6-dataset-manifest.json`). Task text is the only prompt: a 241-token system prompt states the schema, the slot rules (destination null when absent; T16 restore inverts source/destination), the mode phrases, the constraint→`ckey/cvalue` table and the limit phrase; the user turn is the P2 prompt. Sequence length 311–353 tokens (median 331) → `max_seq_length 384`.

Known dataset defect, measured: **T8** ("Install the package listed in `{source}` …") contains no `{pattern}` in its text while gold carries a drawn `pattern` — 12 of the 200 eval rows have an unobservable slot, so 188/200 is the highest attainable exact score on this eval set.

### 3.2 Training (MLX, R9's recipe)

`P6-lora.yaml`: `mlx-community/Qwen3.5-0.8B-4bit`, LoRA **r = 16, scale 2.0 (α/r → α = 32), dropout 0**, lr **1e-4** constant AdamW, **batch 1, seq 384, `mask_prompt`, `grad_checkpoint`, `num_layers` 16**, seed 77112231, `steps_per_eval 150`, `save_every 150`; planned 600 iters, **stopped by SIGTERM after the iter-150 save** because validation loss had converged (0.001) — the adapter under test is `adapters/adapters.safetensors` from step 150. Two probes preceded it: batch 1 for 10 iters (216.8 s, 2.78 GB RSS / 6.09 GB footprint) and **batch 2 → `[METAL] Command buffer execution failed: Insufficient Memory` at 8.54 GB footprint** (so batch 1 only; this reproduces R9's OOM finding at seq 384 with `grad_checkpoint` on). Timings run under the sibling-probe load noted in the header; `/usr/bin/time -l` supplied wall, `ru_maxrss` and peak memory footprint.

### 3.3 Eval (`P6-src/P6-eval.py`, `P6-analyze.py`)

Same protocol as `R9-eval.py`: the training system prompt, **`enable_thinking=false`**, greedy (`temp 0`), `max_tokens 256`, answer = text after the last `</think>`, first `{…}` parsed. `valid` = a JSON object parsed; `exact` = parsed dict equals gold on all 8 fields; per-field accuracy over all 200 and over rows whose gold is non-null. Paired statistics: exact McNemar on discordant pairs, 10,000-resample paired bootstrap percentile CI (seed 1234) for each rate and the difference. Both conditions ran back-to-back on the same host with the base run second (`P6-mlx-base-nothink.json`, `P6-mlx-adapted-nothink.json`).

### 3.4 GGUF round-trip

1. `P6-src/P6-mlx-to-peft.py`: mlx `lora_a (in, r)` / `lora_b (r, out)` → PEFT `lora_A.weight = lora_a.T (r, in)` / `lora_B.weight = lora_b.T (out, r)`, key `language_model.model.layers.N.…` → `base_model.model.model.layers.N.…`, `lora_alpha = scale · r = 32`; 124 pairs.
2. `convert_lora_to_gguf.py` from the **llama.cpp 1.2.0 worktree (`7b923e60a`)** and from **HEAD (`cbe12fc`)**, `--base` = a directory holding only the base's `config.json`/tokenizer files (the MLX snapshot's `model.safetensors.index.json` makes the converter walk quantised weights and die with `KeyError: 'U32'` — pass a config-only directory), `--outtype f32`.
3. Load with the host's `llama-cli`/`llama-server` **1.2.0** against (a) the unsloth `Qwen3.5-0.8B-Q4_K_M.gguf` the host already had and (b) `base-merged-bf16.gguf` converted from `Qwen/Qwen3.5-0.8B` with HEAD's `convert_hf_to_gguf.py`.
4. Score the 200 prompts through `llama-server` + `P6-src/P6-llama-eval.py` (same system prompt and the no-think chat template P2 verified byte-identical to llama.cpp's own rendering; greedy, `seed 42`, `cache_prompt:false`, `n_predict 160` without grammar / 128 with), once per condition: adapted, base, each with the `P6-flat.gbnf` schema grammar on and off. `P6-flat.gbnf` pins field order and enums for the 8-slot frame; it is a P6-specific grammar, not the R2 IntentFrame grammar.

### 3.5 Conditioning

Host shared with a gate-chase llama-server and an ML-acceleration benchmark: 1-min load was 2.4–5.6 through training (median 3.4) and 2.2–2.8 during the llama.cpp evaluations; the first batch-1 probe ran at load 15.8. So the ≈12 s/iter and 7.07 GB footprint are upper bounds; R9's uncontended 3.37 s/iter at seq 256 and 3.80 GB footprint stand as the lower bound of the same recipe.

## 4. Results

### 4.1 Eval at n = 200 (measured, MLX, greedy, no-think)

| Condition | JSON valid | exact | 95 % CI exact | intent | source | destination | pattern | mode | ckey | cvalue | limit |
|---|---|---|---|---|---|---|---|---|---|---|---|
| base | 200/200 | **21 (10.5 %)** | 6.5–15.0 % | 0.540 | 0.710 | 0.550 | 0.915 | 0.905 | 0.405 | 0.635 | 0.940 |
| **adapted (step 150)** | 200/200 | **180 (90.0 %)** | 85.5–94.0 % | 1.000 | 0.955 | 0.980 | 0.945 | 1.000 | 1.000 | 1.000 | 1.000 |
| Δ (pp) | 0 | **+79.5** | 74.0–85.0 (paired) | +46.0 | +24.5 | +43.0 | +3.0 | +9.5 | +59.5 | +36.5 | +6.0 |

Paired table: both right 21, base-only 0, adapted-only 159, neither 20; exact McNemar two-sided **p < 1e-47**. Median generation time 1.98 s/row (base) vs 1.72 s/row (adapted). Restricted to the 188 rows whose gold slots are all observable (T8 excluded): base 21/188 = 11.2 %, adapted **179/188 = 95.2 %**. Per-template exact (base/adapted/n): T1 1/13/13, T2 2/12/12, T3 0/10/12, T4 1/13/13, T5 0/12/12, T6 2/13/13, T7 7/13/13, T8 0/1/12, T9 6/13/13, T10 1/12/12, T11 1/12/12, T12 0/13/13, T13 0/9/12, T14 0/13/13, T15 0/13/13, T16 0/8/12 (`P6-analysis.json`).

Miss taxonomy (20 rows, all JSON-valid): **11** T8 unexplained `pattern` (unobservable; the adapter guesses `*.json`/`*.png`/`*.csv` from the constraint value), **5** `~/Projects/codex-engine` → `~/Projects/codex-engine-engine` (token doubling on a hyphenated slug; T3 ×2, T13 ×3), **4** T16 restore inversion (`from A into B` emitted as source A / destination B). The base's errors are of a different kind: ckey wrong in 119/161 constrained rows and intent wrong in 92/200.

### 4.2 Training cost and adapter (measured)

| Metric | Value |
|---|---|
| Steps / samples | 150 steps, batch 1, **150 examples = 0.1 epoch** of 1,500 rows (masked prompt → 74 tokens/step trained) |
| Wall clock | **1,832.98 s** (`/usr/bin/time`, 30.5 min; includes model load and two 5 s val passes → **≈12 s/iter**); host load 2.4–5.6 |
| Peak RSS / peak memory footprint | **2,361,688,064 B (2.36 GB)** / **7,070,781,016 B (7.07 GB)** — footprint 1.9× R9's 3.80 GB (seq 384 vs 256, concurrent probes); batch 2 OOMs at 8.54 GB |
| Loss | train 0.226 (it 25) → 0.109 (50) → 0.064 (75) → 0.017 (100) → 0.012 (125) → 0.021 (150); **val 0.559 (it 1) → 0.001 (it 150)** |
| Adapter | `adapters.safetensors` **28,891,680 B** + `adapter_config.json` 987 B = **28.89 MB** F32; 124 (A,B) pairs; 7,215,104 trainable params = 0.959 % of 752.39 M; layers 8–23; targets `linear_attn.{in_proj_a,in_proj_b,in_proj_qkv,in_proj_z,out_proj}`, `self_attn.{q,k,v,o}_proj`, `mlp.{gate,up,down}_proj` (identical shape to R9's) |

### 4.3 GGUF round-trip (measured)

| Step | Result |
|---|---|
| mlx → PEFT (`P6-mlx-to-peft.py`) | 124 pairs, 248 tensors, `adapter_model.safetensors` 28,893,928 B, `lora_alpha` 32, 12 target module names |
| `convert_lora_to_gguf.py` @ 1.2.0 (`7b923e60a`) | exit 0, **248 tensors, 28,877,696 B** |
| `convert_lora_to_gguf.py` @ HEAD (`cbe12fc`) | exit 0, 248 tensors, 28,877,696 B — **byte-identical** to the 1.2.0 output (`cmp` clean; tensor-name lists identical) |
| Adapter tensor names written | `blk.{8..23}.attn_qkv.weight.lora_{a,b}`, `blk.{8..23}.attn_gate.weight.lora_{a,b}`, `blk.{8..23}.ssm_beta.weight.lora_{a,b}`, `blk.{8..23}.ssm_alpha.weight.lora_{a,b}`, `ssm_out`, `ffn_gate/up/down`, `attn_{q,k,v,o}` on the 4 full-attention layers — **unmerged halves**, never `attn_qkv_gate` / `ssm_beta_alpha` |
| Base GGUF tensor names, unsloth Q4_K_M (532,517,120 B) | **unmerged**: `blk.N.attn_qkv.weight`, `blk.N.attn_gate.weight`, `blk.N.ssm_alpha.weight`, `blk.N.ssm_beta.weight` (320 tensors) |
| Base GGUF tensor names, ggml-org Q4_0 (header only, lastModified 2026-11-26) | **unmerged** (identical names) |
| Base GGUF tensor names, `Qwen/Qwen3.5-0.8B` → HEAD `convert_hf_to_gguf.py` BF16 | **merged**: `blk.N.attn_qkv_gate.weight`, `blk.N.ssm_beta_alpha.weight` (299 tensors) — the effect of #32102 |
| Load on unsloth Q4_K_M base, `llama-cli 1.2.0 --lora p6-lora.gguf` | **loads** (model served, `/health` ok, 200 prompts answered) |
| Load on a merged-name base, `llama-cli 1.2.0 --lora p6-lora.gguf` | **fails**, exit 1: `llama_adapter_lora_init_from_file_ptr: failed to apply lora adapter: LoRA tensor 'blk.10.attn_gate.weight' does not exist in base model (hint: maybe wrong base model?)` → `common_init_: failed to load lora adapter 'p6-lora.gguf'` |
| Issue state (GitHub API, 2026-12-22) | **#33843 open** (created 2026-12-05, 1 comment 2026-12-07 "still reproduces on current master (b13046-24-gb40e0de)"); **PR #33869 open, not merged**; HEAD's `conversion/qwen.py::_merge_shared_input` returns early for LoRA tensors (`hasattr(data, "get_lora_A_B")`) so the merge is still skipped |

### 4.4 Served through llama.cpp, 200 prompts (measured; `llama-server 1.2.0`, unsloth Q4_K_M base, `-ngl 99`, 4 threads, ctx 2048, greedy)

| Condition | grammar | JSON valid | exact | 95 % CI exact | intent | source | destination | pattern | mode | ckey | cvalue | limit | median latency | tokens/row (med) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| base GGUF | off | 200/200 | **24 (12.0 %)** | 8.2–17.2 | 0.530 | 0.815 | 0.455 | 0.780 | 0.910 | 0.460 | 0.660 | 0.955 | 1,020 ms | 49 |
| base GGUF | on (`P6-flat.gbnf`) | 200/200 | **25 (12.5 %)** | 8.6–17.8 | 0.540 | 0.810 | 0.455 | 0.755 | 0.920 | 0.470 | 0.670 | 0.955 | 1,018 ms | 49 |
| **adapted GGUF** (`--lora p6-lora.gguf`) | off | 200/200 | **176 (88.0 %)** | 82.8–91.8 | 1.000 | 0.970 | 0.935 | 0.945 | 1.000 | 1.000 | 1.000 | 1.000 | 1,997 ms | 44 |
| **adapted GGUF** | on | 200/200 | **176 (88.0 %)** | 82.8–91.8 | 1.000 | 0.970 | 0.935 | 0.945 | 1.000 | 1.000 | 1.000 | 1.000 | 1,216 ms | 44 |
| adapted MLX (cross-check) | n/a | 200/200 | **180 (90.0 %)** | 85.5–94.0 | 1.000 | 0.955 | 0.980 | 0.945 | 1.000 | 1.000 | 1.000 | 1.000 | 1,720 ms | — |

Wilson 95 % intervals for the llama.cpp rows (the bootstrap paired CIs are MLX-only). All rows: `llama-server 1.2.0`, base `Qwen3.5-0.8B-Q4_K_M.gguf` (unsloth, 532,517,120 B), `-ngl 99`, 4 threads, ctx 2048, `n_predict` 160/128, greedy with `seed 42`, `cache_prompt:false`; host load 2.2–2.8. **The adapter is not a silent no-op:** every one of the 200 prompts answered differently with `--lora` loaded, e.g. `P2-001` base `{"intent":"archive",…}` → adapted `{"intent":"move",…}` (gold `move`); `P2-005` base emitted `"source":"~/Documents/notes/*.csv"` and null ckey/cvalue → adapted `"source":"~/Documents/notes","ckey":"chunk","cvalue":"25"` (gold); `P2-030` base invented `destination`/`ckey` → adapted `null/null` (gold). **Grammar on vs off changes nothing semantic:** on the base it moves 24 → 25/200 exact (Δ one prompt; field accuracies within ±1.5 pp) — because the base already emits schema-shaped, EOS-terminated JSON on 200/200 at 49 tokens median, so the grammar has nothing to repair, exactly the "structure yes, meaning no" split P2 measured on the R2 frame. On the adapted model it is identical to the prompt (176/200 both ways) and only **cuts median latency 39 %** (1,997 → 1,216 ms) by stopping the grammar-legal-but-shorter token path. The GGUF adapted score is 4 rows below MLX's (176 vs 180): different 4-bit quantisation (Q4_K_M vs MLX affine 4-bit group 64) and engine, same direction.


## 5. Findings

### 5.1 At n = 200 the gain is large, uniform, and almost entirely slot binding

Base 21/200 → adapted 180/200 exact, with **0 base-only and 159 adapted-only** discordant pairs: not one prompt the base got right did the adapter break, and the field table shows no regression anywhere. The biggest moves are the fields R9 called "vocabulary": **ckey +59.5 pp** (0.405 → 1.000, the constraint phrase → `by|chunk|format|since|until`), **intent +46.0** (0.540 → 1.000), **destination +43.0** (0.550 → 0.980) and **cvalue +36.5** (0.635 → 1.000). Source (+24.5) and mode (+9.5) improve; `limit` (0.940 → 1.000) and `pattern` (0.915 → 0.945) had little room. R9's n = 30 **scope regression (0.767 → 0.600) does not reproduce** — 23/30 → 18/30 was 5 rows, and at n = 200 the constraint fields are the *most* improved. That is the single most important correction to R9: the "gain and a regression in the same run" caveat was a small-sample artefact on this task, not a property of the adapter.

### 5.2 The gain is task-shaped, not knowledge-shaped — and it arrives in 150 steps

Validation loss is **0.001 by step 150** and train loss 0.017 by step 100: the adapter has learnt the generator's 16 templates and the slot→field mapping, not any corpus knowledge. Two caveats bound the claim: (a) the held-out 200 are **new instances of seen templates** with the same 8 vocabularies — no template is held out, so this is instance-level generalisation, not schema generalisation; (b) at 0.1 epoch the corpus is effectively 150 prompt-answer pairs, which is far below the "200–3k rows" §31.6 assumes and below the capacity regime R9 §5.4 discussed (7.22 M params at 2–3 bits/param). The cost side is therefore *lower* than R9's planning figure (30 min incl. load at seq 384, not 6.4 min per 100 steps at seq 256 — the extra cost is the 330-token prompt and the shared host) and the gain side is *narrower* than "training on 200–3k cases": a templated task converges in one-tenth of an epoch. **A real corpus will not look like this**; the 200-row gate is cheap to pass and cheap to game with template-shaped data.

### 5.3 The GGUF path is base-dependent, and that is the #33843 story in one line

Both GGUFs that exist on this host for Qwen3.5-0.8B (unsloth Q4_K_M, which R1/P2 already use; ggml-org Q4_0, lastModified 2026-11-26) store the linear-attention matrices as **unmerged halves** (`attn_qkv` + `attn_gate`, `ssm_beta` + `ssm_alpha`); a base converted **today** from `Qwen/Qwen3.5-0.8B` with the current `convert_hf_to_gguf.py` stores them **merged** (`attn_qkv_gate`, `ssm_beta_alpha`) because of #32102. `convert_lora_to_gguf.py` on our adapter (both 1.2.0 and HEAD, byte-identical) writes the **unmerged** names, because `_merge_shared_input` in `conversion/qwen.py` returns early for anything that is a `LoraTorchTensor`. Hence: unmerged base → loads, 176/200; merged base → `LoRA tensor 'blk.10.attn_gate.weight' does not exist in base model`.

So R9's §5.5 conclusion ("the spec's engine cannot load the adapter this trainer produces") is **too strong for the bases that are actually published today** and **exactly right for any base converted with current llama.cpp**. The failure is not in the runtime's LoRA loader, which loads and applies the adapter correctly when names match; it is a naming/merging mismatch between the two converters, sitting in PR #33869 (open; title "merge LoRA halves of shared-input tensors", reviewer asks for `cat` in `LoraTorchTensor`, another commenter describes "exact block-diagonal `attn_qkv_gate` / `ssm_beta_alpha` LoRA conversion" — llama.cpp applies one (A,B) pair per base tensor, so a merged tensor needs a block-diagonal A and a concatenated B).

### 5.4 The conversion chain needs three undocumented steps, and two of them fail silently if skipped

1. **mlx → PEFT has no shipped converter.** `mlx_lm` has no export-to-PEFT path; the adapter stores `lora_a (in, r)` / `lora_b (r, out)` under `language_model.model.layers…`, PEFT wants `lora_A (r, in)` / `lora_B (out, r)` under `base_model.model.model.layers…` with `lora_alpha = scale·r`. Skipping the transpose gives a file that *converts and loads* and computes a wrong delta — a silent-wrong class of bug. `P6-mlx-to-peft.py` is 80 lines and should live next to the trainer, or the trainer should emit PEFT.
2. **`--base` must be a config-only directory** for a quantised MLX source: pointing the converter at the `mlx-community/…-4bit` snapshot makes it index `model.safetensors.index.json` and die with `KeyError: 'U32'`. Passing a directory with `config.json` + tokenizer files works.
3. **`--lora` loading has no positive confirmation in `llama-server` logs** at default verbosity — the adapter either loads or the server exits; the proof that it applied is behavioural (the 200-prompt scores above).

### 5.5 Grammar on vs off is a latency lever, not an accuracy lever, on this task

The base already emits valid JSON on 200/200 prompts without a grammar (49 tokens median, EOS-terminated); the 8-slot `P6-flat.gbnf` adds one exact match (24 → 25) and nothing per field. On the adapted model it changes no output but cuts median latency 39 % (1,997 → 1,216 ms). This is the same split P2 measured from the other side (grammar forces structure, meaning is 0–66 %): here the prompt itself is strong enough that the structure comes for free, and grammar's contribution is decode length.

### 5.6 A dataset defect inherited from P2's generator

T8 ("Install the package listed in `{source}` …") never prints `{pattern}`, yet gold carries a drawn `pattern` — 12 of 200 rows (6 %) have an **unobservable slot**, capping exact match at 94.0 % for any model. `P2-src/P2-dataset.py` is the shared generator for P2 and P6; P2's own IntentFrame scorer treated `pattern` as scorable for T8 too, so P2's exact-match ceiling is likewise 188/200. Fixing T8's template (add the pattern) or nulling gold `pattern` there is a one-line change worth making before the generator is reused again.

## 6. What remains blocked or untested

| Item | State | Note |
|---|---|---|
| Merged-base load (#33843 / PR #33869) | **blocked upstream** | PR open, not merged at `cbe12fc`; exact error recorded. Workaround untested: targets without shared-input tensors (q,k,v,o,mlp only) — S2's restriction — would convert/load on any base; a second adapter at r16 restricted targets is the obvious next probe (~30 min) |
| Comparator: 50-shot / retrieval baseline on the same 200 | **not run** | this is still the test that decides "feature vs research switch" (`2-R9` S6, R-IMPL-6) |
| 2B adapter | **not run** | R9 blocked-probe list; unchanged |
| Template-level generalisation | **not measured** | eval draws new instances of the 16 training templates; a held-out template (e.g. T16) would show whether the adapter generalises the mapping rules |
| Counterfactual replay / real corpus | **not run** | §31.6's eval gate wording |
| Multi-adapter serving, unsloth, bf16 base | **not run** | as in R9 |

## 7. Implications for the spec/decision

| Target | Change |
|---|---|
| `2-R9` §1/§5.2/§9 | replace "n = 30, scope regressed" with the n = 200 result: 21 → 180/200, +79.5 pp, no field regression; the scope regression was an n = 30 artefact |
| `2-R9` §5.5 / `2-R9` S8 | the GGUF round-trip is **achieved** on unmerged-name bases (llama-server 1.2.0 + `--lora`, 176/200, 88 % of MLX), and **fails only on bases converted with the current converter**; record base-GGUF tensor naming as an adapter-compatibility precondition (manifest field) |
| `2-R9` S2 | keep the restricted-target recommendation, now for a measured reason: the converter's LoRA merge of shared-input tensors is the only thing that breaks (#33843 / #33869) |
| `2-R9` S6 | the 200-row gate is met on a synthetic task in 30 min — but the same eval is cheap to pass with templated data; add "held-out template" and "vs few-shot/retrieval" to the gate wording |
| `2-R9` S7 | confirmed: every eval row used `enable_thinking=false`; a grammar on/off control on the same data proves the base already emits valid JSON without a grammar at this prompt (200/200) |
| `P2-src/P2-dataset.py` (and `2-R2`/`2-R4` closed numbers) | T8 leaks no `pattern` into the prompt: gold has an unobservable slot on 12/200 rows; exact-match ceiling 188/200 |

## 8. Sources and artefacts

**Primary — host measurements (2026-12-22, this probe)**
- `P6-src/P6-eval.py`, `P6-src/P6-analyze.py`, `P6-src/P6-llama-eval.py`, `P6-src/P6-gguf-eval.sh`, `P6-src/P6-inspect.py`, `P6-src/P6-dataset.py`, configs `P6-src/P6-lora.yaml`, `P6-src/P6-lora-probe-b1.yaml`, `P6-src/P6-lora-probe-b2.yaml`, `P6-src/P6-flat.gbnf`, `P6-src/P6-mlx-to-peft.py`.
- Results: `P6-analysis.json`, `P6-mlx-base-nothink.json`, `P6-mlx-adapted-nothink.json`, `P6-gguf-base-nogrammar.json`, `P6-gguf-base-grammar.json`, `P6-gguf-adapted-nogrammar.json`, `P6-gguf-adapted-grammar.json`, `P6-dataset-manifest.json`, `P6-adapter-size.json`, `P6-merged-base-lora-error.log`, `P6-probe.json`.
- Logs (`P6-src/`): `P6-train.log`, `P6-train.time.log` (ru_maxrss, footprint), `P6-probe-b1.log`, `P6-probe-b2.log` (OOM), `P6-convert-head.log`, `P6-convert-120.log`, `P6-merged-base-lora-error.log`, `P6-server-adapted.log`, `P6-server-base.log`, `P6-gguf-eval-adapted.log`, `P6-gguf-eval-base.log`, `P6-loadavg.log`.
- Scratch: `/Users/mds/.hermes/cache/scratch/closeout-P6/` (adapters, peft-p6, p6-lora.gguf + sha256 in probe.json, base-merged-bf16.gguf, llama.cpp + llama.cpp-1.2.0 worktree, gguf-venv).

**Primary — tool and model versions**
- `mlx-community/Qwen3.5-0.8B-4bit` @ `da28692b5f139cb0ec58a356b437486b7dac7462` (MLX 4-bit, affine group 64) — HF cache.
- `unsloth/Qwen3.5-0.8B-GGUF` `Qwen3.5-0.8B-Q4_K_M.gguf` 532,517,120 B (host copy in `codex-research-R1/models/`, downloaded 2026-12-22 earlier round); `ggml-org/Qwen3.5-0.8B-GGUF` Q4_0 header, lastModified 2026-11-26; `Qwen/Qwen3.5-0.8B` BF16 1,746,942,600 B.
- llama.cpp 1.2.0 build 13368 (`7b923e60a`, 2026-12-16) Homebrew; llama.cpp `cbe12fc` (2026-12-22) cloned; worktree `7b923e60a`; `gguf-py` reader from HEAD; `torch 2.11.0`, `transformers 4.57.6` in a uv CPython 3.12.16 venv.

**Primary — tracker state (GitHub API, read 2026-12-22)**
- ggml-org/llama.cpp **#33843** — open, created 2026-12-05 22:50Z, last comment 2026-12-07 13:52Z ("still reproduces on current master (b13046-24-gb40e0de)"), title and body say base GGUFs only have the merged names since **#32102**.
- ggml-org/llama.cpp **PR #33869** — open, "convert : merge LoRA halves of shared-input tensors for Qwen linear attention"; comments 2026-12-07 (CISC: "You need to implement `cat` in `LoraTorchTensor` instead."), 2026-12-08 (gstohl: FP8 base / `quantization_config` guard still skips the merge).
- HEAD `conversion/qwen.py::_merge_shared_input` early return `hasattr(data, "get_lora_A_B")`; `llama-adapter.cpp` `"LoRA tensor '…' does not exist in base model"`.

**Prior probe artefacts reused**
- `2-R9` (`docs/2-research/2-R9-lora-on-device.md`), `data/R9-eval.py`, `R9-eval.json`, `R9-dataset.py`, `R9-train-log.txt`; `P2` (`P2-200prompt.md`, `P2-dataset.jsonl`, `P2-src/P2-dataset.py`, `P2-run.py`).
