# eval/engine — inference-engine × grammar-engine matrix (Step H / 2-R33)

Probe crate: `probes/engine-matrix/` (llama-cpp-2 =0.1.161, features `common,metal,llguidance`;
GBNF/greedy baseline via `--no-default-features`).

| File | What it is |
|---|---|
| `build_schemas.py` | builds the fixed card schema, the 50-card host capability schema and the P2 preamble from `docs/2-research/data/program-surface/EVAL-set-150.jsonl` + `EVAL150-texts-snapshot.jsonl` + `data/programs/macos-27.3-arm64-2026-12-23/` |
| `run_matrix.sh` | reproduces the Cell 1 probes (info, tokcheck, maskcheck, compile, tax, eval) into `docs/2-research/data/program-surface/ENGINE-*.json` |
| `score_matrix.py` | scores the two eval jsonl files with `eval/eval150/score_lib.py` and compares with the incumbent server rows on the same ids |
| `compare_runs.py` | checks byte-identical output between llguidance, GBNF and the incumbent server runs |
| `../engine-matrix/mistral-probe/` | Cell 2 attempt (mistralrs 0.8.1) — build failed on host; see `ENGINE-mistral-attempt.json` |

Artifacts land in `docs/2-research/data/program-surface/ENGINE-*.json`. Report:
`docs/2-research/2-R33-inference-grammar-engine.md`.
