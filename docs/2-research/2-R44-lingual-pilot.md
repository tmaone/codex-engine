# 2-R44 — Lingual vendoring pilot: defect fixes, the anchored produce, the 2B ablation

| Field | Value |
|---|---|
| **Item** | Phase 1.x, study part 2 — fix the card defects 2-R43 §5 C.3 found; run the record-level ultra-tier produce on the cases' subjects and the system knobs; measure the s/record, gate yield and token cost; run the client-model ablation (deterministic text vs vendored text vs vendored+P0 prompt) on the 44 authored cases and the 71 runtime cases |
| **Status** | complete — defects fixed and cards rebuilt; 110 lingual assets produced and gated; ablation run on the 2B client (2 arms × 3–4 conditions). **Verdict: vendored record text is worth it for `card.description` and `system_knob`, not for `option.description` at a 2B client — the gate admits 35 % of the option texts, the text moves no measurable behaviour, and the corpus costs ~289 h.** The prompt is the bigger lever |
| **Basis** | 2-R43 (floors, audit, cases), protocol 26 (`26-lingual-vendor-protocol.md`), 2-R42 (ultra tier + recipe), 2-R26/2-R35 (P0–P3 preambles, runtime harness), rebuilt card store (`data/cards`, v1.1, 9,503 cards, 106,501 options) |
| **Host** | macOS 27.3.1 arm64, Apple M1, 16 GB, llama.cpp 1.2.0 build 13368; `iogpu.wired_limit_mb = 13824` (was already raised by the owner — the 2-R42 §4.4 recipe as written was used); colima stopped and hindsight SIGSTOPped for the GPU runs, both restored |
| **Artifacts** | `LINGUAL-pilot.json`, `LINGUAL-ablation.json`, `LINGUAL-defects.json`, re-run `LINGUAL-audit.json`; code `probes/lingual/{vendor.py,pilot_report.py,ablate.py,ablation_report.py}`, `eval/lingual/run_ablation*.sh`, `eval/ultra/start_ultra_recipe.sh`; store `data/lingual/` (git-ignored: `releases/2026-12-25.1/records/*.jsonl`, `subjects.json`, `ablation/`) |

---

## 1. Verdict

**1. The card defects were one parser shape class, and fixing it recovered 11,932 option records.**
The GNU `sed` miss was not a sed-specific bug: help2man writes option headers as **`.HP` + a plain tag line +
`.IP` body**, pod2man/POSIX pages write them as **`.IP <tag> [indent]`** blocks, asciidoctor (util-linux) writes a
**plain tag line followed by `.RS`/`.RE`**, mdoc uses **`.TQ`** continuations, and groff/find/X pages use
**single-dash long forms** (`-asc-height`, `-daystart`, `-X32_64`). The scanner recognised only `.It` and `.TP`.
After the class fix (`probes/graph/roff.py` + `helptext.parse_header`) and a full rebuild: **94,569 → 106,501
options (+12.6 %)**, `sed` now carries `-n -e -f -i -E` in 8 of the 9 snapshots (gentoo's sed card, 9 options
and 0 man options, is unchanged), `grep` 84 forms (47 man blocks), `tar` 215 forms, `arch/curl` 330 forms and
278 man blocks (0 parsed before the fix), `addr2line` 28, `agetty` 58; `check_cards` 9,503/9,503 valid, 0 invalid; option
description p50 **6 → 8 words**. Cards with `man_used` and `n_man_opts = 0`: **2,895 → 1,181 (−1,714, 59 %)**.
The remaining 1,181 are classified (`LINGUAL-defects.json`): **804** pages have no option list at all (prose or
NAME-only), **174** document options inline in DESCRIPTION only (`.B \-x` prose mentions — a different extractor,
not built), **87** an OPTIONS section with a flat prose list, **53** no man file on disk (alpine busybox), **43**
stub pages (≤ 40 words), **11** fragments, **9** residual `.IP --` dash bullets. No option record is invented for
a page without an option list. DEF-3 (no `subcommands` field) and DEF-4 (`outcome` template, 96.5 %) are
unchanged — both are structural, not parser shapes.

**2. The anchored produce costs ~2.5× the 2-R43 estimate and the gate rejects most of it.**
110 records: 57 `option.description` (the option records the 44 cases name), 49 `system_knob` (of 82 knobs; only
49 have a man-page paragraph anchor), 4 `card.description` (ls, tar, sed, sysctl on ubuntu — the card-level
slice). **s/record**: 6.24 median / 9.77 mean per option (attempts: 36 once, 21 twice), 11.08 / 13.26 per knob,
78.7 / 226.9 per card; **tokens** p50 281 in / 78 out (option), 382 / 148 (knob), 2,336 / 1,017 (card);
388 in / 150 out per record overall. The 2-R43 **~4 s/record was a 1-attempt, ~25-token-output estimate**; the
real option record is ~78 output tokens and 37 % need a regeneration → **9.77 s/record mean → 289 h for the
106,501 options**, 18 min for the 82 knobs, **145 h for the 2,308 card descriptions** (at the measured 226.9 s
mean incl. retries; 2-R42's 115 s/card had no JSON schema and no retry).

**3. The gate does not transfer from 400-word documents to 1–3 line anchors.**
Strict G-L2 (mean strict content-token support ≥ 0.80, sentences < 0.6 dropped) passes **38/110 (34.5 %)**:
options **12/57 (21 %)**, knobs **22/49 (45 %)**, cards **4/4**. The failures are the metric, not truth: a
faithful condensation scores 0.0 because its one sentence is below 0.6 and gets dropped (`cp -R`: 0.385 strict /
0.462 loose), and "Recursively copies …" fails the action-verb proxy 14 times because the audit's
`starts_with_verb` only looks at the first token. A record-level variant **v1.1-record** (stemmed/loose support,
verb within the first words) passes **54/110 (49 %)**: options **20/57 (35 %)**, knobs **30/49 (61 %)**, cards
4/4. **1 invented term in 110 records** (`--arg`, from `xargs -I`), 0 invented numbers, 2 below-floor
(5-word extractions left as extractive). Either way two thirds of the option texts are rejected or fall back to
extractive — the feed is thin at record level, exactly where the anchors are 1–3 lines.

**4. The ablation is null: the vendored text changes nothing at the 2B client.**
Runtime arm (71 cases, 2-R35 harness, per-turn grammar): the baseline is reproduced **exactly**
(A0 = 0.535 / 0.704 / slot 0.722), the rebuilt card text gives 0.521 / 0.667, and **B (vendored) gives
0.521 / 0.667 — 0 fixes, 0 regressions, identical answers on every case**. Authored arm (42 of 44 cases; D21
and D23 have no expected program): A 0.095 e2e (identity+presence scoring), B 0.071 — **0 fixes, 1 regression**
(K17 `tar -czf`, `-c` dropped). **C (B with a P0-style minimal prompt)** moves things: runtime 0.535 / 0.648
(5 fixes, 4 regressions — unavailable/refuse cases improve, two value cases regress), authored 0.024 (from
0.095; 1 fix, 3 regressions). **The prompt is the variable that matters; the vendored text is not.** Asked
whether vendored text closes the 2B↔4B gap: it cannot, because B does not move the 2B at all; the 4B arm was
not run (time) and 2-R36's 4B extraction margin (+2.6 / +1.7 points) remains the only 4B reference.

**5. What is worth producing.** `card.description` (4/4 pass, 686 words p50, support 0.873 strict / 0.935 loose,
0 invented, 79 s median) — the 2-R42 verdict stands and this pilot confirms it with the record schema and a
JSON schema instead of free JSON. `system_knob` (61 % pass, 27 words p50, 11 s, 0 invented, 18 min for all 82)
— worth it for the 49 anchored knobs and it gives the system landscape prose it does not have today. **Not
`option.description` at 2B**: 35 % gate yield, 289 h, no behavioural change, and the enriched records can even
cost a case (A0→A on the runtime arm: 3 flips, 1 fix / 2 regressions, from the new `du --files0-from` /
`tar --keep-old-files` distractors the parser fix added).

## 2. Defect fixes (step 1)

| id | defect | fix |
|---|---|---|
| DEF-1 | GNU sed 6 families miss `-n -e -f -i -E` (2-R43 C.3) | class fix in `probes/graph/roff.py`: option blocks scanned as **hp** (`.HP` + tag + `.IP` body), **ip** (`.IP <tag> [indent]`, pod2man/POSIX), **pt** (plain tag + `.RS`/`.RE`, asciidoctor), **TQ** (as `.TP`); pod2man paired short+long tags merged (`.IX`/`.PD` gap, block without body); `.IX`/`.PD`/`.TQ` skipped in render; `_ip_tag_text` strips quotes and the indent. `probes/graph/helptext.py` `parse_header`: single-dash long forms (`-asc-height`, `-daystart`) accepted as style `long`. Cards rebuilt (`cards/build_cards.py`), `check_cards` clean, `probes/lingual/audit.py` re-run |
| DEF-2 | 2,895 cards `man_used` with `n_man_opts = 0` (1,250 also help 0) | 1,714 fixed by DEF-1; 1,181 left, classified in `LINGUAL-defects.json`: 804 no option list (prose/NAME-only), 174 inline-only, 87 prose OPTIONS list, 53 no man file, 43 stub, 11 fragment, 9 residual dash bullets. No record invented |
| DEF-3 | no `subcommands`/mode-word field | unchanged (structural; protocol 26 §11) |
| DEF-4 | `outcome` template on 96.5 % | unchanged this round (kind `card.outcome` in the floors table; the pilot produce covered option/knob/card-description) |

Numbers: `before` {cards 9,503, options 94,569, man_used∧n_man_opts=0 2,895, ∧help=0 1,250} → `after` {9,503,
**106,501**, **1,181**, 876}; option.description p50 6 → 8 words; `G8_description` 2,289; commit `d74911d`.

## 3. The produce (steps 2–3)

**Subjects** (`probes/lingual/vendor.py subjects`, `data/lingual/subjects.json`): 57 option records (every
`expected.option_forms` form of the 44 cases, on the case's host(s), one record per (host, program, form)), 82
knobs of `LINGUAL-system.json` (49 with a located man-page paragraph, 8 undocumented T6 candidates, the rest
with `doc: null`), 4 cards (ls, tar, sed, sysctl on ubuntu, `available_words ≥ 400`).

**Protocol conformance**: every asset is the protocol 26 §2 record (text, anchor file/span/quote, evidence,
fields, aspects, metrics, gate, floor, producer, release, text_sha256), anchors are the card's own provenance
spans (option) or the man-page NAME + paragraph (knob) or the 12k-char document window (card). Prompt family
`P-desc-opt-v1`, `P-knob-v1`, `P-desc-card-v1`: anchored prompt ("use only what the ANCHOR states … do not add
conventions"), JSON shape by `json_schema` with `{text, claims[]}` for options/knobs (claims carry the sentence
and its anchor quote), one regeneration naming the failing rule, then fall back to the extractive text with
`needs_review`.

| kind | n | words p50 | support strict / loose p50 | strict pass | v1.1 pass | invented | s/record med / mean | tok in / out p50 | attempts |
|---|---:|---:|---|---:|---:|---:|---|---|---|
| card.description | 4 | 686 | 0.873 / 0.935 | 4/4 | 4/4 | 0 | 78.7 / 226.9 | 2,336 / 1,017 | 2,2,2,2 |
| option.description | 57 | 15 | 0.714 / 0.800 | 12 (21 %) | 20 (35 %) | 1 | 6.2 / 9.8 | 281 / 78 | 36×1, 21×2 |
| system_knob | 49 | 27 | 0.800 / 0.846 | 22 (45 %) | 30 (61 %) | 0 | 11.1 / 13.3 | 382 / 148 | 41×1, 8×2 |
| **all** | **110** | 21 | 0.767 / 0.833 | **38 (34.5 %)** | **54 (49 %)** | 1 | 9.0 / 19.2 | 388 / 150 sum-mean | |

Timing probe: the whole produce is the probe (110 anchored records, 1,207 s for 106 option+knob records; the
4 cards 908 s). Extrapolation at the measured means: **106,501 options × 9.77 s = 289 h**; 82 knobs = 18 min;
2,308 cards × 226.9 s = 145.5 h. Compare 2-R43's unverified ~4 s/record (~105 h): the estimate was 2.5× low.

Examples (ingestible in the report, all from the release):

| record | deterministic (today) | vendored (adopted) |
|---|---|---|
| ubuntu `ls -a` | Do not ignore hidden files (files with names that start with '.'). | Do not ignore hidden files, whose names start with '.'; the flag takes no value. |
| macos `grep -r` | Recursively search subdirectories listed. (i.e., force grep to behave as rgrep | Search subdirectories listed recursively; takes no value, forcing grep to behave as rgrep. (support 0.385 strict → **rejected**, extractive kept) |
| macos `tar -c` | Create a new archive containing the specified items. The long option form is --create. | creates … ; the long option form is --create. (**rejected**: G-L4/G-L6 value-kind aspect on a nullary option) |
| ubuntu card `ls` | extractive 400-word band | 706 words, support 0.869, adopted |

## 4. The gate at record level (a finding, not a nuisance)

- **G-L2 (support) with a 1–3 line anchor is a morphology test as much as a faithfulness test**: strict
  content-token overlap gives `cp -R` 0.385 for "copies directories recursively, follows symbolic links, and
  continues copying despite errors", and because the single sentence is < 0.6 it is dropped and the mean
  becomes **0.0** (17 option records show `G-L2 support 0.0` this way). Loose (stemmed) support 0.46 for the
  same text.
- **G-L4 action-verb** with `audit.starts_with_verb` (first token only) fires on adverb-initial sentences
  ("Recursively copies …", 14 records). v1.1-record accepts a verb within the first words.
- **G-L4/G-L6 value-kind** fires on nullary options whose anchor does not state a kind (11) — the record's
  `value_kind` is null but the gate's clause keys on `arity != nullary`.
- **v1.1-record** (stemmed support ≥ 0.80 + relaxed verb) is the recommendation for records; the strict rule
  stays for `card.description` (where it was calibrated and passes 4/4). Reported both in every record.

## 5. The ablation (step 4)

Client: **Qwen3.5-2B-Q4_K_M** (sha256 `aaf42c8b…699223`, re-downloaded to `data/models/` — it was not in this
checkout), `probes/engine-matrix` (llama-cpp-2 0.1.161 + llguidance 1.11.0, Metal, greedy), per-turn grammar
exactly as 2-R35. Arm R = 71 runtime cases through the 2-R35 retrieval+candidate harness; arm L = 42 authored
cases (expected program + 3 distractors, options ranked lexically + the expected ones always included, answer
`{program, options[], value}` under a JSON schema). Conditions: **A0** the 2-R35 text (baseline), **A** the
rebuilt card text (today), **B** = A with the vendored assets (41 options, 46 knobs, 4 cards in the release as
first gated — see §6), **C** = B with a P0-style minimal system prompt.

### Arm R — 71 runtime cases

| cond | text | e2e all | e2e ok-subset | slot norm | program | operation | valid | prompt tok p50 | latency med |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| A0 | 2-R35 graph text | **0.535** | 0.704 | 0.722 | 0.833 | 0.815 | 1.000 | 1,979 | 4.65 s |
| A | rebuilt card text | 0.521 | 0.667 | 0.685 | 0.833 | 0.778 | 1.000 | 2,080 | 5.02 s |
| B | A + vendored | 0.521 | 0.667 | 0.685 | 0.833 | 0.778 | 1.000 | 2,084 | 5.08 s |
| C | B + P0 prompt | 0.535 | 0.648 | 0.648 | 0.815 | 0.759 | 1.000 | 1,899 | 4.87 s |

A→B: **0 fixes, 0 regressions** (per-case identical). A0→A: 3 flips (O28 `du`, V20 `tar` ok→wrong; H01
hostsplit wrong→ok) — the parser fix's new records act as distractors. A→C: 5 fixes / 4 regressions (the P0
prompt returns `unavailable` on three more gap/refuse cases, H10/R03/R04; V02/V03 value cases regress).

### Arm L — 42 authored cases

| cond | program | options exact (ident.) | options subset (ident.) | value presence | e2e (ident.) | e2e strict | prompt tok p50 | latency med |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| A | 0.952 | 0.167 | 0.619 | 0.619 | **0.095** (known 0.19, diverse 0.00) | 0.048 | 2,511 | 5.46 s |
| B | 0.952 | 0.143 | 0.595 | 0.619 | 0.071 (known 0.14) | 0.048 | 2,499 | 5.53 s |
| C | 0.929 | 0.095 | 0.595 | **0.810** | 0.024 (known 0.05) | 0.000 | 2,425 | 6.01 s |

A→B: **0 fixes, 1 regression** (K17, `tar -czf` → `-c` dropped). B→C: 1 fix / 3 regressions (ident). The
program is right 95 % of the time and the options are the hard part — exactly where the text is thin — and the
vendored text did not move it.

### What this says

1. **The vendored option sentence is not the lever at 2B.** Replacing 1–8-word descriptions with gated 15-word
   sentences (and 4 card descriptions with 686-word ones) changes no answer on the runtime harness and costs one
   case on the authored set. This matches 2-R43 §3 A1 (W14: descriptions move models above 7B, not below).
2. **The prompt is the lever** — on the authored arm the richer system message is worth 0.071 e2e over the P0
   form (+3 cases), on the runtime arm the rich 2-R35 prompt vs P0 is ±1 case on `e2e all` but −2 on `ok subset`
   and −2 on program accuracy.
3. **Option-set resolution is the bottleneck** (options-exact 0.14–0.17, value presence 0.62), not program
   selection (0.95). A vendored asset would have to change option choice; it does not.

## 6. Limits

- **B pool**: the ablation's B used the release as first gated, **41 option + 46 knob + 4 card assets**; the
  corrected v1.1-record gate (§4) rejects 21 of those option records and 16 knobs, leaving **20 / 30 / 4**. B was
  not re-run on the smaller pool (time); since B ≡ A on the larger pool, a subset cannot produce an effect, but
  the B rows overstate what the gate would actually adopt.
- **Arm L scoring**: the authored cases name expected values like `archive.tar.gz` or `https://…` that the model
  cannot know; `value_acc` is therefore reported beside `value_presence`. e2e is reported in two forms: strict
  (form-set equality + exact value, 0.048) and identity+presence (any form of the option counts, value present
  or absent as expected, 0.095). Both are consistent across A/B/C.
- **4B not run** (`Qwen3.5-4B-Q4_K_M` was downloaded, 2.74 GB, for the 2B↔4B question; no time left for the
  3×4 min run). With B ≡ A at 2B the gap question is moot for the vendored text, but the 4B row on the authored
  set is the one measurement that could still change the option-text verdict for a bigger client.
- **Card slice is 4 cards**, not a distribution; the 4 all needed a second attempt (the schema `maxLength`
  and `maxItems` are not enforced by llama.cpp 1.2.0 — the first tries ran to `n_predict` and were truncated).
- **Knob coverage**: 49/82 knobs have a paragraph anchor; the other 33 (`doc: null`, plus the 8 T6 candidates:
  `kern.maxfiles`, `iogpu.wired_limit_mb`, `/etc/vconsole.conf`, `/etc/profile.d`, `/etc/ld.so.conf.d`,
  `DYLD_LIBRARY_PATH`, `DYLD_INSERT_LIBRARIES`, the `defaults` domains) need curated anchors first.
- **One host, one quantisation, one client, greedy, one seed.** Everything is single-run; the deltas of 1–3
  cases (0.014–0.043) are inside noise for n=42–71.
- **The 2B model file was not in the checkout**; `Qwen3.5-2B-Q4_K_M.gguf` (sha256 matches 2-R33) and the 4B file
  were re-downloaded into `data/models/` (git-ignored).
- The strict gate's `study` numbers (2-R43's 0.844 median) were document-level; nothing here contradicts them,
  but they do not carry over to 1–3 line anchors.

## 7. Artifacts

| artifact | content |
|---|---|
| `docs/2-research/data/program-surface/LINGUAL-pilot.json` | 110 records: counts, gate by kind and rule (strict + v1.1), words, support, invented, timing, tokens, extrapolation |
| `docs/2-research/data/program-surface/LINGUAL-ablation.json` | arms R/L per condition, A→B, A→C, B→C fixes/regressions per case |
| `docs/2-research/data/program-surface/LINGUAL-defects.json` | DEF-1..4, before/after, the 1,181 remaining cards by class, sed/representative program form checks |
| `docs/2-research/data/program-surface/LINGUAL-audit.json` | re-run on the rebuilt store |
| `data/lingual/releases/2026-12-25.1/records/{option.description,system_knob,card.description}.jsonl` (git-ignored) | the asset records (protocol 26 §2) |
| `probes/lingual/vendor.py` | subjects, produce (anchored prompts, JSON schema, gate, regenerate-once), regate |
| `probes/lingual/pilot_report.py`, `ablation_report.py` | LINGUAL-pilot.json, LINGUAL-ablation.json |
| `probes/lingual/ablate.py`, `eval/lingual/run_ablation*.sh` | the two arms × conditions: build, engine run, score |
| `eval/ultra/start_ultra_recipe.sh` | the 2-R42 §4.4 recipe as written (needs the wired limit 13824) |
