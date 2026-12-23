# 2-R25 — Model evaluation on the program-surface dataset (`R-PROG-7`, benchmark)

| Field | Value |
|---|---|
| Item | `R-PROG-7` evidence → `2-R25` (benchmark behind `2-R21`'s pilot) |
| Roadmap § | `docs/3-implementation/21-codex-engine-program-surface-research.md` §3 row `R-PROG-7`, §4 protocol |
| Feeds | round 21 exit criterion "measured accuracy evidence and a stated model-size floor"; spec §32.7 step 5 (extractor contract), §32.8 (model ladder) |
| Date | 2026-12-23 |
| Status | complete (4B on 30 of 60 docs, stated) |
| Evidence grade | **strong for the ranking** (60 docs × 2 models + 30-doc matched 4B arm, one grammar, greedy, same prompts); **moderate for absolute values** (one host, Q4_K_M, one seed, single pass, 6,000-char window) |
| Evaluation set | `data/program-surface/EVAL-set.jsonl` — 60 docs, 20 `man` / 20 `help` / 20 `sub`, 9 families, seed 42 (built before this run, not rebuilt) |
| Models | `Qwen3.5-0.8B/2B/4B-Q4_K_M.gguf`, `models.json` sha256s |
| Serving | llama.cpp 1.2.0 `llama-server`, `-ngl 99`, 1 slot, `-c 8192`, `/completion`; greedy (temp 0, top_k 1, seed 42); no-think chat template; hand-written GBNF `EVAL-schema.gbnf`; `n_predict 700` |
| Artifacts | `EVAL-0.8B.jsonl` (60), `EVAL-2B.jsonl` (60), `EVAL-4B.jsonl` (30), `EVAL-summary.json`, `EVAL-schema.json`, `EVAL-schema.gbnf`; scripts in `~/.hermes/cache/scratch/codex-research-R1/eval/` |
| Host probes | 3 runs (0.8B 60 docs, 2B 60 docs, 4B 30 docs), one model resident at a time, no concurrent work during the runs |

## 1. Verdict

On the stratified 60-doc set, with grammar-constrained decoding, **2B is the model floor for option extraction and 0.8B is not usable for option lists**: 2B returned valid JSON on 98.3 % of documents (59/60), kept every dash (100 %), and recalled **78.3 %** of the regex option candidates (81.2 % of the long `--` ones), against 0.8B's 61.7 % valid, 41.5 % recall and 78.0 % dash retention. 0.8B's failures are not malformation — the GBNF guarantees structure — but **cap-truncation by duplicate fill**: it pads `options` to the schema ceiling with repeats (2.95 listed entries per unique name on man pages) and hits the 700-token cap on 23 of 60 documents (70 % of man pages). **4B buys recall at the price of invented names**: on its 30-doc arm it reached 96.6 % long-option recall and 96.7 % validity, but 26.4 % of the names it returned do not occur in the window it was shown — 111 of 420, 78 of them in one doc (`flock(2)`, a syscall page with no options, for which it fabricated a whole CLI table with `--no-*` twins). So the ranking for the pipeline is **2B > 4B > 0.8B on trustworthiness, 4B > 2B > 0.8B on recall**, and the closed-world check against the full document is not optional at any size.

The deterministic baseline is the reference the models are measured against, not a competitor: the regex list has 100 % recall by definition, and what the models add over it is real but narrow — 44 extra verified names at 2B (31 dash-like: bundled shorts `-jnqvDFSV`, non-letter shorts `-4`, `-?`, single-dash long `-nonewline`, argument-taking groups `-[F:doRx:SPvqChV]`, negated forms `--[no-]decorate-refs`) — while what they lose is large: 2B misses 187 of 863 candidates (21.7 %), 4B misses 41 of 348 (11.8 %), 0.8B misses 505 (58.5 %) and drops the leading dash on 108 matched names. Verdict for §32.7/§32.8: keep **parse first, LLM for the residue**, floor the ladder at **2B** for `options`/`subcommands`, use 0.8B only for `summary` and short help blocks, and reject 4B's output through a `name ∈ full document text` gate before it reaches a `ProgramSpec`.

## 2. Method

### 2.1 Set and windows

The 60 records were read as built (`EVAL-set.jsonl`; `id`, `kind`, `family`, `program`, `path`, `bytes`, `sha256_16`, `tokens_est`, `n_options_regex`, `options_regex_sample`). Each document was decoded from its path under `data/programs/` (`.gz` / `.bz2` decompressed), then:

- **`man` (20)** — rendered with `mandoc -T utf8 -O width=80` and the overstrike sequences stripped (`.\x08` removed); this is what the harvest pipeline would show a model and what `2-R21` measured. All 20 rendered.
- **`help` (20), `sub` (20)** — the captured text as stored (`.out` / `.err`).

The model saw `Program: <name>\n\n` + the **first 6,000 characters** of that text, and the record carries `window_truncated` (15 of 60: 13 man, 2 sub).

### 2.2 Schema, grammar, prompt

Schema `EVAL-schema.json`: `{"summary": str ≤400, "options": [{"name": str ≤40}] ≤80, "subcommands": [str ≤40] ≤60}`, all three required, no additional properties. llama.cpp 1.2.0's JSON-schema converter is not installed on this host and `2-R21` T4 showed its `pattern` is not enforced, so the grammar is the hand-written bounded `EVAL-schema.gbnf` (fixed key order, `char{0,400}` summary, `char{1,40}` names, `{0,79}` / `{0,59}` array bounds). `n_predict 700`; generation ends at grammar completion or the cap. System prompt: emit one JSON object with `summary`, `options` (each name copied exactly, leading dashes kept), `subcommands`; use only names in the text; list each name at most once; emit only the JSON. Chat template: the `2-R21`/P2 no-think form (`<|im_start|>assistant\n<think>\n\n</think>\n\n`), greedy.

### 2.3 Scoring definitions

Candidates are the option-like tokens of the document, `OPT_RE = (?<![\w-])(--[A-Za-z0-9][-A-Za-z0-9_]*|-[A-Za-z])(?![\w-])` — the same regex the set builder used, recomputed over the **decoded and rendered** text (see §2.4). Per document:

- **valid_json** — `json.loads(text_out)` succeeds (no schema validator needed: the GBNF is the schema); **truncated** — `finish_reason == length` at the cap.
- **recall (all)** — |model names ∩ candidates| / |candidates|, pooled over the set; **recall (long)** — same over candidates starting `--`. Names are compared as option tokens: `--`/`-`/`−` stripped, case preserved; a returned name is split into its option tokens with `OPT_RE` first, so 2B's combined form `-a, --all` counts for both `-a` and `--all`. **recall (strict)** is the narrower reading of the same metric on the whole returned string (no splitting) and is reported beside it because the combined form is a formatting choice, not a miss.
- **dash retention** — share of returned option tokens that still start with `-` or `−`; **dash dropped** — matched candidates whose returned form lost it (`help` for `--help`).
- **invented** — returned option tokens that are not a substring of the 6,000-char window (case-sensitive, same text the model saw). **verified** is its complement; **extra over regex** — verified tokens that are not regex candidates.
- **subcommands** — counts returned, verified in window, and (from the per-document data) how many are option-like or absent.
- **latency** — wall seconds per `/completion` request (prompt + decode), median over documents.

### 2.4 Dataset defects found, and how they were handled

1. **Stored candidates are noise for compressed docs.** `build_eval_set.py` computes `options_regex_sample` on raw file *bytes* (`open(p,'rb').read().decode`) with no decompression, so the 17 `.gz`/`.bz2` docs carry candidates drawn from gzip/bzip2 binary (e.g. `man-01` `link(2)` lists `-E`, `-R`, neither of which exists in the page). Scoring therefore recomputes candidates from the decoded text; the stored field is kept in each scored record as `n_options_regex_stored` for traceability. A rebuild of the set should decompress before the regex (and render roff), or store the candidate list instead of a sample.
2. **Roff vs rendered.** Raw roff has `\-b` and `\fB` escapes; the `2-R21` pilot used rendered pages. All `man` docs here are rendered, so `text_source` is `rendered` for man and `raw` for the other two kinds.
3. **`sub-08` is not help text.** `busybox bbconfig` is a KBuild `.config` dump (2 regex candidates, 30,368 bytes). It is the only document on which 2B and 4B truncate, and all three models degenerate into repeated compounds there (`--no-quiet-quiet-quiet-verbose`, `--force-force-force-force-force-upgrade`). The doc is kept in the set (the set is not rebuilt) but flagged; a harvest-style filter would drop it.
4. **Combined names.** 2B writes `-a, --all` and `-m, --mapfile mapfile`; 4B writes the same style. This is why the two recall bases exist.

## 3. Results

Conditions: Qwen3.5-{0.8B,2B,4B} Q4_K_M, greedy, GBNF, 700-token cap, 6,000-char window, llama.cpp 1.2.0 server on macOS 27.3.1 M1, 16 GB. 0.8B and 2B on all 60 docs; 4B on 30 (10 per kind: `man/help/sub-00…09`).

### 3.1 Validity, recall, typography, latency

| Model | Kind | Docs | Valid JSON % | Truncated % | Recall all % | Recall long % | Recall strict % | Dash retention % | Invented % | Median s |
|---|---|---|---|---|---|---|---|---|---|---|
| 0.8B | all | 60 | 61.7 | 38.3 | 41.5 | 41.4 | 29.8 | 78.0 | 3.8 | 7.5 |
| 0.8B | man | 20 | 30.0 | 70.0 | 16.2 | 17.1 | 8.5 | 75.0 | 0.0 | 12.9 |
| 0.8B | help | 20 | 80.0 | 20.0 | 61.9 | 62.3 | 57.0 | 74.2 | 2.5 | 7.3 |
| 0.8B | sub | 20 | 75.0 | 25.0 | 43.6 | 39.8 | 22.1 | 85.7 | 7.5 | 4.7 |
| 2B | all | 60 | 98.3 | 1.7 | 78.3 | 81.2 | 45.2 | 100.0 | 3.9 | 6.5 |
| 2B | man | 20 | 100.0 | 0.0 | 71.2 | 66.7 | 35.8 | 100.0 | 3.0 | 6.4 |
| 2B | help | 20 | 100.0 | 0.0 | 81.8 | 92.5 | 62.5 | 100.0 | 7.6 | 6.5 |
| 2B | sub | 20 | 95.0 | 5.0 | 81.1 | 81.0 | 36.9 | 100.0 | 0.0 | 6.5 |
| 4B | all | 30 | 96.7 | 3.3 | 88.2 | 96.6 | 63.8 | 100.0 | 26.4 | 13.5 |
| 4B | man | 10 | 100.0 | 0.0 | 89.0 | 100.0 | 22.0 | 100.0 | 56.6 | 14.2 |
| 4B | help | 10 | 100.0 | 0.0 | 82.0 | 90.3 | 73.4 | 100.0 | 15.1 | 12.5 |
| 4B | sub | 10 | 90.0 | 10.0 | 94.9 | 100.0 | 84.7 | 100.0 | 10.4 | 13.4 |

Pooled macro recall (mean of per-doc recall, undoes the long-document weighting): 0.8B 59.8 %, 2B 81.9 %, 4B 89.0 %. Median summary length where valid: 136 / 129 / 228 chars.

### 3.2 Matched 30-doc subset (4B's arm, all three models on the same 30 docs)

| Model | Valid % | Trunc % | Recall all % | Recall long % | Dash retention % | Invented % | Subcommands | Median s |
|---|---|---|---|---|---|---|---|---|
| 0.8B | 70.0 | 30.0 | 45.7 | 43.4 | 73.4 | 5.7 | 101 | 5.8 |
| 2B | 96.7 | 3.3 | 82.2 | 84.6 | 100.0 | 8.1 | 18 | 6.3 |
| 4B | 96.7 | 3.3 | 88.2 | 96.6 | 100.0 | 26.4 | 30 | 13.5 |

4B moves recall +6.0 points over 2B (all) / +12.0 (long) and doubles latency, while invented names go from 8.1 % to 26.4 %. The whole difference in invented names is traceable to two documents (`flock(2)` and a help page; §4.2).

### 3.3 Counts (where the names and the candidates are)

| Model | Kind | Candidates | Model tokens | Hits | Missed | Extra over regex | Dash dropped | Listed ÷ unique |
|---|---|---|---|---|---|---|---|---|
| 0.8B | all | 863 | 492 | 358 | 505 | 88 | 108 | 1.19 |
| 0.8B | man | 260 | 48 | 42 | 218 | 6 | 12 | 2.95 |
| 0.8B | help | 291 | 283 | 180 | 111 | 71 | 73 | 1.02 |
| 0.8B | sub | 312 | 161 | 136 | 176 | 11 | 23 | 1.03 |
| 2B | all | 863 | 786 | 676 | 187 | 44 | 0 | 1.01 |
| 2B | man | 260 | 213 | 185 | 75 | 13 | 0 | 1.01 |
| 2B | help | 291 | 303 | 238 | 53 | 21 | 0 | 1.01 |
| 2B | sub | 312 | 270 | 253 | 59 | 10 | 0 | 1.00 |
| 4B | all | 348 | 455 | 307 | 41 | 14 | 0 | 1.05 |
| 4B | man | 91 | 162 | 81 | 10 | 3 | 0 | 1.10 |
| 4B | help | 139 | 165 | 114 | 25 | 11 | 0 | 1.00 |
| 4B | sub | 118 | 128 | 112 | 6 | 0 | 0 | 1.05 |

### 3.4 Subcommands

Regex candidates are options only, so subcommands have no deterministic ground truth here; the column that can be measured is whether the string occurs in the window the model saw, plus what kind of string it is.

| Model | Returned | Verified in window | man / help / sub | Notes |
|---|---|---|---|---|
| 0.8B | 154 | 143 (92.9 %) | 9 / 117 / 28 | 81 of the 154 are option-like (matched to an option candidate, e.g. `help` for `--help`, `c` `l` `b` from a `[-clb]` group): subcommand recall collapses into the option list. 11 absent from the window, incl. `usbcfwflasher --reset` compounds. |
| 2B | 24 | 24 (100 %) | 0 / 0 / 24 | one page (`sub-01`, 18) and `sub-15` (6); 2B emits no `subcommands` on man/help at all — conservative, not wrong where it does emit. |
| 4B | 30 | 30 (100 %) | 0 / 8 / 22 | 8 on `help-…` captured command lists; verified strings. |

### 3.5 Deterministic baseline: what the model adds, what it loses

By construction the regex list recalls 100 % of its own candidates (0 ms per doc, no GPU). Scoring the three models against it:

- **What the models add over the regex list.** 2B's 44 verified extras are concentrated in forms the regex cannot express: bundled short groups (`-jnqvDFSV`, `-cv`, `-nn`, `-qq`, `-OO`), non-letter shorts (`-4`, `-6`, `-?`), single-dash long names (`-nonewline`, `-translation`), argument-taking groups (`-[F:doRx:SPvqChV]`, `-[fFsKUpuyOvqChV]`), and `[no-]` negated forms (`--[no-]decorate-refs`). 4B: 14 such extras (it also emits whole forms like `-?`, `-jnqvDFSV`). 0.8B: 4 dash-like extras only; the other 87 are argument placeholders (`FILE`, `NUM`, `SPEC`) and bare words (`device`, `blocks-count`) filed as options.
- **What the models lose.** Missing candidates (pooled): 0.8B 505/863 (58.5 %), 2B 187/863 (21.7 %), 4B 41/348 (11.8 %). 0.8B additionally returns 108 matched names **without their dash** (78.0 % retention; 75.0 % on man), and pads arrays with repeats (2.95 listed per unique name on man). 2B and 4B never drop a dash (100 %). Invented names: 2B 26 (20 unique; generic `-h -v --help` added on 4 docs, 12 of them in `help-06`), 4B 111 names / 124 token occurrences (92 distinct), 0.8B 17 (mostly argument placeholders and one leaked prompt example `-s, --source <PID> which PID to g0` in `sub-05`).
- **Baseline conclusion.** Names should come from the parser/regex first (100 % recall, exact typography, no invented entries). The model's contribution to `options` is a short tail of bundled/negated/non-letter forms that the regex syntax could be widened to catch (`-[A-Za-z0-9?]`, `-[A-Za-zarn:]+` groups, `--\[no-\]`); what it is actually needed for is `summary` and the kind/semantic classification of options, where this run measures nothing (the schema has no kind field) — `2-R21`'s floor stands.

## 4. Observations

1. **Grammar guarantees structure, not termination.** No model produced malformed JSON in 150 runs: every invalid record was `finish_reason == length` at 700 tokens — 23/60 for 0.8B, 1/60 for 2B, 1/30 for 4B. Validity is therefore a budget question, and the budget is eaten by repetition. 0.8B fills to the schema ceiling with duplicates (man 2.95 listed per unique); the "each name at most once" instruction in the prompt did not change it (tested on 2 docs before the run: identical duplicate fill). The GBNF bound of 80 (`maxItems`) is the mechanism: at 0.8B, given a ceiling, it emits until the ceiling.
2. **4B's hazard is fluency, not sloppiness.** On `man-07` (`flock(2)`, zero options) 4B returned 78 option tokens that do not exist — `--verbose --quiet --force --dry-run --timeout --retry --lock-type --file --process --daemon --background --foreground --interactive` and their `--no-*` twins, plus `--no-no-interactive`. On `man-01` it returned `-link`, `-linkat` (single-dash long forms of the function names). It also enumerates a `--no-X` twin for long options it reports (55 of its 124 invented occurrences, 42 distinct, are `--no-` names). 2B's inventions are the generic `-h/-v/--help` reflex on 4 docs. Both classes are removed by a single `name ∈ full-document text` check (§2.3) — the validator must run it, and must run it against the **full** document, not the window (`2-R21` T3).
3. **Rendering matters more than the model for man pages.** With rendered man pages and the GBNF, 0.8B keeps 75.0 % of dashes (vs 40–79 % on the raw-roff pilot) and 2B/4B keep 100 %; the `2-R21` "dashes disappear" defect is a prompt/format interaction that a rendered input plus a grammar removes at ≥2B.
4. **A handed candidate list would change the task.** 2B's misses (187 of 863) are concentrated on long option lists and on docs where the window cuts the OPTIONS section (13 man docs truncated at 6,000 chars). Neither the model nor the regex knows the page; the parser, run on the full page, does. Feeding the parser's candidate list as an `enum` per document is impossible for long pages, so the rule is validate-after, drop-if-absent.
5. **Throughput.** 2B at 6.5 s/doc median on this host (60 docs in ~7 min with model load) and 4B at 13.5 s/doc (30 docs in ~7 min); 0.8B is *slower* than 2B on man (12.9 s median) because it burns the full 700-token budget looping. Smaller is not cheaper when the budget is the binding constraint.

## 5. Limits

- **Quantisation and sampling**: Q4_K_M only; greedy only (temp 0, top_k 1, seed 42); one run per document, so the tail is not measured; no repetition penalty (a penalty would change the 0.8B loop and is a separate experiment).
- **Window**: 6,000 characters (~1,600 prompt tokens), 15 of 60 documents truncated at the window (13 man, 2 sub); recall is against the **full** document, so a model cannot reach 100 % on those documents from what it saw — the window-limited ceiling is not separately scored here (the `2-R21` T3 observation stands: a name absent from the window may be correct and present later in the page).
- **Set size and shape**: 60 documents, 9 Linux/macOS families, one doc per program; 20 per kind; `sub-08` is a config dump, not help text; no `--help` vs `man` pairing of the same program; non-English pages and `info`/completion docs are absent. 4B ran on 30 docs (10 per kind) only — its rows are not comparable to the 60-doc rows without the matched subset (§3.2).
- **Language and task**: English, option names only; no `kind`/arity field, so the semantic part of `§32.7` step 5 (argument kinds, which `2-R21` says is the scale-dependent part) is not measured here. Subcommand precision has no deterministic ground truth in this set, only "occurs in the window".
- **Host**: one M1, 16 GB, shared nothing during the runs; latencies are wall-clock of one `/completion` call, model resident, prompt not cached (`cache_prompt false`).
- **Grammar**: hand-written GBNF equivalent to the JSON Schema, fixed key order (summary → options → subcommands) and hard bounds; a converter-generated grammar would pretty-print differently and change the token budget.

## 6. Artifacts and sources

| Artifact | Content |
|---|---|
| `data/program-surface/EVAL-set.jsonl` | the 60-doc set (pre-existing, unmodified) |
| `data/program-surface/EVAL-schema.json`, `EVAL-schema.gbnf` | schema and the bounded grammar used |
| `data/program-surface/EVAL-0.8B.jsonl` | 60 records: `id, kind, model, text_source, full_chars, window_chars, window_truncated, n_predict, text_out, finish_reason, tokens_predicted, tokens_evaluated, latency_s, valid_json, schema_ok` |
| `data/program-surface/EVAL-2B.jsonl` | 60 records, same shape |
| `data/program-surface/EVAL-4B.jsonl` | 30 records (`man/help/sub-00…09`), same shape |
| `data/program-surface/EVAL-summary.json` | per model: `all`, `by_kind`, `matched30`, `matched30_by_kind`, and per-doc scored rows (`hits`, `hits_long`, `hit_strict`, `nodash_hits`, `verified`, `invented`, `extra_verified`, `missing_examples`, …) |
| scripts | `eval_common.py` (decode/render/candidates), `eval_run.py` (resume-safe runner), `eval_score.py` (score + summary), `analyze.py` / `inv_class.py` (adds/loses, invented classes) — `~/.hermes/cache/scratch/codex-research-R1/eval/` |
| prior reference | `2-R21-llm-spec-extraction.md` (T1–T6 pilot), `data/closeout/P2-src/` (grammar-driven runner pattern), `docs/3-implementation/dataset-harness/build_eval_set.py` |

## 7. Proposed change list

1. **§32.8 model ladder — set the floor at 2B for `options` and `subcommands`; 0.8B for `summary` and short help only.** Evidence: 0.8B 30 % valid on man pages, 41.5 % recall, 78 % dash retention vs 2B 100 %/71.2 %/100 % (§3.1). No change to the rung order.
2. **§32.7 step 5 — the validator gate is `name ∈ full-document text` (case-sensitive), applied to every returned option token after splitting combined forms.** Evidence: 2B 3.9 %, 4B 26.4 %, 0.8B 3.8 % invented names; 4B's `flock(2)` table (§4.2). Also drop `--`/`-` from the returned form only when the document has the other form.
3. **§32.7 — the option name source stays the parser/regex; the extractor prompt should carry the parser's candidate list as context** (not as an exhaustive enum) and the parser's regex should be widened to `-[A-Za-z0-9?]`, bundled short groups, single-dash long names and `--[no-]` forms — the only verified value the models added (§3.5). This supersedes `2-R21` S1's "candidate list in the prompt" only in that the list is context, not an enum.
4. **Grammar/schema — do not raise `options.maxItems` above ~16, or drop the ceiling; the ceiling is filled.** Evidence: 0.8B duplicate fill 2.95 × unique on man, 23/60 cap-truncations. Alternatively set the GBNF terminator to stop on the first repetition — not expressible in GBNF, so the ceiling is the lever.
5. **Harvest job (R-PROG-9) — sanitise the input: render man pages, drop non-help captures like `sub-08` (KBuild config)**, keep `text_source` in the job record. Evidence: §2.4, §4.3.
6. **Set builder — fix `build_eval_set.py` to decompress and render before the regex** (or store the full candidate list, not a 15-item sample) and flag config dumps; a rebuild of the 60-doc set should follow, since the stored `n_options_regex` for 17 docs is noise (§2.4).
7. **Optional follow-up probe (not run here) — the semantic field**: re-run 2B/4B with an `options[].kind` enum on the same 60 docs to settle whether 4B is needed for anything at all; this run cannot answer it.
