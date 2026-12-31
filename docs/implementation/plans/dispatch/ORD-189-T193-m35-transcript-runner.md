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

## RESULT
