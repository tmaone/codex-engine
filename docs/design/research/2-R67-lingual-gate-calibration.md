# 2-R67 — Lingual gate `ling-gate-v1` (G-L1…G-L7), store skeleton, calibration

| Field | Value |
|---|---|
| **Item** | Task 2-R67 — first step of the gates/produce stage (protocol 26): implement the lingual gate G-L1…G-L7 as `lingual/gate.py` (rule version `ling-gate-v1`), the floors copy, the P-* prompt family, the store builder + §9 coverage queries (`lingual/store.py`), and calibrate the gate on the existing evidence before any production run |
| **Status** | complete — gate, prompts, store builder and all 10 coverage queries implemented; calibrated on the 2-R44 pilot assets (110), the 2-R42 ultra 53 cards and a fresh 1,000-record extractive sample; release skeleton `2026-12-26.1` built (pilot subset re-gated); **Verdict: `ling-gate-v1` passes the ultra synth text it was calibrated on (card.description 33/53 = 62.3 %; 50/53 on support alone) and rejects the pilot record assets only through aspects the pilot produce never emitted (knob `layer`/`volatility` 49/49); the strict content-token support is a document metric and fails 1–3-line anchors, so span-anchored kinds need `ling-gate-v1.1` (stemmed support for anchors < 200 words). The extractive baseline passes 20.9 % — it is not a substitute for a produce.** |
| **Basis** | protocol 26 (`26-lingual-vendor-protocol.md` §2–§10), 2-R43 (`LINGUAL-floors.json`, audit regexes), 2-R44 (pilot 110 assets, strict 34.5 % / v1.1-record 49 %, §4 finding), 2-R42 (ultra 53, support 0.844/0.835, 9 invented names), 2-R30 §8.2 (support scorer), 2-R66d (claims: T7 nix/sysctl/kconfig descriptions), card store `data/cards` (12,877 cards, 152,036 options, 5,121 env, 3,250 config) |
| **Code** | `lingual/{gate.py,anchors.py,store.py,floors.json,README.md}`, `lingual/prompts/*.md` (17 + README), `probes/lingual/gate_calibrate.py` |
| **Data** | `LINGUAL-gate-calibration.json`; store `data/lingual/releases/2026-12-26.1/{records/,manifest.json,gate-report.json,floors.snapshot.json,release.json}`, `data/lingual/index.sqlite` (both releases, FTS5) |

---

## 1. Verdict

**1. The gate is implemented as protocol 26 §5 states, with every rule a separate result per asset.**
`lingual/gate.py` returns `{rule_version, pass, status, failures[], rules{G-L1..G-L7}}` plus `metrics`,
`aspects` and `floor`; `status` ∈ `pass | below_floor | rejected`. It reuses the 2-R30/2-R44 support
scorer (`eval/desc_lib.py: sentence_support`, sentences < 0.6 dropped before the mean) and the 2-R43
aspect regexes (`probes/lingual/audit.py`); nothing is re-implemented. Thirteen prompt files for the §4
family plus four for the kinds the §4 table only names by row (`P-syn`, `P-usage`, `P-outcome`,
`P-label`) are in `lingual/prompts/`.

**2. `ling-gate-v1` passes the ultra synth text it was calibrated on, at document anchor.**
The 2-R42 53 `description_synth` texts re-gated against their page window (mandoc render, 12k chars,
`doc_chars` reproduced for 52/53 pages): **33/53 pass (62.3 %)**. Failures: G-L1 above cap 5 (1005–1332
words), G-L3 10 cards / 25 terms, G-L2 3 (0.796, 0.697, 0.773), G-L5 2 (`su` identical on gentoo and
opensuse). G-L4 passes 53/53. Support after the 0.6 drop: median 0.882, mean 0.869; over all sentences
median 0.836 (2-R42: 0.844 median — the scorer reproduces the stored per-record values, |diff| < 0.05
on 39/53).

**3. On the 2-R44 pilot assets, `ling-gate-v1` passes 14/110 (12.7 %) — the drop from the stored 38/110
(34.5 %) is G-L4 aspects of the pilot's own prompt shape, not the gate's thresholds.**
49/49 `system_knob` assets declare `layer: null, volatility: null` (the pilot's `P-knob-v1` did not emit
the §4 shape) → G-L4 fails every knob. With those two fields declared (counterfactual) knobs pass 16/49
and the remaining failures are G-L2 24 and G-L4 13. Options: 11 pass, 1 below floor, 45 rejected;
G-L4 (action_verb 15, value_kind 11, interaction 6, default 3) and G-L2 37 of 57.

**4. The strict content-token support is a document metric; span anchors need `ling-gate-v1.1`.**
G-L2 strict fails 61/110 pilot assets and 37/57 option texts, typically because the model adds words
the 1–3-line anchor does not contain ("; the flag takes no value", support 0.625). G-L2 loose/stemmed
on anchors < 200 words (the 2-R44 §4 finding as a rule version, thresholds 0.80 / 0.6 unchanged) plus an
adverb-tolerant action verb carries the pilot to 19/110 and the extractive options 108 → 120/500.
`ling-gate-v1` stays the normative rule; v1.1 is the recommended variant for span-anchored kinds.

**5. The fresh extractive baseline passes 20.9 % (209/1000): it is honest text that mostly lacks the
aspect declaration the gate asks for.** card.description 92/200 (46 %), option.description 108/500
(21.6 %), env_var 4/50 (8 %), config_path 5/50 (10 %), system_knob 0/200 (0 %; 103/200 with the two
declared fields). G-L4 fails 644 records — 202 option `action_verb`, 200+200 knob
`layer`/`volatility`, 150 option `value_kind`, 42 env `default_stated`, 41 config `format` — and G-L1
fails 334 (183 options < 6 words, 76 knobs < 8 words, 57 card descriptions < 40). G-L2 fails only 39
(3.9 %), G-L3 26, G-L5 76 (duplicate helper/library cards).

---

## 2. What was built

### 2.1 The gate (G-L1…G-L7)

| rule | implementation | threshold / definition |
|---|---|---|
| G-L1 | `floor_for` + word count (`len(text.split())`); `card.description` min 400 only where `available_words >= 400`, else `short_of_target` and min 40 | `lingual/floors.json` (`LINGUAL-floors.json` byte copy) |
| G-L2 | `score_support` → `desc_lib.sentence_support` over `token_sets(anchor)`; drop sentences < 0.6; mean of the kept ≥ 0.80; dropped sentences recorded with their score | 0.80 / 0.6 (unchanged) |
| G-L3 | `literal_classes`: option forms (`-x`/`--x`), paths (`/…`), upper-case tokens, numbers, quoted single-token values; membership in the anchor text, the record's own forms/label/value name, or substring for paths | invented = 0 |
| G-L4 | `aspects_for(kind, text, fields, anchor, variant)`: 17 kinds, audit.py regexes; evidence-conditional aspects (default, interaction, precedence, format) required only where the anchor or a field has them | all required present |
| G-L5 | normalised-text sha256 + 4-gram shingle Jaccard ≥ 0.85 over the release (`DuplicateIndex`); builder template sentences (outcome, protocol 23) | 0 |
| G-L6 | `agreement_violations`: default value, option value kind (number/enum/boolean/time/port), enum members, env kind, config role/access, knob layer/volatility stated in prose vs the record's field; a default asserted with no field and no anchor evidence | all agree |
| G-L7 | `label_violations` (`option.label`): kebab-case, 1–3 words, no `short-` placeholder, unique in the card | all |

Re-anchoring for calibration (`lingual/anchors.py`): the stored §2 records clip `anchor.quote` to
400 chars, so anchors are re-derived from the store with the same reads the produce used — option span
via provenance (vendored logic of 2-R44 `vendor.py`), man 5 paragraph for knobs (`vendor.knob_subjects`),
the 12k window for cards (`desc_lib.doc_text`, the 2-R40/2-R42 render). Pilot: 4 cards, 12 options, 36
knobs re-anchored; 45 options and 13 knobs keep the stored quote (no longer span or already longest).

### 2.2 Prompts, store, queries

* `lingual/prompts/<kind>.md` — `P-desc-card-v1`, `P-syn-v1`, `P-usage-v1`, `P-outcome-v1`,
  `P-label-v1`, `P-desc-opt-v1`, `P-desc-val-v1`, `P-env-v1`, `P-cfg-v1`, `P-node-v1`, `P-edge-v1`,
  `P-verb-v1`, `P-intent-v1`, `P-knob-v1`, `P-err-v1`, `P-example-v1`, `P-lex-v1`; each file has the
  anchor, structured fields, shape grammar (JSON object of the reply), text template and the G-L4
  aspect checklist; `prompts/README.md` maps kind → prompt → method → shape → floors.
* `lingual/store.py build` writes `records/<kind>.jsonl`, `manifest.json` (counts, sha256 per file,
  versions), `gate-report.json` (per rule total/fail/examples, per kind), `floors.snapshot.json`,
  `release.json` (§7 record + `manifest_sha256`) and rebuilds `index.sqlite`
  (`records(record_id, kind, subject_id, program, family, status, words, support, …)` + `records_fts`
  FTS5 external content). Both releases are in the index; `current` is untouched (2026-12-25.1).
* Queries 1–10 as `Store` methods and CLI (`coverage`, `renderability`, `missing`, `failures`,
  `below-floor`, `literal-risk`, `system-gaps`, `diff`, `cases`, `route`) plus `search`. All were run
  against `2026-12-26.1`; e.g. `system-gaps` returns the 8 curated undocumented knobs, `missing --host
  ubuntu-26.04` counts the absent kinds of a whole snapshot, `cases` 7/44 cases all-pass (12/56
  expected-option checks) under `ling-gate-v1` vs 8/44 (15/56) under the stored pilot gate.

---

## 3. Calibration evidence

Three arms, two rule versions (`ling-gate-v1` = §5 as written; `v1.1` = stemmed support where the anchor
is < 200 words + adverb-tolerant action verb; 0.80 / 0.6 / 0 unchanged). Full data:
`LINGUAL-gate-calibration.json`. Seed 20261226.

| arm | source | n | v1 pass | v1.1 pass | note |
|---|---|---:|---:|---:|---|
| pilot_ultra | 2-R44 assets, ultra tier, re-anchored | 110 | 14 (12.7 %) | 19 (17.3 %) | stored gate: strict 38 (34.5 %), v1.1-record 54 (49.0 %) |
| ultra53 | 2-R42 `description_synth`, card.description | 53 | 33 (62.3 %) | 33 (62.3 %) | 52/53 `doc_chars` reproduced; support median 0.882 |
| extractive | fresh sample, all kinds | 1000 | 209 (20.9 %) | 221 (22.1 %) | 200 cards, 500 options, 50 env, 50 config, 200 T7 knobs |

### 3.1 Per kind (ling-gate-v1)

| arm | kind | n | pass | below_floor | rejected | failures by rule (count) |
|---|---|---:|---:|---:|---:|---|
| pilot | card.description | 4 | 3 | 0 | 1 | G-L3 1 |
| pilot | option.description | 57 | 11 | 1 | 45 | G-L2 37, G-L4 35, G-L1 2, G-L3 1 |
| pilot | system_knob | 49 | 0 | 0 | 49 | G-L4 112 (layer 49, volatility 47), G-L2 24, G-L1 1 |
| ultra53 | card.description | 53 | 33 | 0 | 20 | G-L3 10, G-L1 5, G-L2 3, G-L5 2 |
| extractive | card.description | 200 | 92 | 4 | 104 | G-L1 57, G-L4 53, G-L5 36, G-L3 24, G-L2 12 |
| extractive | option.description | 500 | 108 | 38 | 354 | G-L4 401, G-L1 183, G-L5 29, G-L2 27, G-L6 20, G-L3 2 |
| extractive | env_var | 50 | 4 | 0 | 46 | G-L4 88, G-L6 6, G-L1 5, G-L5 4 |
| extractive | config_path | 50 | 5 | 0 | 45 | G-L4 67, G-L1 13, G-L5 7, G-L6 4 |
| extractive | system_knob | 200 | 0 | 0 | 200 | G-L4 452 (layer 200, volatility 200), G-L1 76, G-L6 3 |

Record-level rule failures for the same arm are in `LINGUAL-gate-calibration.json` (`rule_fail_records`).

Counterfactual (the §4 P-knob shape present: `fields.layer="L4"`, `fields.volatility="dynamic"`):
pilot knobs 16/49 (32.7 %), extractive knobs 103/200 (51.5 %) pass — the only remaining aspect gap is
`meaning` 50/200 (terse kconfig/sysctl descriptions: "defined value : PER_SCOSVR3 …") and `default` 2.

### 3.2 Which rules cause the 34.5 % / 49 % pilot numbers

Decomposition of the pilot's 110 assets under the new gate (record level):

| class | records | reading |
|---|---:|---|
| G-L2 only (support) | 48 | strict support on 1–3-line anchors: the binding failure of 2-R44 §4 |
| G-L2 + action_verb | 13 | the 16 records between 34.5 % and 49 % (loose support + relaxed verb) |
| action_verb only | 2 | strict verb test on a leading adverb ("Recursively copies") |
| neither | 47 | pass 14 + G-L4-only 30 + G-L1+G-L4 2 + G-L3 1 (G-L4 here is the new aspect layer) |
| G-L2+G-L4 | 44 | both |

So the stored 34.5 % → 49 % gap is exactly G-L2 strict vs stemmed support (13 records also need the
verb fix); the new gate adds G-L4, which costs the 49 knobs (layer/volatility) and 31 options
(action_verb 15, value_kind 11, interaction 6, default 3).

### 3.3 2B / 4B reference

The 2B per-record texts lived in git-ignored `data/cards/_model_sample/runs_synth.jsonl` and are gone
(only the aggregate is in `ULTRA-desc.json`); 4B `description_synth` was never run (2-R42 §4.2). Stored
2B rows on the same 53 cards: 52 valid, 1 truncated, 342 words median, support median 0.609 / mean
0.612, **38 of 52 valid outputs below 400 words** → on `ling-gate-v1` the 2B fails G-L1 (card floor 400
where `available_words >= 400`) on at least 38/53 and G-L2 (median 0.609 < 0.80) on most; the 44/53
"support gate passed" in 2-R42 is at the old ≥ 0.5 gate, not 0.80 (the floors text quotes it as 0.80 —
that reading is wrong). Extrapolated per-record: 2B would pass ≤ ~5/53 under v1; ultra 33/53.

---

## 4. Failing examples (one per rule)

* **G-L1** — ultra `hexdump` 1121 words > 1000 (also `ssh` 1066, `lsblk` 1015, `reset` 1332, `tnftp`
  1005): cap applies; §3.1 says cut at a sentence boundary or regenerate.
* **G-L2** — pilot `ls -a` (macos): "Include directory entries whose names begin with a dot; the flag
  takes no value." → 0.625 (anchor: "Include directory entries whose names begin with a dot"). The
  model's boilerplate "; the flag takes no value" is the failure. Ultra `test`: 0.796, `aclocal-1.19`
  0.697, `apt-cache` 0.773.
* **G-L3** — ultra `systemd-firstboot` (arch): `--chrome, --mute-console, --welcome, /LoadCredential,
  /SetCredential, /etc/passwd, /etc/shadow, /modifying, 249, 254, 255, ASCII, chrome` (13 terms; the
  page in the current store is 18,774 chars vs `doc_chars` 15,194 → page-version artifact). Others:
  `/192/256` (openssl), `/ftp-master.debian.org/new.html` (reportbug), `/add/delete` (ldapmodify),
  `-obsdgroups -osysvgroups` (chown alpine). The 9 invented option names 2-R42 counted on `ssh` and
  `infocmp` are **not** reproduced on the re-derived windows (those names occur in the current page
  text) — the window, not the checker, is the limiting factor. The 2-R42 pilot's own sysctl card is
  caught: 13 invented literals because its description provenance points at `sysctl(2)` while the text
  describes `sysctl(8)`.
* **G-L4** — pilot knobs all: `fields.layer = null`, `fields.volatility = null` → "aspect layer
  missing". Pilot `cp -R` (macos): "Flag taking no value; copies directories recursively…" → action_verb
  missing. Extractive env (`grep` `GREP_COLORS`-class records): no default stated → `default_stated`
  missing (42/50). Extractive option: "Print help information." → 3 < 6 words (G-L1) and value kind
  n/a.
* **G-L5** — ultra `su` on gentoo and opensuse: identical text (j = 1.0); extractive
  card descriptions: `timeout: the monitored command dumped core` ×6 and 36 near-duplicate helper/library
  cards (`libxml2.so`, `librpm.so…`).
* **G-L6** — extractive option `-o` (enum): "Output file to hold the extent." → declared value kind
  `enum` never stated. Ultra `test`: "defaults to false" with no default in the field or anchor (now
  cleared with the `defaults to` handler: 0 on ultra53 after the fix; the pre-fix count was 3).
* **G-L7** — 0 failures in all three arms (no `option.label` assets exist yet; the rule is exercised by
  the card-store audit, 26 % placeholders).

---

## 5. What changed in the gate during calibration (rule bookkeeping)

No threshold moved: `mean_min 0.80`, `drop_below 0.6`, `invented 0`, floors unchanged. What was
defined (and is the gate's contract, documented in `lingual/gate.py`):

1. **G-L3 term classes.** A quoted multi-word phrase ("and the command-line form") is prose, scored by
   G-L2, not a closed-world term; option forms, paths, upper-case tokens, numbers and quoted
   single-token values are terms. Quoted phrases not in the anchor are reported in the rule detail.
2. **G-L6 default handler** recognises "defaults to X" (audit.DEFAULT does not) and strips trailing
   punctuation; value-kind conflicts are checked only among number/enum/boolean/time/port; the
   record's `value_name` counts as the named value.
3. **G-L4 definitions**: `purpose` = a verb (ACTION_VERBS or the supplementary man-page list) within
   the first 15 words of the first sentence; `interaction` is required only where the anchor has a
   strong restriction phrase (`same as`, `implies`, `overrides`, `ignored`, `alias for`, …), not on
   any incidental "without"; `system_knob.meaning` accepts the kconfig voice ("Say yes here…").
4. **Empty texts** are not G-L5 duplicates (they fail G-L1/G-L2).
5. **`ling-gate-v1.1`** (new rule version, `gate.GATE_VERSIONS`): for anchors < 200 words the support
   scorer is the stemmed variant (both the drop and the mean), and the action-verb aspect accepts one
   leading adverb (2-R44 §4). Document anchors keep `ling-gate-v1`.

---

## 6. What the produce must change (before a production run)

1. **Emit the §4 P-knob shape**: `{text, layer, volatility}` in the JSON and `fields.layer` /
   `fields.volatility` on the asset, populated from protocol 25 §3. Without it G-L4 fails 49/49 pilot
   and 200/200 extractive knob assets; with it the yield is 32.7 % (pilot) and 51.5 % (extractive).
2. **Use PNG/prompt shape for options**: ask for the value kind when `arity != nullary` (11 pilot
   fails), a default only where the anchor states one, and the interaction where `INTERACTION_STRONG`
   matches (6 fails). Stop the "; the flag takes no value" boilerplate — it is what G-L2 rejects.
3. **For span-anchored kinds, gate with `ling-gate-v1.1`** (or accept ~half the option texts failing
   G-L2 strict on anchors shorter than 200 words). Record the rule version in the release record.
4. **Card descriptions**: the ultra tier's cards above 1000 words (5/53) should be cut at a sentence
   boundary or regenerated (G-L1 cap); 10/53 G-L3 hits need prompt-side "use only the literal as
   spelled" plus the exact window the model saw (store `doc_chars` with the asset so a later re-gate can
   use the same window).
5. **Deduplicate before the gate**: two families gave the identical `su` text; `DuplicateIndex` is in
   the release build and must run over the production set (not only the calibration subset).
6. **Card-store gaps the gate surfaces**: the ubuntu `sysctl` card's description provenance is
   `sysctl(2)` while its text describes `sysctl(8)`; env records carry `default` on 2.9 % and
   `config_files.format` on 6.1 % — `default_stated` and `format` cannot pass without those fields.
   Long runs of 0-word or "timeout: …" descriptions (2/200 card descriptions) must be excluded from
   the queue, not gated.

---

## 7. Store skeleton and coverage

`data/lingual/releases/2026-12-26.1/` — calibration subset = the 110 pilot assets re-gated under
`ling-gate-v1` with the re-derived anchors: card.description 4 (3 pass, 1 rejected), option.description
57 (11 pass, 1 below_floor, 45 rejected), system_knob 49 (49 rejected). `manifest.json`,
`gate-report.json` (per rule total/fail/examples), `floors.snapshot.json`, `release.json`
(`manifest_sha256` recorded, `supersedes: 2026-12-25.1`), `records/<kind>.jsonl`.
`index.sqlite` rebuilt with both releases (FTS5 over text: `search --q recursively` returns the
matching assets). `current` holds `2026-12-25.1` (the store had no pointer file; it is created pointing at the adopted
pilot release) — the calibration release is a skeleton, not an adopted release. `diff --a 2026-12-25.1
--b 2026-12-26.1` shows 0 changed texts (same `text_sha256`), which is the expected result of a re-gate.

Case coverage (`LINGUAL-cases.json`, 44 cases, 37 with option/knob checks): 56 expected-form checks,
12 pass on the skeleton (7 cases all-pass); the pilot release as stored gives 15/56 and 8 cases. The
gate admitting 12 of 57 option assets is the reason the pilot's vendored pool shrinks from 41 to 20
option assets (2-R44 §5).

---

## 8. Open items

* Re-running the ultra53 arm needs the exact 2026-12-23 windows (the current store's pages differ for
  `systemd-firstboot`); a release should store `anchor.chars_full`/window so the gate can be re-run
  reproducibly. Not a gate defect.
* `ling-gate-v1.1` is not yet the default: the produce should choose per kind (v1 for documents, v1.1
  for spans) and the release record should carry one version; if both are used, split the release or
  record a `kind → variant` map in `gate-report.json` (schema addition).
* `option.value_description`, `example`, `lexicon_term`, `query_verb`, `graph_*` kinds have prompt
  definitions but no assets in the store yet; their aspect tests are untested against real text.
