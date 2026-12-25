# probes/graph — ProgramCard graph prototype (step F1)

Deterministic materialisation of ProgramCards and the program graph for a 119-name × 4-snapshot
sample, with an exact query surface, the D170 host resolver and a semantic query index.
No LLM is run: `description_synth` stays `pending`; every field is parsed/extracted/deduced.

Design: `docs/3-implementation/24-program-graph-protocol.md`.
Report and numbers: `docs/2-research/2-R34-graph-prototype.md`.
Store: `data/graph/` (git-ignored) — `cards/`, `graph.db`, `graph_build.json`, `coverage.json`,
`battery.json`.

## Reproduce

```sh
python3 probes/graph/build_cards.py         # 476 cards  -> data/graph/cards/
python3 probes/graph/build_graph.py         # graph.db + semantic index (bge-small ONNX if present)
python3 probes/graph/run_battery.py         # battery + coverage numbers
```

Sample: every program name present in all four snapshots macOS 27.3 / Ubuntu 26.04 / Fedora 45 /
Alpine 3.24 (119 names × 4 = 476 cards). `--families`, `--names`, `--limit` narrow it.

The semantic index uses `bge-small-en-v1.5` ONNX int8 (384-d, CPU EP) from the close-out probe P3
(sha256 `bf64d054…c1197`, 33.8 MB). It is not in the repo: look for
`$CODEX_BGE_DIR/model_int8.onnx`, `data/graph/models/bge-small-en-v1.5/`, or the scratch dir
`~/.hermes/cache/scratch/f1/models/bge-small-en-v1.5/`
(`Xenova/bge-small-en-v1.5` → `onnx/model_int8.onnx` + `tokenizer.json`). If it is absent the
build falls back to the pure-numpy TF-IDF embedder and records `tfidf-fallback` in the store;
`--embedder tfidf|onnx` forces either.

## Files

| File | Role |
|---|---|
| `roff.py` | mdoc/man(7) reader: section map, `.It`/`.TP` option blocks, inline `Fl` forms, SEE ALSO `.Xr`, per-char source line map |
| `helptext.py` | help capture choice + option-table parser (busybox tab table, aligned columns, clap block, usage bundles) |
| `labels.py` | `label-map-v1` subset, `kind-map-v1`, kebab labels, short-only placeholder rule |
| `cardbuild.py` | stages 0,1,2,4,5 for one card (`build_card`), reuses `harvest/census_completions.py` parsers |
| `build_cards.py` | sample selection + write cards + `_manifest.json`, `_build_stats.json` |
| `graph.py` | SQLite schema, card→node/edge materialisation, 2-R31 confidence pass, operation overlay + `equivalent_to`, resolver, semantic index |
| `embed.py` | bge-small ONNX int8 embedder + TF-IDF fallback |
| `build_graph.py` | cards → `graph.db` (+ semantic units) |
| `query.py` | CLI: `stats`, `label`, `options`, `operations`, `resolve`, `caps`, `seealso`, `pattern`, `semantic` |
| `run_battery.py` | timed query battery + coverage numbers → `data/graph/battery.json`, `coverage.json` |

## Query examples

```sh
python3 probes/graph/query.py label verbose
python3 probes/graph/query.py caps tar zstd
python3 probes/graph/query.py resolve sort general-numeric-sort
python3 probes/graph/query.py operations sort
python3 probes/graph/query.py seealso sort --host macos-27.3
python3 probes/graph/query.py config /etc/paths.d           # programs whose card reads a config path (2-R41)
python3 probes/graph/query.py env SSH_AUTH_SOCK             # programs whose card uses an env var (2-R41)
python3 probes/graph/query.py env 'MAN*' --prefix
python3 probes/graph/query.py semantic "invert the match: select lines that do not match" -k 5
```

Cards are schema v1.1 (protocol 23 §2.14/§2.15): `config_files[]` and `env_vars[]` are materialised
as `config:<path>` / `envvar:<NAME>` nodes with `reads_config` / `reads_env` edges.
