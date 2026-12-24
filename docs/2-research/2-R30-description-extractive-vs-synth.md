# 2-R30 — The description field three ways: extractive floor, 2B synth, extract+compress (hook `D-description`, step D)

| Field | Value |
|---|---|
| Item | extraction-pipeline deep dive, step D (`2-R30`, hook `D-description`); sits under protocol `22` (dataset), `23` §2.3–§2.4, §7 Q1–Q2, NFR81 (sequential) |
| Feeds | `23` §2.3 (`description` extractive floor, 400–1000 words), §2.4 (`description_synth`, sentence-support gate), §7 Q1 (length rule), §7 Q2 (ship both always?) |
| Prior | `2-R26` (150-doc eval, P2 preamble), `2-R27` (2B characterisation), `2-R28` (source yield), `2-R29` (C-consensus), `23` (program-card protocol) |
| Date | 2026-12-24 |
| Status | complete — 50-doc sample, deterministic floor + expanded extractive, 50 synth runs, 32 compress runs (18 skipped), 20 judge ratings, 12 explicit-target probe runs, 6 grammar-cap probes; sequential, one model resident; no network |
| Model / runtime | `Qwen3.5-2B-Q4_K_M.gguf` (1.28 GB), llama.cpp 1.2.0 (build 13368), `llama-server -ngl 99 -c 8192 -t 4 -np 1 --no-warmup`, greedy (`temperature 0, top_k 1, seed 42`), no-think template, window 12,000 chars, `n_predict` 2500 |
| Artifacts | `DESC-sample.json`, `DESC-extractive.json`, `DESC-score.json`, `DESC-gate.json`, `DESC-length-rule.json`, `DESC-judge.json`, `DESC-synth-target.json`, `DESC-grammar-probe.json` in `docs/2-research/data/program-surface/`; scripts `desc_lib.py`, `desc_build.py`, `desc_extract.py`, `desc_run.py`, `desc_score.py`, `desc_gate.py`, `desc_rule.py`, `desc_judge.py` in `docs/3-implementation/dataset-harness/`; raw runs `~/.hermes/cache/scratch/desc-probe/runs/{synth,compress,judge,synth_target}.jsonl` |

## 1. Verdict

**The 400–1000 word `description` of protocol `23` §2.3 is not reachable by the field's own literal floor, and no method reaches it on more than a fifth of the documents — the band has to become a ceiling, not a quota.** On the 50-doc sample the literal floor (man: NAME line + first 1–3 DESCRIPTION prose paragraphs; help: first prose paragraph after the usage block) reaches **0/50 in the band**: median **27 words** (p90 106, max 175), 18/50 under 20 words, option-name coverage **7.8 %**, both an input and an output statement on **5/50**. A deterministic **expanded extractive** selector in the §2.3 section order fixes the coverage (**89.2 %** of documented option names, 100 % on the 29 normal docs, 52 % on the long ones), is span-exact by construction (100 % verbatim), and reaches the band on **11/50** — the other **39/50 documents do not hold 400 words of eligible material** (available words median 167; 41/50 below the rule's target), so no method, extractive or generative, can fill 400 words from them. **2B synth** (P2-style, "400 to 1000 words") is 50/50 valid JSON, 0 truncated, fluent (judge 4.67/5), median **276 words**, **11.8 s**, 349 generated tokens, states inputs and outputs on 46/50 — but covers **35 %** of option names and only **8.3 %** of its sentences pass a ≥0.8 lexical support check (mean support 43.4 %); the §2.4 gate leaves a **median of 0 words** and empties 33/50 documents, and on the 11 thin documents support is **0.0 %** while the model asserts input/output behaviour on **11/11**. **Extract+compress** is the worst arm: 10/32 runs loop to the 2,500-token cap (invalid, 71 s each), valid outputs hold 4 % of options and 1.5 % support. **Recommendation: `description` ships as the expanded deterministic extractive, filled to `min(target, available_words)` and flagged `short_of_target` when the documentation runs out; `description_synth` exists on every card (owner answer to §7 Q2, 2026-12-24) but is populated only where it is grounded — behind a field-level gate and only where the document has material (available ≥ 400 words and mean sentence support ≥ 0.5 → 10/50 docs, none of them thin), `null` elsewhere; the extract+compress route is dropped.**

## 2. Method

### 2.1 Sample (`DESC-sample.json`)

Built by `desc_build.py` from the nine family snapshots under `data/programs/`, seed 20261224: **20 man + 20 help + 10 sub**, round-robin across the nine families inside each bucket, deduplicated by decoded-text sha256, no program repeated within a kind. Pools: man = `man1/man1p/man8/man8p` only (program manuals; syscall/format pages excluded), rendered with `mandoc -T utf8 -O width=80`; help = `*/help/*.out|*.err` passing the 2-R26 help-like filter; sub = `*/sub/*/*.out`. Non-docs (kernel-config dumps, listings, man pages captured as help) dropped. Overstrike collapsed (bold `X\bX`, underline `_\bX`). Quotas: man 5 thin (< 800 chars) + 5 long (> 12,000) + 10 normal; help 4 thin (< 600) + 3 long + 13 normal; sub 2 thin + 0 long + 8 normal (only one sub capture exceeds 12k and it is a rendered man page, rejected). Result: **11 thin, 8 long, 31 normal**; families 2–10 docs each; 8 documents truncated by the 12,000-char window; 18/20 man pages have a DESCRIPTION; 9/50 documents have no option-like token. Texts are pinned (up to 30,000 chars, `text_chars` holds the full length).

### 2.2 The arms

| Arm | Rule | Output |
|---|---|---|
| **floor** | man: NAME line + first 1–3 prose paragraphs of DESCRIPTION (prose = not an option entry, not a lead-in ending `:`, not a heading, ≥ 4 words; stop at ≥ 150 words). help: first prose paragraph after the usage block (or before it), then up to 3 (a `Usage:` paragraph's prose lines count, synopsis lines do not). | `description_extracted` with `sentences[{text, span{start,end,unit}, span_exact}]` |
| **expanded** (a+) | protocol `23` §2.3 order: NAME + DESCRIPTION paragraphs, OPTIONS, ENVIRONMENT, FILES, EXIT STATUS, NOTES, EXAMPLES, OPERANDS/COMMANDS/ARGUMENTS/DIAGNOSTICS/RETURN VALUE (help: pre-usage prose + everything after the usage block); paragraphs added until the per-doc target; never > 1000 words | same sentence/span form |
| **synth** (b) | P2-style preamble: role + task ("one JSON object, `description`, 400 to 1000 words … say what the program is and does, what it takes as input, what it produces as output, and its options and modes of operation. Use only facts stated in the text. Do not invent … Do not use marketing language."); user = `Program: <name>` + first 12,000 chars; grammar `{"description": char{0,7000}}`, bounded ws `{0,8}`, `n_predict` 2500 | 50 runs, `DESC-score.json` |
| **compress** (c) | same grammar; prompt carries only the **floor** text ("use only facts contained in the extract"); run where the floor has ≥ 20 words (32 docs), skipped for 18 | 32 runs, 10 loops, `DESC-score.json` |

A separate 12-doc probe (`DESC-synth-target.json`) repeats **synth** with the per-doc target stated in the prompt ("about N words (at least N−100)"). A grammar probe (`DESC-grammar-probe.json`) tested the `char{0,N}` cap.

Length rule (provisional, from §7 Q1): `c = 0.6·min(1, window_chars/12000) + 0.4·min(1, n_options/40)`, `target_words = clamp(round100(400 + 600·c), 400, 1000)`; `available_words` = words in all eligible material (unfilled).

### 2.3 Scoring (definitions fixed before the numbers)

- **Valid / truncated**: `json.loads` of the grammar output; `finish_reason == length` at the 2,500-token cap.
- **Support**: sentence-split the output; content tokens = lowercased words ≥ 4 chars minus stopwords; a token is supported if it is in the document's lowercased token set (strict) or a stem variant of one (loose); sentence supported at ≥ 0.8 (`DESC-gate.json` repeats at 0.7/0.6/0.5). "Document" = the pinned text of §2.1 (not only the window). `words_after_support_gate` = words of sentences at ≥ 0.8.
- **Invented options**: option-like tokens in the output that are neither in the doc's option set nor a substring of the doc text (closed world, as 2-R26). **Invented numbers**: numeric tokens (≥ 2 chars) not a substring of the doc text.
- **Option coverage**: |option-like tokens in the output ∩ doc option names| / |doc option names|, over the 41 documents with options; reported by bucket because thin docs have 0–5 names.
- **Input/output statements**: share of documents whose output has ≥ 1 sentence matching a fixed input regex ("reads/input/stdin/accepts/takes/argument/operand/given/supplied") and an output regex ("writes/output/stdout/prints/displays/produces/emits/generates/returns/reports").
- **Fluency**: heuristic (mean sentence length, repeated 5-gram rate) over all 50; plus a 1–5 readability rubric from the same 2B on 20 outputs (6 floor, 6 expanded, 6 synth, 2 compress — the 6 chosen docs are the only ones with all four texts), self-judgement bias noted.

## 3. (a) The extractive floor

| | all (50) | man (20) | help (20) | sub (10) | thin (11) | normal (31) | long (8) |
|---|---|---|---|---|---|---|---|
| words median | **27** | 51 | 17 | 20 | 10 | 27 | 80 |
| words p10–p90 | 6–106 | 23–146 | 4–34 | 6–29 | 4–24 | 6–106 | 20–113 |
| max words | 175 | 175 | 34 | 29 | 51 | 175 | 113 |
| in 400–1000 | **0** | 0 | 0 | 0 | 0 | 0 | 0 |
| < 20 words | 18 | 4 | 7 | 1 | 4 | 10 | 0 |
| option coverage (41 docs) | **0.078** | 0.070 | 0.113 | 0.000 | 0.375 | 0.030 | 0.104 |
| input / output / both docs | 15 / 15 / **5** | 8 / 10 / 5 | 7 / 2 / 0 | 0 / 3 / 0 | 2 / 3 / 0 | 10 / 10 / 4 | 3 / 2 / 1 |
| span_exact | 100 % | 100 % | 100 % | 100 % | 100 % | 100 % | 100 % |

The floor is exact and cheap (0 ms) but it is a synopsis, not a description. Extraction methods: man 18 `man_name_description` + 2 `man_name_only_no_description`; help/sub `help_post_usage` 14, `help_no_usage_first_prose` 9, `help_pre_usage` 4, `help_empty` 3. Five man pages are pure stubs (e.g. `icuexportdata(1)` 246 chars, NAME only); four help captures are usage-error `.err` files (164–283 chars, no prose at all) and one sub capture is a busybox usage block (283 chars).

### 3.1 (a+) Expanded deterministic selection

| | all | man | help | sub | thin | normal | long |
|---|---|---|---|---|---|---|---|
| words median (p10–p90) | **166** (21–998) | 238 | 148 | 166 | 21 | 170 | **999** |
| in 400–1000 | **11** | 8 | 3 | 0 | 0 | 3 | **8/8** |
| reached rule target | 7 | 6 | 1 | 0 | 0 | 1 | 6 |
| option coverage | **0.892** | 0.822 | 0.908 | 1.000 | 0.875 | 0.997 | 0.521 |
| input / output / both docs | 33 / 39 / **28** | 15 / 16 / 12 | 14 / 16 / 12 | 4 / 7 / 4 | 2 / 4 / 0 | 23 / 28 / 21 | 8 / 7 / 7 |

Coverage is why this arm matters: it is the only one that names the program's options (100 % on the 29 normal docs with options; 52 % on the long docs where the 1000-word cap truncates the option tables). It reaches 400–1000 words on **exactly the 11 documents that hold ≥ 400 eligible words** (8 long + `man-13`, `man-14`, `man-19`) and on no other. `available_words` (the eligible material a document holds) has median 167, p90 1,726, max 4,190; **11/50 documents hold ≥ 400 eligible words and 8/50 hold ≥ 1,000**.

## 4. (b) 2B synth on the document

| | all (50) | man | help | sub | thin | normal | long |
|---|---|---|---|---|---|---|---|
| valid JSON / truncated | **50 / 0** | 20/0 | 20/0 | 10/0 | 11/0 | 31/0 | 8/0 |
| words median (p10–p90) | **276** (197–368) | 241 | 273 | 319 | 219 | 282 | 311 |
| in 400–1000 | **2** | 1 | 0 | 1 | 0 | 2 | 0 |
| latency median | 11.75 s | 11.4 | 11.2 | 12.8 | 8.3 | 12.6 | 17.0 |
| generated tokens median | 349 | 320 | 352 | 393 | 270 | 364 | 387 |
| prompt tokens median | 510 | 752 | 476 | 450 | 211 | 515 | 2,957 |
| option coverage | **0.350** | 0.346 | 0.343 | 0.379 | 0.800 | 0.365 | 0.068 |
| sentences ≥ 0.8 support | **8.3 %** | 14.5 % | 6.0 % | 0.7 % | **0.0 %** | 6.2 % | 28.1 % |
| sentences ≥ 0.6 support | 26.4 % | 40.8 % | 21.3 % | 7.9 % | 1.5 % | 25.4 % | 64.6 % |
| mean sentence support | 43.4 % | 52.5 | 39.8 | 32.6 | 20.4 | 45.8 | 66.0 |
| words kept after 0.8 gate (median) | **0** | 10 | 0 | 0 | 0 | 0 | 91.5 |
| invented options / numbers (docs) | 1 / 0 | 0 / 0 | 0 / 0 | 1 / 0 | 1 / 0 | 0 / 0 | 0 / 0 |
| input / output / both docs | 48 / 48 / **46** | 19/20/19 | 20/18/18 | 9/10/9 | **11/11/11** | 29/31/29 | 8/6/6 |
| repeated 5-grams | 0.0044 | 0.0019 | 0.0077 | 0.0028 | 0.0033 | 0.0058 | 0.0004 |
| mean sentence length (words) | 25.4 | 25.0 | 25.4 | 25.9 | 27.2 | 24.9 | 24.6 |

Shape of the answer: fluent, well-formed, on average **124 words short of the band** (48/50 below 400; the two that pass are `ldconfig` 438 and `dnf5 reinstall` 563, both normal-size documents of 3,505 and 1,683 chars — dense option tables the model can paraphrase at length; none of the 8 long documents passed). The model never loops on this prompt (max 670 tokens, max 3,888 chars; no answer near the 7,000-char cap). Latency is the documented 2B budget: prompt median 1.0 s (max 6.2 s at 3,138 prompt tokens; 486 tok/s) plus generation median 9.9 s (max 21.2 s; 35 tok/s); RSS 1.5–2.0 GB.

**The generated text is generic and largely unsupported, and the support metric tracks how much documentation exists** (Spearman support ~ available words 0.83, ~ doc chars 0.865):

- Thin (246-char `icuexportdata(1)`, NAME only): 206 words, mean support 20.7 %, **0 % of sentences at ≥ 0.8**, yet input/output/both = true. The model supplies a generic CLI description from prior knowledge.
- `pdfman`: doc says "The pdfman command renders a manual page in PDF. All the arguments are interpreted by man(1)." Synth: 150 words, mean support 36 %, 0 % of sentences at ≥ 0.8, and it imports the page footer ("part of the Linux man-pages 6.18 release from May 17, 2025" — the footer says `2025-05-17`).
- Long `lsof` (137k chars, 12k window): 232 words, mean support 75.5 %, **44.4 %** of sentences at ≥ 0.8 — the top of the sample; support rises with material, not with output length.
- Invented options are not the failure mode: one token in one doc (`-s` in `busybox netstat`) and no invented numeric claims — the P2 preamble + closed-world check from 2-R26 hold. The failure mode is *vague correctness*, not fabrication of names.

### 4.1 Explicit target probe (`DESC-synth-target.json`, 12 docs)

Stating the target ("about N words, at least N−100") helps only where the document is large: 11/12 valid (one loop to the 2,500-token cap, `cryptsetup`), median **320 words** (baseline 276), 2/11 within ±20 % of target, 2/11 ≥ 400, support ≥ 0.8 11.7 % / ≥ 0.6 30.9 % / mean 42.1 %. The one success is the largest document (`lsof`, target 1000 → **1,138 words**, 76.6 % of sentences ≥ 0.8, mean support 85.6 %); the second is `man-14` (640 vs 800). On those two the baseline prompt gave 232 and 278 words; on `man-05` (target 1000) the probe gave 303 against the baseline's 352, and on `help-24` 320 against 365. **The model can hit a length target only when the material is there to fill it**, which is the same conclusion as §3.1.

## 5. (c) Extract+compress (floor text only)

Run on the 32 documents whose floor has ≥ 20 words; 18 skipped (< 20 words — nothing to expand). Prompt median 175 tokens (the 12k window is not sent).

| | all (32) | man (18) | help (9) | sub (5) | thin (4) | normal (20) | long (8) |
|---|---|---|---|---|---|---|---|
| valid JSON | 22 (**69 %**) | 13 | 4 | 5 | 3 | 16 | 3 |
| truncated at 2,500 tok | **10** (31 %) | 5 | 5 | 0 | 1 | 4 | 5 |
| words median (over 32; valid only) | 200 / 241 | 241 | 0 | 190 | 152 | 241 | 0 |
| in 400–1000 | 8 | 5 | 1 | 2 | 1 | 6 | 1 |
| latency median (valid) | 15.9 s / 9.8 s | 15.9 | 70.9 | 7.6 | 12.3 | 13.6 | 71.0 |
| generated tokens median | 528 | 528 | 2500 | 228 | 370 | 450 | 2500 |
| option coverage | **0.040** | 0.070 | 0.000 | 0.000 | — | 0.012 | 0.103 |
| sentences ≥ 0.8 support | **1.5 %** | 2.6 % | 0.0 % | 0.0 % | 0.0 % | 0.5 % | 8.6 % |
| mean sentence support | 35.8 % | 41.0 | 31.2 | 26.1 | 21.8 | 34.1 | 59.0 |
| invented options / numbers | 0 / 0 | 0 | 0 | 0 | 0 | 0 | 0 |

The arm is dominated by its own failure mode: expanding a 20–100-word extract to 400–1,000 words makes the model pad until the token cap — 5/8 long docs and 5/9 help docs end as a 13.5–14.4k-char unterminated JSON in ~71 s (the dominant 2-R27 loop). Where it does return valid output it is shorter than the room it was given (241 words) and says less than the floor did (coverage 4 %, i.e. it paraphrases the option-name-free prose and drops the names). **Drop the arm.**

## 6. Comparison and the faithfulness gate

| metric (50 docs unless noted) | floor | expanded | synth | compress (32) |
|---|---|---|---|---|
| words median (p10–p90) | 27 (6–106) | 166 (21–998) | 276 (197–368) | 200 (0–490) |
| in 400–1000 | 0 | **11** | 2 | 8 |
| valid JSON / truncated | n/a (verbatim) | n/a (verbatim) | **50 / 0** | 22 / 10 |
| faithful by sentence support | **100 %** (verbatim) | **100 %** (verbatim) | 8.3 % (≥0.8), 26.4 % (≥0.6), mean 43.4 % | 1.5 %, 14.1 %, mean 35.8 % |
| words kept after 0.8 gate, median | n/a | n/a | **0** (33/50 docs keep 0) | 0 (19/22 keep 0) |
| option coverage | 0.078 | **0.892** | 0.350 | 0.040 |
| input & output statements | 5 | 28 | 46 | 16 |
| invented option names / numbers | 0 / 0 | 0 / 0 | 1 / 0 | 0 / 0 |
| latency median | 0 ms | 0 ms | **11.8 s** | 15.9 s (9.8 s valid, 71 s loop) |
| generated tokens median | — | — | 349 | 528 |
| rep-5 / mean sentence length | 0.0006 / 16.7 | 0.0165 / 73.8 | 0.0044 / 25.4 | 0.0016 / 28.9 |
| judge 1–5 (20 outputs, same 2B) | 3.50 (n=6) | 3.33 (n=6) | **4.67** (n=6) | 4.50 (n=2) |

Read the fluency row with care: extractive text is a concatenation of man-page lines (headings, tables, wrapped fragments), so its mean sentence length (73.8 for expanded) is an artefact of unpunctuated table lines being joined by the sentence splitter, and its rep-5 rate is the repetition of option tables. The judge rates the model's own prose highest (4.67 vs 3.33 for expanded) — taken as a readability signal it is self-judged, and it says what one expects: synth reads better, extractive is what the page says. Neither fluency measure is a reason to accept unsupported sentences.

The gate, at four thresholds (`DESC-gate.json`, synth over 50 docs):

| per-sentence threshold | sentences kept | median words kept | docs keeping ≥ 200 words | docs keeping 0 |
|---|---|---|---|---|
| 0.8 (§2.4 as written) | 10.9 % | 0 | 1 | **33** |
| 0.7 | 19.0 % | 0 | 5 | 29 |
| 0.6 | 30.6 % | 56.5 | 8 | 18 |
| 0.5 | 45.7 % | 93.5 | 13 | 11 |

As written (§2.4: every sentence must be supported), **the gate deletes the synth on 33 of 50 docs and leaves a mean of 27 words**; it passes only for documents that supplied a lot of text. Field-level view: mean support ≥ 0.5 in 17/50 docs, ≥ 0.6 in 12/50, half the sentences ≥ 0.6 in 11/50; **mean support ≥ 0.5 and available ≥ 400 words in 10/50** (`man-05/06/07/08/09/13/14/19`, `help-24`, `help-26`) — 0 thin, 0 sub.

## 7. Length rule (answers §7 Q1)

Five candidate rules tested against what the documentation can supply (`DESC-length-rule.json`; "attainable" = available_words ≥ target; "reaches" = deterministic expanded extractor produced ≥ target words):

| rule | target distribution | attainable (avail ≥ target) | expanded reaches | median \|gap\| | synth within ±20 % |
|---|---|---|---|---|---|
| R1 constant 400 | 400 × 50 | **11** | 11 | 287 | 13 |
| R2 bucket band thin 400 / normal 600 / long 1000 | 400×11, 600×31, 1000×8 | 9 | 4 | 381 | 1 |
| R3 size+options (current) | 400×14, 500×11, 600×15, 700×1, 800×3, 1000×6 | 9 | 6 | 370 | 2 |
| R4 available material: clamp(round100(avail), 400, 1000) | 400×40, 600×1, 800×1, 1000×8 | 10 | 5 | 240 | 10 |
| R5 R3 bounded by available | 400×40, 600×1, 800×3, 1000×6 | 10 | 7 | 240 | 10 |

No rule that demands ≥ 400 words can be satisfied by the documentation for more than 11 of 50 documents, because **available_words < 400 on 39/50** (median 167) — this is a property of the corpus, not of the formula. What the formula can do is rank: `c` (R3) correlates with available_words at ρ = **0.877**, and available_words itself with doc chars at ρ = **0.966** (option count ρ = 0.661) — so doc size is an adequate *a-priori* estimator and available_words is the exact one. Synth word count follows neither (ρ 0.397 with chars, 0.423 with target, 0.459 with available): the model's own length is near-constant, so the target must be stated in the prompt and must still be a ceiling.

**Proposed rule:**
1. `complexity = available_words` (the words the document holds in the §2.3-eligible sections; computed by the same extractor that builds the field — no extra pass). Before extraction, the a-priori estimator `c = 0.6·min(1, window_chars/12000) + 0.4·min(1, n_options/40)` ranks the same corpus (ρ = 0.877 with available_words).
2. `target_words = clamp(round100(available_words), 400, 1000)` (rule R4): 400 while the document holds under 450 eligible words, then in 100-word steps up to the 1000 cap at ≥ 1,000; equivalently `min(target_prior, available_words)` with R3 as the prior.
3. Acceptance: when `available_words ≥ 400`, `400 ≤ words ≤ 1000` and `words ≥ target_words − 100`; when `available_words < 400` the field is complete at `available_words` with `short_of_target: true` and `available_words` recorded in provenance (39/50 in this sample). `effective_words = min(target_words, available_words)` is what the extractor fills to.
4. For `description_synth` the target is passed in the prompt and the same rule applies, but §4 shows the model will often undershoot by ~40 %; do not gate on length for synth.

Test of the rule on the sample: 11 documents get a 400–1000 word extractive description (8/8 long + 3 normal); 39 are flagged short at a median of 132 words (mean 134) with all their eligible material used (no truncation by choice, 100 % span exact). This is the only rule consistent with both the 400-word band and the corpus.

## 8. Recommendation (answers §7 Q2, and what fills what)

The owner's answer to §7 Q2 (2026-12-24, §7.1) fixes the shape: **both fields exist on every card, always** (they may differ by host), and the synth may be omitted from a distribution but not from the dataset. The measurements below decide what the two fields contain, and when the synth is populated rather than `null`.

1. **`description` ← expanded deterministic extractive** (protocol §2.3 selection order, filled per §7 above, sentences verbatim with span + `span_exact`). Not the literal floor: the floor is a synopsis (median 27 words, 7.8 % option coverage) and shipping it would make the field empty for its own purpose. Do **not** gate on 400 words as a hard acceptance; use `short_of_target` + `available_words`. Option coverage is the reason this is the primary field: 0.89 vs 0.35 synth vs 0.04 compress.
2. **`description_synth` ← 2B synth on the 12k window, labelled, kept separate, gated at field level, populated only where the document has material**: the measured gate is `available_words ≥ 400` **and** mean sentence support ≥ 0.5 (10/50 docs; `DESC-gate.json`); inside the field drop sentences below 0.6 (keeps 30.6 % of sentences, 8 docs ≥ 200 words; at 0.8 the field is empty). The field carries `text: null` + `gate` record on the other 40 docs (the `pending` placeholder of §2.4 becomes this measured outcome, not a model run).
3. **Never ship synth where the extractive floor is thin** — the opposite of the hypothesis in Q2. Support is 0.0 % (≥ 0.8) on thin docs while the model asserts input/output behaviour on 11/11; the thin case is informational (no text), not a model problem, and the card must say `short_of_target`, not fill the gap with invented CLI conventions. Where the docs are rich, synth is supported (mean 62–81 % on the 8 long docs) but adds nothing to coverage; it is a readability layer, not the description.
4. **Extract+compress: drop.** It wastes 15.9 s median / 71 s when it loops, loses 10/32 to the token cap, and produces the least supported, least complete text.
5. **Is the synth needed at all?** Without it, a card loses no documented content: expanded extractive reaches the band wherever the documents can, covers the options (0.89 vs 0.35), and states inputs and outputs on 28/50 vs 46/50 for synth — but the synth's 46 includes the 11 thin docs where it is unsupported. The synth's contribution is a fluent ~300-word narrative on the 10 rich-doc cards; per the owner's answer it stays in the dataset on every card, with `text: null` where the gate fails; a distribution may omit it.

## 9. Observations and limits

- **The 400–1000 word band was written for the corpus we wish we had.** 39/50 documents do not hold 400 eligible words; 18/50 have under 20 words in the floor. The band should be read as a ceiling with a `short_of_target` flag, or the wording in the protocol changed (e.g. "up to 1000 words, target per §7").
- **The literal floor and the expanded selector are the same rule stopped at different points** — the distance between them (27 → 166 words, 7.8 % → 89 % option coverage) is the cost of defining the field as "NAME + 1–3 paragraphs". Stop selection at the target, not at a paragraph count.
- **The §2.4 gate as written is an empty-set gate for this model**: 100 % of sentences would have to clear 0.8 lexical support and the median document keeps 0 words; a per-sentence 0.6 drop + field-level ≥ 0.5 mean keeps something on the docs where synth is grounded. If the protocol keeps "every sentence must be supported", the honest consequence is `description_synth: null` for all 50 docs.
- **Grammar cap not enforced above 2,000 chars.** `jstr ::= '"' char{0,7000} '"'` was honoured at 200/1,200/2,000 chars and ignored at 2,500/3,000/7,000 in llama.cpp 1.2.0 (identical 14,164-char run to the 2,500-token cap); a chunked `(char{0,40}){0,175}` form did not finish in 400 s (grammar sampling too slow). `maxLength` must be a validator rule (`len ≤ 7000`, `finish_reason != length`), not a grammar rule; in the synth arm nothing came near it (max 3,888 chars), in compress ten runs did.
- **Support is lexical.** The loose check accepts stem variants only; legitimate paraphrase is penalised, so "8.3 % supported" understates semantic faithfulness. The independent signals (thin docs assert behaviour absent from the text; judge rates fluency high) agree that the issue is generic content, not spelling.
- **Sample limits**: 50 docs, 9 families, one model (2B Q4_K_M), greedy only, one host shared with a desktop; 8 long docs; 20-output judge with the same model; help captures include usage-error `.err` files (4 of the 11 thin docs) which is what the corpus really holds. No 4B arm (out of scope, `2-R27` covers the tier).
- **Determinism**: greedy, seed 42; one synth re-run on the same doc at the same window is expected to be byte-identical per 2-R27 (not re-run here). The sample and every text are pinned in `DESC-sample.json`; raw run records carry timings and tokens.

## 10. Files

`docs/2-research/data/program-surface/`:

- `DESC-sample.json` — 50 docs, pinned text (≤ 30k chars), path, family, bucket, `text_chars`, `sha256_16`, `n_options`, `n_words`, man `sections`, `name_line`.
- `DESC-extractive.json` — per doc `floor` and `expanded` texts, sentences with `span{start,end,unit}` and `span_exact`, word counts, option coverage, input/output statements; `available_words`, complexity parts, target; aggregates by kind/bucket.
- `DESC-score.json` — per doc per method metrics (words, target error, latency, tokens, coverage, I/O, fluency, support, invented, gate words) and aggregates; includes the generated texts for synth/compress.
- `DESC-gate.json` — gate thresholds (0.8/0.7/0.6/0.5), field-level gate counts, support vs material correlations.
- `DESC-length-rule.json` — five rules, attainability, compliance, rank correlations, available-words distribution.
- `DESC-judge.json` — 20 judge ratings by method.
- `DESC-synth-target.json` — 12-doc explicit-target probe.
- `DESC-grammar-probe.json` — `char{0,N}` cap measurements.

Scripts in `docs/3-implementation/dataset-harness/`: `desc_lib.py` (decode, roff/section/paragraph/sentence spans, option/support checks), `desc_build.py` (sample), `desc_extract.py` (floor + expanded), `desc_run.py` (synth / synth_target / compress / judge), `desc_score.py`, `desc_gate.py`, `desc_rule.py`, `desc_judge.py`. Raw runs: `~/.hermes/cache/scratch/desc-probe/runs/`; probes: `~/.hermes/cache/scratch/desc-probe/*.py`.

## 11. Proposed change list

| Target | Change |
|---|---|
| `23` §2.3 (`description`) | Floor = **expanded** deterministic selection in the §2.3 section order (NAME + DESCRIPTION prose, then OPTIONS…), not NAME + 1–3 paragraphs; keep span + `span_exact` invariants |
| `23` §2.3 / §7 Q1 | Replace "400–1000 words depending on complexity" with: `target = clamp(round100(available_words), 400, 1000)`; acceptance `400 ≤ words ≤ 1000` when `available_words ≥ 400`; otherwise accept at `available_words`, set `short_of_target: true`, record `available_words`; the a-priori proxy is `c = 0.6·min(1, window/12000) + 0.4·min(1, options/40)` (ρ 0.877 with available_words) |
| `23` §2.4 (`description_synth`) | Field exists always (owner §7.1); populate `text` only where `available_words ≥ 400` and mean sentence support ≥ 0.5 (10/50); drop sentences below 0.6 support; `text: null` + gate record otherwise; never populate for thin docs |
| `23` §2.4 / §4.4 (grammar) | `maxLength 7000` is a **validator** rule (`len ≤ 7000` and `finish_reason != length`), not a GBNF `char{0,7000}` cap (not enforced > 2000 chars in llama.cpp 1.2.0); keep `n_predict` 2500 for synth, 1500 suffices (max 670 tokens) — 2500 only exposes the loop |
| `23` §6 (hook `D-description`) | Close with this report: `description` = expanded extractive; `description_synth` = optional labelled field under the field-level gate; extract+compress dropped |
| `23` §7 Q1 | Answer: complexity = eligible words (or the 0.88-correlated size+options proxy); formula and shortfall flag above |
| `23` §7 Q2 | Owner answer (§7.1): both fields exist always. Measured consequence: **inverted from the question's hypothesis** — populate `description_synth` only where the extractive is rich (available ≥ 400 words, mean support ≥ 0.5), `text: null` + gate on the rest; never populate it where the extractive is thin; `description` alone carries the documented content |
| `2-R26` / 2-R27 eval guidance | Add: the extractive-expansion failure class (loops to the token cap when asked to expand a < 100-word extract; 10/32) and the grammar cap finding |
