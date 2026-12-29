# 26 — Lingual Vendoring Protocol (draft v0.1)

| Field | Value |
|---|---|
| **Status** | draft v0.1 (round 23), owner brief 2026-12-25: every part of the graph and all landscapes must be linguistically vendored, descriptions produced by the ultra tier (2-R42) and gated, with custom soft floors/caps per level. **Amended 2-R82 (§17 text storage, Q105) and 2-R83 (§18 doc-page kind + evidence pack, Q108; §19 distillation corpus rows, Q110).** Companion to protocol `23` (ProgramCard), `24` (ProgramGraph), `25` (configuration state) — this is the normative text the study `2-R43` measures against |
| **Basis** | `2-R43` (floors, audit, system index, web evidence); `2-R30` §7–8 (length rule, support gate); `2-R40` §3.1 (G8); `2-R41` (env/config records, 560 env names, 764 config paths); `2-R42` (ultra tier: Qwen4-35B-A3B IQ2_S, support 0.844, 53/53); `2-R26` §5(a2) closed-world gate; `2-R35` (71-case runtime set) |
| **Data** | `docs/2-research/data/program-surface/LINGUAL-floors.json` (the table, normative values), `LINGUAL-audit.json` (today's state), `LINGUAL-system.json` (system-level index), `LINGUAL-web.json` (evidence), `LINGUAL-cases.json` (test cases v1, 44 authored intents), `LINGUAL-cases-v2.json` (verification suite, 599 stratified record-derived cases), `LINGUAL-extraction-design.json` (2-R71 design + pilot) |
| **Code** | `probes/lingual/{audit.py,system_index.py,floor_check.py,cases.py,cases_v2.py,context_pilot.py}`, `lingual/context.py` (context plans, §4b–§4d) |
| **Not in v0.1** | non-English assets; the embedding index over assets; per-host canonical overlays of an asset (assets are per snapshot); runtime caching; the ultra-tier produce itself (2-R42 recipe runs it) |

---

## 1. What a lingual asset is

A **lingual asset** is the prose that makes a graph or landscape record usable by an agent: a
sentence or paragraph with a record id, an anchor in the evidence, a measured gate result, a
producer, and a release. It is not a field someone wrote once. Every sentence in a card, a graph
node gloss, a query verb, a system knob or a lexicon term is one of these records.

Three properties are normative:

- **A1 — every asset is anchored.** The asset names the evidence block it is written from (`anchor`):
  an option quote span, an ENVIRONMENT block of a man page, a FILES line, a man 5 paragraph, a
  help line, a completion description. An asset without an anchor is not valid.
- **A2 — every asset is measured.** Words, aspect checklist, sentence support, invented terms,
  literal support. A number is recorded with the asset, not inferred later.
- **A3 — every asset is versioned and immutable per release.** Re-wording an asset makes a new
  release; a card references `lingual_ref: <release_id>/<record_id>`.

A4 — **the record stays the source of truth for structure.** The asset describes the option,
env var, path, edge, knob that exists as a record; it never creates one (protocol 23 §2, G1–G5
remain the structural gates). Where a card lacks a record (e.g. the GNU `sed` card has no `-n`
although the manual documents it, `2-R43` §4.2), the lingual layer reports `missing_record`, it
does not invent the option.

## 2. The asset record

```json
{
  "record_id": "ling:macos-27.3/opt:ls:-A/description/r1",
  "kind": "option.description",
  "subject": {"type": "option", "id": "opt:ls:-A", "program": "ls", "host": "macos-27.3"},
  "snapshot": "macos-27.3-arm64-2026-12-23",
  "text": "Lists every entry in a directory, including names that begin with a dot; it also lists '.' and '..' unless -I is given. Automatically set for the super-user.",
  "lang": "en",
  "anchor": {"kind": "man-option-span", "file": "programs/ls/man/man1/ls.1", "span": [76, 86], "quote": "-A …"},
  "evidence": [{"kind": "man", "file": "…", "sha256": "…", "span": [77, 86], "quote": "…"}],
  "fields": {"forms": ["-A", "--almost-all"], "setting": "flag", "arity": "nullary", "value_kind": null},
  "aspects": {"action_verb": true, "value_kind": "n/a", "default": true, "interaction": true},
  "metrics": {"words": 27, "chars": 168, "sentences": 2, "mean_sentence_support": 0.91,
              "sentences_ge_08": 1.0, "invented_terms": [], "literals": ["-I"], "literal_support": 1.0},
  "gate": {"rule_version": "ling-gate-v1", "pass": true, "failures": []},
  "producer": {"method": "synth", "model": "qwen4-35b-a3b-iq2_s", "recipe": "2-R42 §2.2",
               "prompt_id": "P-desc-opt-v1", "params": {"temperature": 0, "seed": 42}},
  "release": {"id": "2026-12-25.1", "built_at": "2026-12-25T16:00:00Z", "supersedes": null},
  "review": {"status": "auto-accepted", "by": "lingual/gate.py", "at": "2026-12-25"},
  "text_sha256": "…"
}
```

`subject.type` ∈ `program | option | option_value | env | config | node_type | edge_type |
query_verb | intent_class | knob | error_class | example | lexicon_term`. `producer.method` ∈
`extracted | normalised | synth | authored`. `review.status` ∈ `auto-accepted | pending |
needs_review | rejected`.

## 3. Kinds, floors, caps (normative table)

Values live in `LINGUAL-floors.json`; this is the table of record. Words are whitespace tokens
(`len(text.split())`, the 2-R40 G8 counter). `basis`: **E** = an evidence id exists for the number
or the shape; **M** = mixed (shape from evidence, number by convention); **C** = convention.

| # | kind | subject | min | target | max | aspects (required) | basis |
|---|---|---|---:|---|---:|---|---|
| 1 | `card.description` | program (extractive `description`; synth `description_synth`) | 40; **400 when available_words ≥ 400** else `short_of_target` | clamp(round100(avail), 400, 1000) | 1000 | purpose; mechanism/scope; named options; inputs/outputs; caveats | E |
| 2 | `card.synopsis` | program | 4 | 14 | 40 | what it does; operand class | C |
| 3 | `card.usage` | program | 1 invocation | 1–3 invocations | 30 each | standard form; help/version form; one argument-bearing form | E |
| 4 | `card.outcome` | program | 8 | 20 | 60 | primary effect; exit status (codes or "not documented"); side effects; **no template** | E |
| 5 | `option.label` | option | 1 | 1 | 3 | a word, kebab-case; no `short-x` placeholder; unique in card | E |
| 6 | `option.description` | option | 6 | 14 | 40 | action verb; value kind + constraint (if valued); default (if any); interaction/restriction (if any) | M |
| 7 | `option.value_description` | option value | 4 | 10 | 30 | kind; units/range; enum members; syntax; differs from option text | M |
| 8 | `env_var` | env record | 6 | 20 | 50 | meaning; type; effect; default; precedence; read_when | M |
| 9 | `config_path` | config record | 5 | 15 | 50 | what is read; format; role/access; precedence; default | M |
| 10 | `graph_node_type` | node type | 3 | 8 | 15 | category; what it denotes; one example id | C |
| 11 | `graph_edge_type` | edge type | 4 | 12 | 25 | direction; relation verb; cardinality | C |
| 12 | `query_verb` | query catalogue | 5 | 12 | 30 | return row; inputs typed; scope | C |
| 13 | `intent_class` | runtime class | 3 | 10 | 20 | user goal; action class; program family; one utterance | C |
| 14 | `system_knob` | knob (path / env / MIB / defaults domain) | 8 | 25 | 60 | meaning; type+units; layer; default; precedence; enumerator; volatility | M |
| 15 | `error_class` | error class | 4 | 12 | 30 | when raised; meaning; remedy; exit-code mapping | E |
| 16 | `example` | example (command + gloss) | 3 | 8 | 20 (≤ 300 chars) | one copyable command; 3–15-word gloss; flags closed-world to the card | E |
| 17 | `lexicon_term` | term | 1 | 3 | 5 (+ definition ≤ 25 words) | term; one-sentence definition; one use | C |

Row sources: 1 from 2-R30 §7 rule R4 and 2-R42; 3–4 from man-pages(7) SYNOPSIS/EXIT STATUS and
`clig.dev`; 6–9 from W05 (allowed value, format, entity type), W02 (enum + description), W21
("beyond a crude list of unexplained option letters"); 14–15 from protocol 25 §3 and W27; 16 from
W28/W25. Rows marked E carry an evidence id; the numbers in rows marked M or C are convention and
must be tuned against the produce's pass rates; only row 1's band and the 0-invented-terms rule
are measured on our own corpus.

### 3.1 Soft floors and caps

- A record **below floor** keeps its text and is flagged `below_floor: true` with `available_words`
  — the evidence may hold no more (2-R30 §9: 39/50 documents hold under 400 eligible words).
  No builder pads a text to reach a floor.
- A record **above cap** is cut at a sentence boundary (prose) or rejected and regenerated (synth).
- The card description floor is **conditional**: 400 only where the document has ≥ 400 available
  words; otherwise the asset equals what the evidence holds and carries `short_of_target: true`.
- Caps are ceilings for rendering as well as building: a distribution renders the band and may drop
  `description_synth`, the dataset keeps it (2-R30 §8).

### 3.2 Precision rule

- **P1** — every literal in the text (option form, path, env name, number, quoted value, upper-case
  token) must occur in the asset's evidence span (`literal_support = 1.0`).
- **P2** — a value set is named or is an explicit "one of …"; `etc`, `various`, `other`, `several`,
  `and so on`, `some` are refused for a value set (measured: 2.4 % of option texts carry a vague
  term today, `LINGUAL-audit.json`).
- **P3** — no new nouns: a noun phrase about behaviour must occur in the anchored block or be the
  record's own field names (this is the closed-world gate of 2-R26 §5(a2), applied to prose).
- **P4** — a default, a precedence and an interaction are stated only where the evidence states
  them; absent evidence is `n/a`, never "usually".

## 4. The anchored-prompt family

One prompt per kind, each with a **grammar for shape** and a **template for text**. Prompt ids are
`P-<kind>-v<N>`; the family is closed (a new kind adds a prompt and a floor row, never a free-form
prompt at build time).

| prompt | anchor (the evidence block) | structured fields given | shape grammar |
|---|---|---|---|
| `P-desc-card` | the full document window (12k chars) + selected sentences | name, family, n_options, available_words | JSON `{text}`; ids/booleans in JSON; text free |
| `P-desc-opt` | the option's quote span (man/help) | forms, style, arity, setting, value kind, default | `{text, claims[]}` |
| `P-desc-val` | the value's quote span + option span | kind (11-kind enum), arity, enum members if any | `{text}` |
| `P-env` | ENVIRONMENT block line(s) | name, kind (enum), default, values, related_option | `{text, precedence?, default?}` |
| `P-cfg` | FILES block line(s) | path, role (enum), access (enum), format | `{text, format?}` |
| `P-node` / `P-edge` / `P-verb` / `P-intent` | the type table row + one instance | id, fields, direction | `{text, example?}` |
| `P-knob` | man 5 paragraph for the knob, or the T2 enumerator's card record | knob, layer (L0–L7), volatility (enum), evidence tier (T1–T6) | `{text, layer, volatility}` |
| `P-err` / `P-example` / `P-lex` | the program's error text / the command + its card / the term's instances | ids | `{text}` |

Rules: (i) the prompt says **"use only what the anchor states; name the literals; do not add
conventions"**; (ii) `claims[]` lists each sentence's anchor quote so the gate scores sentence by
sentence (FActScore-style atomic claims, W30); (iii) the target word count is passed in the prompt
and is a validator ceiling, not a grammar rule (2-R30 §9: a llama.cpp grammar cap was ignored above
2,000 chars).

## 5. The gate (G-L1 … G-L7)

| rule | what it checks | threshold |
|---|---|---|
| **G-L1 length** | words in `[min, max]` for the kind; the conditional floor for `card.description` | floors table |
| **G-L2 support** | mean sentence support of the text against the anchor/document ≥ **0.80**; sentences < 0.6 are dropped before the mean (2-R30 §8.2) | 0.80; drop < 0.6 |
| **G-L3 closed-world terms** | every option form, path, env name, literal in the text occurs in the document/span (2-R26 §5(a2)); invented count must be **0** | 0 |
| **G-L4 aspects** | the kind's required aspects are each present (audit regexes, `probes/lingual/audit.py`) | all required |
| **G-L5 no template / no duplicate** | text is not the builder's template sentence and not a near-duplicate of another record's text (hash of the normalized text) | 0 |
| **G-L6 declared-field agreement** | a default, kind, precedence or role stated in the text equals the record's field; none invented | all |
| **G-L7 label validity** | labels kebab-case, not `short-` placeholders (for `option.label`) | all |

A record failing G-L1/G-L4 keeps its extractive text with `below_floor`. A synth record failing
G-L2/G-L3/G-L5/G-L6 is **rejected** → keeps the previous text or falls back to extractive, with
`gate.failures[]` recorded. A gate never deletes a card or a record.

Measured anchors for the thresholds: ultra tier 53/53 at mean support ≥ 0.80 (median 0.844, mean
0.835, 69.7 % of sentences ≥ 0.8) vs the 2B 44/53 (0.609); 9 invented option names on 2 cards,
caught by G-L3 (2-R42). An external SummaC-style sentence-NLI check is a periodic audit, not the
inline gate (W31).

## 6. Grammar vs text (the division)

- **Grammar holds shape**: record ids, enum fields (`kind`, `role`, `access`, `arity`, `layer`,
  `volatility`), booleans, option forms, JSON keys, and the *absence* of forbidden literals. Shape
  is not guessable and must be exact (W35, W36, W37).
- **Text is generated free and validated after**: strict format constraints measurably degrade
  reasoning (W34), a grammar cannot enforce truth and cannot enforce length above a few thousand
  chars in our engine (2-R30 §9), and the support gate needs a whole sentence to score.
- Consequence: an asset's prose is never a set of per-aspect fields glued together; the aspects are
  checked on the finished sentence(s) (G-L4), not imposed as a template inside the grammar.

## 7. Versioning and releases

- **Floors, prompts, gate rule, model+recipe**: each has a version (`floors v1`, `P-* v1`,
  `ling-gate-v1`, `2-R42` recipe). A change to any of them makes a **new release**; no in-place edit.
- **Release record**: `{release_id, built_at, producer{model,recipe}, floors_version, gate_version,
  prompt_versions, counts{by kind, pass, below_floor, rejected}, manifest_sha256}`.
- **Card link**: `lingual_ref` = `<release_id>/<record_id>`; the card keeps its deterministic text
  until a release is adopted for a family.
- **Diff**: by `record_id` (added / changed / withdrawn); `text_sha256` detects rewording.
- **Rollback**: point `current` at the previous release; the previous texts are intact.

## 8. Store layout

```
lingual/                      in the repo (authored, deterministic)
  floors.json                 the normative table (copy of LINGUAL-floors.json)
  prompts/<kind>.md           P-* prompts + their shape grammars
  gate.py                     G-L1..G-L7
data/lingual/                 build output (git-ignored, like data/graph)
  current                     pointer file -> releases/<release_id>
  releases/<release_id>/
    records/<kind>.jsonl      one asset per line (§2)
    manifest.json             counts, sha256 of each file, versions
    gate-report.json          per rule: total, fail, examples
    floors.snapshot.json
  system/<family>/knobs.jsonl system-level assets (kind system_knob)
  index.sqlite                records(kind, subject_id, program, family, status, words, support), FTS5 over text
```

Index columns exist to answer the coverage queries without reading JSONL. The store is rebuilt per
release; nothing in it is hand-edited.

## 9. Coverage queries (the API of the store)

1. **coverage by kind** — `select kind, status, count(*)` → pass / below_floor / missing per kind, per family.
2. **card renderability** — for a program, which kinds have a passing asset, which are missing.
3. **missing assets** — records that exist and have no asset of their kind (e.g. 6,230 options with empty text; 215 config paths with empty text today).
4. **gate failures by rule** — which records fail G-L2/G-L3, by family, with the offending sentence.
5. **below floor** — records flagged `below_floor` with `available_words` (the honest short list).
6. **literal risk** — assets whose literals are not in their span (would-be G-L3 failures).
7. **system gaps** — knobs with no man 5 page and no card record (`documented: false`: 8 of 82 today).
8. **release diff** — records added/changed/withdrawn between two releases.
9. **case coverage** — for each case in `LINGUAL-cases.json`, which expected option/value has an asset and passes the gate.
10. **route coverage** — for a runtime intent, the asset text of the resolved option/env/knob (the text the agent will read).

## 10. System-level subjects

The system landscape (protocol 25 §3) has no card, so its assets are built from the format pages
and the curated table:

- **subjects**: `system_knob` (file path, directory, env var, kernel MIB, defaults domain), with
  `kind` = `file | dir | drop-in | env | kernel | defaults`.
- **anchor**: the man 5 NAME line + the paragraph that describes the key; for env vars the program
  card's ENVIRONMENT record; for T6 entries the curated table row.
- **evidence tier** is carried from protocol 25 §3.2; a T6 asset is `needs_review` until a human or
  an enumerator confirms it (the store's `review.status`).
- **the index**: `LINGUAL-system.json` is the first cut — per family the man 5 page count (197–364),
  the NAME description of the 36 macOS key pages (`launchd.plist(5)` … `com.apple.Boot.plist(5)`),
  51/51 key Linux pages present in ubuntu/debian/arch/nixos (45 in opensuse, 30 in gentoo, 0 in
  alpine, 0 in ubuntu for `sudoers`), 82 knobs of which 74 have a page or a card record and 8 have
  none.
- **enumerators are cards**: `sysctl`, `defaults`, `launchctl`, `plutil`, `scutil`,
  `systemsetup`, `networksetup`, `pmset`, `system_profiler`, `csrutil`, `security` (33 / 33 macOS
  tools carded) and `systemctl`, `journalctl`, `systemd-analyze`, `hostnamectl`, `localectl`,
  `timedatectl`, `udevadm`, `loginctl`, `dpkg`, `rpm`, `pacman`, `apk` (27 / 29 Linux tools carded).
  Their `options[]` supply the T2 capture vector; their asset text must say which verb reads state
  (`sysctl -a`, `systemctl show`, `defaults read`).

## 11. What this changes elsewhere

- **Protocol 23 (card schema 1.2)**: `lingual_ref` on every prose field; `below_floor` /
  `short_of_target` / `aspects` / `metrics` recorded; `outcome` loses the template sentence (today
  96.5 % of cards carry it, `LINGUAL-audit.json`).
- **Protocol 24**: node and edge types gain glosses of kind `graph_node_type` / `graph_edge_type`;
  query catalogue verbs gain `query_verb` assets.
- **Protocol 25**: system knobs reference assets; T6 assets carry `needs_review`.
- **Runtime**: the agent reads the asset text (route coverage query 10), not the raw field.
- **Records**: `subcommands` / mode words are not a card field today (`defaults write`,
  `launchctl print`, `systemctl show`, `find -name` have no record); a `subcommand` kind and a
  `subcommand` record are a prerequisite for the `query_verb` assets of those tools.

## 12. Open questions for the owner

1. Is `description_synth` a replacement for `description` or a second asset of the same subject
   (both kept, `lingual_ref` distinguishing producer)? The 2-R42 verdict says a separate offline
   produce — the protocol assumes two assets, one extractive, one synth, same kind.
2. Does the ultra-tier produce cover `option.description` (94,569 records, most with only 2–6 words
   of source) or only the 2,308 eligible card descriptions? The floors make option text a
   candidate; the measured cost (2-R42: ~115 s per card document, 81 h for 2,516 cards) says
   option-level synth is a separate, much larger budget.
3. Should `below_floor` text be shown to the agent at all, or hidden behind `missing`?

## 13. Amendment — doc pages as lingual subjects (2-R45, protocol 27)

The subject vocabulary of §4/§10 is extended from cards and the curated system table to the
**documentation corpus**: every doc record of `data/docs/<family>/<section>/<name>.json`
(protocol 27 §4; 46,548 pages, levels `program` / `system` / `development`) is a potential
subject, anchored on its own page rather than on a card.

- subject id `doc:<family>/<section>/<name>`; kinds available from the record: a page-level
  `graph_node`-style summary gloss, `system_knob` (via `describes_knob`), and for command pages
  the `option` / `env var` / `config path` kinds from `options[]`, `environment[]`, `files[]`.
- the anchor is the page text (NAME/DESCRIPTION span) with the record's `sha256`, `family`,
  `section`; floors, caps and the G-L1…G-L7 gate apply unchanged.
- the system and development levels are produced **from these pages** (protocol 27 §7): man 5
  format pages, man 8 admin pages, man 2/3 API pages are the evidence for the no-card surface, and
  the 8 curated knobs without a page stay `curated`.
- the graph link is `is_source_of`: doc → `lingual:<subject-id>` (`lingual` nodes, 77 edges for the
  2-R44 pilot store `data/lingual/subjects.json`); the full corpus store is the same shape.
- a doc page that is not attached to a card (`documents`) is a first-class lingual subject too —
  `docs_not_attached` (40,248) is the queue.

## 14. Amendment — implementation and calibration (2-R67)

The package `lingual/` is the normative code of §2–§9: `floors.json` (copy of the 2-R43 table),
`prompts/<kind>.md` (one file per kind of §3, `P-<kind>-v1`, with anchor, structured fields, shape
grammar and text template), `gate.py` (G-L1…G-L7), `anchors.py` (anchor texts from the stores) and
`store.py` (release builder + the §9 queries 1–10 + FTS search). Prompt ids: `P-desc-card-v1`,
`P-syn-v1`, `P-usage-v1`, `P-outcome-v1`, `P-label-v1`, `P-desc-opt-v1`, `P-desc-val-v1`, `P-env-v1`,
`P-cfg-v1`, `P-node-v1`, `P-edge-v1`, `P-verb-v1`, `P-intent-v1`, `P-knob-v1`, `P-err-v1`,
`P-example-v1`, `P-lex-v1`.

Two gate rule versions exist. `ling-gate-v1` is §5 as written (strict content-token support, mean
≥ 0.80 over sentences ≥ 0.6). `ling-gate-v1.1` keeps those thresholds and changes only (i) the support
scorer to the stemmed variant where the anchor is shorter than 200 words (the strict metric was
calibrated on 400-word documents, 2-R44 §4) and (ii) the action-verb aspect to accept one leading
adverb. Span-anchored kinds (`option.description`, `option.value_description`, `env_var`, `config_path`)
use v1.1; document-anchored kinds use v1. G-L3's closed-world terms are option forms, paths, env names,
upper-case tokens, numbers and quoted single-token values (a multi-word quoted phrase is prose, scored
by G-L2). G-L4 aspects that depend on the evidence (default, interaction, precedence, format) are
required only where the anchor or the asset's `fields` carry them; a `system_knob` asset must declare
`fields.layer` and `fields.volatility` (P-knob shape) — the 2-R44 pilot assets do not and fail G-L4.
Calibration (2-R67): `docs/2-research/2-R67-lingual-gate-calibration.md`,
`LINGUAL-gate-calibration.json`.

## 15. Amendment — short-span kinds: rule version v1.2, prompts v2, block anchors (2-R69)

`ling-gate-v1.2` is the rule version for span-anchored kinds (anchors shorter than 200 words); the
thresholds of §5 and the floors are unchanged and v1 / v1.1 stay as written.

- **G-L2 short-anchor leniency** — where the anchor is shorter than 200 words a sentence with ≥ 3
  content tokens is scored `min(1.0, matched / (n_content − 1))`: one unanchored content token is
  forgiven per sentence (a 1–3-sentence condensation of a 10–30-word block loses 0.80 on one word).
  The mean ≥ 0.80 and the drop < 0.6 stay; sentences of 1–2 content tokens are scored as in v1.1.
- **G-L2 evidence vocabulary** — the support anchor of a span-anchored asset is the anchor block
  plus the record's declared field values (kind, type, knob_kind, values, format, role, access,
  default, layer, volatility, evidence_tier): the structured fields §4 hands the prompt are evidence.
- **P4 in the aspects** — env_var `default_stated` and config_path `format` are required only where
  the record's field or the anchor carries them (as `config_path.default` already was); "the anchor
  states a default" means a default *value* ("default is X", "defaults to X", "default: X", "if
  unset"), not the adjective; the env effect aspect accepts the verb stems of `audit.ENV_EFFECT`
  (controlling, setting, specifying …). A declared field equal to the `n/a` sentinel carries no value.
- **G-L6** — "default is not stated", "default: n/a", an article or a non-scalar field value
  (`[ ]`, `{ }`, a Kconfig block) is not a stated default; role/access conflicts are not tested for a
  declared value with no vocabulary row (`runtime`).
- **Prompts** — `P-knob-v2` (`lingual/prompts/system_knob.v2.md`, supersedes `P-knob-v1`), `P-env-v2`,
  `P-cfg-v2`: the aspect checklist leaves the prose request, the structured fields are returned in
  the JSON and not repeated as sentences, no "n/a" / "not stated" sentences, and a Kconfig build
  instruction ("say Y here") is not a default. The v1 files stay.
- **Anchors** — for `env_var` / `config_path` the anchor is the man page's ENVIRONMENT / FILES
  **block** (`anchors.field_block_anchor`: NAME line + tag + paragraph, span = the block); an env
  record whose name is only mentioned in prose (`man-environment` on a sentence that is not an
  ENVIRONMENT entry) is not a subject for production. Knob assets declare `fields.layer` and
  `fields.volatility` from the protocol 25 class (L0/static kconfig, L0/slow sysctl, L2/static nix;
  `n/a` when no class applies) and keep `fields.default` only when it is a scalar.

Re-pilot (2-R69): `docs/2-research/2-R69-lingual-short-span-kinds.md`, `LINGUAL-short-span.json` —
system_knob 4B 31/60 (51.7 %, 65 % with one T = 0.4 regeneration), config_path 4B 11/20 (55 %),
env_var 5/20 (25 %; 0/7 where no ENVIRONMENT block exists).

## 16. Amendment — lingual extraction design: §4b context plan, §4c mappable-field inventory, §4d textual sectioning (2-R71)

The three subsections below are normative and belong after §4 in the reading order of this
protocol (`§4b`, `§4c`, `§4d`). They implement the owner brief of 2026-12-26: *feed the context
discretized — main plus additionals; extract per field/attribute of function, usage, config,
tune, mappable attribute or characteristic, everything we capture and maintain; textual sectioning
per item: a main block + context, or on-demand auxiliaries constructed upon dispatch in the
runtime; everything designed, identified, expanded, mapped, verified before the main extraction.*

- **Code**: `lingual/context.py` — `PLANS` (all 17 kinds), `build(kind, src, con)`,
  `assemble(plan, include/only)`, `evidence_text(plan)`, `context_record(plan)`,
  `dispatch(kind, src, want)`. **Prompts**: `P-desc-card-v3`, `P-desc-opt-v3`, `P-env-v3`,
  `P-cfg-v3`, `P-knob-v3` (`lingual/prompts/<kind>.v3.md`; the v1/v2 files stay). **Verification
  suite**: `probes/lingual/cases_v2.py` → `LINGUAL-cases-v2.json`. **Pilot**:
  `probes/lingual/context_pilot.py`. **Report**: `docs/2-research/2-R71-lingual-extraction-design.md`,
  `LINGUAL-extraction-design.json`.
- §1–§15 stand unchanged: A1–A4, the floors/caps of §3, P1–P4 of §3.2, the gate of §5 (all
  versions), the division of §6 (prose is free; aspects are checked on finished sentences) and the
  release rules of §7. Nothing in §4b–§4d glues fields into prose; they only say **which evidence a
  producer is shown and where the rest is kept**.

### §4b — Context plan per kind (normative)

A **context plan** for a kind K is a versioned object `ctxplan-v<N>/<kind>` (today `ctxplan-v1`),
defined in `lingual/context.py:PLANS`. It replaces the single flat anchor of §4 with an ordered,
labelled list of blocks:

```json
{
  "plan_id": "ctxplan-v1/card.description",
  "main":  {"id": "name_synopsis_desc", "role": "main", "feed": "feed", "source": "doc:NAME+SYNOPSIS+DESCRIPTION", "budget": 1600, "rule": "always …"},
  "additional": [
    {"id": "options_span", "role": "evidence", "feed": "feed", "source": "doc:OPTIONS", "budget": 3000, "rule": "section present"},
    {"id": "see_also", "role": "pointers", "feed": "on-demand", "source": "doc:SEE ALSO", "budget": 400, "rule": "never fed"}
  ]
}
```

Rules (R1–R8):

- **R1 — one main block, always.** The main block is the defining evidence of the kind (NAME /
  SYNOPSIS + first paragraph for a card, the option quote span, the ENVIRONMENT block, the FILES
  line, the man 5 paragraph or T7 record for a knob, the completion description, the type-table
  row, the error text). The asset's `anchor.quote` is the main block (truncated to 400 chars for
  cards); a plan without a non-empty main block is not producible.
- **R2 — additional blocks are named, typed by role and budgeted.** `role` ∈ `evidence`
  (prose evidence of the same page or record), `named-items` (structured names or vendor
  descriptions: the card's options index, sibling tag lines, a T7 completion description, an
  enumerator's options), `pointers` (cross-references), `metadata` (owner, version, package,
  licence), `aux` (program line). `feed` = `feed` for `main | evidence | named-items`;
  `on-demand` for `pointers | metadata | aux` — the latter are **never** given to the producing
  model (§4d).
- **R3 — inclusion rules.** `always`; `if present` (non-empty source); `if thin` (the main block's
  DESCRIPTION body is < 60 words → `help_output` for cards); `never fed` (on-demand). An empty
  source yields no block (`included: false`, `reason`); a block over budget is **cut at a
  whitespace boundary**, not rejected. Budgets are chars.
- **R4 — order and labels.** The producer reads the blocks in plan order, each rendered
  `=== <id> [<role>] ===` then the text. Prompt text is reproducible byte-for-byte from the
  record: `build` is a pure function of the record, its snapshot and the claims ledger.
- **R5 — the support anchor is the fed context.** G-L2 and G-L3 score the text against
  `evidence_text(plan)` = main + every fed additional block, in order; G-L4/G-L6 read the same
  anchor; the v1.2 evidence vocabulary (§15) still adds the declared fields. `evidence_sha256` is
  recorded. The old single-span anchor is the special case where only the main block is fed.
- **R6 — closed world is kept per source.** `named-items` blocks come from the record or the
  claims ledger (never from a model); a form named in the options index is a literal the card
  already holds; `pointers` and `metadata` are never evidence.
- **R7 — caps.** At most 12 fed blocks per kind; total fed budget ≤ 9,500 chars for
  `card.description`, ≤ 2,200 for `option.description`, ≤ 2,200 for `env_var` / `config_path`,
  ≤ 2,500 for `system_knob`. A plan change is a new plan version and a new prompt id (`P-*-v4`).
- **R8 — the plan is per kind, not per program.** No per-program prompts; a program's evidence
  decides which blocks are non-empty, not the plan.
- **R9 — evidence-pack layout (default for the short-span kinds).** Where the anchor is a span
  (option, env, config, knob), the default fed layout is an **evidence pack**: (a) the anchor
  (main block) first; (b) the record's structured fields as short lines (`forms: …`, `kind: …`,
  `role: …`, `layer: …`, `volatility: …`); (c) at most **3** relevant ledger claims (a completion
  description, the `has_field` spec, an example); total **≤ 450 tokens (~1,800 chars)** per item.
  An additional block that would exceed the pack budget is dropped from the feed in plan order and
  stays an on-demand auxiliary. `card.description` is exempt from the 450-token pack (its anchor
  is a document): main ≤ 1,600 chars + fed additionals to the R7 cap. (2-R72 P1.)
- **R10 — invariant prefix (KV-prefix reuse).** The prompt layout is prefix-stable: the system
  text and the fixed header of the user template (the plan's boilerplate and the block-label
  convention) come first and are identical for every item of a kind; the variable parts — the
  record's field lines, then the anchor and the additional blocks — follow in a fixed order, so a
  llama.cpp / KV prefix cache can be reused across items of the same kind. A block text is never
  moved into the system part. (2-R72 P9.)
- **R11 — anchor quality before wording.** Block/span selection dominates both the gate and
  citation support (the ALCE/G-Cite finding of 2-R72): where a plan chooses between a longer span
  and a cleaner block (the man OPTIONS block over a help line, the ENVIRONMENT block over a prose
  mention, the NAME+SYNOPSIS+DESCRIPTION head over a flat window), the cleaner block wins even at
  extra chars; prompt wording is the weaker lever.

**The 17 plans of `ctxplan-v1`** (main block; additional blocks `id: role, budget`; `†` =
on-demand, never fed):

| # | kind | main block (defining evidence) | additional blocks (role, char budget) | inclusion rules |
|---|---|---|---|---|
| 1 | `card.description` | `name_synopsis_desc` — doc NAME + SYNOPSIS (≤ 700) + first DESCRIPTION paragraph(s) (1,600) | `description_rest`: evidence 3,000; `options_span`: evidence 3,000; `options_index`: named-items 1,000 (card options[] forms + label, ≤ 40 lines); `environment`: evidence 600; `files`: evidence 600; `examples`: evidence 1,000; `exit_status`: evidence 400; `help_output`: evidence 1,200; `completion_spec`: named-items 600; `see_also`†: pointers 400; `package_metadata`†: metadata 300 | sections cut at heading; help_output only if DESCRIPTION body < 60 words; completion_spec if the claims ledger holds ≥ 1 option description for the program; SEE ALSO and package metadata never fed |
| 2 | `card.synopsis` | `record_fields` — program name, family, first sentence(s) of the description (600) | — | always; on-demand `program`† aux 160 |
| 3 | `card.usage` | `synopsis_usage` — SYNOPSIS section + `usage.invocations[]` (600) | `options_index`: named-items 600 | if the card has options |
| 4 | `card.outcome` | `effects_exit` — EXIT STATUS section + `outcome.effects[]` (800) | `environment`: evidence 300; `files`: evidence 300; `examples`: evidence 400 | if present |
| 5 | `option.label` | `option_span` — the option's tag line (300) | `options_neighbours`: named-items 300 | if siblings exist (label uniqueness) |
| 6 | `option.description` | `option_span` — the option's quote span (man OPTIONS block or help line) (1,400) | `option_neighbours`: named-items 300 (forms of ≤ 4 neighbours each side); `help_span`: evidence 400 (help capture line of the option, when the anchor is a man span); `related_env_files`: evidence 300 (env/config records whose related_option is a form); `completion_spec`: evidence 300 (carapace/fig description + value domain); `program`†: aux 160; `package_metadata`†: metadata 200 | neighbours if the card lists the option; completion_spec if the ledger holds the option (label, long form, short-x) |
| 7 | `option.value_description` | `value_span` — the value constraint span of the option (800) | `option_span_rest`: evidence 400; `value_domain`: named-items 300 | valued options only; domain if the ledger holds it |
| 8 | `env_var` | `env_block` — the man ENVIRONMENT block (NAME line + tag + paragraph) (1,000) | `program`: evidence 160; `related_option`: evidence 500; `siblings`: named-items 200 (names only ≤ 6); `files`: evidence 300; `package_metadata`†: metadata 200 | related_option if fields.related_option names an option or an option's text names the variable; block anchor required (help/para anchors keep only program + siblings) |
| 9 | `config_path` | `files_block` — the man FILES block (NAME line + tag + paragraph) (1,000) | `program`: evidence 160; `related_option`: evidence 500 (option whose text names the path basename ≥ 4 chars); `siblings`: named-items 200; `environment`: evidence 300; `package_metadata`†: metadata 200 | block anchor first (§15); sibling paths from card.config_files[] |
| 10 | `graph_node_type` | `type_row` — the type-table row + one instance id (400) | `instances`†: aux 300 | always; on-demand instance list |
| 11 | `graph_edge_type` | `type_row` — the row + one instance edge (400) | `instances`†: aux 300 | as 10 |
| 12 | `query_verb` | `verb_spec` — the catalogue row: inputs typed, returned columns, scope (400) | `example_call`†: aux 300 | always |
| 13 | `intent_class` | `class_row` — the class row + one utterance (400) | `routed_programs`†: aux 300 | always |
| 14 | `system_knob` | `knob_record` — the T7 record: has_description + type/default/summary lines (1,200) | `knob_spec`: evidence 400 (has_field: kconfig prompt/defaults, sysctl namespace/doc_path, nix location; dependency sexps dropped); `knob_example`: evidence 300; `enumerator`: named-items 300 (options of the T2 enumerator card: sysctl, defaults, nix-env); `siblings`: named-items 200 (names only); `package_metadata`†: metadata 200 | knob_spec if a has_field record exists; enumerator if the knob kind maps to a card; man 5 paragraph is the main block when the knob is a file path (protocol 25 §3) |
| 15 | `error_class` | `error_text` — the program error message + exit code (600) | `program`: evidence 160; `examples`: evidence 300 | if present |
| 16 | `example` | `command_gloss` — the example command + card option forms (400) | `option_spans`: evidence 600 (spans of the flags used) | flags closed-world to the card |
| 17 | `lexicon_term` | `term_instances` — the term's instances (300) | `definition_source`: evidence 200 | if a definition sentence exists |

Implemented builders today: kinds 1, 6, 8, 9, 14 (the five produced kinds). Kinds 2–5, 7,
10–13, 15–17 are declared in `PLANS` with the record-fields main block and no fed additional
block; their builders are a later increment (protocol §12 item 2 still applies to option-level
synth volume).

### §4c — Mappable-field inventory (normative)

Every field or attribute the system captures and maintains is either **mapped to a prose kind**
(has an asset that states it), **structured-only** (a declared field the producer is given and
the gate reads — never prose), or **needs auxiliary** (no prose kind yet, or the fact lives in
another record that must be attached as a context block). The inventory is the checklist for
"everything we capture and maintain"; a field in no class is a gap.

**Program card** (`schemas/program-card.schema.json`, 1.1) — subject class `program`:

| field | source record field | disposition | kind / block |
|---|---|---|---|
| name, family, snapshot, paths, real_path, kind, class, owner, version, impl_class, binary_sha256, man_date | `program.value.*` | structured-only | declared fields; `owner`/`version` → `package_metadata`† |
| synopsis text | `synopsis.value.text` | prose kind | `card.synopsis`; main of `card.description` |
| extractive description | `description.value.text` (+ `available_words`) | prose kind (extractive) | `card.description` (method extracted) |
| synthesised description | `description_synth.value.text` | prose kind (synth) | `card.description` (method synth) |
| usage invocations | `usage.value.invocations[]` | prose kind | `card.usage`; SYNOPSIS block |
| inputs / outputs (streams, files, destinations) | `inputs.value[]`, `outputs.value[]` | **needs auxiliary** (no kind today; proposed `card.io`) | DESCRIPTION / OPTIONS spans, FILES, help |
| outcome text, effects[], extensible | `outcome.value.*` | prose kind | `card.outcome`; EXIT STATUS block |
| options[] (index) | `options.value[]` | structured-only names + per-option kinds | `options_index` block; `option.*` kinds |
| positionals[] | `positionals.value[]` | structured-only; **needs auxiliary** (`card.operands`) | SYNOPSIS block (operand class of `card.synopsis`) |
| references[] (see also, name, section) | `references.value[]` | structured-only | `see_also`† pointers (never fed) |
| coverage (man/help/subhelp/completions/info/docdir/whatis/pkgdesc) | `coverage.value.*` | structured-only | inclusion rule for `help_output`; anchor routing |
| config_files[] | `config_files.value[]` | prose kind per record | `config_path` |
| env_vars[] | `env_vars.value[]` | prose kind per record | `env_var` |
| disagreements[] | `disagreements[]` | structured-only (QC) | never prose |
| undocumented_candidates[] | `undocumented_candidates[]` | structured-only (never a record, A4) | never prose |
| subcommands[] | `subcommands[]` | structured-only; **needs auxiliary**: the `subcommand` record kind of §11 is still missing | DESCRIPTION/COMMANDS span |
| gates, build_stats, record_ids, schema_version, card_id | `gates.*`, `build_stats.*`, `record_ids.*` | structured-only (internal) | — |

**Option** — subject class `option`:

| field | source record field | disposition | kind / block |
|---|---|---|---|
| forms (form, style, attachment) | `options[].forms[]` | structured-only (literals) | declared field; `options_index`, `option_neighbours` |
| label | `options[].label` | prose kind | `option.label` (kebab-case, unique, G-L7) |
| setting, arity, attachment | `options[].setting`, `arity`, `forms[].attachment` | structured-only | declared fields in the prompt |
| description (extractive phrase) | `options[].description` | prose kind | `option.description`; `related_option` block of env/config |
| value kind + value domain (constraint, enum members, units, range) | `options[].features`, `value_kind` | prose kind when valued | `option.value_description`; declared `value_kind` |
| default | text of the record or anchor; no field today | **needs auxiliary** (a declared `default` field is proposed) | anchor span; aspect only where the anchor states a value (P4) |
| interaction / restriction (implies, overrides, ignored, conflicts, cannot be used with) | not a field | **needs auxiliary** | `option_neighbours`; the anchor text |
| consensus, origin, label_basis | `options[].*` | structured-only (build metadata) | — |
| provenance / field_provenance / confidence | `options[].provenance` | structured-only | anchor selection |

**Environment variable** — subject class `env`:

| field | source record field | disposition | kind / block |
|---|---|---|---|
| name | `env_vars[].name` | structured-only (literal) | declared; `siblings` |
| description | `env_vars[].description` | prose kind | `env_var` |
| kind (path/string/bool/number/enum/list/other) | `env_vars[].kind` | structured-only | declared field (`kind`) |
| default | `env_vars[].default` | structured-only + aspect (P4) | declared; text only if anchor states a value |
| values (enum members) | `env_vars[].values` | structured-only | declared |
| required | `env_vars[].required` | structured-only | no gate rule today; **needs auxiliary** (not yet in the declared vocabulary) |
| related_option | `env_vars[].related_option` | structured-only + block | `related_option` (the option's span/record) |
| type / effect / precedence / read_when | aspects in the text; not fields | prose aspects (G-L4) | anchor; `program` block |
| evidence, confidence, field_provenance, provenance | `env_vars[].*` | structured-only | anchor selection (`env_block` / para / span) |

**Configuration path** — subject class `config`:

| field | source record field | disposition | kind / block |
|---|---|---|---|
| path | `config_files[].path` | structured-only (literal) | declared; `siblings` |
| kind (file / dir / glob) | `config_files[].kind` | structured-only | **needs auxiliary** in the prompt (not declared today) |
| role (config/state/cache/data/runtime/other) | `config_files[].role` | structured-only | declared field |
| access (read/write/read-write) | `config_files[].access` | structured-only | declared field |
| format (ini/json/…/null) | `config_files[].format` | structured-only + aspect (P4) | declared |
| description | `config_files[].description` | prose kind | `config_path` |
| precedence, default, who reads it and when | aspects in the text; no fields | prose aspects (G-L4) | anchor; `related_option`, `environment` |
| evidence, confidence, field_provenance, provenance | `config_files[].*` | structured-only | anchor selection |

**System knob** — subject class `knob` (protocol 25 §3, claims ledger T7):

| field | source record field | disposition | kind / block |
|---|---|---|---|
| knob name (and subject id `knob:<source>:<name>`) | claim `subject` | structured-only (literal) | declared |
| description | claim `has_description` | prose kind | `system_knob` (main `knob_record`) |
| type, default, summary | claims `has_type`, `has_default`, `has_summary` | structured-only; scalar default only (`n/a` else) | declared fields + `knob_record` lines |
| prompt / defaults / namespace / doc_path / location | claim `has_field` (record) | structured-only (Kconfig sexps dropped) | `knob_spec` block |
| example | claim `has_example` | structured-only (evidence) | `knob_example` block |
| layer (L0–L7), volatility (static/slow/dynamic/volatile), evidence tier (T1–T7) | protocol 25 class per source table; `evidence_tier` from the claim tier | structured-only (declared, echoed in JSON) | declared fields `layer`, `volatility` |
| kind (file/dir/drop-in/env/kernel/defaults) | protocol 25 §3 | structured-only | declared `knob_kind` |
| enumerator tool | protocol 25 §3.2 / §10 enumerator list | structured-only + block | `enumerator` (T2 card options) |
| values / range, precedence | not fields | prose aspects where the anchor states them (P4) | anchor; `knob_spec` |
| man 5 paragraph | protocol 25/27 doc page | prose kind (main block when present) | `system_knob` main (file-path knobs) |

**Other subject classes** (kinds 3–4, 7, 10–17 of §3):

| subject class | fields captured | disposition | kind / auxiliary |
|---|---|---|---|
| card usage / outcome | usage invocations, effects, exit status | prose kinds | `card.usage`, `card.outcome` |
| option value | value kind, enum members, units, range, syntax | prose kind | `option.value_description` |
| error class | when raised, meaning, remedy, exit-code mapping, message text | prose kind | `error_class`; program line + examples blocks |
| example | command, gloss, flags (closed-world to the card) | prose kind | `example`; `option_spans` block |
| lexicon term | term, definition, use, instances | prose kind | `lexicon_term`; definition source block |
| intent class | user goal, action class, program family, one utterance | prose kind | `intent_class`; `routed_programs`† |
| graph node type | category, what it denotes, one example id | prose kind | `graph_node_type`; `instances`† |
| graph edge type | direction, relation verb, cardinality | prose kind | `graph_edge_type`; `instances`† |
| query verb | return row, typed inputs, scope | prose kind | `query_verb`; `example_call`† |
| capability record (protocol 31 §2) | `capability_id`, `name`, `description`, `aliases`, `members[]{program, family, equivalence, note, evidence}`, claims `provides`/`satisfies`/`gap`/`fills_gap`/`no_equivalent`, class | `description`: **needs a new kind** (`capability.py`-style one-paragraph asset; no §3 row today — a floor row is a prerequisite); `aliases`, `members`, `equivalence` structured-only | proposed `capability` kind; members block as `named-items` |
| doc page (protocol 27 §4) | page id, family, section, name, NAME line, text, sha256, `options[]`, `environment[]`, `files[]`, `describes_knob` | prose subject by §13; page-level summary **needs a kind** | §13 subject; page NAME + first paragraph as main |

Reading of the inventory: 12 of the 17 §3 kinds are covered by §4b plans today; the gaps that
matter for the next extraction pass are `inputs`/`outputs` and `positionals` (no kind), option
`default` and `interaction` (no record field; anchor only), `env_vars[].required`, config `kind`,
and a `capability` kind. Each is marked **needs auxiliary** above.

### §4d — Textual sectioning and on-demand auxiliaries (normative)

- **D1 — the distribution of an item is main + auxiliaries.** An item's context is the main block
  (pre-produced, attached to the record as `context.main`) plus the auxiliary blocks kept in the
  store (`context.additional[]`, each by id, role, source, budget, chars, sha256). Nothing is
  **pre-glued**: the asset record stores block references and hashes, never the concatenated
  context text, and the prose text stays free (§6 stands: the aspect list is never glued into the
  asset). `lingual/context.py` rebuilds any block deterministically from the record, its snapshot
  and the claims ledger.
- **D2 — what is fed at produce.** Only blocks with `feed = feed` (roles `main`, `evidence`,
  `named-items`) are assembled for the producing model, labelled `=== <id> [<role>] ===`, in plan
  order. `pointers`, `metadata` and `aux` blocks (`see_also`, `package_metadata`, `program`,
  instances, …) are **never fed**: they cannot leak into the text or widen the support anchor.
- **D3 — what is on demand.** The runtime assembles an auxiliary when the dispatch asks for it:
  `context.dispatch(kind, src, want=["see_also", "package_metadata"])` returns the main block and
  the requested blocks only (e.g. "what else is related", "who owns it"). The runtime never reads
  a block that is not in the plan; the store answers without re-running a model.
- **D4 — the gate anchor is the fed context.** `evidence_text(plan)` (main + fed additional
  blocks) is the support anchor for G-L2/G-L3/G-L4/G-L6; `evidence_sha256` and each block's sha256
  are recorded in the asset's `context` block, so a text can be re-gated from the record alone.
  `anchor.quote` holds the main block only.
- **D5 — budgets.** Blocks are cut at whitespace to their budget; a cut is recorded in
  `chars` vs `budget`. A block whose source is missing is recorded with `included: false` and a
  reason. The prompt is reproducible: same record, same plan, same bytes.
- **D6 — the asset record gains one block** (protocol §2):

```json
"context": {
  "plan_id": "ctxplan-v1/card.description", "version": "ctxplan-v1",
  "main": {"id": "name_synopsis_desc", "role": "main", "feed": "feed", "source": "doc:NAME+SYNOPSIS+DESCRIPTION",
           "budget": 1600, "chars": 1112, "sha256": "6a6614c557e56829", "included": true},
  "additional": [{"id": "options_span", "role": "evidence", "feed": "feed", "source": "doc:OPTIONS",
                  "budget": 3000, "chars": 2995, "sha256": "c5582bddd3b654db", "included": true}],
  "n_fed": 5, "fed_chars": 5693, "aux_chars": 58, "evidence_sha256": "…"
}
```

  The `producer.prompt_id` names the prompt version (`P-*-v3` for a plan-fed produce) and the
  release records the plan version beside the prompt and gate versions (§7).
- **D7 — runtime consumers.** §9 query 10 (route coverage) reads the main block + `named-items`;
  the on-demand blocks are the runtime's to ask for. A card's `see_also` stays a pointer, not a
  sentence: it is what the runtime can fan out to, never what the description claims.

**Gate check G-L8, atomic-claim support — designed (2-R90, CR-004).** Score each claim at sentence level with **MiniCheck** (Flan-T5-Large 770M; DeBERTa-v3-Large 435M as the fast encoder) against a 1–3 sentence evidence window (max over windows, min over claim sentences). Gate rule: `p ≥ τ_hi` supported · `p < τ_lo` unsupported · between = **uncertain** (quarantined, never counted accepted). τ chosen on a labelled calibration set at a recorded risk level (e.g. precision among accepted ≥ 97 % at maximum coverage), recorded in `gate:g-l8` with the model digest; re-validated on a frozen holdout. Placement: after the deterministic name validation and closed-world gate, before a row is counted accepted. The calibration measurement is a CPU task (2-R90 §5); until it runs, G-L2 stays a precision proxy as before.

---

## 17. Amendment (2-R82) — text storage and distribution (Q105, protocol 35)

The owner's Q105 rule (28 §13) applies to every text this protocol produces and to everything a
distribution carries:

- **T6 authored text** (the 17 kinds) is ours and travels verbatim, with its anchor, gate result
  and producer; **T1 doc text** travels with its licence and attribution; **T7 text** used as an
  anchor, an example or a description ships verbatim only where its licence row permits
  redistribution (attribution travelling), and as a **pointer + cache** otherwise.
- A lingual asset records `text_mode: verbatim | pointer` beside `text_sha256`; an asset whose
  anchor text is pointer-only ships its own generated text (T6) and keeps the anchor as a `ref`.
- **The seed pack** (protocol 35 §9) carries the licence ledger (`LICENCES.json`), the attribution
  strings and this rule; a pack that would ship verbatim text without a permitting licence or an
  attribution fails verification. No source is excluded from the seed for being pointer-only: the
  claims and the T6 text travel, the T7 text is fetched by the user.

## 18. Amendment (2-R83) — the doc-page kind and its evidence pack (Q108; draft for approval)

Owner decision, 2026-12-27 (Q108): **AGREE** — the doc pages get an **evidence pack** and all it
implies: a context plan for the doc-page kind, a prompt variant, and a gate pass. **Ablation +
full run when the GPU lease frees** (PLAN A14, queued behind A1). Recorded in 28 §15.10.

- **Kind**: `doc.page` — the page-level summary gloss, the kind §4c lists as *needs a kind*
  (protocol 26 §13 makes every doc page a lingual subject; 40,248 pages are unattached to a card).
  Subject id `doc:<family>/<section>/<name>` (§13); the asset states in one gated paragraph what
  the page is about and for whom. Proposed floors/caps (pending the ablation): min 20, target
  clamp(avail, 30, 120) words, max 160 — the `card.synopsis` band scaled to a page.
- **Context plan**: `ctxplan-v1/doc.page` (§4b), an evidence pack in the R9 sense (page-anchored,
  so the `card.description` exemption applies, not the 450-token pack):
  - main `name_desc` — NAME line + SYNOPSIS + first DESCRIPTION paragraph (≤ 1,400 chars);
  - additional (fed, in plan order): `description_rest` 2,400; `synopsis` 400; `options_span`
    2,000; `examples` 800; `environment` 400; `files` 400; `exit_status` 300; `diagnostics` 500;
    `see_also`† pointers 400; `page_metadata`† metadata 200 (family, section, licence, sha256).
  - inclusion rules: `if present` for every additional block; `name_desc` always; on-demand blocks
    never fed. R7 cap: ≤ 9,500 chars fed; a change is `ctxplan-v2` + a new prompt id.
- **Prompt variant**: `P-doc-v1` — the `P-desc-card-v3` shape (prefix-stable, §4b R10; block
  labels; shape grammar 1–3 sentences) with the doc-page plan's blocks and the gloss aspects:
  what the page documents; for whom (level); what it covers; the caveat(s) the page states.
- **Gate pass**: `ling-gate-v1.1` (document-anchored kind: G-L1…G-L7 as in §5 with the v1.1
  support scorer; G-L2/G-L3 scored against `evidence_text(plan)` per R5; no invented terms — the
  closed-world check is the option forms / paths / env names / upper-case tokens of the plan).
- **What it implies**: `lingual/context.py` gains `PLANS["doc.page"]`; `lingual/prompts/doc.page.md`
  (`P-doc-v1`); `LINGUAL-floors.json` gains the row; the case suite gains page-anchored cases (the
  holdout today covers the kinds, not page-anchored ones — Annex F Q108); the produce run is the
  queue (doc pages: 46,548 corpus pages, 40,248 unattached).
- **Ablation before the full run** (A14, 100 records): evidence pack (plan) vs the man-page block
  alone, measured on G-L1…G-L7 pass rate and on the holdout cases; the full run starts only if
  the pack does not lose to the block.
- **Q108 closed** by this section (definition); the measurement is A14 and queued on the lease.

## 19. Amendment (2-R83) — the distillation corpus rows (Q110, decided)

Owner decision, 2026-12-27 (Q110): **AGREE** — distillation corpus: accepted rows first;
**style-failed (G-L1/G-L2) rows kept as a separate hard set**; **invention-failed (G-L3/G-L5) rows
excluded**. Recorded in 28 §15.11; binds A6 (P7 ultra → 4B).

| Row class | Gate outcome | In the corpus |
|---|---|---|
| accepted | G-L1…G-L7 pass | **first** — the shipped corpus (precision) |
| style-failed | G-L1 (length/shape), G-L2 (support by the anchor) | **kept beside it as a separate hard set** — never mixed into the accepted rows; a labelled stage, evaluated on its own (recall signal: the 4B fails these too) |
| invention-failed | G-L3 (unsupported content tokens), G-L5 (§5 closed-world) | **excluded** — a student must not learn an invented term or a clipped fact |

- The two sets are separate releases/partitions with a `stage` label (`accepted` / `hard`);
  a training pass reads one stage at a time and reports each separately, so a precision change
  cannot hide inside a recall gain.
- G-L4/G-L6/G-L7 failures are neither style nor invention: they stay out of both sets until a
  rule assigns them (recorded as an open detail, not a blocker).
- **Q110 closed** by this section.
