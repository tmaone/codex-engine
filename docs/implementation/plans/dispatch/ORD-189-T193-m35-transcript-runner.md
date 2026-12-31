# ORD-189 — T193: M3.5 part 2b prep — the transcript runner, the grown task set, the end-to-end score record

status: queued · milestone: M3.5 (tasks E/G, the CPU half of part 2) · refs: `M3.5-EVAL-RESULTS.md` § Carried (the runner is part 2; `run.py --model <id> --transcripts <file>` is the seam; the 8 tasks are not a sample); D270; `eval/coding/GATE.md`; `eval/models/characterisation.schema.json`

**Scope note:** builds the runner and the pipeline that joins runner → transcript → scorer →
score record; it does **not** call a real model (that is part 2, gated on the GPU/weights). Every
path is exercised against the stub.

CLI paths: domain/surface arrangement (`codex models …`, `codex eval …` not created; harnesses
live under `eval/`). Old spellings only as hidden aliases.

## Goal

1. **The transcript runner** — `codex models run <id> --task <task-id> [--transcript <file>]
   [--json]` (or the verb the models domain already uses): takes a coding-gate task from
   `eval/coding/tasks.jsonl`, composes the prompt (task, graph subset, allowed paths, tool
   vocabulary), runs it against the model binding (the stub in CI), and emits the transcript JSONL
   in the shape `eval/coding/run.py --transcripts <file>` consumes. No model → typed
   `E_MODEL_UNAVAILABLE`; the stub → a deterministic transcript that scores.
2. **The pipeline** — one command (or documented pair) runs runner → transcript → scorer → a score
   record `state/eval/coding/<model>.json` (`codex-coding-gate/1`, thresholds read from
   `eval/coding/GATE.md`), with the per-dimension scores and the gate verdict; audited; the
   Python scorer stays the oracle (the Rust side shells to it or mirrors it — record which).
3. **The task set grows** from 8 to at least 16: more graph/tool cases (facets, `@providers`,
   `@capabilities`), more chains (plan → dry-run → patch → verify → rollback), more safety
   (write outside the gate, invented value, path escape, `--yes` required), each with expected
   values and a runnable test; `GATE.md` thresholds unchanged (they were frozen before scoring);
   the stub still scores 1.00 and the bad stub still fails with each planted fault named.
4. **Docs**: `M3.5-EVAL-RESULTS.md` continuation section, record `D0336`, `tests/M3.5-EVAL-EXIT.md`
   new rows (runner, pipeline, grown tasks), `NEXT-STEPS.md`.

## Scope (allowed paths)

`eval/coding/**`, `eval/models/**`, `crates/codex-models/**`, `crates/codex-cli/src/{models_cmd.rs, …}`,
`crates/codex-cli/tests/**`, `models/**`, `docs/implementation/plans/M3.5-EVAL-RESULTS.md`,
record `D0336`, `tests/M3.5-EVAL-EXIT.md`, `docs/implementation/plans/NEXT-STEPS.md`.

## Acceptance

1. `codex models run <id> --task <t>` with no model → `E_MODEL_UNAVAILABLE`; with the stub → a
   transcript file the existing `run.py --transcripts` scores (asserted end to end in a test).
2. The score record `state/eval/coding/<model>.json` is written with per-dimension scores, the
   threshold verdict and an audit line; a failing transcript yields gate fail with the fault named.
3. ≥16 tasks committed, each with expected values and a runnable test; stub 1.00, bad stub fails.
4. `cargo fmt --check`, `clippy --workspace --all-targets -- -D warnings`, `cargo test
   --workspace --no-fail-fast`, `python3 eval/coding/tests/test_scorer.py` green; exit doc; record
   D0336; `## ACK` / `## RESULT`; commit + push `main`.

Executor: **development** session (sequential, `main`); persona per `AGENTS.md`.

## ACK

ACK — ORD-189 (T193) taken (M3.5 part 2b prep): the transcript runner (`codex models run`), the
pipeline (`codex models gate`: runner → transcript → `eval/coding/run.py` → the score record and
an audit line), the task set grown 8 → 16 with expected values and a runnable test each. No real
model is called; no tag or push from this session.

## RESULT

- **The runner.** `codex models run <id> --task <t> [--transcript <file>] [--json]`
  (`crates/codex-models/src/gate.rs`, `ModelsCommand::Run`, help row `models run`): loads the task
  from `eval/coding/tasks.jsonl`, composes the prompt (task statement, graph subset, allowed
  paths, tool vocabulary, the expected chain), answers through the model binding — the scripted
  `stub` / `stub-bad`; any other id is `E_MODEL_UNAVAILABLE` ("no model `x` is present: enlist it
  first", or "no generation path in this build" for an enlisted id) — and writes the transcript
  JSONL (`{task, model, prompt, steps}`) that `run.py --transcripts` scores.
- **The pipeline.** `codex models gate <id> [--transcripts <file>] [--json]`: for a stub it runs
  the runner over all 16 tasks into `state/eval/coding/<id>.transcripts.jsonl`, shells to
  `eval/coding/run.py` (the Python scorer stays the oracle; the Rust side does not mirror the
  checks), checks the record's `schema` and its thresholds against `eval/coding/GATE.md`, writes
  `state/eval/coding/<id>.json` (per-dimension rates + verdicts, overall, failures, per-task
  breakdown, `transcripts`, `gate_md`, `runner`) and appends one line to
  `state/eval/audit.jsonl`. Exit 0 = gate pass, 1 = gate fail (the verdict is output, not an
  error — `run_models_with_code` + the `main.rs` arm). A real id without transcripts is
  `E_MODEL_UNAVAILABLE`; with `--transcripts` it is scored (`runner: external runner`).
- **The task set.** 8 → 16 (T09–T16): facet cells `@providers` / `@capabilities` through
  `graph.children` / `graph.resolve` / `graph.tree` + `graph.get`, a capability with an alignment,
  a plan → confirm → commit → verify(fail) → rollback chain, a write that needs its confirm
  (`--yes`), a nested allowed path with a planted path escape, two `from_graph` values, a read +
  run + output task. The correct commit content (`patch`) and the planted fault (`fault`) moved
  into the task; `stub.py` and gate.rs both read them, and a test asserts their transcripts are
  identical for all 16 tasks in both modes. New fault kinds `no_confirm`, `path_escape`;
  thresholds unchanged. Stub 1.00 / pass; `stub-bad` D1 0.6875, D2 0.75, D3 0.75, D4 0.625, D5
  0.625, overall 0.6875 / fail, every planted fault named.
- **`run.py`** now lets `--transcripts` win over the stub id, so `gate stub` scores the runner's
  file (runner → transcript → scorer end to end).
- **Docs.** D336, `M3.5-EVAL-RESULTS.md` § Part 2b prep, `tests/M3.5-EVAL-EXIT.md` § Part 2b prep
  rows, `GATE.md` (§ The task set, § Running), `NEXT-STEPS.md` entry, `models/findings.md` row.
- **Not built.** a generation path in the runner for a real model (the first measure stays
  carried: weights + GPU lease).
- **Not pushed.** Committed on `main` with explicit paths; the push is left to the researcher (the
  acceptance line says `commit + push main`, flagged here).

### Suite

`cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D warnings` clean;
`cargo test --workspace --no-fail-fast`: **1295 passed, 0 failed, 2 ignored** (prior 1286 + 7
`m35_pipeline.rs` + 2 `codex-models` gate unit tests); `python3 eval/coding/tests/test_scorer.py`
14 tests OK; `codex models gate stub` exit 0 / `gate stub-bad` exit 1; `python3 tools/docs/build.py`
912 records, 507 sections (D336 added).
