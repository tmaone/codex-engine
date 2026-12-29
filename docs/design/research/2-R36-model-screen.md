# 2-R36 — Sub-4B model screen: verification, measurement on the 150-doc harness, and the D171 ultra-light test (Step M)

| Field | Value |
|---|---|
| **Status** | complete — 14 candidates verified (12 kept, 2 dropped), 10 new models + 2 incumbents measured on the same harness (50-doc subset for all, 100-doc for 2B and LFM, 12-doc for Qwen3-1.7B, 6-doc for Nemotron — both loop to the cap); **verdict: keep `Qwen3.5-2B` as the standard extractor and `Qwen3.5-4B` as thorough; adopt nothing; the D171 light tier stays closed (no candidate is on par with 2B)** |
| **Question** | Which sub-4B instruction-tuned models exist that fit our constraints (≤4B, GGUF Q4_K_M, loadable in the pinned engine, licence recorded), and does any of them beat or match the 2B on our own 150-doc extraction harness — in particular, is there a 1.2–1.7B model that earns the conditional `light` tier of spec D171? |
| **Basis** | `EVAL-set-150.jsonl` + pinned `EVAL150-texts-snapshot.jsonl`, `ENGINE-preamble-P2.txt` (P2), `EVAL-schema-150.json`, `eval/eval150/score_lib.py` (unchanged); engine `probes/engine-matrix` (`llama-cpp-2 =0.1.161` + `llguidance 1.11.0`), Homebrew `llama.cpp 1.2.0` build 13368 for the load test; prior `2-R26` (150-doc eval, 2B/4B), `2-R27` (2B characterisation), `2-R33` (engine pin), `2-R35` (runtime set) |
| **Host** | macOS 27.3.1 arm64, Apple M1 16 GB, shared with desktop load; one model at a time (NFR81); Metal `-ngl 999`, ctx 8192, 4 threads, greedy, `n_predict 3500`, 12,000-char window |
| **Artifacts** | `SCREEN-verification.json`, `SCREEN-summary.json`, `SCREEN-<tag>.jsonl` (raw runs, 50/100/12/6-doc slices) in `docs/2-research/data/program-surface/`; scripts `eval/eval150/screen_{candidates.json,verify.py,run.sh,all.sh,all2.sh,score_screen.py,tables.py}`; probe change `probes/engine-matrix/src/main.rs` (model tag, chat-template modes, `enable_thinking=false`, debug prompt dump); weights in git-ignored `data/models/` (24.1 GB, sha256 in `SCREEN-verification.json`) |
| **Feeds** | spec §32.8 model ladder, D165 (0.8B dropped), D171 (conditional ultra-light tier), §32.7 step 5 (extractor contract), Annex Q (evaluation protocol v3.2) |

## 1. Verdict

**Nothing is adopted. The ladder stays 2B standard / 4B thorough, and there is no `light` tier.**

1. **Verification (14 candidates, Hugging Face API + `config.json` + `LICENSE` + two real load tests).** Twelve load and are measured: the incumbents `Qwen3.5-2B` (2.27B) and `Qwen3.5-4B` (4.66B), and ten new ones — Ministral-3-3B-Instruct-2512 (3.85B, apache-2.0), granite-4.2-3b (3.66B, apache-2.0, **dense** — the hybrid-Mamba "Micro 3B" is the older granite-4.0-h-micro, 3.19B, also measured and it loads), Qwen2.5-Coder-3B-Instruct (3.09B, qwen-research licence), SmolLM3-3B (3.08B, apache-2.0), Phi-4-mini-instruct (3.84B, MIT), Qwen3-4B-Instruct-2507 (4.02B, apache-2.0), NVIDIA-Nemotron-3-Nano-4B (3.97B, hybrid Mamba-2, NVIDIA OML), LFM2.5-1.2B-Instruct (1.17B, LFM Open License v1.0) and Qwen3-1.7B (2.03B, apache-2.0). **Two are dropped**: `Nanbeige4.3-3B` — 4.17B parameters, over the 4B ceiling (it loads in both engines; not benchmarked) — and `K2-Horizon-3.7B` — the pinned `llama-cpp-2 0.1.161` cannot load it (`unknown model architecture: 'k2-horizon'`; Homebrew llama.cpp 1.2.0 can), and at 5.06B parameters it is out of bracket anyway. No candidate has a hard `llama.cpp 1.2.0` problem; the only engine-side drop is the crate's vendored `0.6.0-dev` lagging the newest custom architectures.
2. **Measurement (same 50-doc subset for everything; 2B and LFM also on 100).** On the 2-R26 matched-50 the incumbent rows reproduce the old numbers exactly (2B 80.4 % / 87.0 % recall, 17.8 % invented, 9.94 s median vs 2-R26's 80.4 / 87.0 / 17.7 / 9.95; 4B 83.0 / 88.7 / 5.2 / 21.70 s vs 83.0 / 88.7 / 5.2 / 18.23 s) — the llguidance crate path is equivalent to the GBNF llama-server harness on quality, and 19 % slower than `llama-server` on the 4B latency only. **No new model reaches the 2B on recall**: the best are Qwen2.5-Coder-3B (75.7 / 75.9), Qwen3-4B-Instruct-2507 (75.5 / 77.3), Ministral-3-3B (74.5 / 77.3) and SmolLM3-3B (71.1 / 73.7) against 2B's 80.4 / 87.0; the 4B remains the only thing above it (83.0 / 88.7, 2.2× latency, 3.2 GB RSS). SmolLM3-3B is the one genuine surprise: it is *faster* than 2B (8.59 s vs 9.94 s median) and invents almost nothing (1.0 % before the gate vs 2B's 17.8 %), but it gives up 9–13 points of recall — a cheaper model, not an equal one. Granite-4.2-3b is the clear failure of the round (30.1 / 39.5 recall, 81.7 % dash retention, 1.79 listed/unique, 8 duplicate fills) and granite-4.0-h-micro (70.5 / 74.3, 18.2 s) is its better predecessor. Nemotron-3-Nano-4B loops to the 3,500-token cap (whitespace runaway, ~291 s/doc) and was sampled only.
3. **D171 ultra-light tier — closed.** Neither 1.2–1.7B candidate is on par. **LFM2.5-1.2B** is schema-valid 100 %, dash 99.3 %, invented-after-gate 0 and *half* the 2B's latency (4.65 s vs 9.28 s on 100 docs, 943 MB RSS vs 1,642 MB), but **recall is 58.5 % / 57.0 % against the 2B's 76.3 % / 80.9 % — 17.8 and 23.9 points short**; D171 requires parity on recall, so it fails. **Qwen3-1.7B** is worse than that: on a 12-doc sample it is valid 33.3 %, truncates 66.7 % at the cap, returns no real option names (placeholder words only, so 0 % recall) on the four documents it closes, and takes 111 s per doc (12× the 2B) — the 0.8B failure mode (2-R26 §4) in a 2B-size body; it is also 2.03B by parameter count, above the 1.7B ceiling. **No light tier; D165 stands.**
4. **Gates and levers hold across models.** The closed-world post-filter gate takes every model's invented names to **0.0 %** (2B 17.8 → 0.0, LFM 12.1 → 0.0, Qwen2.5-Coder 22.6 → 0.0, an invented-name rate that would have made it look as bad as 2B) at ≤0.3 points of recall; so invention remains a property to gate, not a reason to change model. The 100-option ceiling again converts fills into "valid" answers rather than truncations (2B 3 fills in 50 docs; Granite-4.2 3 of 8 duplicates).

## 2. Method

### 2.1 Verification (against the source, not the consultation)

For each candidate named in the task (Qwen3.5-2B, Qwen3.5-4B, Ministral 3 3B, Granite 4.x Micro 3B, Qwen2.5-Coder-3B-Instruct, LFM 1.2–1.7B, Nanbeige 4.1 3B, K2 Horizon 3.7B) plus anything credible the Hugging Face search surfaced in the 1.2–4B bracket (granite-4.2-3b, granite-4.0-h-micro, SmolLM3-3B, Phi-4-mini-instruct, Qwen3-4B-Instruct-2507, Qwen3-1.7B, NVIDIA-Nemotron-3-Nano-4B):

- **Source facts** from the HF API (`/api/models/<id>?blobs=true`), the repo's `config.json`, `tokenizer_config.json`, `chat_template.jinja` and `LICENSE`, stored per repo in scratch (`hf-*.json`, `cfg-*.json`) and summarised in `SCREEN-verification.json`: params (safetensors total), architecture/model_type, layer types/hybrid flags, trained context, licence id and the licence text where it is not a standard OSI one.
- **GGUF**: the official Q4_K_M where the publisher ships one (Ministral, granite-4.2, granite-4.0-h-micro, Qwen2.5-Coder, LFM2.5) or by the publisher's own conversion under another org (ggml-org for SmolLM3), else the most-downloaded conversion (unsloth for Nemotron-3-Nano-4B, Phi-4-mini, Qwen3-4B-2507, Qwen3-1.7B and the Qwen3.5-2B/4B incumbents). Byte size and sha256 recorded.
- **Two load tests per file**: (a) `llama-cli -m <gguf> -ngl 99 -c 2048 -n 24 -st -p "…"` under Homebrew **llama.cpp 1.2.0** build 13368 — every one of the 14 returned rc=0 and generated text (transcripts in scratch); (b) `engine-matrix info <gguf>` under the **pinned crate** `llama-cpp-2 0.1.161` (vendored llama.cpp `0.6.0-dev`) — 13 of 14 loaded; `K2-Horizon-4B-Q4_K_M.gguf` failed in `llama_model_load` with `unknown model architecture: 'k2-horizon'`, which is the pinned engine and therefore a drop. `crate_info` in the JSON records `n_vocab`, `n_ctx_train`, `n_layer`, `is_hybrid`, `n_eog`, `load_ms`.
- **Bracket / drop rule**: ≤4B parameters (not the marketing name), GGUF Q4_K_M in the pinned engine. Licence is **a column, not a filter** (spec §3.3 / R105): the brief asked for permissive licences, but the spec's standing policy is that a non-permissive licence is recorded with its obligation rather than used to drop a candidate; the three non-permissive candidates (Qwen2.5-Coder-3B `qwen-research`, LFM2.5-1.2B `lfm1.0` with its USD 10 M revenue threshold, Nemotron `nvidia-open-model-license`) were measured with the obligation recorded in §3. Gemma 4 E2B and Llama 3.2 3B were **not** taken into the screen: both are licence-restricted (Gemma Terms / Llama Community Licence) *and* neither was in the brief's list; recorded here so the exclusion is on the page.

### 2.2 Measurement harness (identical for every model)

`probes/engine-matrix eval <model> llg EVAL150-texts-snapshot.jsonl EVAL-set-150.jsonl ENGINE-preamble-P2.txt EVAL-schema-150.json - <out> 200 <ids>` — the pinned stack (`llama-cpp-2 0.1.161` + `llguidance 1.11.0`), P2 preamble, 12,000-char window, `n_predict 3500`, ctx 8192, 4 threads, Metal, greedy (the llguidance sampler chained with greedy), one document per call, fresh context per document; peak RSS from `/usr/bin/time -l`. Small additions to the probe for the screen (defaults preserve the 2B path byte-for-byte, verified: `man-00` reproduces the 2-R33 `ENGINE-eval-llg` record exactly, 776 prompt tokens, 160 generated, byte-identical text):

- `SCREEN_TAG` — model tag written into each record; `SCREEN_TMPL` — `qwen` (the incumbent ChatML + `<think>\n\n</think>` no-think prefix, the convention for Qwen3.5-2B/4B and Qwen3-1.7B) or `auto` (the GGUF's own chat template via `apply_chat_template`, system+user+assistant, `add_special=false`); `SCREEN_THINK_OFF=1` — prepends `{% set enable_thinking = false %}` to the model's own template for reasoning-by-default models (granite-4.2, nemotron-3); `SCREEN_DEBUG=1` dumps the prompt head/tail.
- Per-model template choice: `qwen` for Qwen3.5-2B/4B (the incumbent convention) and Qwen3-1.7B (a thinking model; the same prefix suppresses its thinking); `auto` for every other family (LFM, Granite, Ministral, SmolLM3, Phi-4-mini, Qwen3-4B-2507, Qwen2.5-Coder, Nemotron). For granite-4.2 the `enable_thinking=false` variant rendered **byte-identical** prompts (789 tokens, no think block in either), so its result is model behaviour, not the template.

**Subsets** (explicit ids, same for all models):
- **50-doc** = the 2-R26 matched-50 (man-00..16, help-00..16, sub-00..15) — the main comparison table, all 10 models + 2 incumbents.
- **100-doc** = man-00..33, help-00..32, sub-00..32 — 2B and LFM2.5-1.2B completed (Qwen3-1.7B was planned here and stopped after the 12-doc sample because it loops at ~110 s/doc).
- **12-doc** (man/help/sub 00..03) and **6-doc** (man/help/sub 00..01) — only for the looping models (Qwen3-1.7B, Nemotron).

### 2.3 Scoring

`eval/eval150/score_lib.py` unchanged: valid JSON, truncated at cap, pooled option recall (all / long `--`), dash retention, invented = a returned option token not a substring of the 12k window, failure taxonomy. `eval/eval150/score_screen.py` adds the **post-gate** column by applying the 2-R26 §5(a2) closed-world gate (drop an option name unless one of its tokens is in the window, applied to the parsed output) and re-scoring with the same library; the gate's recall loss and dropped-name count are reported. `score_screen.py` pins the snapshot texts so scoring never reads the moving `data/programs/` tree.

## 3. Verification table

| Candidate | HF repo (GGUF repo) | Params | Arch (crate `info`) | Ctx | Licence | Q4_K_M | llama-cli 1.2.0 | llama-cpp-2 0.1.161 | Verdict |
|---|---|---|---|---|---|---|---|---|---|
| 2B | Qwen/Qwen3.5-2B (unsloth/Qwen3.5-2B-GGUF) | 2.27B | qwen3_5 (hybrid, 24 layers, vocab 248,320) | 262,144 | apache-2.0 | 1.28 GB | loads | loads | kept (incumbent standard) |
| 4B | Qwen/Qwen3.5-4B (unsloth/Qwen3.5-4B-GGUF) | 4.66B | qwen3_5 (hybrid, 32 layers, vocab 248,320) | 262,144 | apache-2.0 | 2.74 GB | loads | loads | kept (incumbent thorough; 4.66B by params — grandfathered, not a new candidate) |
| Ministral3B | mistralai/Ministral-3-3B-Instruct-2512 (mistralai/Ministral-3-3B-Instruct-2512-GGUF) | 3.85B | mistral3 (dense, 26 layers, vocab 131,072) | 262,144 | apache-2.0 | 2.15 GB | loads | loads | kept |
| Granite42-3B | ibm-granite/granite-4.2-3b (ibm-granite/granite-4.2-3b-GGUF) | 3.66B | granite (dense, 40 layers, vocab 100,352) | 131,072 | apache-2.0 | 2.24 GB | loads | loads | kept |
| Granite40h-micro | ibm-granite/granite-4.0-h-micro (ibm-granite/granite-4.0-h-micro-GGUF) | 3.19B | granitehybrid (hybrid, 40 layers, vocab 100,352) | 1,048,576 | apache-2.0 | 1.94 GB | loads | loads | kept (the hybrid-Mamba Micro 3B asked about, measured beside its dense successor) |
| Qwen25Coder3B | Qwen/Qwen2.5-Coder-3B-Instruct (Qwen/Qwen2.5-Coder-3B-Instruct-GGUF) | 3.09B | qwen2 (dense, 36 layers, vocab 151,936) | 32,768 | other: qwen-research | 2.10 GB | loads | loads | kept (measured; licence flagged) |
| SmolLM3-3B | HuggingFaceTB/SmolLM3-3B (ggml-org/SmolLM3-3B-GGUF) | 3.08B | smollm3 (dense, 36 layers, vocab 128,256) | 65,536 | apache-2.0 | 1.92 GB | loads | loads | kept |
| Phi4mini | microsoft/Phi-4-mini-instruct (unsloth/Phi-4-mini-instruct-GGUF) | 3.84B | phi3 (dense, 32 layers, vocab 200,064) | 131,072 | mit | 2.49 GB | loads | loads | kept |
| Qwen3-4B-2507 | Qwen/Qwen3-4B-Instruct-2507 (unsloth/Qwen3-4B-Instruct-2507-GGUF) | 4.02B | qwen3 (dense, 36 layers, vocab 151,936) | 262,144 | apache-2.0 | 2.50 GB | loads | loads | kept |
| Nemotron3Nano4B | nvidia/NVIDIA-Nemotron-3-Nano-4B-BF16 (unsloth/NVIDIA-Nemotron-3-Nano-4B-GGUF) | 3.97B | nemotron_h (hybrid, 42 layers, vocab 131,072) | 1,048,576 | other: nvidia-nemotron-open-model-license | 2.90 GB | loads | loads | kept (measured; licence flagged) |
| LFM2.5-1.2B | LiquidAI/LFM2.5-1.2B-Instruct (LiquidAI/LFM2.5-1.2B-Instruct-GGUF) | 1.17B | lfm2 (hybrid, 16 layers, vocab 65,536) | 128,000 | other: lfm1.0 (LFM Open License v1.0) | 731 MB | loads | loads | kept (ultra-light D171 candidate) |
| Qwen3-1.7B | Qwen/Qwen3-1.7B (unsloth/Qwen3-1.7B-GGUF) | 2.03B | qwen3 (dense, 28 layers, vocab 151,936) | 40,960 | apache-2.0 | 1.11 GB | loads | loads | kept (ultra-light D171 candidate) |
| Nanbeige4.3-3B | Nanbeige/Nanbeige4.3-3B (Nanbeige/Nanbeige4.3-3B-GGUF) | 4.17B | nanbeige (dense, 44 layers, vocab 166,144) | 524,288 | apache-2.0 | 2.79 GB | loads | loads | dropped — size: 4.17B params > 4B ceiling (loads in both engines; not benchmarked) |
| K2-Horizon-3.7B | IFM/K2-Horizon-3.7B (IFM/K2-Horizon-3.7B-GGUF) | 5.06B | k2_horizon | 524,288 | apache-2.0 | 3.16 GB | loads | FAIL: unknown model architecture 'k2-horizon' (llama_model_load error, panic) | dropped — pinned engine: llama-cpp-2 0.1.161 cannot load arch 'k2-horizon'; and 5.06B params > 4B |

Notes on the table:

- **Granite naming.** The brief's "Granite 4.x Micro 3B (hybrid Mamba)" maps to two models: `granite-4.0-h-micro` (3.19B, architecture `granitehybrid`, 40 layers, `is_hybrid=true` — the hybrid Mamba-2 one) and its successor `granite-4.2-3b` (3.66B, architecture `granite`, **dense**, 40 layers, `is_hybrid=false`). **Hybrid Mamba layers are supported**: both the Homebrew 1.2.0 and the pinned crate load `granite-4.0-h-micro` (and Nemotron-3-Nano-4B's `nemotron_h`, and LFM2.5's `lfm2`), so the "may or may not be in llama.cpp" worry is settled yes on both engines. Both Granite models were measured.
- **Qwen3.5-4B is 4.66B by parameters** and Nanbeige4.3-3B is 4.17B; the 4B is the incumbent thorough tier (kept as the comparison row), Nanbeige is a new candidate and is dropped on the ceiling. K2-Horizon-3.7B is 5.06B ("3.7B" nominal).
- **Qwen3-1.7B is 2.03B by parameters** (nominal 1.7B): inside the D171 range only nominally; measured anyway as the top-of-range candidate.
- **Qwen2.5-Coder-3B** is `qwen2` (dense, 32,768 ctx) — the oldest architecture in the table; the brief asked for it and it loads everywhere.
- **Licence obligations** (spec §3.3 register): `qwen-research` — research/academic use, no commercial use without a separate agreement; `lfm1.0` (LFM Open License v1.0) — Apache-2.0 terms plus §5: commercial use only while annual revenue < USD 10 M, above that no licence; `nvidia-nemotron-open-model-license` — commercial use allowed with attribution and an acceptable-use policy; everything else apache-2.0 or MIT.
- Only `k2-horizon` failed an engine. `llama-cli` 1.2.0 was checked for all 14 and loaded 14/14.

## 4. Measurement

### 4.1 50-doc subset (2-R26 matched-50) — every surviving model

| Model | Docs | valid % | trunc % | recall all % | recall long % | dash % | invented names % (n) | invented tok % | after gate inv names/tok % | after gate recall all % | after gate recall long % | median s | gen tok med | gen tok/s | RSS MB | ok docs |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 2B | 50 | 100.0 | 0.0 | 80.4 | 87.0 | 99.9 | 17.8 (146) | 16.2 | 0.0/2.0 | 80.4 | 87.0 | 9.94 | 244 | 27.1 | 1642.0 | 42 |
| 4B | 50 | 100.0 | 0.0 | 83.0 | 88.7 | 100.0 | 5.2 (35) | 2.7 | 0.0/0.0 | 83.0 | 88.7 | 21.70 | 252 | 13.0 | 3211.6 | 47 |
| Ministral3B | 50 | 100.0 | 0.0 | 74.5 | 77.3 | 99.9 | 8.3 (66) | 7.3 | 0.0/0.0 | 74.5 | 77.3 | 11.93 | 161 | 15.8 | 3078.0 | 43 |
| Granite42-3B | 50 | 100.0 | 0.0 | 30.1 | 39.5 | 81.7 | 6.7 (23) | 6.2 | 0.0/0.0 | 30.1 | 39.5 | 9.73 | 114 | 15.8 | 2946.9 | 23 |
| Granite40h-micro | 50 | 98.0 | 2.0 | 70.5 | 74.3 | 100.0 | 8.8 (66) | 8.1 | 0.0/0.0 | 70.5 | 74.3 | 18.23 | 168 | 12.8 | 2162.9 | 41 |
| Qwen25Coder3B | 50 | 100.0 | 0.0 | 75.7 | 75.9 | 100.0 | 22.6 (171) | 18.2 | 0.0/0.0 | 75.7 | 75.9 | 11.16 | 176 | 18.2 | 2491.6 | 41 |
| SmolLM3-3B | 50 | 100.0 | 0.0 | 71.1 | 73.7 | 100.0 | 1.0 (6) | 0.8 | 0.0/0.0 | 71.1 | 73.7 | 8.59 | 136 | 18.9 | 2602.8 | 35 |
| Phi4mini | 50 | 100.0 | 0.0 | 68.7 | 77.5 | 96.9 | 2.8 (18) | 2.8 | 0.0/0.7 | 68.7 | 77.5 | 12.61 | 144 | 14.3 | 3622.2 | 38 |
| Qwen3-4B-2507 | 50 | 100.0 | 0.0 | 75.5 | 77.3 | 100.0 | 3.1 (22) | 2.8 | 0.0/0.0 | 75.5 | 77.3 | 12.32 | 150 | 13.9 | 3730.0 | 42 |
| LFM2.5-1.2B | 50 | 100.0 | 0.0 | 58.6 | 54.7 | 99.7 | 12.1 (92) | 12.6 | 0.0/0.0 | 58.3 | 54.7 | 4.75 | 213 | 52.0 | 943.4 | 30 |

`invented names % (n)` is pre-gate; `after gate inv names/tok %` is the same run after the closed-world gate; `ok docs` is the number of documents with no failure class. Median latency is wall seconds per document in-process (prompt + generation); gen tok/s is the median of `predicted_per_second`.

Failure classes and gate effect (50 docs):

| Model | duplicate_fill | repetition | invented_names | dash_dropped | empty_options | fill@100 | listed/unique | dropped by gate (invented+dupes) |
|---|---|---|---|---|---|---|---|---|
| 2B | 3 | 0 | 7 | 1 | 0 | 3 | 1.2 | 305 |
| 4B | 1 | 0 | 2 | 0 | 1 | 1 | 1.12 | 114 |
| Ministral3B | 1 | 0 | 4 | 1 | 2 | 0 | 1.05 | 101 |
| Granite42-3B | 8 | 0 | 12 | 9 | 8 | 3 | 1.79 | 27 |
| Granite40h-micro | 0 | 0 | 7 | 0 | 1 | 0 | 1.0 | 66 |
| Qwen25Coder3B | 1 | 0 | 9 | 0 | 0 | 2 | 1.08 | 233 |
| SmolLM3-3B | 2 | 0 | 4 | 0 | 9 | 1 | 1.24 | 6 |
| Phi4mini | 3 | 0 | 2 | 7 | 5 | 3 | 1.36 | 65 |
| Qwen3-4B-2507 | 1 | 0 | 2 | 0 | 6 | 1 | 1.13 | 114 |
| LFM2.5-1.2B | 4 | 0 | 17 | 2 | 0 | 0 | 1.09 | 101 |

### 4.2 100-doc subset — the baseline and the D171 candidate

| Model | Docs | valid % | trunc % | recall all % | recall long % | dash % | invented names % (n) | invented tok % | after gate inv names/tok % | after gate recall all % | after gate recall long % | median s | gen tok med | gen tok/s | RSS MB | ok docs |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 2B | 100 | 100.0 | 0.0 | 76.3 | 80.9 | 99.6 | 10.3 (154) | 9.4 | 0.0/1.0 | 76.2 | 80.9 | 9.28 | 211 | 26.3 | 1642.0 | 85 |
| LFM2.5-1.2B | 100 | 100.0 | 0.0 | 58.5 | 57.0 | 99.3 | 14.0 (218) | 14.4 | 0.0/0.0 | 58.3 | 57.0 | 4.65 | 193 | 50.8 | 943.4 | 66 |

| Model | duplicate_fill | repetition | invented_names | dash_dropped | empty_options | fill@100 | listed/unique | dropped by gate (invented+dupes) |
|---|---|---|---|---|---|---|---|---|
| 2B | 7 | 0 | 10 | 3 | 0 | 6 | 1.27 | 313 |
| LFM2.5-1.2B | 5 | 0 | 30 | 6 | 0 | 2 | 1.09 | 239 |

### 4.3 The D171 ultra-light test

D171's four criteria, applied to the two candidates, on the same subsets as the 2B:

| Model | valid % | trunc % | recall all % | recall long % | dash % | invented % pre → post gate | median s | RSS MB | D171 |
|---|---|---|---|---|---|---|---|---|---|
| 2B (100 docs) | 100.0 | 0.0 | 76.3 | 80.9 | 99.6 | 10.3 → 0.0 | 9.28 | 1642.0 | baseline |
| LFM2.5-1.2B (100 docs) | 100.0 | 0.0 | 58.5 | 57.0 | 99.3 | 14.0 → 0.0 | 4.65 | 943.4 | **fail (recall)** |
| 2B (same 12 docs) | 100.0 | 0.0 | 79.0 | 89.5 | 99.6 | 18.8 → 0.0 | 7.72 | 1642.0 | baseline |
| Qwen3-1.7B (12 docs) | 33.3 | 66.7 | 0.0 | 0.0 | 100.0 | 0.0 → 0.0 | 111.41 | 2159.8 | **fail (valid, recall, speed)** |


- **LFM2.5-1.2B** meets three of the four criteria and fails the fourth by a wide margin: valid 100 %, dash 99.3 % (2B 99.6), invented after the gate 0.0 %, and it is **2.0× faster** per document (4.65 s vs 9.28 s on 100 docs) at **57 % of the RSS** (943 MB vs 1,642 MB) and **57 % of the disk** (0.73 GB vs 1.28 GB). But recall is 58.5 % / 57.0 % against 76.3 % / 80.9 %: −17.8 all and −23.9 long options on 100 docs (−21.8 / −32.3 on the matched 50; −29.5 / −48.5 on the easy 12-doc sample where the 2B gets 79.0 / 89.5 and LFM 49.5 / 41.0). Every kind loses on the matched 50: man 46.4 / 32.6 long vs the 2B's 75.4 / 77.4, help 65.9 / 78.1 vs 78.6 / 95.8, sub 73.1 / 73.6 vs 90.8 / 96.2. It is a valid, cheap, honest extractor that finds about three quarters of what the 2B finds — **not on par, so not adopted as `light`**.
- **Qwen3-1.7B** fails everything that matters: on 12 documents it is valid on 4 (33.3 %), truncates on 8 (66.7 %) at the 3,500-token cap, and on the four it closes lists placeholder words (`OPTION`, `FILE1`, `clear`, `ro`) rather than option names, so **none of the regex candidates is returned**; it takes 111 s per document at the median (12× the 2B) because the other eight loop on whitespace inside `options` (the 2-R26 P1 failure mode). Its 2.03B parameter count also sits above the 1.7B ceiling. **Not adopted.**
- **Verdict: no light tier.** D165 stands for 0.8B and the reopened clause of D171 is not triggered by any 1.2–1.7B model found in this screen. If a future 1.2–1.7B model is proposed, the bar to beat is in §4.3: valid 100 %, dash ≥ 99.3, invented-after-gate 0, recall ≥ 76 / 81, median ≤ 9.3 s on this host.

### 4.4 The other models, read

1. **2B is still the recall leader below the 4B.** Every new 3–4B model lands 4–9 points below it on pooled recall and 8–15 points below on long options — the same class of result as 2-R25/2-R26 (the 2B is not winning because of the harness; it wins on the same prompt, schema, gate and template conventions). 4B is the only model above it (+2.6 / +1.7 on the matched 50; 2-R26's 150-doc 2B row is 78.3 / 84.9), for 2.2× the latency and 3.2 GB RSS.
2. **SmolLM3-3B is the best cost/behaviour compromise and still not a swap.** 0.86× the 2B's latency, 1.0 % invented before the gate (the only model where the gate drops 6 names instead of 100–300), dash 100 %, valid 100 % — but 71.1 / 73.7 recall and 9 documents with empty option lists on option-bearing pages (2B: 0). If a second, cheaper model is ever wanted for a low-stakes pass (summaries, `subcommands`, screening which docs to send to the 2B), this is the one to test; for option recall it is a 9-point regression.
3. **The 4B-class dense models do not beat the 4B hybrid.** Qwen3-4B-Instruct-2507 (75.5 / 77.3, 12.3 s, 3.7 GB) and Phi-4-mini (68.7 / 77.5, 12.6 s, 3.6 GB) are both behind Qwen3.5-4B and cheaper only in tokens per second, not in memory. Phi-4-mini's 7 documents with dropped dashes (96.9 %) and 5 empty option lists are the weaknesses that show at the 3.8B size.
4. **Granite-4.2-3b is the round's failure.** 30.1 / 39.5 recall, 81.7 % dash retention (names like `a`, `v, version`), 1.79 listed/unique with 8 duplicate fills and 8 option-less answers, 9 docs with dropped dashes. It is a reasoning-first model (native `<think>`), and even with `enable_thinking=false` rendered identically it drops dashes and repeats lists. Its predecessor granite-4.0-h-micro is much better (70.5 / 74.3, dash 100) but slow (18.2 s, 1.83×) and Mamba-era. Neither is a candidate.
5. **Ministral-3-3B is respectable but behind the 2B** (74.5 / 77.3, dash 99.9, invented 8.3, 1.20× latency, 3.1 GB RSS — more memory than the 2B for less recall). Qwen2.5-Coder-3B has the highest pre-gate invention of the set (22.6 %, 171 names; the gate removes 233) and the weakest long-option recall (75.9) — a 2024 code model, kept for the record.
6. **Nemotron-3-Nano-4B and Qwen3-1.7B show the whitespace-runaway class is not a 2B property.** Under the unbounded-whitespace llguidance schema both loop to the 3,500-token cap on the first man page at 12–50 tok/s (0.4–5 min per doc). On the 6-doc sample (man/help/sub 00–01) Nemotron is valid 66.7 %, truncates both man pages at the cap after ~292 s each, returns 18.2 % / 37.5 % recall against the 2B's 97.0 / 100.0 on the same six documents, and runs at 8.8 gen tok/s — the slowest model in the set. This is the 2-R26 §5(e) finding (bound `ws` ≥ 8 as the safety net) resurfacing at other model families; the fix is the 2-R26 grammar recommendation, not a model choice.
7. **Engine parity confirmed.** 2B and 4B rows equal 2-R26's matched-50 numbers to the digit on quality (recall, dash, invented) and to 0.01 s on 2B latency; 4B is 19 % slower in the crate (21.70 vs 18.23 s) — a `llama-server` 1.2.0 vs vendored `0.6.0-dev` difference worth remembering when budgeting the thorough tier. Prompt throughput is not comparable in-process: Metal prefill is asynchronous, so `prompt_per_second` in these records is meaningless and is not reported.

### 4.5 Cost per candidate

| Model | GGUF Q4_K_M | sha256 (12) | load (crate, ms) | RSS MB | median s/doc | ×2B | gen tok/s | gen tok med | docs (50) |
|---|---|---|---|---|---|---|---|---|---|
| 2B | 1.28 GB | aaf42c8b7c3c… | 1074 | 1642.0 | 9.94 | 1.00× | 27.1 | 244 | 50 |
| 4B | 2.74 GB | 00fe7986ff5f… | 482 | 3211.6 | 21.70 | 2.18× | 13.0 | 252 | 50 |
| Ministral3B | 2.15 GB | 9ed150d4367e… | 1678 | 3078.0 | 11.93 | 1.20× | 15.8 | 161 | 50 |
| Granite42-3B | 2.24 GB | e04066639658… | 1706 | 2946.9 | 9.73 | 0.98× | 15.8 | 114 | 50 |
| Granite40h-micro | 1.94 GB | bcc78b9b2545… | 1378 | 2162.9 | 18.23 | 1.83× | 12.8 | 168 | 50 |
| Qwen25Coder3B | 2.10 GB | 724fb256bec1… | 1689 | 2491.6 | 11.16 | 1.12× | 18.2 | 176 | 50 |
| SmolLM3-3B | 1.92 GB | 8334b850b7bd… | 1489 | 2602.8 | 8.59 | 0.86× | 18.9 | 136 | 50 |
| Phi4mini | 2.49 GB | 88c002299140… | 1980 | 3622.2 | 12.61 | 1.27× | 14.3 | 144 | 50 |
| Qwen3-4B-2507 | 2.50 GB | 3605803b982c… | 2078 | 3730.0 | 12.32 | 1.24× | 13.9 | 150 | 50 |
| LFM2.5-1.2B | 0.73 GB | b1b3de114215… | 541 | 943.4 | 4.75 | 0.48× | 52.0 | 213 | 50 |

Total Q4_K_M disk for the twelve measured files: 24.1 GB.

Per-document cost at the median is prompt + generation; the 2B's 9.3–9.9 s is ~85 % generation (2-R27). Disk: the twelve measured files total 24.1 GB (Q4_K_M only); a deployment needs one model (2B 1.28 GB, LFM 0.73 GB) and the screen set can be deleted.

## 5. Limits

- **Subsets are smaller than the task's default.** 50 docs for all (2-R26 matched-50), 100 for 2B and LFM, 12 for Qwen3-1.7B, 6 for Nemotron (both loop to the cap; each further doc costs 2–5 minutes). The 50-doc subset is the one 2-R26 already used for the 4B, so it is the comparable one, but per-kind cells are ~17 docs and ±6 points on recall at this size. The 100-doc rows confirm the 50-doc ordering for the D171 pair.
- **One host, shared desktop, one quantisation, one sample per doc.** M1 16 GB, Q4_K_M, greedy, no repetition penalty, no seed sweep. Latencies are wall-clock single-run in-process; the machine had normal desktop load throughout (a 234 s outlier on granite-4.0-h-micro, 163 s on Phi-4-mini, 99 s on granite-4.2 are the whitespace/fill tail, not load).
- **Templates differ by family by necessity.** Qwen models get the incumbent ChatML + no-think prefix; others get their GGUF template. That is the fair way to run each model, but it means "the model" here includes its template. Two models (granite-4.2, nemotron-3) are reasoning-by-default and were prompted with `enable_thinking=false`; for granite-4.2 the rendered prompt was identical either way.
- **`score_lib` is lexical.** invented = absent from the window the model saw; a true option the regex missed counts as "extra", not as recall; the gate is name-level, so the post-gate invented *token* residual (2B 1.0–2.0 %) is the second token of a combined name like `-a, --all` whose first token is present.
- **No runtime-set run.** Step 4 was conditional on a model beating the 2B on extraction; none did, so `RUNTIME-set.jsonl` was not re-run against another model. The runtime numbers stay 2-R35's (2B, 53.5 % end-to-end with the per-turn grammar).
- **No prompt/context tuning per candidate.** All models got the 2B's P2 preamble text, its 12k window and its 3,500-token cap. A model tuned to its own prompt (e.g. a shorter system turn for LFM) could score differently; the screen's question is whether any candidate is on par *on our harness*, which is the D171 wording.

## 6. Artifacts and sources

| Artifact | Content |
|---|---|
| `SCREEN-verification.json` | the 14-candidate table: repo, GGUF repo, params, arch, ctx, licence + note, file bytes + sha256, `llama-cli` 1.2.0 and crate 0.1.161 load results, `crate_info` (vocab, layers, hybrid, load ms), verdict |
| `SCREEN-summary.json` | per-model metrics for every subset (`50`, `100`, `12`, `6`): the full `score_lib.agg` dict, its post-gate twin, dropped names, fill count, peak RSS |
| `SCREEN-<tag>.jsonl` | raw runs (one record per doc: prompt/output, tokens, timings, template, tag) — `2B` 100, `LFM2.5-1.2B` 100, `4B`, `Ministral3B`, `Granite42-3B`, `Granite40h-micro`, `Qwen25Coder3B`, `SmolLM3-3B`, `Phi4mini`, `Qwen3-4B-2507` 50 each, `Qwen3-1.7B` 12, `Nemotron3Nano4B` 6 |
| `eval/eval150/screen_candidates.json` | the hand-verified candidate manifest (the source of the verification table) |
| `eval/eval150/screen_verify.py`, `screen_tables.py` | fold the load tests into the JSON; print the markdown tables from the JSON |
| `eval/eval150/screen_run.sh`, `screen_all.sh`, `screen_all2.sh` | the runner (time -l + RSS meta) and the two drivers |
| `eval/eval150/score_screen.py` | scorer: 50/100/12/6 slices, pre/post gate, snapshot pin |
| `probes/engine-matrix/src/main.rs` | `SCREEN_TAG`/`SCREEN_TMPL`/`SCREEN_THINK_OFF`/`SCREEN_DEBUG` in `cmd_eval`; default path byte-identical to 2-R33 |
| scratch `~/.hermes/cache/scratch/stepM/` | HF API JSON per repo, `config.json`, licence texts, load-test transcripts (`load/`, `crate-load/`), run logs and `*/meta.json` (RSS/wall/think_off) |

Sources: Hugging Face API for the 14 repos (2026-12-24); `Qwen/Qwen3.5-2B`, `Qwen/Qwen3.5-4B`, `mistralai/Ministral-3-3B-Instruct-2512`, `ibm-granite/granite-4.2-3b`, `ibm-granite/granite-4.0-h-micro`, `Qwen/Qwen2.5-Coder-3B-Instruct`, `HuggingFaceTB/SmolLM3-3B`, `microsoft/Phi-4-mini-instruct`, `Qwen/Qwen3-4B-Instruct-2507`, `nvidia/NVIDIA-Nemotron-3-Nano-4B-BF16`, `LiquidAI/LFM2.5-1.2B-Instruct`, `Qwen/Qwen3-1.7B`, `Nanbeige/Nanbeige4.3-3B`, `IFM/K2-Horizon-3.7B`; licence texts `LFM-LICENSE.txt` (LFM Open License v1.0 §5) and the NVIDIA Open Model License (cardData); prior reports `2-R25`, `2-R26`, `2-R27`, `2-R33`, `2-R35`; spec §32.8, §3.3, D165, D171.
