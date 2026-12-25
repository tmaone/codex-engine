# labels/ — short-label map (protocol 23 §2.7, Q7; 2-R39)

`short-label-map.json` is the curated map from a short-only option letter to its linguistic
label, so the F1 graph can name `-v` as `verbose` (or `invert-match` for grep) instead of the
placeholder `short-v`. `probes/graph/labels.py` consults it in `label_for(forms, program)`:
program entry first, then the global `"*"` entry, then the placeholder.

| File | What it is |
|---|---|
| `short-label-map.json` | the map: `{ "<program>": { "<letter>": entry }, "*": { "<letter>": entry }, "meta": {...} }` |
| `build_label_map.py` | deterministic builder (no model) from the F1 cards — re-run it to regenerate |
| `README.md` | this file |

## Entry shape

```json
"cp": { "R": { "label": "recursive", "confidence": "high",
               "evidence": "man-help-pairing",
               "sources": [{"host": "macos", "forms": ["-R"], "label": "recursive",
                            "kind": "man-help-pairing", "quote": "..."}] } }
```

`confidence`: `high` (man/help or completion pairing) · `medium` (peer-host consensus or a
resolved conflict) · `low` (description-derived, `needs_review: true`).
`evidence` is the strongest tier behind the chosen label, in the order the builder applies:

| tier | evidence | rule |
|---|---|---|
| a | `completion-spec` | the option's completions quote pairs the short and long form (zsh `-v[verbose]`, fish `-s v -l verbose`). macOS completion files are upstream GNU docs (2-R28) and never count as (a). |
| b | `man-help-pairing` | the same `.TP` block / help line names both (`-c bytes, --bytes=bytes`). |
| c | `same-program-consensus` | a peer host's option for the same program carries the long form and the shared short form (the F2 rule; 665 host proposals, 653 unanimous); form-merge records without a quote land here too. |
| d | `description-derived` | nothing else: a kebab label from the option description, `confidence: low`, `needs_review: true`. A curation backlog — **not applied to the graph by default** (`LABEL_MAP_APPLY_DERIVED=1` applies it). |

Conflicts (a program/letter with several candidate labels) are resolved by (a)/(b) evidence:
completion-spec beats man/help; in a man/help header the label whose long form the quote lists
*first* after the short wins; a man/help vote outweighs a host that only had its own record
label; ties break on alias mentions (`[alias: --utc]`), host count, then spelling. Every
resolution is in `meta.conflicts_resolved` (27 program-letters) and the 12 F2 host-level
conflicts are in `meta.f2_conflicts_resolved`.

`"*"` holds a letter only when **every** program that has that letter (with evidence or as a
placeholder) resolves to the same label. Only `-9` → `best` (gzip/gunzip/zcat) passes; CLI short
letters are program-scoped, and `meta.collisions` records the 52 letters that differ per program
(`-c`: `changes`, `check`, `characters`, `context`, `count`, `read-clear`, ...).

## Rebuild and validate

```bash
python3 labels/build_label_map.py                  # -> labels/short-label-map.json
python3 probes/graph/build_cards.py                # cards, label_basis short-label-map:<evidence>
python3 probes/graph/build_graph.py                # graph + semantic index (~2 min)
python3 probes/graph/run_battery.py                # 24-query battery, coverage.json
python3 probes/graph/validate_label_map.py \
  --before-cards <copy of cards before the map> --before-coverage <coverage.json> \
  --before-battery <battery.json>                  # -> LABEL-validation.json
```

`validate_label_map.py` recomputes the graph before/after numbers, the case-level runtime
answerability check (2-R35: a case is answerable when the host's option for its shared short
form resolves to the case's gold operation label — no LLM), the battery diff and the remaining
placeholders. Numbers are in `docs/2-research/2-R39-label-map.md`; the data is in
`docs/2-research/data/program-surface/LABEL-validation.json`.

Note: the Alpine snapshot lives in `data/container-extension/`, so `build_cards.py` now looks in
both `data/programs/` and `data/container-extension/` for snapshot directories.
