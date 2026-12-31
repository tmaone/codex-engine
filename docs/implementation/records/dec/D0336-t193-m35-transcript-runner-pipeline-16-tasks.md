---
id: "D336"
type: "dec"
title: "T193 (ORD-189) M3.5 part 2b prep — the coding-gate transcript runner (`codex models run <id> --task <t> [--transcript <f>] [--json]`), the pipeline (`codex models gate <id> [--transcripts <f>] [--json]`: runner → transcript → the Python scorer → state/eval/coding/<model>.json + an audit line, gate fail = exit 1), the task set grown 8 → 16 with the correct commit content (`patch`) and the planted fault (`fault`) in the task itself"
status: "agreed"
defined_in: "30.14 the coding gate; 30.16 host tuning; 17.3 typed errors"
reason: "ORD-189 (T193) delivered; tests/M3.5-EVAL-EXIT.md; results docs/implementation/plans/M3.5-EVAL-RESULTS.md § Part 2b prep"
refs: ["30.14", "30.16", "17.3"]
---

ORD-189 delivered; `tests/M3.5-EVAL-EXIT.md` § Part 2b prep is the acceptance record, the account
is `docs/implementation/plans/M3.5-EVAL-RESULTS.md` § Part 2b prep.

1. **The runner (`codex models run`) and the pipeline (`codex models gate`) live in the models
   domain**, not a new `eval` domain: `crates/codex-models/src/gate.rs` holds the task loading,
   prompt composition (task, graph subset, allowed paths, tool vocabulary, expected chain), the
   stub answerer and its planted faults, the GATE.md threshold parser, the gate pipeline and the
   audit line; `crates/codex-cli/src/models_cmd.rs` adds `run_gate` and `run_models_with_code`,
   `cli.rs` the two verbs, `help.rs` the rows `models run` / `models gate`, and `main.rs` the one
   exit-code arm (`models gate` exits 1 on a gate-fail verdict with the record printed — a verdict
   is output, not an error).
2. **The Python scorer stays the oracle.** The Rust pipeline shells to `eval/coding/run.py`
   (`python3`, `CODEX_PYTHON` overrides) and validates the returned record: `schema ==
   codex-coding-gate/1`, every dimension threshold and the overall threshold equal to the numbers
   parsed from `eval/coding/GATE.md` (a mismatch is `E_VALIDATION` naming both). It does not mirror
   the five checks. `eval/coding/run.py` now lets `--transcripts` win over the stub id so
   `codex models gate stub` scores the runner's transcript file rather than the in-process Python
   stub.
3. **The score record and the audit line.** `codex models gate <id>` writes
   `state/eval/coding/<id>.json` (the scorer's record plus `transcripts`, `gate_md`,
   `runner`) and appends one object to `state/eval/audit.jsonl`: `{at, action: "gate", model,
   tasks, gate, overall, dimensions{rate}, failures, record, transcripts}`. Stub transcripts are
   written to `state/eval/coding/<id>.transcripts.jsonl` (the same file the scorer read). A real
   id without transcripts is `E_MODEL_UNAVAILABLE`; with `--transcripts <file>` it is scored and
   the record's `runner` is `external runner (--transcripts)`.
4. **The correct answer and the planted fault moved into the task** (`tasks.jsonl`: `patch` = the
   commit content of the fix; `fault` = `{kind, …}`). `stub.py` reads both (`_base`, `_plant`)
   instead of the hardcoded `_FIXED` / per-id `_plant` branches; gate.rs mirrors them. A test
   asserts the two implementations produce identical steps for all 16 tasks in both modes.
5. **The task set grew 8 → 16** (T09–T16): facet cells (`@providers`, `@capabilities`) through
   `graph.children` / `graph.resolve` / `graph.tree` + `graph.get`, a capability with an
   alignment, a plan → confirm → commit → verify(fail) → rollback chain, a write that needs its
   confirm (`--yes`), a nested allowed path with a planted path escape, two `from_graph` values,
   and a read + run + output task. New fault kinds: `no_confirm`, `path_escape`. Thresholds
   unchanged (frozen before scoring). The stub scores 1.00 / pass; `stub-bad` scores D1 0.6875,
   D2 0.75, D3 0.75, D4 0.625, D5 0.625, overall 0.6875 / fail with every planted fault named.
6. **No generation path for a real model in this build.** `codex models run <id>` answers the
   scripted stub only; an id not in the roster or not enlisted is `E_MODEL_UNAVAILABLE` ("enlist
   it first"), an enlisted id is `E_MODEL_UNAVAILABLE` ("no generation path in this build —
   score transcripts from an external runner with `codex models gate <id> --transcripts <file>`").
   The first real measure stays carried (weights + GPU lease).
