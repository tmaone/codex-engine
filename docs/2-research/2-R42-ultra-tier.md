# 2-R42 — Ultra tier as a linguistic oracle: Qwen4-35B-A3B GSQ-RCO IQ2_S on the 16 GB M1

| Field | Value |
|---|---|
| **Item** | Phase 1.2 — ultra-tier trial (Qwen4-35B-A3B, 35B/3B-active MoE, 1M ctx) via the GSQ-RCO GGUF recipe on the 16 GB M1, used as a **linguistic oracle** to decide whether bigger-model descriptions are worth seeding — not as a swap |
| **Status** | complete — verified (HF API + card + llama.cpp 1.2.0), downloaded (35.15 GB, sha256 = HF LFS oids), loaded and measured on both arms: 50-doc extraction (matched-50) and 53-doc eligible description_synth. **Verdict: no material gain on extraction (2B/4B adequate, 82.1/87.0 vs 80.4/87.0 and 83.0/88.7); material gain on description_synth (support 0.844 vs 0.609, gate 53/53 vs 44/53, 769 vs 342 words) — seed `description_synth` from the ultra tier as an optional offline produce, not a runtime swap.** colima restarted, hindsight SIGCONTed |
| **Question** | Does a 35B/3B-active MoE at IQ2_S fit and run on a 16 GB M1 with reversible RAM freeing; does it beat the 2B/4B on the 150-doc extraction and description_synth tasks; is seeding ultra-tier descriptions worth it; and what are the mechanics for a 24–32 GB end user? |
| **Basis** | `EVAL-set-150.jsonl` + pinned `EVAL150-texts-snapshot.jsonl`, `EVAL150-preambles.json` (P2), `EVAL-schema-150.gbnf`, `eval/eval150/score_lib.py` unchanged; `data/cards/_model_sample` (2-R40 residue sample, 2B) and its 53 eligible cards; prior `2-R26` (150-doc eval), `2-R30` (synth vs extractive), `2-R36` (model screen, matched-50 rows), `2-R40` (residue sample) |
| **Host** | macOS 27.3.1 arm64, Apple M1, 16 GB (17,179,869,184 B), llama.cpp 1.2.0 build 13368 (Homebrew), `iogpu.wired_limit_mb=0` (default, **no sudo used**); colima (8 GiB) stopped and hindsight SIGSTOPped for the run, both restored |
| **Artifacts** | data `docs/2-research/data/program-surface/ULTRA-{verify,summary,tables,desc}.json`, `ULTRA-Qwen4-35B-A3B-IQ2_S.jsonl` (50 raw records); scripts `eval/ultra/{start_ultra.sh,ultra_run.py,ultra_score.py,ultra_tables.py,make_desc_sample.py,ultra_desc_compare.py}`; desc runs in git-ignored `data/cards/_model_sample_qwen4/`; weights in git-ignored `data/models/qwen4-35b/` (35.15 GB) |

## 1. Verdict

**It fits and it runs, but as an oracle only on the description task.** Qwen4-35B-A3B in the ISTA-DASLab
GSQ-RCO IQ2_S build (13.39 GB) plus the Q8_0 n-gram table (21.76 GB) — **35.15 GB on disk, sha256 equal to
the hub's LFS oids** — loads in **llama.cpp 1.2.0** (arch `qwen4exp`, `--ple` for the n-gram table) in
**8.1 s**, but the recipe's `-c 32768` and the default 2048-token batch **OOM the Metal allocator** on the
default wired limit (first compute: `ggml_metal_synchronize: error: command buffer 0 failed with status 5
… Insufficient Memory`). Without sudo the working configuration is **`-c 16384 -b 512 -ub 256 -ncmoe 8`**
(experts of the first 8 layers on CPU, freeing ~2.2 GB of GPU memory): **14.2 gen tok/s and 120 prompt
tok/s on an 806-token probe**, 12.4 / 55.6 median in the eval, ~9.8 GB RSS. `-fa on` is silently
**disabled** for this arch in 1.2.0 (K/V rows unsupported), and the pinned `llama-cpp-2 0.1.161` crate
cannot load `qwen4exp`, so the run is on llama-server with the 2-R26 GBNF, not the llguidance path.

**Extraction (2-R26 matched-50, P2, same grammar, gate): the ultra tier is not a gain.** Recall
**82.1 % all / 87.0 % long** against the 2B's 80.4 / 87.0 and the 4B's 83.0 / 88.7 — **+1.7 / 0.0 over the
2B (inside noise at n=50), −0.9 / −1.7 under the 4B**, at **2.9× the 2B's latency (29.16 s vs 9.94 s)**,
1.34× the 4B's, and **35 GB of disk and ~12 GB of GPU wired memory against 0.7 / 3.2 GB**. What it does
better is hygiene: **2.7 % invented option names before the gate (18) vs 17.8 % (146) for 2B and 5.2 %
(35) for 4B**, zero duplicate fills, zero truncations, 100 % dash retention, 104/104 subcommands verified.
What it does worse: **5 option-less answers on option-bearing docs (2B 0, 4B 1)**, so its `ok` count is 42,
the same as the 2B's. The gate still takes every model to 0 invented names. **2B and 4B are adequate for
extraction; do not run the ultra tier there.**

**Description synth: a material, consistent gain.** On the 53 cards the 2-R30 §8.2 rule allows to attempt
(`available_words ≥ 400` of the 2-R40 residue sample): **53/53 valid, 0 truncated, 769 words median
(436–1,332), mean sentence support 0.844 median / 0.835 mean, 53/53 passing the support gate against the
2B's 44/53 (83 %), and not one card where the ultra tier's support is below the 2B's** — at 112.5 s median
latency (5.8× the 2B's 19.4 s). The 2B's failure on this task was length and support (342 words median,
38 of 52 valid below the 400-word floor, mean sentence support 0.609, 44/53 gate); the ultra tier writes
in the band (0 of 53 below 400 words; 5 above 1,000) with sentence support ≈0.84 and 69.7 % of sentences
supported at ≥0.8 against the 2B's 16.2 %. **The one regression: 9 invented option names on 2 cards
(`ssh` 7, `infocmp` 2)** against 0 for the 2B on the same 53 — small, and the closed-world gate catches
it, but descriptions need the gate too.

**Recommendation.** (1) **Do not swap 2B/4B** — extraction is unchanged at 2.9× the 2B's latency (1.34× the
4B's), ~4–7× the memory and 13–27× the disk. (2) **Seed `description_synth` releases from the ultra tier as an optional offline produce**, run
only on the **2,516 eligible cards** (`available_words ≥ 400`), never on the other 6,986: **~81 h on this
host** at the measured mean 115.45 s/card, ~45 h with the wired limit raised (man-02 ran 1.8× faster).
(3) Keep the deterministic extractive `description` as the card's field and the 2B synth for anything
inline. (4) Record the mechanics (§4.4) for an end user with 24–32 GB: the same files, the recipe's flags
unchanged (`-c 32768`, no `-ncmoe`, `sudo sysctl -w iogpu.wired_limit_mb=13824` on a 16 GB host), ~14.5 GB
GPU + 1 GB embedding + KV, **16.7 tok/s measured** against the recipe's 15–20.

## 2. Method

### 2.1 Verification (before the download)

- **Hub**: `HF API /api/models/ISTA-DASLab/Qwen4-35B-A3B-GSQ-RCO-GGUF?blobs=true` — exists, not gated,
  **licence apache-2.0** (the card: the quantized weights inherit the base model's Apache 2.0; GSQ-RCO
  tooling under the lab's repo licence), 29 files, 7.07 M downloads, last modified 2026-12-22. The two
  files the brief names are there: `Qwen4-35B-A3B-GSQ-RCO-IQ2_S-00001-of-00002.gguf` **13,386,391,840 B**
  and `ngram/Qwen4-35B-A3B-ngram-Q8_0.gguf` **21,760,487,616 B** → **35,146,879,456 B (35.15 GB)**. The card
  confirms the sizes the brief quoted (IQ2_S on GPU 11.88 GB, embedding 1.02 GB, IQ3_XXS 14.03 GB on GPU,
  ngram BF16 40.96 GB) and the recipe: the n-gram table is file 2 of 2, passed either as a symlink
  `…-00002-of-00002.gguf` or with **`--ple`**; reasoning effort `xhigh|high|low|off` (default `high`,
  `off` = `--reasoning-budget 0`); `--spec-type draft-mtp --spec-draft-n-max 3` for the MTP layer (0.49 GB,
  loaded only with the flag); card benchmark **IQ2_S = 95.3 % of BF16** on its five benchmarks.
- **Engine**: Homebrew **llama.cpp 1.2.0 build 13368 (7b923e60a)**. `libllama` carries the arch
  (`strings`: `qwen4exp`, `llama_model_qwen4exp`, `src/models/qwen4exp.cpp`, `llm_graph_input_qwen4exp_ple`,
  `graph_mtp`). `llama-server --help` has **`--ple, --shard`**, **`--spec-type` (incl. `draft-mtp`)**,
  **`--reasoning-effort LEVEL`**, **`--reasoning-budget N`**, **`--cache-ram/-cram`**, **`-ctk/-ctv`**,
  `-fa`, `--jinja`, `--no-warmup`, `-ncmoe`. So **no flag is missing** in 1.2.0. The pinned Rust crate
  `llama-cpp-2 0.1.161` (vendored 0.6.0-dev) cannot load the arch — the ultra runs on llama-server with
  `EVAL-schema-150.gbnf` (2-R26's grammar), the GBNF path, not llguidance.
- **Host**: 162 GiB disk free (131 GiB after the download), 16 GB RAM, `iogpu.wired_limit_mb=0`.
- **Memory freeing (reversible, no sudo)**: `colima` **was running** (aarch64, 4 CPU, **8 GiB**) →
  `colima stop` at 10:30:05 (swap used 4,869 MB → 780 MB; `memory_pressure` free 67 %). `hindsight-embed`
  was running: `uvx hindsight-api@1.3.2 --port 9177` (pid 7228, 20 MB) and its `hindsight-api` python
  (pid 7230, **192 MB**) → **SIGSTOP at 10:38** (`T` state confirmed; its postgres children left running,
  ~90 MB). `memory_pressure` free 70 % after. Nothing else stopped, no sudo. **Resumed at the end**:
  `SIGCONT 7228 7230` at 13:07 (state `S`; `/health` → `{"status":"healthy","database":"connected"}`) and
  `colima start` at 13:06 (`status`: Running, aarch64 / 4 CPU / 8 GiB; docker answers). The owner freed
  desktop memory and raised `iogpu.wired_limit_mb` to 13824 at 12:20 — after the extraction arm, mid-way
  through the synth arm (which finished on the `-ncmoe 8` config); the retry is in §2.2.

### 2.2 Memory and configuration search (recorded, not hidden)

The recipe as written failed at the first `/completion`, not at load (load says `model loaded`,
`listening` in 8.06 s; then `ggml_metal_synchronize: error: command buffer 0 failed with status 5`,
`error: Insufficient Memory (00000008:***)`, `backend is in error state`). Attempts, in order:

| ctx | batch | nodes | result |
|---|---|---|---|
| 32768 | 2048 (default) | all GPU | **fail** — Metal Insufficient Memory at first compute |
| 16384 | 2048 | all GPU | **fail** — same |
| 32768 | 512 / ub 256 | all GPU | **fail** — same |
| 8192 | 2048 | all GPU | OK — serves (8.6 GB RSS) |
| 4096 | 2048 | all GPU | OK — serves |
| 16384 | 512 / ub 256 | all GPU | OK — serves, but **3.7 gen tok/s** after an 806-token prompt; `memory_pressure` 5–10 % free, wired 14.3 GB, swap 2.9 GB — the OS pages the process |
| 16384 | 512 / ub 256 | `-ncmoe 12` | OK — 11.2 gen tok/s, pressure 19–21 % free, wired 12.1 GB |
| **16384** | **512 / ub 256** | **`-ncmoe 8`** | **OK — 14.18 gen tok/s, 120.5 prompt tok/s, pressure 14–17 % free, RSS 9.8 GB — USED** |
| 16384 | 512 / ub 256 | `-ncmoe 6` | OK — 14.04 gen tok/s, pressure 12–16 % free |

`-ncmoe N` puts the MoE experts of the first N layers on the CPU: 8 layers ≈ 2.2 GB off the GPU. The
default wired limit on this 16 GB machine left only ~1.6 GB to macOS with everything on GPU, and the
swap thrash cost 4× the generation speed. **None of this needed sudo**; `iogpu.wired_limit_mb` stayed 0
for both measured arms. `-fa on` is accepted and disabled by the engine for this arch.

**The wired limit was then raised by the owner** (`iogpu.wired_limit_mb` 0 → **13824** at 12:20) and the
recipe was retried **as written** — `-c 32768`, default 2048 batch, no `-ncmoe`, `--ple` — and it
**works**: probe 16.67 gen tok/s / 180.9 prompt tok/s; `man-02` (3,325 prompt + 558 gen tokens) **57.2 s
against 102.8 s** at `-ncmoe 8` (1.8×), RSS 7.7 GB, `memory_pressure` 6 % free. So the only blocker was
the Metal wired limit, and the exact command for a 16 GB host is **`sudo sysctl -w iogpu.wired_limit_mb=13824`**
(resets on reboot). The measured arms below are the `-ncmoe 8` ones (no sudo); the greedy output differs
slightly between the two configs (different summation order: `man-02` 558 vs 760 tokens, both valid JSON).

**MTP speculative decoding (`--spec-type draft-mtp --spec-draft-n-max 3`)** loads and speeds generation
**16.7 → 24.1 tok/s (1.44×)** on the probe, but on `man-02` it changed the answer — **62 tokens,
`options: []`** against 558 tokens with options — and the probe text looped on one sentence. Not used;
do not enable it for extraction without a task-level check.

### 2.3 Arms

- **Extraction**: `eval/ultra/ultra_run.py` — the 2-R26 contract byte-for-byte (P2 preamble, ChatML +
  `<think>\n\n</think>` prefix, first 12,000 chars, `EVAL-schema-150.gbnf` posted per request, greedy
  `temperature 0, top_k 1, seed 42`, `n_predict 3500`, `cache_prompt false`, one `/completion` per doc,
  pinned texts). Subset: the **2-R26 matched-50** (`man-00..16, help-00..16, sub-00..15`) so that the 2B
  and 4B rows are the 2-R36 table's (reproduced here with the same scorer).
- **Description synth**: `cards/model_residue.py --mode synth` (the 2-R40 D2-synth prompt, GBNF
  `DESC-jstr-7000`, 12,000-char window, `n_predict 2500`, greedy) on **the 53 eligible cards** of the
  2-R40 residue sample (`eval/ultra/make_desc_sample.py` writes the eligible-only sample to
  `data/cards/_model_sample_qwen4`), scored by the same script (sentence support vs the full document,
  gate = `available_words ≥ 400` ∧ mean support ≥ 0.5, invented option names vs the doc's option regex).
- **Scoring**: `eval/eval150/score_lib.py` unchanged through `eval/ultra/ultra_score.py` and
  `ultra_tables.py` (post-gate column = the 2-R26 §5(a2) closed-world gate).

## 3. Verification and files

| Item | Value |
|---|---|
| repo | `ISTA-DASLab/Qwen4-35B-A3B-GSQ-RCO-GGUF`, apache-2.0, not gated, 29 files |
| main file | `Qwen4-35B-A3B-GSQ-RCO-IQ2_S-00001-of-00002.gguf` — 13,386,391,840 B — sha256 `d7d93422aa6c…` = HF LFS oid |
| n-gram table | `ngram/Qwen4-35B-A3B-ngram-Q8_0.gguf` — 21,760,487,616 B — sha256 `537fac733dd3…` = HF LFS oid (passed with `--ple`) |
| total | **35,146,879,456 B = 35.15 GB** (`du -sh` 33 GiB); download 5.5 min (~106 MB/s); local `data/models/qwen4-35b/` (git-ignored) |
| other builds (not downloaded) | IQ3_XXS 15.54 GB file / 14.03 GB on GPU — the brief's "too big"; Q2_K_XL 14.46 GB / 12.96; ngram BF16 40.96 GB |
| engine | llama.cpp 1.2.0 (build 13368), arch `qwen4exp` present; `--ple`, `--spec-type draft-mtp`, `--reasoning-effort/-budget`, `--cache-ram`, `-ctk q4_0` all in `--help` |
| load | **8.06 s** (`loading model` → `listening`, no warmup), RSS 7.0 GB at load |
| config used (measured arms) | `-m IQ2_S --ple ngram_Q8_0 -ngl 99 -np 1 -c 16384 -ctk q4_0 -ctv q4_0 --cache-ram 0 -fa on --jinja --reasoning-effort low --no-warmup -t 6 -b 512 -ub 256 -ncmoe 8` (no sudo) |
| config with wired limit 13824 | the recipe as written — `-c 32768`, default batch, no `-ncmoe` — works: 16.67 gen tok/s probe, `man-02` 57.2 s; `sudo sysctl -w iogpu.wired_limit_mb=13824` |
| runtime notes | `-fa on` **disabled by the engine** (K/V rows unsupported for this arch in 1.2.0); `blk.40.*` MTP layer unused without `--spec-type draft-mtp`; `--reasoning-effort` is inert for `/completion` (no chat template) |

Full record: `ULTRA-verify.json`.

## 4. Measurement

### 4.1 Extraction — 2-R26 matched-50 (P2, GBNF, greedy, 12k window, 3,500 cap)

| Model | Docs | valid % | trunc % | recall all % | recall long % | dash % | invented names % (n) | invented tok % | after gate inv names/tok % | after gate recall all/long % | median s | gen tok med | gen tok/s | ok docs |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 2B (2-R36) | 50 | 100.0 | 0.0 | 80.4 | 87.0 | 99.9 | 17.8 (146) | 16.2 | 0.0/2.0 | 80.4 / 87.0 | 9.94 | 244 | 27.1 | 42 |
| 4B (2-R36) | 50 | 100.0 | 0.0 | 83.0 | 88.7 | 100.0 | 5.2 (35) | 2.7 | 0.0/0.0 | 83.0 / 88.7 | 21.70 | 252 | 13.0 | 47 |
| **Qwen4-35B-A3B IQ2_S** | 50 | **100.0** | **0.0** | **82.1** | **87.0** | **100.0** | **2.7 (18)** | **2.1** | 0.0/0.0 | 82.1 / 87.0 | **29.16** | 212 | 12.4 | 42 |

Mean latency 38.62 s (the honest number here: the tail runs to 136.65 s on the longest prompt, `man-10`,
2,125 prompt tokens + 1,086 generated).

Same-25 stratified slice (first 9 man / 8 help / 8 sub of the matched-50): 2B 80.8 / 90.8, 4B 87.6 / 95.4,
ultra **85.4 / 94.2** — again between the two, closer to the 4B.

Per kind (matched-50):

| Model | kind | Docs | recall all % | recall long % | invented names % | median s | ok |
|---|---|---|---|---|---|---|---|
| 2B | man / help / sub | 17/17/16 | 75.4 / 78.6 / 90.8 | 77.4 / 95.8 / 96.2 | 10.0 / 21.3 / 24.1 | 14.57 / 8.92 / 6.50 | 13/14/15 |
| 4B | man / help / sub | 17/17/16 | 75.8 / 85.9 / 92.9 | 77.8 / 100.0 / 98.1 | 0.0 / 15.6 / 0.0 | 29.07 / 20.63 / 14.91 | 17/15/15 |
| ultra | man / help / sub | 17/17/16 | 73.9 / 88.2 / 90.8 | 77.0 / 100.0 / 94.3 | 0.0 / 8.7 / 0.0 | 39.79 / 26.34 / 21.89 | 15/13/14 |

Failure classes (documents, non-exclusive): 2B `ok 42`, invented 7 docs, duplicate_fill 3, dash_dropped 1;
4B `ok 47`, invented 2, duplicate_fill 1, empty_options 1; **ultra `ok 42`, invented 3, empty_options 5**,
no duplicate fill, no truncation, no dash drop. Subcommands verified 104/104 (2B 70/70, 4B 64/64) — the
model lists more subcommands on the `man` pages that have them. Gate: drops 18 names (2B 305, 4B 114) at
no recall loss.

Where it loses: **`man-03` (the apt page, 12 candidates), `man-09` (2), `help-01` (`csrutil`, 1), `sub-03`
(1), `sub-11` (`microdnf swap`, 7) come back with `options: []`** although the window has the candidates
— 5 docs (2B 0, 4B 1); `help-06` (`tnftp`) carries 14 of the 18 invented names. The 75.4 → 73.9 man recall
is that empty-answer class; the model is not worse at reading, it is more willing to answer "none".

### 4.2 Description synth — the 53 eligible cards of the 2-R40 residue sample

Same D2-synth prompt, GBNF `DESC-jstr-7000`, 12k window, `n_predict 2500`, greedy; the 2B rows are the
2-R40 sample restricted to the same 53 ids (`ULTRA-desc.json`).

| Measure | 2B, 53 eligible | ultra, 53 eligible | change |
|---|---:|---:|---|
| valid JSON | 52 (98.1 %) | **53 (100.0 %)** | +1.9 |
| truncated at 2,500 | 1 (1.9 %) | **0** | −1.9 |
| latency median / mean / p90 (s) | 19.37 / 21.86 / — | 112.45 / 115.45 / 150.68 | ×5.8 |
| description words median (min–max) | 342 (—) | **769 (436–1,332)** | in band |
| valid outputs below 400 words | 38 of 52 | **0 of 53** | |
| valid outputs above 1,000 words | — | 5 | (flagged, not padded) |
| mean sentence support, median / mean | 0.609 / 0.612 | **0.844 / 0.835** | +0.24 / +0.22 |
| sentences supported at ≥0.8 (mean) | 0.162 | **0.693** | ×4.3 |
| cards with support ≥0.8 | — | 38 of 53 | |
| **support gate passed** (`available_words ≥ 400` ∧ support ≥ 0.5) | **44 of 53 (83.0 %)** | **53 of 53 (100 %)** | +9 cards |
| cards where ultra support < 2B support | — | **0** | |
| invented option names (cards) | 0 (0) | 9 (2: `ssh` 7, `infocmp` 2) | +9 |
| words after the 0.6 sentence gate, median | 211.5 | **731** | |

The 9 cards the 2B failed and the ultra tier passes are `kdb5_ldap_util` (0.456 → 0.862), `test`
(0.279 → 0.748), `chmem` (0.474 → 0.916), `aclocal-1.19` (invalid → 0.605), `ldapmodify` (0.486 → 0.827),
`xsubpp` (0.446 → 0.894), `networkctl` (0.477 → 0.872), `gpg-wks-client` (0.415 → 0.785), `tunelp`
(0.489 → 0.804). Support is higher on every one of the 53 — this is not a threshold artefact; the 2B
paraphrases past the document on thin pages (2-R40's own reading) and the ultra tier stops doing that.

Against the 2-R30 full-document 2B number (8.3 % sentence support) the comparison is not apples to apples
(2-R30 ran the D2-synth prompt on the 50-doc `DESC-sample` with the 2B); the comparable rows are the 2-R40
53 here. The 2-R40 all-225 2B rows (support 0.435, gate 44/225) remain the corpus-rate figure: the gate
still admits only the 53 of 225, and those are the cards to produce.

Cost for seeding: eligible 2,516 cards × 115.45 s mean = **80.7 h** (median-based 78.6 h) on this host at
the `-ncmoe 8` config; the recipe config with the raised limit ran `man-02` 1.8× faster → **~45 h**. The
53-card run took 13:04 − 11:20 = 104 min wall (median 112.45 s/card, mean 115.45 s/card).

### 4.3 Speed, memory, disk (the cost side)

| | 2B | 4B | ultra (IQ2_S + ngram Q8_0) |
|---|---|---|---|
| disk (one model) | 1.28 GB | 2.74 GB | **35.15 GB** (13.39 + 21.76) |
| GPU wired / RSS at eval | 1.64 GB RSS | 3.21 GB | **~12.1 GB wired GPU at `-ncmoe 8`, RSS 7.0–9.8 GB** |
| latency, extraction median | 9.94 s | 21.70 s | **29.16 s** (×2.9 / ×1.34) |
| gen tok/s median (extraction) | 27.1 | 13.0 | 12.4 |
| prompt tok/s median | — | — | 55.6 |
| load | 1.1 s (crate) | 0.5 s (crate) | 8.1 s (server, 35 GB mmap) |
| recipe claim 15–20 tok/s | | | **measured 14.2 probe / 12.4 median** at `-ncmoe 8`; **16.7 probe** with the wired limit raised |

With `iogpu.wired_limit_mb=13824` and the recipe as written: 16.67 gen tok/s / 180.9 prompt tok/s on the
806-token probe, `man-02` 57.2 s (1.8× faster than `-ncmoe 8`), RSS 7.7 GB, `memory_pressure` 6 % free.

### 4.4 Mechanics for an end user with 24–32 GB (the recipe, not our workaround)

1. **Files** (35.15 GB): `Qwen4-35B-A3B-GSQ-RCO-IQ2_S-00001-of-00002.gguf` (13.39 GB) and
   `ngram/Qwen4-35B-A3B-ngram-Q8_0.gguf` (21.76 GB) from
   `ISTA-DASLab/Qwen4-35B-A3B-GSQ-RCO-GGUF` (`hf download <repo> <both files> --local-dir …`; hf 1.33.0
   ignores `--include` when files are named on the command line). sha256 `d7d93422aa6c…` and
   `537fac733dd3…`. On a 24–32 GB machine the card's BF16 table (40.96 GB) is the recommended one; the
   Q8_0 table serves both and changes neither speed nor memory.
2. **Engine**: llama.cpp ≥ 1.2.0 (arch `qwen4exp`); Homebrew `llama.cpp 1.2.0` works. The Rust crate
   `llama-cpp-2 0.1.161` does not.
3. **Command** (works as written on 24–32 GB; on 16 GB only after `sudo sysctl -w iogpu.wired_limit_mb=13824`):

```bash
llama-server -m Qwen4-35B-A3B-GSQ-RCO-IQ2_S-00001-of-00002.gguf \
  --ple ngram/Qwen4-35B-A3B-ngram-Q8_0.gguf \
  -ngl 99 -np 1 -c 32768 -ctk q4_0 -ctv q4_0 --cache-ram 0 -fa on --jinja --reasoning-effort low
```

   (`--ple file` is the card's alternative to `ln -s ngram/… Qwen4-…-00002-of-00002.gguf`; the table is
   mmap'd from the SSD either way. `--reasoning-effort low|off` and `--reasoning-budget 0` only act on
   `/v1/chat/completions`; on raw `/completion` the prompt's own no-think prefix is what suppresses
   thinking.)
4. **Without sudo on 16 GB**: add `-b 512 -ub 256 -ncmoe 8 -c 16384` — 12.4 gen tok/s, the config the
   measured rows used.
5. **Do not add `--spec-type draft-mtp` for extraction** in 1.2.0 (faster but changed the answer on
   `man-02`); `-fa on` is disabled by the engine for this arch; `blk.40` (the MTP layer, 0.49 GB) is
   unused without the flag.
6. **Memory**: ~11.9 GB weights on GPU + ~1 GB BF16 token embedding in system RAM + KV (q4_0, 32k) +
   ~0.3 GB compute buffers; 24 GB is comfortable, 16 GB needs the wired limit (8.8 GB GPU at `-ncmoe 8`).

## 5. Limits

- **One host (M1 16 GB), one quantisation (IQ2_S), one n-gram table (Q8_0, the card's own benchmarks
  used BF16), one grammar (GBNF via llama-server; not llguidance), one sample per doc, greedy.** The
  extraction deltas between 80.4 and 82.1 at n=50 are inside the ±6-point per-cell noise 2-R36 records.
- **The engine is not the pinned one.** llama-cpp-2 0.1.161 cannot load `qwen4exp`; the ultra arm runs
  on Homebrew llama.cpp 1.2.0 GBNF, the same engine 2-R26 measured the 2B/4B rows on, so the comparison
  is engine-fair but the llguidance path is untested for this model.
- **The 50-doc slice is the 2-R26 matched-50** (17 man / 17 help / 16 sub), not a fresh 25/25 draw — it is
  the slice the 2B/4B numbers come from, so the rows are comparable; the 25-doc sub-slice is reported
  beside it for the 25/25 shape.
- **No runtime-set run** (2-R35 71 cases): the extraction arm already showed no gain and the synth arm
  is slow; not run.
- **Description synth is the eligible set only (53 of 225);** the 172 ineligible cards were not run — the
  gate says they must not be.
- **Thermals / desktop load**: the machine was shared with the desktop; latency is wall clock single-slot.
  The owner freed desktop memory and raised `iogpu.wired_limit_mb` to 13824 at 12:20, after the extraction
  arm and mid-way through the synth arm; the retry with the recipe config (§2.2) is a single `man-02`
  probe, not a second measurement of the arms. The two configs produce slightly different greedy outputs
  (CPU MoE summation order); the tables are the `-ncmoe 8`, wired-limit-0 arms.
- **MTP speculative decoding is not tested at task level.** It raised the probe to 24.1 tok/s but changed
  `man-02`'s answer to an empty option list; treat it as unusable in llama.cpp 1.2.0 until a task-level
  check says otherwise.
- **`--ple` vs symlink** was not compared: the whole run used `--ple` (card-documented alternative) and
  the table was mmapped either way — no `--ple`-off arm exists, so "no --ple streaming if that's what
  breaks" was not a factor here (`--ple` worked).
- **Memory freeing was partly undone by the owner** during the run (GUI processes), and the wired limit
  was raised by them; the verdict on the 16 GB limit is from the `-ncmoe 8` arm that needed neither.

## 6. Artifacts and sources

| Artifact | Content |
|---|---|
| `ULTRA-verify.json` | repo, files, sha256, licence, flags, host, memory freeing, every config attempt, probes |
| `ULTRA-Qwen4-35B-A3B-IQ2_S.jsonl` | 50 raw extraction records (prompt/output, tokens, timings, latency) |
| `ULTRA-summary.json` | scorer output: 50 / 25 / all / by-kind, pre/post gate, taxonomy |
| `ULTRA-tables.json` | the 2B/4B/ultra matched-50 and by-kind tables, same-25 slice, taxonomy |
| `ULTRA-desc.json` | 53-card description synth: 2B vs ultra, eligible-only |
| `ULTRA-desc-53.jsonl`, `ULTRA-desc-summary.json` | the 53 raw description records and the `model_residue.py` summary |
| `eval/ultra/start_ultra.sh` | the server command (config in §2.2) |
| `eval/ultra/ultra_run.py`, `ultra_score.py`, `ultra_tables.py` | extraction runner, scorer, comparison tables |
| `eval/ultra/make_desc_sample.py`, `ultra_desc_compare.py` | eligible-only sample builder, 53-card comparator |
| `data/cards/_model_sample_qwen4/` (git-ignored) | the ultra desc runs + summary |
| `~/.hermes/cache/scratch/qwen4-server-8092*.log` | server logs (load, OOM attempts, timings) |
| `~/.hermes/cache/scratch/qwen4-hindsight-before.txt` | hindsight process list before SIGSTOP |

Sources: Hugging Face API and model card for `ISTA-DASLab/Qwen4-35B-A3B-GSQ-RCO-GGUF` (2026-12-25);
`llama-server --help` and `strings libllama.1.2.0.dylib` (llama.cpp 1.2.0 build 13368); prior rounds
`2-R26`, `2-R30`, `2-R36`, `2-R40`; the owner's brief with the AI-proposed recipe
(`web-0d709be04f0cc806-pasted.txt`).
