# `lingual/` — the lingual gate, floors, prompts and store (protocol 26)

Authored, deterministic pieces of the lingual layer (protocol `26-lingual-vendor-protocol.md`).
Build output lives in `data/lingual/` (git-ignored).

| path | what |
|---|---|
| `floors.json` | the normative floors/caps/precision table — a byte copy of `docs/2-research/data/program-surface/LINGUAL-floors.json` (2-R43) |
| `prompts/<kind>.md` | the anchored-prompt family `P-*` (§4): anchor, structured fields, shape grammar, text template, aspects; `prompts/README.md` is the kind → prompt table |
| `gate.py` | G-L1…G-L7, rule versions `ling-gate-v1` (protocol as written) and `ling-gate-v1.1` (2-R67 calibration: stemmed support for anchors < 200 words, adverb-tolerant action verb) |
| `anchors.py` | anchor texts from the card/claims stores: option span, env/config span, the 12k P-desc-card document window (the 2-R40/2-R42 `desc_lib.doc_text` render), system-knob man 5 paragraph |
| `store.py` | release builder (records, manifest, gate-report, floors.snapshot, release.json, index.sqlite with FTS5) and the §9 coverage queries (1–10 + text search) |

## The gate

```
res = gate.gate_record(rec, floors=None, peers=DuplicateIndex(), variant="ling-gate-v1")
# -> {"gate": {"rule_version","pass","status","failures":["G-L2 …"],"rules":{G-L1..G-L7}},
#     "metrics": {...}, "aspects": {...}, "floor": {...}}
rec2 = gate.apply_gate(rec, ...)   # the same, written onto the asset (text_sha256, review)
```

| rule | check | threshold |
|---|---|---|
| G-L1 | words in the kind's `[min,max]`; `card.description` floor 400 only when `available_words >= 400`, else `short_of_target` | floors.json |
| G-L2 | mean sentence support of the text against the anchor ≥ 0.80, sentences < 0.6 dropped before the mean (`desc_lib.sentence_support`, the 2-R30/2-R44 scorer) | 0.80, drop 0.6 |
| G-L3 | closed-world terms: option forms, paths, env names / upper-case tokens, numbers, quoted single-token values must occur in the anchor or the record's own forms; invented = 0 (multi-word quoted phrases are prose, reported but not a term) | 0 |
| G-L4 | the kind's required aspects (`aspects_for`): audit.py regexes; evidence-conditional aspects (default, interaction, precedence, format) are required only where the anchor or a field carries them | all |
| G-L5 | no builder template sentence; no near-duplicate (normalised-text sha256 or 4-gram shingle Jaccard ≥ 0.85) of another record in the release | 0 |
| G-L6 | declared-field agreement: a default / value kind / enum member / env kind / config role-access / knob layer-volatility stated in the text equals the record's field, and no default is asserted where neither field nor anchor states one | all |
| G-L7 | `option.label`: kebab-case, 1–3 words, no `short-` placeholder, unique in the card | all |

`status` ∈ `pass` | `below_floor` (only the soft G-L1 floor clause failed) | `rejected`.
Reused code: `eval/desc_lib.py` (support), `probes/lingual/audit.py` (aspect regexes).

## Store

```
data/lingual/
  current -> 2026-12-25.1            pointer (release id)
  releases/<id>/{records/<kind>.jsonl, manifest.json, gate-report.json,
                 floors.snapshot.json, release.json}
  index.sqlite                       records(...) + records_fts (FTS5, external content)
```

```
python3 lingual/store.py build --release 2026-12-26.2 --records data/lingual/releases/2026-12-26.1/records
python3 lingual/store.py query coverage [--family ubuntu]
python3 lingual/store.py query renderability --program ls --host ubuntu-26.04
python3 lingual/store.py query missing --host ubuntu-26.04
python3 lingual/store.py query failures --rule G-L2
python3 lingual/store.py query below-floor
python3 lingual/store.py query literal-risk
python3 lingual/store.py query system-gaps
python3 lingual/store.py query diff --a 2026-12-25.1 --b 2026-12-26.1
python3 lingual/store.py query cases
python3 lingual/store.py query route --program ls --host ubuntu-26.04 --forms=-l,-a
python3 lingual/store.py query search --q recursively
```

Calibration: `probes/lingual/gate_calibrate.py` → `docs/2-research/data/program-surface/LINGUAL-gate-calibration.json`.
