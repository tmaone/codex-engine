# 26 — Lingual Vendoring Protocol (draft v0.1)

| Field | Value |
|---|---|
| **Status** | draft v0.1 (round 23), owner brief 2026-12-25: every part of the graph and all landscapes must be linguistically vendored, descriptions produced by the ultra tier (2-R42) and gated, with custom soft floors/caps per level. Companion to protocol `23` (ProgramCard), `24` (ProgramGraph), `25` (configuration state) — this is the normative text the study `2-R43` measures against |
| **Basis** | `2-R43` (floors, audit, system index, web evidence); `2-R30` §7–8 (length rule, support gate); `2-R40` §3.1 (G8); `2-R41` (env/config records, 560 env names, 764 config paths); `2-R42` (ultra tier: Qwen4-35B-A3B IQ2_S, support 0.844, 53/53); `2-R26` §5(a2) closed-world gate; `2-R35` (71-case runtime set) |
| **Data** | `docs/2-research/data/program-surface/LINGUAL-floors.json` (the table, normative values), `LINGUAL-audit.json` (today's state), `LINGUAL-system.json` (system-level index), `LINGUAL-web.json` (evidence), `LINGUAL-cases.json` (test cases) |
| **Code** | `probes/lingual/{audit.py,system_index.py,floor_check.py,cases.py}` |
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
