# 2-R26 — 150-document model evaluation on the program surface: preamble ablation, cross-model arm, grammar/schema experiments (`R-PROG-7` benchmark, round 2)

| Field | Value |
|---|---|
| Item | `R-PROG-7` evidence → `2-R26` (the 150-doc round the owner asked for: "pick 150 programs … not bounded by truncation issues and artificially imposed limitations … clear results") |
| Roadmap § | `docs/3-implementation/21-codex-engine-program-surface-research.md` §3 row `R-PROG-7`, §4 protocol |
| Feeds | spec §32.7 step 5 (extractor contract), §32.8 (model ladder); Annex Q (evaluation protocol v3.2: 2B floor, caps derived from the schema's worst case, no artificial truncation, 150-program set, preamble ablation) |
| Prior | `2-R25` (60-doc set, 0.8B/2B/4B, single preamble, 6,000-char window, 700-token cap) |
| Date | 2026-12-23 |
| Status | complete (2B on all 150 × 4 preamble levels; 0.8B on 150 at P2; 4B on 50 at P2; experiments on 20 hard docs + 16 truncating docs; characterisation in `2-R27`) |
| Evidence grade | **strong for the preamble ranking and the gate** (150 docs × 4 levels = 600 runs, one grammar, greedy, single host); **moderate for absolute recall** (one host shared with desktop load, Q4_K_M, 12,000-char window, greedy only) |
| Evaluation set | `data/program-surface/EVAL-set-150.jsonl` — 150 docs, 50 `man` / 50 `help` / 50 `subcommand help`, 9 families, seed 20261224 |
| Models | `Qwen3.5-{0.8B,2B,4B}-Q4_K_M.gguf` (sha256 in `2-R25` / `data/models.json`), llama.cpp 1.2.0 build 13368, `llama-server --no-warmup`, `-ngl 99 -c 8192 -t 4 -np 1`, greedy (`temperature 0, top_k 1, seed 42`), no-think chat template |
| Artifacts | `EVAL-set-150.jsonl`, `EVAL-schema-150.{json,gbnf}`, `EVAL-schema-150-bws.gbnf`, `EVAL150-preambles.json`, `EVAL150-{0.8B,2B,4B}-*.jsonl` (raw runs), `EVAL150-scored-*.jsonl`, `EVAL150-summary.json`; scripts `~/.hermes/cache/scratch/codex-research-R1/eval150/` |

## 1. Verdict

On the 150-doc set, with a grammar whose caps come from the worst case (summary 600, **100** options, 80 subcommands, 3,500-token cap, 12,000-char window), **2B returns valid JSON on 100 % of documents at the recommended preamble (P2) with 0 % truncation, 78.3 % pooled option recall (84.9 % of the long `--` options), 99.4 % dash retention and 10.2 % invented names.** The preamble is the result of this round: **the task description is worth +31.8 points of recall and −12.7 points of invented names over the bare instruction**, while a role sentence *alone* is worse than the bare instruction (P1: 90 % valid, 39.3 % recall, 15 % truncation at the cap — the role invites the model to fill lists it cannot ground); adding the "documentation of a program distributed by default with Linux/macOS" sentence buys +0.5 recall and **+6.7 points of invented names**. So the preamble to ship is **P2, without P3's system-context sentence**.

The 10.2 % invented names are not a model-size property but **five option-less documents plus one fill event** (123 of 219 names come from 5 of the 16 docs that have no regex candidate at all; 61 from `nix edit` filling to the 100-item ceiling). A **substring gate `name ∈ document text` removes every invented name at −0.1 recall and zero measurable cost** (doc-level clean 130/150 → 146/150) — the gate is the deliverable, not the grammar. **0.8B stays out** (51.8 % recall, 75.6 % dash retention, 2.34 listed per unique name, 8 docs at the cap): the 100-item schema makes its fill *valid* instead of truncating it, which is worse than `2-R25`'s visible failure. **4B at P2 is no longer a fabricator** (5.2 % invented on the matched 50) and gives +2.6 recall / +1.7 long for 1.8× latency and 3.15 GB vs 1.67 GB RSS; the ranking 2B > 4B > 0.8B on trust is now 4B ≈ 2B on trust with 4B's edge in recall paid in latency.

Measured improvements, ranked by gain/cost: **P2 preamble** (free, +31.8 recall); **post-filter gate** (free, invented → 0); **fill flag** (`len == maxItems` or `listed/unique > 1.3`, free); **`ws` bound ≥ 8** (removes the whitespace-runaway class; bound 4 empties the lists); **chunk docs > 12k chars** (+38 recall on the 9 long docs at 4.3× latency). Rejected on measurement: two-pass name-first (2.6× latency, −12.3 recall, 89.9 % dash retention), per-doc enum grammar (−4.7 recall for the same invented→0 the gate gives free), `kind` field (+53 % latency, +69 % tokens, −6.3 recall), tighter caps (−16.5 recall), 4-slot batching (+18 % aggregate for 3.4× latency).

## 2. Method

### 2.1 The 150-document set (`EVAL-set-150.jsonl`)

Built by `build150.py` from the nine family snapshots under `data/programs/` (seed 20261224): 50 `man` pages, 50 program `help` captures, 50 `subcommand` help captures, round-robin across the nine families after a per-family shuffle (macOS 19, arch/fedora/debian/gentoo 18, ubuntu 17, nixos-minimal/opensuse 16, alpine 10), deduplicated by the sha256 of the decoded text. Each record: `id, kind, family, program, path, bytes, sha256_16, tokens_est, n_options_regex, options_regex_sample` plus `text_chars, text_source, window_chars, window_truncated`.

- **Decompression is fixed.** `2-R25` defect 1 (candidates computed on compressed bytes) is gone: every doc is decoded first (`.gz`/`.bz2`/`.xz`/`.zst`), roff overstrike collapsed, and **man pages are rendered with `mandoc -T utf8 -O width=80`** — the same text `2-R25` showed the model — before the option regex runs. 44 of the 50 man docs are stored compressed; all 50 rendered (`text_source: rendered`).
- **Non-docs are dropped.** The pool filter removes kernel-config dumps (`CONFIG_*` lines — the `busybox bbconfig` class from `2-R25` defect 3), directory listings, `stat` output, DNS replies and state dumps (`total …`, `-rw-…` listing lines, `IO Block:`, `;; ->>HEADER<<`, `sessionID=`): 40 candidates were dropped before sampling and 0 remain in the 150.
- **Shape.** `man` 569–153,152 chars (median 5,908), `help` 320–6,413 (802), `sub` 303–8,345 (878). 2,523 regex option candidates in the full texts (1,006 man / 865 help / 652 sub), 1,459 of them long (`--`). 16 docs have **zero** option candidates (9 man — `printf(3)`-style pages —, 2 help, 5 sub).
- **Window.** The model sees the first **12,000 characters** of the decoded/rendered text (context 8192 − 3,500 generation cap still fits: the longest prompt in the runs is 3,357 tokens). 9 docs are cut by the window (all man pages > 12k; the window holds 2,378 of the 2,523 candidates = **94.3 % ceiling** for any model); each record carries `window_chars` and `window_truncated`.

### 2.2 Schema and grammar (`EVAL-schema-150.json` / `.gbnf`)

Same three fields as `2-R25`, with caps derived from the worst case of the grammar instead of hand-tightened: `summary` ≤ 600 chars, `options` ≤ 100 items of `{"name"}` with the name ≤ 48 chars, `subcommands` ≤ 80 strings of ≤ 48 chars. Worst case ≈ 11.1k output chars ≈ **3,500 tokens** → `n_predict = 3500`. The grammar allows **empty arrays**, so a model that finds nothing can stop immediately; the caps are ceilings, not targets. `max_tokens` therefore never binds a legitimate answer: of the 800 ablation and cross-model runs, truncation at the cap occurred only where the model looped (2B: P0 2 docs, P1 15 docs; 0.8B: 8 docs) and those loops are audited in §5.7. A bounded-whitespace variant `EVAL-schema-150-bws.gbnf` (`ws ::= [ \t\n]{0,4}`) is tested in §5 (e).

### 2.3 Preamble ablation (`EVAL150-preambles.json`)

Four cumulative levels, each one string with a `<<DOC>>` placeholder; the text before the placeholder is the **system** turn, the document (`Program: <name>\n\n` + first 12,000 chars) is the **user** turn, and the assistant turn opens with the `2-R21`/`2-R25` no-think prefix. Nothing else differs between levels.

| Level | Content |
|---|---|
| **P0 none** | `Extract the options from this documentation into the JSON schema.` |
| **P1 role** | P0 + `You are a principal-level computer systems engineer and principal researcher. You inspect program documentation and extract what it reveals.` |
| **P2 role+task** | P1 + the task description: three fields, `summary` ≤ 600 chars; `options` each by its exact printed name, leading dashes kept; `subcommands` copied exactly; "Do not invent: use only names that appear in the text"; "Copy names verbatim, including dashes"; "Output only the JSON". |
| **P3 role+task+system** | P2 + `This is documentation of a program distributed by default with a Linux (or macOS) system; the manual page or help text follows. Output only the JSON.` |

The full texts are in `EVAL150-preambles.json`. 600 runs: 150 docs × 4 levels, 2B, sequential, one model resident.

### 2.4 Scoring (identical to `2-R25` §2.3)

Candidates = option-like tokens of the decoded/rendered **full** text (`OPT_RE = (?<![-\w])(--[A-Za-z0-9][-A-Za-z0-9_]*|-[A-Za-z])(?![-\w])`). Per document: **valid JSON** (`json.loads`; the GBNF makes this structural), **truncated** (`finish_reason == length` at the cap), **recall (all / long)** pooled over the set (a returned name is split into option tokens first, so `-a, --all` counts for both; a `--` candidate is "long"), **dash retention** (share of returned option tokens still starting with a dash), **invented** = returned option tokens that are not a substring of the window the model saw (case-sensitive), **extra over regex** = verified tokens the regex does not produce, **latency** = wall seconds per `/completion`. Macro recall (mean of per-doc recall) is reported beside pooled. Raw runs carry option-level token/name counts, timings (`prompt_per_second`, `predicted_per_second`), `tokens_evaluated`, `tokens_predicted`, `window_chars`.

**Failure taxonomy** (per document, non-exclusive, `score_lib.taxonomy`): `ok` (no class), `truncated_cap`, `invalid_json`, `error`, `duplicate_fill` (listed ÷ unique names > 1.3), `repetition_names` (compound-repeat names or a name > 60 chars), `invented_names` (> 0), `dash_dropped` (> 0), `empty_options` (valid but no options on a doc that has candidates).

**Data-tree churn during the run.** At 17:39 the NixOS snapshot directory was renamed and split (`nixos-26.11` → `nixos-minimal-26.11` + `nixos-system-26.11`) by a concurrent job, which broke 16 of the 150 paths mid-run. The 16 records were remapped to `nixos-minimal-26.11` (the same content: all 16 decoded-text sha256_16 values match) and **all 150 decoded texts were pinned** to `EVAL150-texts-snapshot.jsonl`, so the runs and the scoring no longer depend on the moving tree. The set's `family` for those 16 is `nixos-minimal-26.11-arm64-2026-12-23`; the set is still 9 families.

## 3. Preamble ablation — 2B, 150 docs × 4 levels

Conditions: `Qwen3.5-2B-Q4_K_M`, greedy, `EVAL-schema-150.gbnf`, `n_predict 3500`, 12,000-char window, one slot, host M1 16 GB.

### 3.1 Headline per level (all 150 docs)

| Run | Docs | valid % | trunc % | recall all % | recall long % | dash % | invented names % | invented tokens % | median s | gen tok med |
|---|---|---|---|---|---|---|---|---|---|---|
| 2B P0 none | 150 | 98.7 | 1.3 | 46.5 | 48.5 | 97.3 | 22.9 | 25.0 | 8.91 | 246 |
| 2B P1 role | 150 | 90.0 | 10.0 | 39.3 | 39.3 | 96.0 | 23.5 | 26.7 | 10.48 | 290 |
| 2B P2 role+task | 150 | 100.0 | 0.0 | 78.3 | 84.9 | 99.4 | 10.2 | 8.8 | 8.14 | 203 |
| 2B P3 role+task+system | 150 | 100.0 | 0.0 | 78.8 | 85.3 | 99.7 | 16.9 | 14.6 | 7.42 | 218 |

Δ against P0 (points):

| Level | Δvalid | Δtrunc | Δrecall all | Δrecall long | Δdash | Δinvented names | Δmedian s |
|---|---|---|---|---|---|---|---|
| P1 − P0 | −8.7 | +8.7 | −7.2 | −9.2 | −1.3 | +0.6 | +1.6 |
| P2 − P0 | +1.3 | −1.3 | **+31.8** | **+36.4** | +2.1 | −12.7 | −0.8 |
| P3 − P0 | +1.3 | −1.3 | +32.3 | +36.8 | +2.4 | −6.0 | −1.5 |

Δ against P2 (what P3 adds): recall +0.5 all / +0.4 long, invented names **+6.7 points**, truncation 0 → 0.

### 3.2 Per document kind

| Run | Kind | Docs | valid % | trunc % | recall all % | recall long % | dash % | invented names % | median s | gen tok med |
|---|---|---|---|---|---|---|---|---|---|---|
| P0 | man | 50 | 98.0 | 2.0 | 39.2 | 39.2 | 99.7 | 39.3 | 13.64 | 328 |
| P0 | help | 50 | 98.0 | 2.0 | 50.9 | 56.1 | 97.2 | 16.7 | 8.65 | 250 |
| P0 | sub | 50 | 100.0 | 0.0 | 52.1 | 52.4 | 94.3 | 11.1 | 6.29 | 173 |
| P1 | man | 50 | 90.0 | 10.0 | 34.2 | 32.1 | 99.9 | 29.3 | 14.11 | 367 |
| P1 | help | 50 | 86.0 | 14.0 | 41.4 | 43.4 | 87.5 | 16.0 | 9.23 | 295 |
| P1 | sub | 50 | 94.0 | 6.0 | 44.5 | 44.0 | 99.4 | 21.9 | 8.44 | 234 |
| P2 | man | 50 | 100.0 | 0.0 | 69.7 | 70.8 | 98.6 | 12.6 | 11.25 | 228 |
| P2 | help | 50 | 100.0 | 0.0 | 78.6 | 89.8 | 100.0 | 7.5 | 7.73 | 221 |
| P2 | sub | 50 | 100.0 | 0.0 | 91.1 | 96.8 | 100.0 | 10.3 | 5.20 | 158 |
| P3 | man | 50 | 100.0 | 0.0 | 72.1 | 75.7 | 99.3 | 21.0 | 10.16 | 228 |
| P3 | help | 50 | 100.0 | 0.0 | 78.6 | 85.7 | 100.0 | 17.0 | 7.19 | 233 |
| P3 | sub | 50 | 100.0 | 0.0 | 89.4 | 96.4 | 100.0 | 10.4 | 5.31 | 163 |

### 3.3 Failure classes per level (documents, non-exclusive)

| Run | ok | truncated_cap | invalid_json | duplicate_fill | repetition_names | invented_names | dash_dropped |
|---|---|---|---|---|---|---|---|
| P0 | 74 | 2 | 2 | 18 | 4 | 53 | 10 |
| P1 | 61 | 15 | 15 | 24 | 6 | 60 | 3 |
| P2 | 130 | 0 | 0 | 9 | 0 | 15 | 4 |
| P3 | 126 | 0 | 0 | 9 | 0 | 17 | 3 |

### 3.4 Reading

1. **The task description is the load-bearing part, and it is not the role.** P2 − P0 = +31.8 points of pooled recall (+36.4 long), −12.7 points of invented names, +1.3 validity, −0.8 s. P1 − P0 = **−7.2 recall, −8.7 validity** — the role sentence alone makes the model *worse*: it does not know what to list, so it invents generic flags and fills the array. Role does not help; the field list + "copy verbatim" + "do not invent" + "output only the JSON" does.
2. **Validity at both P0 and P1 failures is a termination problem, not a decoding problem.** All 2 invalid P0 records and all 15 invalid P1 records are `finish_reason == length` at 3,500 tokens (the GBNF never emits malformed JSON). Of P1's 15, 7 are a **whitespace runaway** — the model indents with tabs until the cap because `ws ::= [ \t\n]*` is unbounded — and 8 are duplicate fill; P0's 2 are duplicate fill (`preconv, preconv, preconv …`). §5 (e) shows that bounding `ws` removes the whitespace class (and that a 4-character bound also empties the lists).
3. **The system-context sentence (P3) buys nothing and costs invention.** +0.5 recall for +6.7 points of invented names: `help-00` (`xzdiff`, a 353-char help with no options) returns 100 invented options, `man-22` returns 89 invented compounds (`re2c:yyfill:enable=1`) — both are fill-to-100 events that P2 avoids on those docs. Removing the sentence is the cheapest improvement in this round.
4. **Invented names concentrate in a few documents, all of them option-less or very short.** At P2, 219 invented names across 15 of 150 docs: the 16 option-less docs contribute 125 of them (5 of those docs alone 123: `man-46` 38, `help-00`/`xzdiff` 37, `man-12` 19, `man-44` 17, `man-13` 12) and one fill event (`sub-13`, `nix edit` filling to 100 with `--expr-from-file name path`-style compounds) contributes 61. At P3 the option-less docs contribute 194 of 386. This is the 4B `flock(2)` reflex from `2-R25`, now visible at 2B with a 100-item ceiling.
5. **Long options are recalled better than short ones at every level** (P2 84.9 vs 78.3 pooled), and subcommand help is recalled best (91.1 % P2) — the same shape as `2-R25`.
6. **Latency is not the constraint at this schema.** Median 7.4–10.5 s/doc, 8.14 s at P2; P2 is 0.8 s *faster* than P0 because it stops instead of filling; P3 is faster still (7.42 s) because it fills with compounds instead of enumerating properly.

## 4. Cross-model arm at P2 (role + task)

Conditions as §3, P2 preamble only: 0.8B and 2B on all 150 docs, 4B on **50** docs matched by id (`man/help-00…16`, `sub-00…15` — the 4B run is slower, 18 s/doc). The matched-50 rows are the like-for-like comparison; each model's row is recomputed on exactly those 50 ids.

| Run | Docs | valid % | trunc % | recall all % | recall long % | dash % | invented names % | invented tokens % | median s | gen tok med |
|---|---|---|---|---|---|---|---|---|---|---|
| 0.8B P2 | 150 | 94.7 | 5.3 | 51.8 | 60.2 | 75.6 | 9.8 | 9.4 | 5.34 | 291 |
| 2B P2 | 150 | 100.0 | 0.0 | 78.3 | 84.9 | 99.4 | 10.2 | 8.8 | 8.14 | 203 |
| 4B P2 | 50 | 100.0 | 0.0 | 83.0 | 88.7 | 100.0 | 5.2 | 2.7 | 18.23 | 252 |
| 0.8B P2 matched-50 | 50 | 98.0 | 2.0 | 50.6 | 59.1 | 83.6 | 6.2 | 5.6 | 6.75 | 432 |
| **2B P2 matched-50** | 50 | 100.0 | 0.0 | 80.4 | 87.0 | 99.9 | 17.7 | 15.2 | 9.95 | 244 |
| **4B P2 matched-50** | 50 | 100.0 | 0.0 | 83.0 | 88.7 | 100.0 | 5.2 | 2.7 | 18.23 | 252 |

| Run | ok | truncated_cap | duplicate_fill | repetition | invented_names | dash_dropped |
|---|---|---|---|---|---|---|
| 0.8B P2 | 63 | 8 | 32 | 1 | 28 | 54 |
| 2B P2 | 130 | 0 | 9 | 0 | 15 | 4 |
| 4B P2 (50) | 47 | 0 | 0 | 0 | 2 | 0 |

**Reading.**

1. **0.8B stays unusable for option names.** It is valid 94.7 % of the time only because the 100-item schema *legalises* the fill that used to truncate at 700 tokens: it pads arrays with 2.34 listed entries per unique name (32 docs), drops the leading dash on 486 of 1,994 returned tokens (dash retention 75.6 %, 54 docs), invents `NUMFMT(2)…NUMFMT(99)` on a `printf(3)`-style page (99 names on `man-23`), and still hits the 3,500-token cap on 8 docs. Recall 51.8 % all / 60.2 % long. Nothing about the 150-doc, 12k-window, 3,500-cap setup rescues it.
2. **4B is now a clean, small improvement over 2B, not a fabricator.** On the matched 50: +2.6 recall all (+1.7 long), 100 % dash retention, 0 truncation, 5.2 % invented names against 2B's 17.7 %, at **1.8× the latency** (18.2 s vs 10.0 s median) and 4× the memory (§`2-R27`). 2B's 17.7 % on this subset is five option-less docs (its `man` / `printf(3)`-style pages, `xzdiff`) plus one fill (`sub-13`); 4B's 5.2 % is two short help captures (`help-00`, `help-06`) where it adds a `--help`/`--version` reflex. Memory: 1.67 GB RSS (2B), 3.15 GB (4B), 0.82 GB (0.8B) at `-c 8192 -np 1` (`2-R27` §5).
3. **The ranking is unchanged from `2-R25` in order and in reason** — 2B is the floor, 0.8B is out — but the 4B verdict changes: with the P2 preamble and this schema 4B no longer fabricates option tables wholesale (35 invented names in 2 docs vs 111 in the 30-doc `2-R25` arm), so the closed-world gate is still required at every size but 4B is no longer the worst offender. If the engine can afford 1.8× latency for +2.6 points of recall it may run 4B; the gate is what decides trust, not the size.
4. **Against `2-R25`** (different set, so indicative only): 2B recall is flat (78.3 / 84.9 vs 78.3 / 81.2) with a 2× window and a larger cap; 2B invented is up (10.2 % vs 3.9 %) because the 150-doc set deliberately includes 16 option-less docs and the 100-item ceiling lets a fill be "valid"; 0.8B is up on validity (94.7 vs 61.7) and recall (51.8 / 60.2 vs 41.5 / 41.4) for the same reason (fills no longer truncate); 4B recall is down (88.7 vs 96.6 on a different, harder 50) and invented is down (5.2 vs 26.4). The single stable finding across both rounds: **the preamble and the ceiling decide validity and invention; the model size decides recall.**

## 5. Grammar / schema experiments (2B, P2)

Subset: `exp20.json` — the 20 highest-candidate-count docs per kind plus one low-count doc per kind (`man-22/16/10/02/29/40/00`, `help-36/25/27/03/45/49/00`, `sub-37/45/30/13/10/02`; 1,031 regex candidates, 290,971 chars). They are deliberately hard docs; the baseline on them is the P2 run restricted to the same 20 ids (100 % valid, 69.7 % recall all / 76.5 % long, 12.9 % invented, 21.69 s median, 591 generated tokens median). Every comparison below is on the same 20 ids.

| Experiment | Docs | valid % | recall all % | recall long % | invented names % | invented tokens % | median s | gen tok med |
|---|---|---|---|---|---|---|---|---|
| **P2 baseline** (same 20 docs) | 20 | 100.0 | 69.7 | 76.5 | 12.9 | 11.4 | 21.69 | 591 |
| (a1) closed-world **enum grammar** — `name` ∈ doc candidate list | 20 | 100.0 | 65.0 | 71.7 | 0.1 | 0.1 | 19.35 | 573 |
| (a2) closed-world **post-filter gate** — drop names not in the window (applied to the baseline output) | 20 | 100.0 | 69.7 | 76.5 | **0.0** | 0.0 | 21.69 | 591 |
| (b) **two-pass** — pass 1 names only (1,000-token cap), pass 2 `kind` per name with the name enum = pass 1 list (2,500-token cap) | 20 | 100.0 | 57.4 | 63.0 | 1.2 | 1.2 | 39.57 | 1,005 (261 + 769) |
| (c1) **schema + required `kind`** enum `flag\|arg\|optarg` (same bounds) | 20 | 100.0 | 63.4 | 69.8 | 0.9 | 0.9 | 33.30 | 999 |
| (c2) **tighter schema** — `kind` + summary 300, options 40 × 32, subcommands 40 × 32 | 20 | 100.0 | 53.2 | 58.7 | 1.1 | 1.1 | 32.11 | 908 |
| (d) **chunking** — 9 docs > 12k chars, 6,000-char chunks unioned (× the 9-doc baseline) | 9 | 100.0 | 86.1 | 97.8 | 19.3* | 19.3* | 88.38 | 2385 |
| └ same 9 docs: P2 baseline (12k window) | 9 | 100.0 | 47.9 | 45.6 | 9.2 | 8.0 | 20.35 | 462 |
| (e) **bounded `ws`** — `[ \t\n]{0,4}` on 16 docs that truncated at P0/P1 | 16 | 100.0 | 0.0 | — | — | — | 4.15 | 84 |
| └ same grammar `{0,8}` on 4 of those docs (run stopped after 4 of 6) | 4 | 100.0 | — (1 completed with 100 options, 1 short, 2 at the cap) | — | — | — | — | — |

\* (d) verified against the concatenation of the chunks it saw (up to 36k chars) rather than the 12k window, so it is comparable to the baseline's 9.2 % only in kind, not in reference text.

**Reading.**

1. **The gate (a2) dominates every generation-side fix.** Dropping returned names whose tokens are not in the window removes all 12.9 % invented names on the 20 docs (and 10.2 % → 0.0 % on all 150) at **−0.1 recall** and **zero latency/tokens** (measured on the 150: recall 78.3 → 78.2, doc-level `ok` 130 → 146). 868 names dropped from the 2B P2 output = 219 invented + 649 duplicates. This is what §32.7 step 5 should say, with the gate applied to the **full** document, not the window.
2. **Two passes (b) is the most expensive experiment and loses on every axis.** With caps that let each pass finish (the first attempt at 700/1,200 tokens produced 5 truncated, invalid pass-2 answers — an artefact of the caps, not of the method, so it was re-run at 1,000/2,500): valid 100 %, but recall 57.4 / 63.0 (−12.3 / −13.5 against the single pass), **dash retention 89.9 %** (pass 1 emits names without dashes and pass 2 must copy them), 2.6× the latency (39.6 s vs 21.7 s) and 70 % more tokens (1,005 vs 591). Splitting the task does not help at 2B: the single call with the gate is strictly better.
3. **The enum grammar (a1) buys the same invented → ≈0 but pays 4.7 points of recall** (65.0 vs 69.7; long 71.7 vs 76.5) — it cannot emit combined forms (`-a, --all`, `-F FMT, --format FMT`), argument-taking forms, or any option the regex missed — and it was 11 % *faster* (19.35 vs 21.69 s, 573 vs 591 tokens) because the alternation stops the model from inventing. Its cost is the per-doc grammar (0.5–1.6 KB) and the loss of the extras. Use it only when the candidate list is small and names must be exact.
4. **`kind` (c1) suppresses invention by itself** (0.9 % vs 12.9 %) but costs **+53 % latency and +69 % generated tokens** (33.3 s, 999 tokens vs 21.7 s, 591) and −6.3 recall: the model assigns a kind to every item, and on the option-less docs it now emits almost nothing instead of a generic list. It is the schema change to make **only if** the `kind` field is wanted; the gate gives the same invented → 0 for free.
5. **Tighter bounds (c2) cost recall, not just tokens.** Capping options at 40 drops recall to 53.2 (from 69.7) — the hard docs have 50–93 candidates and the cap truncates legitimate lists. The worst-case-derived cap (100) is the right choice; a ceiling is a safety net, but "listed = 100" must be flagged as a fill, not read as a complete list.
6. **Chunking (d) is the only lever that moves recall on long docs** — 86.1 / 97.8 against 47.9 / 45.6, because the 12k window only holds 59.6 % of those 9 docs' candidates — at **4.3× the latency** (88.4 s vs 20.4 s) and with invented 19.3 % (needs the gate). Only 9 of 150 docs (6 %) exceed 12k chars, so the cost lands on the long tail of man pages.
7. **Bounding `ws` is not a free fix.** `ws ::= [ \t\n]{0,4}` removes the whitespace-runaway class (no truncation on 16/16) but the model then closes both arrays empty on **all 16** docs (0 options, 84 generated tokens) — a 4-character bound starves its pretty-printer. At `{0,8}` content returns (one of the four runs completed with 100 options) but two still fill to the cap. Report it as a safety net for the whitespace class only, at bound ≥ 8, and never as a substitute for the task description.
8. **Truncation at the cap is a model loop, not a schema limit.** Doubling `n_predict` from 3,500 to 7,000 at `-c 16384` (`cap7k.jsonl`) on two of the truncating docs: `man-06` at P1 (whitespace runaway) ran to 7,000 tokens and still hit the cap (226 s); `man-31` at P0 (duplicate fill) closed at **3,511 tokens** with 100 items — 11 tokens above the old cap, and still a 100-entry fill. So a doubled cap rescues the marginally-over fill (with an unusable answer) but not the whitespace loop; the cap is a guard rail, and the fix is the preamble (P2) plus the bounded `ws`, not a bigger cap.

## 6. Improvement proposals, ranked by measured gain / cost

| # | Change | Measured gain | Measured cost | Where |
|---|---|---|---|---|
| 1 | **Preamble = P2** (role + task description: field list, exact names, keep dashes, do not invent, JSON only). Drop P1's role-only form and P3's "distributed by default with a Linux (or macOS) system" sentence. | +31.8 recall / +36.4 long / −12.7 invented / +1.3 valid vs P0; dropping P3's sentence removes a further +6.7 invented at no recall loss | none (P2 is faster than P0: 8.14 s vs 8.91 s) | §3 |
| 2 | **Closed-world post-filter gate** `name ∈ window text` (full document in the real pipeline), token-wise, applied to `options` and `subcommands` | invented 10.2 → 0.0 % (2B, 150 docs), 5.2 → 0.0 (4B), 9.8 → 0.0 (0.8B); doc-level `ok` 130 → 146 | recall −0.1; 0 ms, 0 tokens | §5 (a2) |
| 3 | **Flag fills**: treat `len(options) == maxItems` (100) or `listed/unique > 1.3` as a failed extraction, not a result | catches 9 fills at P2, 24 at P1, 32 at 0.8B | 0 ms; a counter in the scorer | §3.3, §4 |
| 4 | **Grammar safety net**: `ws ::= [ \t\n]{0,8}` | removes the whitespace-runaway class (7 of P1's 15 truncations) | bound 4 collapses the lists to empty; use ≥ 8 only | §5 (e) |
| 5 | **Chunk docs > 12k chars** into 6k chunks, union, gate | recall 47.9 → 86.1 on the 9 long docs (+38.2), long 45.6 → 97.8 | 4.3× latency (88 s vs 20 s), invented 19.3 % before the gate | §5 (d) |
| 6 | **Schema `kind` enum** only if a `kind` field is wanted | invented 0.9 % without the gate | +53 % latency, +69 % tokens, −6.3 recall | §5 (c1) |
| 7 | **Per-doc enum grammar** for short candidate lists only | invented 0.1 %, −11 % latency | −4.7 recall, per-doc grammar build | §5 (a1) |
| 8 | **Do not add model size for trust; 4B only for recall** | 4B +2.6 recall / +1.7 long on matched 50 | 1.8× latency, 3.15 GB vs 1.67 GB RSS | §4 |
| — | **Do not split into two passes** (names, then attributes) | none (invented 1.2 % *with* enum, recall −12.3) | 2.6× latency, 2× calls, dash 89.9 % | §5 (b) |

## 7. Limits

- **One host, shared.** M1 16 GB, macOS 27.3.1, desktop load present during the runs (WindowServer, Spotlight, wallpaper); load average 3.4–8.3. Latencies are wall-clock of a single `/completion` on a single slot with `cache_prompt: false`; absolute numbers are host-specific, the deltas are within-run.
- **One quantisation, one sampler.** Q4_K_M, greedy (`temp 0, top_k 1, seed 42`), no repetition penalty, one run per document (the tail is not measured). A repetition penalty would change the fill behaviour and is a separate experiment.
- **Window and ceiling.** 12,000-char window (9 docs cut; 94.3 % candidate ceiling); the first 12k chars of a man page are often not the OPTIONS section, which is why 9 long docs sit at 45.6 % long recall. Recall is scored against the full document, so window-cut docs cap the model.
- **Set composition.** 16 of 150 docs have zero regex candidates (9 man, 2 help, 5 sub); they are deliberate — they are where invention shows (125 of the 219 invented names at P2; 16 have 0 invented) — but they make the invented-% figures set-dependent. `help-00` (`xzdiff`, 353 chars) is the smallest "doc"; `man-22` is a 153k-char page. 50 docs per kind is still small for per-kind deltas (±5 points).
- **Family churn mid-run.** The NixOS snapshot was split/renamed while the 2B P2 run was in flight; 16 records were remapped to `nixos-minimal-26.11` (content identical, sha256_16 verified) and the 150 texts were pinned. Later changes to `data/programs/` cannot affect the artifacts.
- **Scoring is lexical.** `invented` = absence from the text the model saw, not semantic wrongness; a true option missed by the regex is counted as "extra", not as recall. Subcommands have no deterministic ground truth (only "occurs in the window").
- **Experiments run on hard docs.** The 20-doc subset is the top-candidate tail, not a random sample; the gate and enum numbers on all 150 are in §4/§5 where measured (gate only).
- **4B is a 50-doc arm**; its rows are not comparable to the 150-doc rows without the matched-50 table.

## 8. Artifacts and sources

| Artifact | Content |
|---|---|
| `data/program-surface/EVAL-set-150.jsonl` | the 150-doc set (50 man / 50 help / 50 sub, 9 families, seed 20261224; decompressed + rendered man, candidates on rendered text) |
| `data/program-surface/EVAL-schema-150.json`, `.gbnf` | the worst-case-derived schema (summary ≤ 600, options ≤ 100 × 48, subcommands ≤ 80 × 48) and its grammar |
| `data/program-surface/EVAL-schema-150-bws.gbnf`, `-bws8.gbnf` | bounded-whitespace variants (`ws` ≤ 4 / ≤ 8) |
| `data/program-surface/EVAL150-preambles.json` | the P0–P3 preamble texts, split at `<<DOC>>` into system text + document |
| `data/program-surface/EVAL150-texts-snapshot.jsonl` | the 150 decoded/rendered texts pinned at build time (id, path, text_source, sha256_16) — the runs and scoring read from this snapshot, so later changes to `data/programs/` cannot alter them |
| `data/program-surface/EVAL150-{0.8B,2B,4B}-*.jsonl` | raw runs (150 × 4 for 2B, 150 for 0.8B P2, 50 for 4B P2) |
| `data/program-surface/EVAL150-2B-{aenum,btwopass,ckind,ctight,dchunk,bwsP1,bws8P1}.jsonl`, `EVAL150-2B-p2gate.jsonl` | experiment runs |
| `data/program-surface/EVAL150-scored-*.jsonl` | per-doc scored rows (hits, hits_long, invented, nodash, timings, failure classes) |
| `data/program-surface/EVAL150-summary.json` | per-run `all`, `by_kind`, failure-class counts |
| scripts | `~/.hermes/cache/scratch/codex-research-R1/eval150/`: `e150_common.py` (decode/render/snapshot), `build150.py`, `run150.py`, `score_lib.py`, `score150.py`, `report_tables.py`, `exp_*.py`, `char_*.py` + `char_all.sh`, `cap_check.py`, `extra_analysis.py` |
| characterisation | `2-R27` (host probes, prompt/gen throughput, memory, ctx, batching, determinism, failure modes) |

