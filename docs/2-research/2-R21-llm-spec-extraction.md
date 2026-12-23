# 2-R21 — Extracting a typed program spec from documentation with a local LLM (`R-PROG-7`)

| Field | Value |
|---|---|
| Item | `R-PROG-7` → `2-R21` |
| Roadmap § | `docs/3-implementation/21-codex-engine-program-surface-research.md` §3 row R-PROG-7, §4 protocol |
| Feeds | round 21 — exit criterion "measured or documented accuracy evidence and a stated model-size floor"; spec §32.7 step 5, §32.8 model ladder |
| Date | 2026-12-23 |
| Status | complete |
| Evidence grade | moderate — one published study on this exact task (GUIde, 20 commands) and one controlled small-model study (0.6B–4B, 14 tasks) agree; the host pilot is 16 documents × 2 models, not a benchmark |
| Fan-out | providers: research-fused + brave, exa, parallel, keenable, tavily, firecrawl, donsetch · queries: 8 angles × 9 calls = 72 · results: 1,203 · unique URLs: 745 (355 domains) · pages read: 11 |
| Host probes | 5 runs: pilot `p08` (0.8B, 16 docs), `p2b` (2B, 8 docs), `p08c` (0.8B, n=1800), `p08d` (schema `pattern`), deterministic `mandoc -T tree` baseline; 2 load/RSS probes (2B, 4B) |

## 1. Verdict

A local LLM can read a man page or `--help` output and emit a schema-valid `ProgramSpec`, but it must be the **second** stage, not the parser. Grammar-constrained decoding does the structural work completely — the host pilot's 0.8B and 2B runs produced **zero structurally invalid JSON when the output was allowed to finish**, and no option name they returned was absent from the source at a 900-token cap (0 of 119); with a larger budget 13 of 123 names fell outside the 6,000-char window, 12 of which occur in the unread part of the same page and one of which occurs nowhere in it. The published small-model study (arXiv 2609.23742, Sep 2026) confirms schema validity goes from 78.6–92.9 % native to **100 %** under constrained decoding for 0.6B–4B models. What the model gets wrong is typography and completeness: on rendered man pages **40–79 % (0.8B) and 35 % (2B) of option names lost their leading dash**, 0.8B recalled **17 %** of the source's long options against 2B's **43 %**, and the freed form filled every array to its schema `maxItems` (a 6-option page became `env: 20, files: 20, subcommands: 30`). The deterministic parser is better at names — `mandoc -T tree` enumerates 42 options for `ls`, 44 for `grep`, 33 for `tar`, 27 for `ssh` in one pass — so the design rule is **parse first (mdoc `.Fl`/`.Ar`, completion specs), LLM only for prose and for the residue the parser cannot type**, with a closed-world candidate list checked against the full document. Model floor: **0.8B is enough for short help blocks and one-line summaries; 2B is the minimum for classifying options in a man page** (semantic accuracy, not structure, is the scale-dependent part; published content accuracy 0.871→1.000 from Qwen-0.6B to Qwen-4B).

## 2. The research question

### 2.1 As posed by the roadmap

> **R-PROG-7** — Can a local LLM extract the spec from documentation, and how well? Prior art (doc → tool schema, NL2Bash, function-calling from docs); prompting and grammar-constrained output; validation and faithfulness checks; hallucination rates; model-size effects (0.8B/2B/4B); cost per program; when a deterministic parser must come first.

### 2.2 What the question involves

| Sub-question | What answers it | Decision it moves |
|---|---|---|
| `Q7.a` Prior art | published studies of doc→schema, NL2Bash, man-page→interface, docstring→JSON schema | whether the task is known-hard or known-solved; what accuracy to expect |
| `Q7.b` Published accuracy | per-study numbers with task and corpus | the accuracy prior for §32.8's model ladder |
| `Q7.c` Prompting strategy | zero/few-shot, chunking long pages, section-by-section, quote-then-extract, repair loops | the extractor's prompt contract (§32.7 step 5) |
| `Q7.d` Grammar-constrained output | P2 measurements + published CD studies | whether the schema can be guaranteed structurally (§30.5) |
| `Q7.e` Validation and faithfulness | invented-parameter studies; host pilot's name-against-source check | the validation gate and trust level (§32.4, §32.9) |
| `Q7.f` Model size | host pilot 0.8B vs 2B; published 0.6B–4B scale study | the model-size floor and ladder default |
| `Q7.g` Deterministic-first boundary | what `mandoc -T tree` / help regex recover without a model | which fields are `parsed` vs `extracted`; what the LLM is asked at all |

### 2.3 Scope

In scope: the extraction step only — doc text in, `ProgramSpec` fields out. Out of scope: which docs exist (R-PROG-3), the section/AST model (R-PROG-4), the argument-kind vocabulary (R-PROG-5), subcommand recursion (R-PROG-6), the job budget (R-PROG-9), prompt-injection and sandbox policy (R-PROG-10).

## 3. Background

### 3.1 What the specification commits to

`§32.7` fixes the pipeline order: "**Parse deterministically** what is structured: `mandoc -T tree` sections, mdoc macros, completion specs, the usage line" (step 4), then "**Extract with the local LLM** what is prose: summary, uses, argument kinds, effects … the schema is bounded and grammar-constrained; the model is told to quote the source; every option or argument name it returns is **validated against the source text** — a name that does not appear is dropped, not trusted" (step 5). `§32.8` makes the model a **per-host capability decision** (`harvest.model`, `harvest.measured_on`) chosen from a 0.8B/2B/4B ladder by measured wall-clock, schema validity, field completeness and factual accuracy. `§32.9` fixes trust levels (`parsed` > `extracted` > `inferred` > `reported`) and treats man/help text as attacker-controlled. This report tests those commitments; it does not reopen them.

### 3.2 State of the field

- **NL2Bash** (Lin et al., 2018, arXiv 1802.08979) is the ancestor: a corpus and semantic parser mapping English to Bash, not an LLM study. The modern benchmark descendants add execution-based equivalence (arXiv 2502.06858, 2025: 600 verified pairs, constrained decoding + parsing + in-context learning improve a model by up to **32 %**, but "model size remains the dominant factor").
- **The exact task has one published study.** *The Command Line GUIde* (VL/HCC Oct 2025, arXiv 2510.01453) prompts an LLM with a man page to emit an annotated CFG for 20 common commands. Mean parse rate **89.8 %**, mean **9.0/10** sample invocations recreatable, but: "naïvely prompting LLMs produced unusable grammars with many errors" — they needed a prompting-and-repair process; `rsync` failed because its man page is "exceptionally long"; `find` because its grammar is complex; `head`/`tail` failed on numeric flags absent from the man page; `uniq` on "uncommon shorthands … not described in its man page".
- **Small models under constrained decoding** are now measured directly: arXiv 2609.23742 (Sep 2026) benchmarks five models (0.6B–4B, three families) on 14 structured-output tasks; CD lifts schema validity from 78.6–92.9 % to **100 %** for every model, while content accuracy stays scale-dependent (Qwen-0.6B 0.871 native → 0.943 XGrammar; Qwen-4B 1.000); instruction-semantic failures are "CD-resistant"; throughput cost 1.6–3.7 % (XGrammar) vs 9–13 % (Outlines). **JSONSchemaBench** (arXiv 2501.10868, 2025) is the evaluation framework behind that claim.
- **Hallucinated parameters are a named failure class**: arXiv 2609.19425 (2026) gives a five-class taxonomy of tool hallucination and argues no gate can reject a call to a tool that does not exist — the defence is a closed-world resolver. That is exactly §32.7's "validated against the source": the engine already has the closed world (the doc text plus the deterministic option list).
- **Adjacent practice**: docstring→JSON-schema generation and OpenAPI-from-docs (SpeCrawler, arXiv 2402.11625; OOPS, arXiv 2601.12735) solve the same shape with LLM + deterministic extraction + validation; `langextract` (google, 2025) is the standing example of grounded, span-carrying extraction (quote-then-extract as a product, not a prompt trick).

## 4. Fan-out method and yield

| Provider | Calls | Results | Unique URLs | Failures | Median latency |
|---|---:|---:|---:|---:|---:|
| research (fused, `mode="research"`) | 8 | 160 | — | 0 | 3,282 ms |
| brave | 8 | 157 | — | 0 | 949 ms |
| exa | 8 | 160 | — | 0 | 766 ms |
| parallel | 8 | 160 | — | 0 | 826 ms |
| keenable | 8 | 80 | — | 0 | 747 ms |
| tavily | 8 | 160 | — | 0 | 378 ms |
| firecrawl | 8 | 140 | — | 1 | 939 ms |
| donsetch (paper + code, 16 calls) | 16 | 186 | — | 0 | 20 ms |
| **total** | **72** | **1,203** | **745** (355 domains) | **1** | — |

Queries (angles, one per line in `data/program-surface/R-PROG-7-fanout.jsonl`):
A1 LLM extract CLI tool schema from man page/help; A2 NL2Bash benchmark accuracy; A3 docstring→JSON schema generation; A4 hallucinated/invented parameters in tool calling; A5 quote-then-extract, chunking long documents, extraction prompts; A6 grammar-constrained decoding accuracy for small models; A7 man page → structured JSON, mandoc/mdoc macros; A8 OpenAPI generation from documentation.

**Fallbacks and failures.** The driver's first invocation (backgrounded) returned empty stdout for all 56 provider calls and was discarded and rerun in the foreground; the never-displayed diagnostic is that the web-search-plus plugin resolves keys through the active Hermes profile, not through a bare subprocess environment — recorded as an operational note, not a provider failure. Firecrawl produced one zero-result call. donsetch's GDELT/vertical index returned the same 6 URLs for `intent=paper` and `intent=code` on most angles (vertical index dedupes by page, not by intent). Pages read (14): arXiv 2510.01453 (abs + §IV Evaluation), arXiv 2502.06858 §5, arXiv 2609.23742 §4, arXiv 2609.19425, arXiv 2601.12735, arXiv 2402.11625, arXiv 2501.10868, arXiv 2508.05192, arXiv 1802.08979, mandoc `mdoc(7)`, explainshell, and three secondary schema-extraction articles.

## 5. Findings

### 5.1 `Q7.a` — Prior art: the task is real, published, and harder than it looks

| Study (date) | Task | Method | Headline result | Relevance to `R-PROG-7` |
|---|---|---|---|---|
| NL2Bash, arXiv 1802.08979 (2018) | English → Bash command | corpus + semantic parser | corpus 12k+ pairs; establishes the doc-grounded CLI task | ancestor; not an extraction study |
| LLM-Supported NL→Bash, arXiv 2502.06858 (2025) | NL→Bash with verified data | constrained decoding, parsing, ICL, IWL | method +32 %; "model size remains the dominant factor" | prompting method matters but does not close a model-size gap |
| **GUIde, VL/HCC 2025, arXiv 2510.01453** | **man page → annotated grammar** (options, args) for 20 commands | LLM prompt + repair loop | **mean parse rate 89.8 %; 9.0/10 recreatable**; naive prompting "unusable"; `rsync` (long page), `find` (nested grammar) failed | the closest prior art; confirms the failure modes the host pilot also hit |
| CD in small LLMs, arXiv 2609.23742 (Sep 2026) | JSON/function-calling extraction, 0.6B–4B | native vs Outlines vs XGrammar | schema validity 78.6–92.9 % → **100 %**; content accuracy scale-dependent 0.871→1.000 | the quantitative basis for "structure free, semantics scale-dependent" |
| JSONSchemaBench, arXiv 2501.10868 (2025) | constrained-decoding frameworks | benchmark | compliance is guaranteed, effectiveness varies | frames CD as necessary-not-sufficient |
| Tool-hallucination taxonomy, arXiv 2609.19425 (2026) | agents calling non-existent tools/args | measurement + closed-world resolver | hallucinated calls are outside any schema gate; only a closed world rejects them | justifies name-against-source validation |
| SpeCrawler arXiv 2402.11625 / OOPS arXiv 2601.12735 (2024–2026) | API docs → OpenAPI | LLM + deterministic structure + validation | usable specs, with hallucination and context-length as named limits | same recipe, different document type |

### 5.2 `Q7.b` — Published accuracy numbers that transfer

- **Parse validity of an LLM-built CLI grammar: 89.8 % mean** on 20 commands (GUIde Table I: 100 % for `sudo`/`xargs`/`echo`, 96.3 % `ls`, 95.7 % `grep`, 81.7 % `find`, 80.8 % `rsync`, 64.6 % `tail`, 52.9 % `head`; manually repaired `head`/`tail` reaches 96.9–97.1 %). Basis: arXiv 2510.01453 §IV, 2025-10.
- **Schema validity under CD: 100 % for 0.6B–4B**; **content accuracy**: Llama-1B 0.771 native → 0.986 XGrammar; Qwen-0.6B 0.871 → 0.943; Qwen-4B 1.000; Phi-4-mini 0.929 → 1.000. Basis: arXiv 2609.23742 §4.2–4.3, 2026-09.
- **No published study measures exactly our record** (summary, usage, args with arity+kind, env, files, subcommands) from man pages + `--help` on a host corpus; the numbers above bound it, the host pilot below measures it.

### 5.3 `Q7.c` — Prompting strategies: what the literature and the pilot support

| Strategy | Evidence | Verdict for the extractor |
|---|---|---|
| Naive zero-shot "emit the spec" | GUIde: "naïvely prompting LLMs produced unusable grammars with many errors" (arXiv 2510.01453 §III) | insufficient alone; needs a schema + repair/validation gate |
| Schema + grammar-constrained output | pilot: 0 malformed JSON in any completed run; arXiv 2609.23742 | **required**, and cheap (P2: +2.3–5.3 ms/token sampler tax) |
| Section-by-section / windowed input | GUIde failed on `rsync`'s "exceptionally long" man page; host pilot's `curl` page is 234 KB rendered vs a 6 KB window | **required** for long pages; one window per section (SYNOPSIS/OPTIONS/ENVIRONMENT/FILES) |
| Quote-then-extract | §32.7 already says "told to quote the source"; `langextract` productises span-grounded extraction | keep as an instruction; with a closed-world name check it is enforceable without span output |
| Repair loop (second pass on failures) | GUIde's parse rate is reported *after* manual repair; `tail`/`head` still short of 100 % | worth one retry on validation failure, not more |
| Few-shot examples | arXiv 2502.06858: in-context learning +2–4 points on GPT-class, less on small models | optional; costs prompt tokens on every program (2B prefill is 2.3 ms/token) |

Pilot field completeness for the 6 completed 0.8B runs: every record carried `summary` (52–204 chars), `usage` (33–107 chars) and `args`; `env`/`files` were **filled to the schema limit** (`20/20` on `chmod`, `sed`; `1/1` on `find`) rather than left empty when the page section was not in the window. The model is not good at "empty list" — see §5.5.

### 5.4 `Q7.d` — Grammar-constrained output is the cheap, decisive control

- Bounded grammar at 0.8B: **200/200 outputs valid** (P2, prior round), sampler tax **+2.3 to +5.3 ms/token**; pretty-printed JSON costs **1.7–1.9× tokens** (P2) — so the schema should be emitted compact (the pilot's JSON is 2-space pretty because llama.cpp's `-jf` pretty-prints; budget for it).
- Published: CD imports 1.6–3.7 % throughput (XGrammar) vs 9–13 % (Outlines) (arXiv 2609.23742 §4.2). llama.cpp's json-schema-to-grammar is in the XGrammar class on this host (P2's +2.3–5.3 ms/token on a ~26 ms/token decode = 9–20 %; measured on 0.8B under load).
- **Host pilot (measured):** with `-jf` (JSON-schema-derived grammar) and `n=900`, **6/16** outputs parsed and validated; the other **10 were truncated mid-JSON** (parser error "Expecting ',' delimiter" at ~2,200 chars, i.e. the 900-token cap), not malformed. `rsync` produced no parseable JSON at all and its text showed character doubling (`opopenrsync`, `aadddreesss`) under greedy decoding. With `n=1800` (`p08c`) the completed set grows; see §6.

### 5.5 `Q7.e` — Validation and faithfulness: the model quotes real names in the wrong form

Host pilot, both models, 24 completed documents (16 at 0.8B, 8 at 2B), 119 option entries:

| Check | 0.8B (`p08`, n=6 valid) | 2B (`p2b`, n=6 valid) | Basis |
|---|---:|---:|---|
| option entries returned | 38 | 81 | measured |
| **invented** (name absent from the window in any form) | **0** | **0** | measured |
| **undashed** (name present only as `-name`/`--name` in the source) | **30 (79 %)** | **28 (35 %)** | measured |
| long options in window recalled | 16.7 % mean | 42.6 % mean | measured |
| `grep` long-option recall | n/a (truncated) | **0.808** (21/26) | measured |
| `brew --help` (3 long options) | 1.000 | 1.000 | measured |
| `jq` (8 long options in window) | 0.0 (names all present, dashes stripped) | 0.750 | measured |

So the hallucination risk on **option names** is small and manageable, but the **typography** is not: a rendered man page sets `.Fl` options in bold as `-a`, and the model normalises to the bare word. Consequence: the current §32.7 rule ("a name that does not appear is dropped") would **drop 30 of 38 correct 0.8B names** unless the check normalises a bare name to `-name`/`--name` before validating — and if it does, the model's name field becomes nearly worthless as a signal, which is the argument for a closed-world **candidate list** instead: the deterministic parser enumerates the page's options, the model only assigns `arg`/`kind`.

With a 1,800-token budget (`p08c`) the picture changes on one axis only: 13 of 123 names were absent from the 6,000-char window, but 12 of those are options in the unread remainder of the same page and just 1 is not in the page at all. The closed-world check must therefore run against the **full document** (or the parser's candidate list over the full document), not against the window the model was shown; otherwise a faithful model's parametric recall is scored as invention and dropped.

Second faithfulness defect: array inflation. `chmod` and `sed` returned `env: 20, files: 20, subcommands: 30` (the `maxItems` ceiling) on windows that mention few or no environment variables. A count check (values must also appear in the doc) would reject them; a tighter schema (no `maxItems` above ~8; separate audit of array lengths) would prevent them.

Published corroboration: instruction-semantic failures survive CD (arXiv 2609.23742 §4.3, Qwen-0.6B emits one of two required calls "because the schema permits it"); tool-hallucination taxonomy (arXiv 2609.19425) says the same for arguments no schema declares.

### 5.6 `Q7.f` — Model size: 0.8B is a summariser, 2B is an option classifier

Host pilot, same 6,000-char windows, `--temp 0 --seed 42`, `-ngl 999 -t 4`, grammar-constrained, cap 900 output tokens:

| Metric | Qwen3.5-0.8B | Qwen3.5-2B | Basis |
|---|---:|---:|---|
| documents, completed (valid JSON) | 16 → 6 | 8 → 6 | measured |
| option entries | 38 | 81 | measured |
| invented names | 0 | 0 | measured |
| undashed names | 79 % | 35 % | measured |
| mean long-option recall | 0.167 | 0.426 | measured |
| mean wall per document (cap 900 tok) | **13.7 s** (7.9–18.0) | **23.5 s** (12.3–34.1) | measured |
| decode rate | 26.1 ms/tok (38.3 tok/s) | 46.0 ms/tok (21.8 tok/s) | measured |
| prefill rate | 1.48 ms/tok (675 tok/s) | 2.30 ms/tok (434 tok/s) | measured |
| load time | ~1 s | 3.85 s | measured |
| peak RSS | ~0.88 GB | ~1.6 GB | measured (`ps`) |
| 4B reference | — | 105.9 ms/tok decode, 7.40 ms/tok prefill, 2.25 s load, **3.16 GB RSS** | measured, concurrent load |

Pilot's qualitative failure modes at 0.8B: repetition loops inside the grammar (`rsync`), truncation, array inflation, option counts far below the deterministic parse (`ls`: model 25 at 2B vs parser 42). At 2B the JSON is well-formed to the end, the 16 most common options of `ls` come back with correct `arg` flags, and `grep` reaches 0.81 long-option recall.

Published scale evidence agrees: content accuracy rises 0.871 → 1.000 from Qwen-0.6B to Qwen-4B under XGrammar (arXiv 2609.23742), and model size is "the dominant factor" in NL→Bash (arXiv 2502.06858). **Model floor: 2B for man-page option classification; 0.8B acceptable for the summary/usage fields and for short help blocks (467-char `brew --help`: 5 options, 0 invented, recall 1.0 at 0.8B).**

### 5.7 `Q7.g` — What the deterministic parser already recovers (the boundary)

`mandoc -T tree` over the same 12 man pages (`data/program-surface/PROG-r7-detparse.json`), counting unique option names from `Fl` elements:

| Page | mdoc `Fl` options | line-start regex fallback | LLM options (2B) |
|---|---:|---:|---:|
| `ls` | **42** | 24 | 25 |
| `grep` | **44** | 23 | 21 |
| `tar` | **33** | 15 | 15 |
| `ssh` | **27** | 14 | — (truncated) |
| `ps` | 19 | 29 | — |
| `find` | 14 | 18 | — |
| `sed` | 7 | 11 | — |
| `date` | 4 | 9 | — |
| `chmod` | 3 | 7 | 11 |
| `jq` (man(7)) | 0 | 8 | 6 |
| `curl` (man(7)) | 0 | 6 | — |
| `rsync` (`.so` include, doc(7)) | 0 | 0 | — |

Basis: measured. mdoc pages parse deterministically with **3–44 names, zero model cost**; man(7)/doc(7) pages (`jq`, `curl`, `rsync`) need the `.TP`-line fallback or the LLM. This is the boundary §32.7 assumes and the pilot confirms: the parser owns names, the model owns prose and typing. It is also why the pilot's LLM option recall is the wrong metric to optimise — the parser is strictly better at the set, the model's value is the `kind`/`arg` column that the parser cannot infer.

## 6. Try-outs and evaluation

| # | Try-out | Method | Result | Verdict | Artifact |
|---|---|---|---|---|---|
| T1 | `p08` — 0.8B, 16 docs, cap 900 tok | `llama-completion -jf schema -no-cnv --temp 0 --seed 42` on 6,000-char windows of 12 man pages + 4 help outputs | 6/16 valid; 10 truncated mid-JSON; 38 options, 0 invented, 30 undashed; mean 13.7 s | **pilot, not benchmark**; truncation dominates the validity figure | `PROG-r7-pilot-p08.jsonl` + `-score.json` |
| T2 | `p2b` — 2B, 8 docs, cap 900 | same prompt/schema | 6/8 valid; 81 options, 0 invented, 28 undashed; mean 23.5 s | 2B's structure holds; dashes still dropped on man pages | `PROG-r7-pilot-p2b.*` |
| T3 | `p08c` — 0.8B, 16 docs, cap 1800 | budget separates truncation from malformation | **10/16 valid**; 123 options, 49 undashed, 13 window-absent (12 real elsewhere in the page, 1 invented); mean 20.8 s | truncation, not malformation, is the residual failure | `PROG-r7-pilot-p08c.*` |
| T4 | `p08d` — schema `pattern: "^-{1,2}[A-Za-z0-9]"` on option names, 4 docs | does the grammar fix the typography? | **pattern not enforced** (identical `jq` output, 8 undashed); 1/4 valid at 900 tokens | validation must normalise; grammar cannot | `PROG-r7-pilot-schema-pattern.json` |
| T5 | Deterministic baseline | `mandoc -T tree` `Fl` walk + line-start regex | 3–44 options/page, 0 ms model time | the parser is the name source | `PROG-r7-detparse.py/.json` |
| T6 | Per-size decode probe | `--perf` on one prompt | 0.8B 26.1, 2B 46.0, 4B 105.9 ms/token; RSS 0.88/1.6/3.16 GB | feeds 2-R23 budget | `PROG-r7-pilot-docs/*.err` |

Pilot conditions: macOS 27.3.1, M1, 8 cores, llama.cpp 1.2.0 `llama-completion`, `-ngl 999 -t 4`, greedy, Qwen3.5-{0.8B,2B,4B}-Q4_K_M, 6,000-char windows (`char` cap chosen to be comparable across models, ~1,670 prompt tokens). The host was shared with web-search fan-out; the 4B probe and part of `p08c` ran concurrently, so the 4B prefill figure is pessimistic (135 tok/s vs 675 tok/s at 0.8B). The sample is 16 documents from one host, one OS, one language; percentages are pilot-scale.

### 6.1 Additional pilot runs (T3, T4)

**T3 — `p08c`: 0.8B, 16 docs, cap 1800 tokens.** 10/16 schema-valid (up from 6/16 at 900); the 6 that still fail are cut at the cap, with outputs of 4.0–4.7 KB. 123 option entries, 49 undashed (40 %), mean wall 20.8 s. **13 names are absent from the 6,000-char window — and 12 of those 13 occur in the unread remainder of the same man page** (`grep`: `-l -m -n -o -p -q -s -u -v -w -x -z`), with only one (`-t`, not a macOS grep option) absent from the page entirely. Two consequences:

1. The model fills gaps from parametric knowledge; the §32.7 closed-world check must run against the **full document**, not the window shown, or it drops 12 correct names to catch 1 wrong one.
2. 0.8B runs to alphabet completion on `grep` — 21 single-letter "options" (`A B C E f H i l m n o p q r s t u v w x z`), plus `egrep/fgrep/zgrep` listed under `subcommands` (they are aliases, not subcommands). Both are schema-legal and semantically wrong: the "quote the source, list only what appears" instruction is not obeyed at this size when the output budget is generous.

**T4 — `p08d`: grammar `pattern` on option names.** A JSON-Schema `pattern: "^-{1,2}[A-Za-z0-9]"` on `options[].name` was **not enforced** by llama.cpp 1.2.0's json-schema-to-grammar: `jq` returned the same 8 undashed names as the unconstrained run (byte-identical output), and 3 of 4 runs truncated. So dash enforcement must live in the validator (or a hand-written GBNF, as in P2), not in a schema `pattern`. `UNVERIFIED` whether this is a version limitation or an interaction with the array/items schema; the observed behaviour is what the pipeline would get.

## 7. Observations

1. **The prompt window, not the model, sets the ceiling.** 6,000 chars is ~1,670 tokens and covers the SYNOPSIS plus the first third of a typical OPTIONS list; `curl`'s rendered page is 234 KB (≈58k tokens, 39× the window). Any per-page extraction is per-section, and completeness is only measurable against the window.
2. **The model will not emit an empty list.** Given `maxItems: 20` it emits 20. Schema limits are treated as targets; either the grammar drops the bound or the validator applies the same "must appear in source" rule to every array element.
3. **Pretty-printed JSON is 1.7–1.9× the tokens of compact** (P2) and llama.cpp `-jf` pretty-prints. On a full surface that is hours, not milliseconds — the extractor should ask for compact output explicitly (a `-no-pretty`-style schema or post-parse reformat).
4. **The man(7) vs mdoc split is the real parser problem**, not model capability: 4 of 12 pages in the sample are not mdoc and the AST recovers 0 options from them.
5. **Greedy decoding is not stable enough at 0.8B on long inputs**: `rsync` degenerated into doubled characters. A repetition check (max n-gram repetition) is a cheap pre-validation.

## 8. Suggestions

1. **S1 — Close the world before generating** (days) — run the deterministic parser first; pass the option names it found as the candidate list in the prompt and require `options[].name ∈ candidates` in the schema (enum from the list is impossible for long pages, so validate post-hoc and drop anything else). Implies: §32.7 step 5 wording, §32.4 trust levels (`parsed` names, `extracted` kinds).
2. **S2 — Normalise names in the validator; do not rely on a grammar `pattern`** (<1 h) — dash-normalise (`name` → `-name`/`--name` if that exists in the full document) and validate against the full document plus the parser's candidate list. The `pattern` experiment (`p08d`) showed llama.cpp 1.2.0 does not enforce it. Implies: Annex P schema, validator rules.
3. **S3 — Set the model floor at 2B for man-page options, 0.8B for summaries and short help** (1 line in `harvest` policy) — publish the ladder as a table in §32.8: `summary/usage → 0.8B`, `options[].arg/kind → 2B`, `4B` only where the host has ≥4 GB to spare. Implies: §32.8 default.
4. **S4 — Window by section, not by character** (days) — cap the prompt at SYNOPSIS+DESCRIPTION+OPTIONS-head, chunk long OPTIONS, and record which section each field came from. Implies: R-PROG-4 integration; extractor contract.
5. **S5 — Validate every array element against the source, and drop `maxItems` ceilings above 8** (<1 h) — a single `must appear in source` check on env/files/subcommands kills the inflation defect seen on `chmod`/`sed`.
6. **S6 — One repair pass, no more** (days) — on validation failure re-ask once with the failed field names; GUIde needed a repair loop for 6 of 20 commands and still left `head`/`tail` below 60 % before manual fixes. Implies: harvest job's retry policy (R-PROG-9).

## 9. Summary

- Structurally, a 0.8B–4B model under a JSON-schema grammar is reliable: published CD studies put schema validity at 100 %; the host pilot produced **0 malformed** JSON among completed runs, and 6/16 (n=900) then 10/16 (n=1800) runs were truncated at the token cap.
- Semantically, names are quoted but not faithfully *typed*: 40–79 % (0.8B) / 35 % (2B) of option names lost their dashes; 0 of 119 absent at a 900-token cap, 13 of 123 window-absent at 1800 (12 real elsewhere in the page, 1 invented).
- Recall is the scale-dependent part: 16.7 % (0.8B) → 42.6 % (2B) long-option recall; published content accuracy 0.871 → 1.000 across 0.6B → 4B.
- `mandoc -T tree` recovers 3–44 option names per mdoc page with no model; it is strictly better than the LLM at the set, and cannot infer kinds.
- Cost: 13.7 s (0.8B) / 23.5 s (2B) per 6k-char document at a 900-token cap (20.8 s at 1800); 26.1 vs 46.0 ms/token decode; this is the input to 2-R23.

## 10. Conclusion

Position: **accept the LLM as the extractor of prose and kinds, never as the enumerator of names**; require grammar-constrained output (already decided, P2), a closed-world candidate list from the deterministic parser, a dash-normalising validator, and a model floor of 2B for man-page option typing with 0.8B allowed for summaries and short help. Confidence: moderate — one exact-task published study and one small-model scale study align with a 24-document host pilot, but the pilot's validity number is confounded by the token cap and the sample is one host. What would change it: a 200-command evaluation across mdoc and man(7) pages with a fixed 2,000-token output budget, measuring per-field accuracy for kinds and arities against a hand-labelled set.

## 11. Sources

**Primary (measured on this host)**: `PROG-r7-pilot-*.jsonl/-score.json` (this round); `PROG-r7-detparse.json`; P2 `R2-*` grammar measurements (prior round); P7 `P7-m1-acceleration.md` (ms/token, RSS).

**Published**: Lin et al., *NL2Bash*, arXiv 1802.08979 (2018); *LLM-Supported Natural Language to Bash Translation*, arXiv 2502.06858 (2025); *The Command Line GUIde: Graphical Interfaces from Man Pages via AI*, arXiv 2510.01453, VL/HCC (2025-10); *Constrained Decoding Eliminates Structural Failures in Small LLMs but Reveals a Scale-Dependent Semantic Gap*, arXiv 2609.23742 (2026-09); *Closed-World Resolution Against Tool Hallucination in LLM Agents*, arXiv 2609.19425 (2026); *JSONSchemaBench*, arXiv 2501.10868 (2025); *SpeCrawler*, arXiv 2402.11625 (2024); *OOPS: Automated generation of REST API specification via LLMs*, arXiv 2601.12735 (2026); *AI-assisted JSON Schema Creation and Mapping*, arXiv 2508.05192 (2025); `mdoc(7)` (mandoc.bsd.lv).

**Secondary**: `theneuralbase.com` "tool schema from docstrings" (2026, U); `amitness.com/posts/function-calling-schema` (U); `salmanq.com` "LLM tool call hallucination" (U); `google/langextract` repo (2025).

## 12. Proposed change list

| Target | Change |
|---|---|
| spec §32.7 step 5 | add: candidate list from step 4 is passed to the model; option names are validated after dash normalisation; every array element validated against the source |
| spec §32.8 | state the ladder: 0.8B summary/usage + short help; 2B option typing; 4B optional |
| Annex P `ProgramSpec` | option `name` pattern `^-{1,2}`; array bounds ≤ 8 without inflation |
| R-PROG-9 (`2-R23`) | consume the 13.7 s / 23.5 s per-program figures and the 26/46 ms/token decode rates |
