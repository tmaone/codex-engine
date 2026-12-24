# `eval/` — model measurement harness

Everything that measures a model against the dataset. Python 3 + llama.cpp (llama-completion /
llama-server, Metal `-ngl 99`, greedy, no-think template); one model at a time.

| Path | What it is |
|---|---|
| `build_eval_set.py` | stratified eval-set builder (decompresses `.gz/.bz2/.xz`, strips roff overstrike, seed-fixed) |
| `eval60/` | the 60-doc round (2-R25): `eval_common.py`, `eval_run.py`, `eval_score.py`, `analyze.py` … |
| `eval150/` | the 150-doc round (2-R26/2-R27): `build150.py`, `run150.py`, `score150.py`, `score_lib.py`, the preamble ablation runners (`run_2b_levels.sh`), the grammar/schema experiments (`exp_*.py`), the 2B characterisation (`bench_tps.py`, `bench_batch.py`, `char_sweep.py`, `char_all.sh`), `report_tables.py` |
| `desc_*.py` | the description prototype (2-R30): build, extract, run, score, gate, length rule, judge |
| `conf_*.py` | the confidence calibration (2-R31): features, fit, consistency |
| `eval150/screen_*` | the Step M model screen (2-R36): candidates manifest + verification fold (`screen_candidates.json`, `screen_verify.py`), runner and drivers (`screen_run.sh`, `screen_all*.sh`), scorer (`score_screen.py`, pre/post gate, 50/100/12/6-doc slices) and table printer (`screen_tables.py`) |
| `engine/knob*`, `knobs_*` | the Step K engine-knob sweep (2-R37): turn-case builder from the F2 runtime prompts (`knob_cases.py`, `knob_case1.py`), variant builds (`knobs_build.sh`), turns/quality driver (`knobs_run.sh`), phases (`knobs_phase1.sh`, `knobs_phase2.sh`), aggregators (`knobs_agg.py` → `KNOB-turnbench.json`, `knobs_score.py` → `KNOB-quality.json`, `knob_table.py`); raw runs under git-ignored `data/knobs/` |

Inputs: `docs/2-research/data/program-surface/EVAL-set*.jsonl` (the pinned sets), the dataset under
`data/programs/`. Outputs: `EVAL*.jsonl`, `DESC-*.json`, `CONF-*.json` and the reports `2-R25`–`2-R31`.
