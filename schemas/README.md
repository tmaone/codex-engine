# `schemas/` — the data contracts

| File | What it is |
|---|---|
| `program-card.schema.json` | JSON Schema 2020-12 (v1.0) for the ProgramCard (protocol 23): identity, synopsis, description, description_synth, usage, inputs, outputs, options, positionals, outcome (extensible), references, coverage, disagreements, provenance — additive (`additionalProperties` allowed) |
| `examples/macos-27.3-sort.card.json` | the worked example: macOS 27.3 `sort`, filled deterministically from `man1/sort.1`, zsh `_sort`, help capture, whatis (383 source refs verified; `description_synth` pending) |

Built by `harvest/build_card_example.py`. The schema is the contract between the extraction
pipeline and the Rust code that consumes cards.
