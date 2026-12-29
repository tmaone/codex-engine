# 2-R32 — Per-field LoRA adapter go/no-go: options field on Qwen3.5-2B (hook `E-adapter`)

| Field | Value |
|---|---|
| **Status** | complete — measured; **verdict: no-go**; hook `E-adapter` closed with a negative result and numbers |
| **Question** | Does a per-field LoRA adapter on 2B beat the incumbent (P2 prompt + closed-world gate) on the options-field task, and at what cost? Go/no-go criteria: held-out +5 recall points, invented ≤ incumbent after gate, latency ≤ 1.2×, adapter ≤ 15 MB (Q8/f16), survives a family holdout (train 7, test 2) and a doc-kind holdout. |
| **Basis** | `ADAPT-*` (this report) on `EVAL-HOLD` (150 docs, macOS + Alpine) and `EVAL-IN` (150 docs, 7 train families); scorer = `score_lib.py` from `2-R26` unchanged; 2B base = `Qwen3.5-2B-Q4_K_M.gguf` (the R1/P2/R26 base, unmerged tensor names, sha256 `aaf42c8b…699223`) |
| **Host** | macOS 27.3.1 arm64, Apple M1, 16 GB; MLX `mlx-lm 0.32.2` / `mlx 0.33.0`; llama.cpp 1.2.0 build 13368 (`7b923e60a`) for serving; llama.cpp HEAD `0e0a8c2` (2026-12-24) for `convert_lora_to_gguf.py` |
| **Artifacts** | `docs/2-research/data/program-surface/ADAPT-*.json`, `ADAPT-*.jsonl`; scripts `ADAPT-src/`; adapters at `data/adapters/` (git-ignored; sha256 in `ADAPT-adapter.json`); scratch `/Users/mds/.hermes/cache/scratch/adapt-E/` |
| **Feeds** | protocol `23` §7.1 hook `E-adapter`; `2-R26` §6/§7 (options field, gate); `2-R9`/`P6` (adapter method, GGUF round-trip); `2-R27` (latency/RSS); `2-R31` (confidence) |

## 1. Verdict

**No-go.** On the held-out family set (macOS + Alpine, 150 docs) the best 2B options-field adapter — 300 optimizer steps of MLX LoRA (r 8, 5.61 M params, 11.23 MB f16 GGUF) on grounded silver pairs from 7 Linux families — scores **78.7 % pooled option recall (82.5 % of long options) against the incumbent's 80.7 % (89.6 %)**: **−2.0 pp** (paired 95 % CI −5.7…+2.0) and **−7.1 pp** (−13.5…−0.9). The required +5 pp is not reached; the point estimate is below the incumbent on both metrics and on all three doc kinds. In-family it is the same story (EVAL-IN: 72.7 / 71.7 against 74.2 / 78.2; −1.6 / −6.5 pp).

The cheap criteria pass: invented names after the gate are 0.0 % for both conditions (the gate removes them by construction; pre-gate the adapter invents 15.1 %, the incumbent 19.7 %), median latency is **0.40×** the incumbent (2.83 s vs 7.16 s; in-family 0.48×), and the adapter is **11.23 MB f16 / 8.83 MB q8_0 / 22.44 MB f32** (5,606,400 params; the ≤ 15 MB budget is met at f16 and q8_0).

The adapter is not useless — it beats **the same prompt without the adapter** by +3.0 pp on the holdout (CI −2.0…+8.4) and **+6.6 pp in-family** (CI +2.0…+11.7, significant), and it wins **8 of the 10 kind × length cells** against that control (the two exceptions: `sub` on the holdout, `man` in-family). What it cannot do is recover the **+5.0 pp (all) / +11.9 pp (long)** that the incumbent's 2-R26 P2 preamble + 3-field schema is worth over a compact options-only instruction (base 75.7 / 77.7 vs incumbent 80.7 / 89.6 on the same 150 docs, no adapter). The 3-field prompt makes the model write a one-sentence summary before the option list and never returns an empty list on a man page; the options-only prompt returns `{"options":[]}` on 18/150 held-out docs (16 man, 2 help). The adapter, trained in the options-only format, learns the copy task and then also learns this degenerate empty-list mode: at step 400 (val loss lowest, 0.021) it returns an empty list on **46/150** held-out docs and recall falls to 67.7 / 61.9.

The **cost** answer: 2B QLoRA on this 16 GB M1 is **memory-bound to ~1,024-token training sequences** (a 4,608-token attempt OOMs; the 248k-vocab `lm_head` + layer activations peak at 7.4 GB at 192 tokens and 16.9 GB at 512 *without* checkpointing, 2.1 / 3.5 GB with it at 192 / 512, and the 1,024-token boundary is at the machine's edge) and costs **~24 s per optimizer step**, so the 400-step adapter took **2.6 h wall** (0.30 epoch of 1,318 rows; 9.06 GB peak RSS) and a full epoch of the built data would take **~8.8 h**. Training saw documents cropped to ≤ ~3,400 chars while evaluation showed 12,000 chars — a window mismatch that this host + trainer cannot remove.

The **doc-kind holdout fails outright**: a man-only adapter (100 steps on the 434 man rows) collapses to `{"options":[]}` on 150/150 evaluated docs — 0.0 % recall on man, help and sub — and the mixed adapter already loses on `man` (−1.5 pp) and `sub` (−5.8 pp) on the holdout and on `man` (−3.5) and `sub` (−3.3) in-family.

Recommendation: **do not adopt** the options-field adapter; keep the incumbent (2B + P2 + closed-world gate) for options. Close hook `E-adapter` with this negative result and three measured conditions for any revisit: (i) train on the **deployment prompt** (P2 preamble with the summary field, or an options instruction shown to be equivalent) — the prompt is worth more than the adapter; (ii) train at the eval window length (≥ 3,400 tokens) or evaluate at the training window; (iii) choose checkpoints by task eval, not val loss.

## 2. Question and criteria

| Criterion (from the task) | Threshold | Measured (family holdout, EVAL-HOLD, n = 150) | Result |
|---|---|---|---|
| Recall gain on held-out set | ≥ +5 pp vs incumbent | **−2.0 pp all** (CI −5.7…+2.0), **−7.1 pp long** (CI −13.5…−0.9) | **fail** |
| Invented names after gate | ≤ incumbent | 0.0 % vs 0.0 % (both zero by the gate; pre-gate 15.1 % vs 19.7 %) | pass (trivially) |
| Latency vs incumbent | ≤ 1.2× | 2.83 s vs 7.16 s median = **0.40×** | pass |
| Adapter size | ≤ 15 MB (Q8/f16) | **11.23 MB** f16, 8.83 MB q8_0 (22.44 MB f32) | pass |
| Family holdout (7 train / 2 test) | survive | fails on the held-out families (§4.1) | **fail** |
| Doc-kind holdout | survive | man-only adapter 0.0 % recall on man/help/sub (150/150 empty); mixed adapter wins only on `help` (+1.7 pp, CI crosses 0) | **fail** |
| (in-family control, EVAL-IN) | not a criterion | −1.6 pp all, −6.5 pp long | fail |

Incumbent definition used throughout: **2B (`Qwen3.5-2B-Q4_K_M`) + 2-R26 P2 preamble + 3-field schema grammar (`EVAL-schema-150.gbnf`) + the 2-R26 closed-world gate**, greedy, 12,000-char window, same llama-server 1.2.0, same scorer as `2-R26`. Adapter condition: **2B + adapter, options-only instruction (`ADAPT-src/data/manifest.json: instruction`) + options-only grammar (`ADAPT-schema-options.gbnf`) + the same gate**, same host, same request path. A third condition (**base 2B, options-only instruction, no adapter**) isolates the prompt/schema change from the adapter's contribution. All three were re-run in this probe on the same 150 + 150 docs (the `2-R26` EVAL-150 numbers are not reused).

## 3. Method

### 3.1 Data (`ADAPT-build.py`, seed 20261231)

- **Train families (7)**: ubuntu, debian, fedora, opensuse, arch, gentoo, nixos-system. **Holdout families (2)**: macos, alpine.
- **Docs** come from the `data/programs/<family>/programs/<name>/{man,help,sub}` snapshots through the `2-R26` pool rules (`build150.py`: size filters, `usage|options|flags` requirement for help/sub, kernel-config/dump rejection) and the `2-R26` decoder (`e150_common.py`: decompress, `mandoc -T utf8 -O width=80` for man pages).
- **Silver label** per doc: the deterministic option set = `OPT_RE` candidates (the scorer's own candidate regex) present in the 12,000-char window the model sees, ordered by first appearance, capped at 100 (the R26 schema ceiling). Target = `{"options":[{"name":"--foo"},…]}`. **Caveat:** this is a proxy for the true option set, not perfection — regex false positives in prose (`-x` as a variable), documented-but-undefined options, and no credit for options the regex misses (`extra_over_regex` in the scorer).
- **Sizes**: train **1,318** rows (man 434 / help 762 / sub 122 — `sub` is scarce because 4 of 7 families collapse to a handful of unique sub-command texts under the pool's content-hash dedupe), valid 180, **EVAL-IN 150** (train families, man 56 / help 52 / sub 42), **EVAL-HOLD 150** (macos 75 + alpine 75; man 50 / help 75 / sub 25 — Alpine has 0 unique sub docs so the draw backfills help). All content-hash-disjoint; 0 overlap with the R26 EVAL-set-150 snapshot.
- **EVAL-HOLD** has 42/150 docs with no candidate in their window and 1,370 candidates total (548 long; 1,343 of them inside the window) — a lighter, shorter set than EVAL-IN (3,238 candidates, 2,053 long, 2,832 in window). Both are scored against full-document candidates, like `2-R26`.
- **Fitting to the training sequence length** (`ADAPT-fit.py`): the 2B-4bit model on this 16 GB host cannot train above ~1,024 tokens (§5.4), so each row's **document text is cropped** (never the answer) to the largest prefix keeping prompt+label ≤ 1,024 tokens, and the silver label is recomputed on the cropped window. 404 of 1,318 train rows are cropped; token median 625, max 1,024. **This is the main design compromise**: at eval the model sees 12,000 chars (~3,400 tokens); training saw ≤ ~3,400 chars.
- **Eval protocol** = `2-R26` §2.4 unchanged: 12,000-char window, same prompt-template prefix, greedy, `n_predict` 3500 (incumbent) / 1200 (options), grammar on, 150 docs per set, `cache_prompt:false`.

### 3.2 Training (MLX, P6 recipe)

`mlx_lm.lora` on `mlx-community/Qwen3.5-2B-4bit`, LoRA **r 8, scale 2.0 (α = 16), dropout 0**, `num_layers` 16 (mlx-lm's default target set = all linear projections in the last 16 layers: `linear_attn.{in_proj_a,in_proj_b,in_proj_qkv,in_proj_z,out_proj}`, `self_attn.{q,k,v,o}_proj` on the 6 full-attention layers, `mlp.{gate,up,down}_proj`), AdamW lr 1e-4 constant, batch 1, `max_seq_length` 1024, `mask_prompt`, `grad_checkpoint`, seed 20261231. Optimizer, lr and batch are identical to `P6`/`2-R9`. **r 8** instead of P6's r 16 was chosen to fit the 15 MB budget: on 2B, r 16 / 16 layers is 11.21 M params (44.9 MB F32, 22.4 MB F16, 11.8 MB Q8), r 8 / 16 layers is **5.61 M params** (22.4 MB F32, 11.2 MB F16, 5.9 MB Q8).

### 3.3 Conversion and size

`ADAPT-mlx-to-peft.py` (the P6 script: transpose A/B, `lora_alpha = scale·r = 16`, drop the `language_model.` prefix; 248 tensors) → `convert_lora_to_gguf.py` (llama.cpp HEAD `0e0a8c2`, `--base` = a config-only directory, `--outtype f16 | f32 | q8_0`) → served with `llama-server 1.2.0 --lora <file>` on the unmerged-name 2B Q4_K_M base. All three outtypes convert cleanly (248 tensors each).

### 3.4 Scoring

`ADAPT-score.py` imports `score_lib.py` from `2-R26` unchanged, with the doc text pinned to the eval record, and applies the `2-R26` gate (`exp_a2_gate.py`: keep an option name only if all its `OPT_RE` tokens occur in the window; dedupe by normalised name). Pre-gate and post-gate metrics, per kind, per family, per doc length (≤ 4,000 chars vs > 4,000 — the training-window scale), and a paired doc-level bootstrap (10,000 resamples, seed 1234) for the recall difference.

## 4. Results

### 4.1 Family holdout — EVAL-HOLD (macOS + Alpine, 150 docs, post-gate unless noted)

| Condition | valid % | trunc % | recall all % | recall long % | dash % | invented % pre-gate | invented % post-gate | median latency s | gen tokens med | doc-level ok |
|---|---|---|---|---|---|---|---|---|---|---|
| **incumbent: 2B P2 + gate** | 100.0 | 0.0 | **80.7** | **89.6** | 98.2 | 19.7 | 0.0 | 7.16 | 198 | 145/150 |
| base 2B, options prompt + gate | 100.0 | 0.0 | 75.7 | 77.7 | 99.9 | 4.2 | 0.0 | 2.48 | 41 | 149/150 |
| 2B + adapter, 200 steps | 100.0 | 0.0 | 75.5 | 78.1 | 100.0 | 19.6 | 0.0 | 2.73 | 51 | 149/150 |
| **2B + adapter, 300 steps (best)** | 100.0 | 0.0 | **78.7** | **82.5** | 100.0 | 15.1 | 0.0 | 2.83 | 55 | 150/150 |
| 2B + adapter, 400 steps (final) | 100.0 | 0.0 | 67.7 | 61.9 | 100.0 | 3.0 | 0.0 | 2.13 | 26 | 142/150 |

Per kind (recall all / long, post-gate):

| Kind (n) | incumbent P2 | base options | adapter 300 | adapter 400 |
|---|---|---|---|---|
| man (50) | 74.4 / 84.1 | 69.8 / 76.7 | 72.9 / 79.5 | 56.0 / 49.4 |
| help (75) | 82.7 / 92.9 | 77.0 / 76.5 | 81.9 / 93.9 | 72.0 / 73.5 |
| sub (25) | 84.5 / 91.5 | 80.6 / 80.1 | 78.8 / 72.7 | 73.0 / 61.4 |

Per doc length (≤ 4,000 chars / > 4,000 chars, post-gate recall all):

| Condition | ≤ 4k (n = 116) | > 4k (n = 34) |
|---|---|---|
| incumbent P2 | 84.7 | 69.8 |
| base options | 78.6 | 67.7 |
| adapter 300 | 81.7 | 70.4 |
| adapter 400 | 72.4 | 54.9 |

Paired doc-level bootstrap (adapter *b* minus reference *a*, 10,000 resamples):

| Comparison | recall all Δ pp [95 % CI] | recall long Δ pp [95 % CI] | man / help / sub Δ all |
|---|---|---|---|
| **adapter 300 − incumbent P2** | **−2.0 [−5.7, 2.0]** | **−7.1 [−13.5, −0.9]** | −1.5 [−6.5, 6.2] / −0.9 [−4.4, 2.6] / −5.8 [−17.9, 11.3] |
| adapter 300 − base options | +3.0 [−2.0, 8.4] | +4.7 [−7.0, 16.2] | +3.1 / +4.9 / −1.8 |
| adapter 200 − incumbent P2 | −5.3 [−9.6, −0.3] | −11.5 [−20.7, −2.2] | −8.4 / −2.1 / −8.6 |
| adapter 400 − incumbent P2 | −13.1 [−19.8, −6.6] | −27.7 [−41.6, −15.9] | −18.4 / −10.7 / −11.5 |

### 4.2 In-family — EVAL-IN (7 train families, 150 docs, post-gate)

| Condition | valid % | trunc % | recall all % | recall long % | invented % pre-gate | median latency s | gen tokens med | doc-level ok |
|---|---|---|---|---|---|---|---|---|
| **incumbent: 2B P2 + gate** | 100.0 | 0.0 | **74.2** | **78.2** | 2.5 | 8.44 | 220 | 149/150 |
| base 2B, options prompt + gate | 100.0 | 0.0 | 66.1 | 71.5 | 2.5 | 3.54 | 81 | 147/150 |
| **2B + adapter 300** | 100.0 | 0.0 | **72.7** | **71.7** | 3.0 | 4.09 | 90 | 149/150 |

Per kind (recall all / long), EVAL-IN:

| Kind (n) | incumbent P2 | base options | adapter 300 |
|---|---|---|---|
| man (56) | 61.8 / 56.1 | 61.2 / 56.6 | 58.3 / 51.5 |
| help (52) | 81.8 / 97.7 | 68.7 / 88.6 | 83.5 / 92.6 |
| sub (42) | 87.2 / 97.5 | 71.6 / 79.4 | 83.9 / 85.4 |

By doc length (EVAL-IN, recall all): incumbent 84.7 (≤ 4k, n = 112) / 60.5 (> 4k, n = 38); base options 76.4 / 52.5; adapter 300 **86.1** / 55.1 — the adapter is above the incumbent only on the short bucket of the training families, and 5.4 pp below it on the long bucket.

Paired bootstrap, EVAL-IN: adapter 300 − incumbent = **−1.6 pp all [−6.4, 2.4], −6.5 pp long [−12.8, −2.0]**; adapter 300 − base options = **+6.6 pp all [+2.0, +11.7], +0.2 pp long [−4.8, 5.5]**.

### 4.3 Learning curve and the step-400 collapse

| Steps (examples seen, epoch of 1,318) | val loss | EVAL-HOLD recall all / long | empty `{"options":[]}` outputs |
|---|---|---|---|
| 200 (0.15) | 0.096 | 75.5 / 78.1 | 0 |
| 300 (0.23) | 0.032 | **78.7 / 82.5** | 0 |
| 400 (0.30) | **0.021** | 67.7 / 61.9 | **46 / 150** |

Step 400 has the lowest validation loss and the worst task score. The collapse is a behaviour, not a decoding failure: greedy, valid JSON, `finish_reason: eos`, 5 generated tokens — the adapter answers `{"options":[]}` on 46 held-out docs (incl. `pod2html(1)` with 25 gold options and `blockdev` help with 12). The same docs are not empty for the base model with the P2 prompt (0/150 empty) though the *options-only* base is empty on 18/150 of them. Two docs where 400 is clearly *better* than 300 (`macbinary encode` 19/20 vs 11/20; `applesingle probe` 17/18 vs 14/18) show the adapter is still learning the copy task; the net effect is dominated by the empty-list mode.

### 4.4 Adapter, size and GGUF round-trip

| Item | Value |
|---|---|
| Trainable params | 5,606,400 (0.298 % of 1,881.8 M as counted by mlx-lm), 248 tensors / 124 (A,B) pairs, layers 8–23 |
| MLX adapter (`qwen35-2b-options-r8.safetensors`, step 300) | 22,456,552 B F32, sha256 `5060159e…90ae751` |
| GGUF f16 (served in every eval above) | **11,230,112 B**, sha256 `535893ac…2654327` |
| GGUF q8_0 (step 400 file; same shapes for 300) | 8,833,952 B, sha256 `64bda58e…a4828` |
| GGUF f32 (step 400) | 22,442,912 B, sha256 `cdb04b14…3b41f2` |
| Step-400 adapter (kept for the curve) | safetensors 22,456,552 B `97aab195…012a03`; f16 GGUF 11,230,112 B `91fda6ce…1d1a88e` |
| `convert_lora_to_gguf.py` (`0e0a8c2`, config-only `--base`) | exit 0 for f16 / f32 / q8_0, 248 tensors each; no #33843 issue because the 2B Q4_K_M base stores unmerged names (`attn_qkv` + `attn_gate`, `ssm_alpha` + `ssm_beta`) |
| Served by | `llama-server 1.2.0 --lora <f16 gguf> -ngl 99 -c 8192 -t 4 -np 1`, loads cleanly, 150/150 prompts answered |

### 4.5 Doc-kind holdout — man-only adapter on help and sub

To test kind transfer directly, a second adapter (**B**) was trained **from scratch on man pages only** — the 434 man rows of the 7 train families (51 of them, 12 %, have zero gold; median doc 3,452 chars), same recipe, 100 optimizer steps, 50 min, seed 20261241 — and evaluated on EVAL-IN (all 150 docs so the in-kind `man` cell is available too). A third checkpoint of the **mixed** adapter at 80 steps (A80) is scored on the same set as a step-count control.

| Condition | Trained on | man (56) | help (52) | sub (42) | all 150 | empty `{"options":[]}` |
|---|---|---|---|---|---|---|
| incumbent: 2B P2 + gate | — | 61.8 | 81.8 | 87.2 | 74.2 | 0 |
| base 2B, options prompt + gate | — | 61.2 | 68.7 | 71.6 | 66.1 | 2 |
| adapter A300 (mixed, best) | man + help + sub | 58.3 | 83.5 | 83.9 | 72.7 | 1 |
| adapter B100 (kind holdout) | **man only**, 100 steps | **0.0** | **0.0** | **0.0** | **0.0** | **150/150** |
| adapter B50 (kind holdout) | man only, 50 steps | 0.0 (8 probed) | 0.0 (8 probed) | 0.0 (6 probed) | 0.0 (22 probed) | 22/22 |
| adapter A80 (step control) | mixed, 80 steps | 49.7 | 64.0 | 82.9 | 61.7 | 0 |

The man-only adapter does not transfer; it collapses to `{"options":[]}` on every document of every kind, including the man pages it was trained on (0.0 % recall, 5 generated tokens, valid JSON, `eos`). The collapse is present at step 50 and still present at step 100 — the "empty list" is the low-loss attractor for a 1,024-token man-page prompt early in training, and with man-only data (12 % zero-gold rows, the hardest documents in the corpus) the adapter never leaves it. The mixed adapter at the same step count (A80) still lists options (61.7 % recall, 49.7 % on man) because 62 % of its batches are short help/sub documents whose labels reward listing. Per-kind cells therefore do not rescue the criterion: the kind-trained adapter loses on `man` (58.3 vs 61.8) and `sub` (83.9 vs 87.2) and wins only on `help` (+1.7, CI crosses 0), and the man-trained one scores zero on everything. The reverse direction (train help+sub → test man) was not trained (host budget, §7); the per-kind cells of A300 give the symmetric view.

## 5. Findings

### 5.1 The adapter learns a real but sub-target gain

Against an identical prompt and schema the LoRA is worth **+3.0 pp (holdout) and +6.6 pp (in-family)** on pooled recall, with the in-family CI excluding zero, and it wins the majority of kind/length cells. That is the "adapter effect" measured cleanly: it is smaller than the task's +5 pp gate on the holdout and, more importantly, it is smaller than the prompt effect it has to beat.

### 5.2 The prompt/schema is worth more than the adapter

On the same 150 holdout docs with no adapter, the 2-R26 P2 preamble + 3-field schema scores **80.7 / 89.6** while the compact options-only instruction scores **75.7 / 77.7** — a **+5.0 pp (all) / +11.9 pp (long)** advantage, i.e. more than the adapter adds, and the reverse of what the 30–50-shot intuition would suggest. In-family the gap is even wider (+8.1 / +6.7). Two observations locate the mechanism: (a) the options-only base returns `{"options":[]}` on 18/150 holdout docs (16 man, 2 help) and 2/150 in-family, the P2 base on none; (b) the P2 output writes a `summary` sentence before the option list (the 3-field grammar fixes that order), which behaves like a reading pass, and also lists `subcommands`. No ablation isolates summary-from-subcommands-from-role here; the measured statement is about the P2 contract as a whole.

### 5.3 The adapter inherits the prompt's degenerate mode and amplifies it

Because the adapter was trained on the options-only format, its label distribution includes the 73 zero-gold training rows (5.5 %) and the short cropped windows. At 400 steps it answers empty on 46/150 held-out docs — 29 of them man pages, 11 help, 6 sub — and the "invented" risk flips: pre-gate invented names drop to 3.0 % (from 15.1 % at 300) because it lists almost nothing. Gate-protected metrics hide this from "invented" but not from "recall". It also explains why `val loss` is the wrong checkpoint selector: the lowest val loss (0.021) belongs to the worst task score. The man-only adapter (§4.5) is the extreme case of the same attractor: with only man documents in each batch, `{"options":[]}` is reached by step 50 and retained at step 100 (0.0 % recall on 150/150 docs), while the mixed adapter at the same step count still lists (61.7 % in-family). The empty list is therefore not one checkpoint's quirk: it is the low-loss attractor for this prompt/schema on long, dense, cropped documents, and whether an adapter escapes it depends on how much short-document data and how many steps it gets.

### 5.4 Training length is the binding constraint, and it is the window, not the batch

Two independent walls on this host: **(i) sequence length**. The 2B Qwen3.5 has a 248,320-token vocabulary; `lm_head` alone is ~1.0 GB in f16 / 2.0 GB in f32, and a minimal forward+backward probe on the 4-bit model measured **7.36 GB at 192 tokens** and **16.9 GB at 512** without gradient checkpointing, **2.06 GB at 192** and **3.52 GB at 512** with it (`mlx-lm`'s checkpointing patches the decoder-layer `__call__`). The boundary is not crisp: a 14-row 1,024-token probe OOM'd (`[METAL] … Insufficient Memory`), a 4-row 900-token probe passed with a 16.2 GB `getrusage` footprint, and a 4,608-token run OOM'd on its first long row. Production setting used here: 1,024 tokens with nothing else resident — a 2B llama-server at 1.7 GB was enough to OOM the training step at iter 84. **(ii) throughput**: **~23–24 s per optimizer step** at a median 625-token row (0.8B in `P6` was ~12 s/step at 384 tokens under load) — `tok/s` reported by the trainer is 4–5 on completion tokens only. So: 400 steps = 2.6 h wall, 300 steps (the best checkpoint) = ~2.0 h, one epoch of 1,318 rows ≈ **8.8 h**, and every additional field or kind-restricted variant pays it again.

Consequence for the data: 400 steps is **0.30 epoch** — the adapter has seen 300–400 of the 1,318 pairs once. That is a fair description of what a 2B LoRA costs on a 16 GB M1, and it is why the adapter is still learning when it collapses: the training regime (cropped documents, short labels) was never the deployment regime (12,000-char documents).

### 5.5 Where the recall is lost (name level)

Comparing per-doc hits at 300 against the incumbent on the holdout: the adapter's residual losses are concentrated on **dual-spelling options** (the doc prints `-v, --verbose`; at 200 steps the adapter emitted only one spelling — `macbinary encode` 11/20, fixed to 19/20 by 400), on dense man-page option lists (`man-22`-style pages where the same grep-able list gives 33 candidates), and on the **> 4,000-char bucket** (70.4 vs 84.7 in the ≤ 4k bucket). Note the incumbent itself drops to 69.8 on the > 4k bucket, so long-doc recall is a host of losses for both. `extra_over_regex` falls from 381 (incumbent) to 35 (adapter, in-family): the adapter is regex-shaped — it lists the option tokens its silver labels contained, which is the ceiling of a copy task: no credit for options the regex missed, no ranking, no explanation.

### 5.6 GGUF round-trip is not the blocker

The `P6` chain works unchanged on 2B: mlx → PEFT (transpose, `lora_alpha = 16`) → `convert_lora_to_gguf.py` → `llama-server 1.2.0 --lora` on the unsloth-style Q4_K_M base. Conversion is deterministic (same tensors/size at f16, f32, q8_0), and the only pre-condition remains base-GGUF identity: the adapter's tensors are the unmerged `attn_qkv` / `attn_gate` / `ssm_alpha` / `ssm_beta` names, so a base converted today with `convert_hf_to_gguf.py` (merged names, #33843) will refuse it. Any adoption would have to pin the base GGUF sha256 in the manifest; here the base is `aaf42c8b…699223` (1,280,835,840 B).

## 6. Cost, economics, risks, recommendation

| Question | Answer from this probe |
|---|---|
| Adopt? | **No.** The adapter fails the +5 pp criterion on the family holdout (−2.0 all / −7.1 long) and on in-family (−1.6 / −6.5); the criteria it passes (latency, size, post-gate invention) are ones a no-adapter pipeline also passes. |
| Wall-clock on this host | 300 steps ≈ 2.0 h; 400 steps ≈ 2.6 h (three sessions, one OOM); one epoch of 1,318 pairs ≈ 8.8 h. 24 s/step, median 625-token row, 1,024-token cap, 9.06 GB peak RSS. |
| Data needed | 1,318 pairs built from 1 doc each; the adapter was still improving at 300 steps, so a usable adapter needs an epoch or more (≈ 1,300+ steps, ≈ 9 h) and documents at eval length, i.e. a training regime this host cannot run with `mlx_lm.lora` at 4-bit 2B. |
| One adapter per field vs one tagged adapter | The measurement argues for the **multi-field tagged** design if it is ever done: the 3-field P2 contract is worth +5 / +12 pp over the options-only contract, and the adapter would otherwise have to relearn that priming. It needs silver labels for `summary` / `subcommands`, which this probe did not build (the description-field adapter was not attempted either). |
| Embedding feasibility | Sizes fit: 11.23 MB f16 / 8.83 MB q8_0 / 22.44 MB f32 for the options adapter (5.6 M params). A second field doubles it. Binary embedding is plausible on size alone, but there is no accuracy case to embed. |
| Re-training triggers | Not adopted → no trigger. If revisited: new base GGUF (sha changes), new prompt contract, new doc kinds, or a way to train at ≥ 3,400 tokens (bf16 base, chunked-CE trainer, or a bigger host). |
| Risks | (a) **Template/format leakage**: the adapter copies a regex-shaped list; recall is measured against the same regex, so the metric is partly circular. (b) **Base-GGUF identity pinning** (#33843): merged-name bases refuse the adapter. (c) **Degenerate empty lists** under more training (46/150 at step 400). (d) **Brittleness to window length**: train ≤ 3.4 k chars, serve at 12 k. |

## 7. Limits and what was not run

- **Budget, not convergence.** 300–400 optimizer steps = 0.23–0.30 epoch of the 1,318 built pairs; the loss had not converged at 300 (it was still falling at 400, where the metric collapsed). This is a statement about what a per-field 2B LoRA costs on a 16 GB M1 in ~2.6 h, which is the requested "at what cost", not a statement about the supremum achievable by a 2B LoRA given 10 h and a 4 k-token training window.
- **Window mismatch is load-bearing.** Training rows are capped at 1,024 tokens (~3,400 chars) because of the host; evaluation uses 12,000 chars. The ≤ 4k-char bucket is where the adapter is closest to the incumbent (81.7 vs 84.7), so the mismatch is not the whole story, but it is not separable from the step budget here.
- One seed (20261231), greedy only, one host (shared; load 2–4 during the runs), one quantisation (Q4_K_M), one prompt pair (P2 3-field vs compact options), no repetition penalty, no batching. Latencies are host-specific; the ratio (0.40×) is the transferable number.
- **Not run**: the description-field adapter; a multi-field tagged adapter; silver labels for `summary`/`subcommands`; a prompt ablation isolating summary vs subcommands vs role; a *matched-window* eval (both conditions at 4,000 chars); the reverse doc-kind holdout (train help+sub → test man); a bf16 base (4 GB) training probe that might lift the sequence cap; P6-style restricted-target LoRA.
- The "doc-kind holdout" is tested in one direction only (man-only adapter, 434 rows, 50 and 100 steps); the reverse (help+sub → man) was not trained. The man-only adapter's collapse to the empty list makes that direction unambiguous but does not measure transfer in an adapter that learned the task; the A300 per-kind cells (§4.2) cover the other side.
- An 80-step mixed checkpoint (A80) was scored on EVAL-IN only (61.7 % recall), not on the holdout; the step curve on the holdout has points at 200 / 300 / 400.
- `eval-in` and `eval-hold` are 150-doc sets built to the R26 pool rules; EVAL-HOLD's composition (42 zero-candidate docs, 25 sub docs) differs from R26's EVAL-150 (16, 50) because macOS/Alpine have no unique sub-command help, so absolute recall is not comparable to R26's 78.3 %.

## 8. Artefacts

| Artefact | Content |
|---|---|
| `docs/2-research/data/program-surface/ADAPT-src/ADAPT-build.py` | deterministic dataset builder (seed 20261231; 1,318 train / 180 valid / 150 + 150 eval; pools + decoder copied from `2-R26`) |
| `ADAPT-src/ADAPT-fit.py` | crops each train row's doc to fit 1,024 tokens and recomputes the silver label on the cropped window |
| `ADAPT-src/ADAPT-kind-sets.py` | man-only (434) and help+sub-only (884) train sets for the kind holdout |
| `ADAPT-src/ADAPT-mlx-to-peft.py` | P6 mlx→PEFT converter (reused unchanged) |
| `ADAPT-src/ADAPT-schema-options.gbnf`, `ADAPT-src/data/manifest.json` | options-only grammar and the instruction string |
| `ADAPT-src/ADAPT-run.py`, `ADAPT-eval.sh` | llama-server runner (same request path as `run150.py`) and the server/eval driver |
| `ADAPT-src/ADAPT-score.py` | scorer: `score_lib.py` + gate, pre/post-gate, by kind / family / length, paired bootstrap |
| `ADAPT-src/data/eval-hold.jsonl`, `eval-in.jsonl` | the two pinned 150-doc sets (text embedded) |
| `ADAPT-src/data/train.jsonl`, `train-fit.jsonl`, `valid*.jsonl` | training data before / after the 1,024-token fit |
| `docs/2-research/data/program-surface/ADAPT-manifest.json`, `ADAPT-eval-hold.jsonl`, `ADAPT-eval-in.jsonl`, `ADAPT-train.jsonl`, `ADAPT-valid.jsonl` | dataset manifest, the two pinned 150-doc eval sets, and the fitted training data (copies of the `ADAPT-src/data/` files, named for the report) |
| `ADAPT-src/data/run-*.jsonl` | raw runs: `baseP2`, `baseOpt`, `adaptA80-opt-in`, `adaptA200-opt`, `adaptA300-opt`, `adaptA400-opt` (holdout) and `-in` variants, `adaptB100-in`, plus a 22-doc `adaptB50` probe in scratch |
| `ADAPT-src/data/ADAPT-hold.json`, `ADAPT-in.json`, `ADAPT-kindB.json`, `ADAPT-adapter.json` | scored summaries for §4.1–4.5, adapter sizes / sha256 / training cost / base pin (also copied to `docs/2-research/data/program-surface/ADAPT-*.json`) |
| `data/adapters/` (git-ignored; rule added to `data/.gitignore`) | `qwen35-2b-options-r8*` (step 300, MLX + f16 GGUF), `-step400*` (MLX, f16, q8_0, f32), `qwen35-2b-options-manonly-r8*` (adapter B, MLX + f16 GGUF) |
| scratch `/Users/mds/.hermes/cache/scratch/adapt-E/` | MLX venv, 2B mlx model, llama.cpp HEAD, logs `trainA*.log`, `trainB.log`, server logs, ck-prefixed checkpoint conversions |
