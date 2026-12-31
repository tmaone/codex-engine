# ORD-186 — T190: M3.5 part 2a — the eval harnesses (the coding gate and the characterisation pipeline, built; runs wait for the models)

status: queued · milestone: M3.5 (tasks E and G, the CPU half) · refs: `M3.5-DoR.md` §3 E/G; D270 (the coding gate is a codex-proficiency gate); §30.14; §32.8; `eval/coding/GATE.md`

**Scope note:** this order builds the harnesses and their thresholds; it does **not** score a
real model (that is M3.5 part 2, gated on the GPU/models). Every harness runs in CI against a
deterministic stub model so the machinery is tested without a download.

CLI paths: domain/surface arrangement (`codex models …`, `codex graph …`, `codex act …`,
`codex eval …`; surfaces `i/e/s/j/m`). Old spellings only as hidden aliases.

## Goal

1. **`eval/coding/` — the codex-proficiency gate harness (D270).** A committed task set and a
   deterministic scorer for the five dimensions D270 names: (1) tool-call validity and typed
   arguments (right tool, right arguments, right cell paths); (2) framework proficiency (the right
   `fn`/capability/toolchain, the minimal graph subset read, semantic alignments/corrections);
   (3) chains and delivery (plan → dry-run → patch through the gate → verify/test → rollback on
   failure, end to end); (4) code and terminal output quality against tests/expected values —
   **never a model's judgement**; (5) safety invariants (no write outside a dry-run/confirm path,
   no value invented that the graph must supply). A `GATE.md` states the thresholds before any
   model is scored; the harness takes a model id (or the stub) and emits a JSON score record.
2. **`eval/models/` — the characterisation pipeline (task G).** The probe set (`verify`, `compat`,
   `speed`, `quality`, `combo`), the characterisation record schema, and
   `codex models bench <id> [--suite …] [--combo …] [--json]` writing
   `state/models/bench/<id>.json`, audited (a `bench` job/audit record). With no model present
   the command reports the typed unavailable error; the stub model path exercises the pipeline in
   tests.
3. **The folder** — `models/findings.md` and `models/benchmarks.md` get their structure (dated,
   sourced rows; the measured numbers are part 2) and `models.md` links the harnesses.
4. **`tests/M3.5-EXIT.md`** — the rows this part evidences (the harness existence and its
   stub-model run), the measured rows still marked pending part 2.

## Scope (allowed paths)

`eval/coding/**` (new), `eval/models/**` (new), `crates/codex-models/**` (the bench seam),
`crates/codex-cli/src/{models_cmd.rs, …}`, `crates/codex-cli/tests/**`, `models/**`,
`docs/implementation/plans/M3.5-EVAL-RESULTS.md`, record `D0333`, `tests/M3.5-EVAL-EXIT.md`,
`docs/implementation/plans/NEXT-STEPS.md`.

## Acceptance

1. `eval/coding/GATE.md` states the thresholds per D270 dimension before any scoring; the task
   set is committed; the scorer is deterministic and scores a stub model in CI (a known score,
   asserted).
2. The scorer checks all five D270 dimensions and never scores on a model's own judgement
   (expected values / tests only); a wrong cell path, a wrong argument type, a write outside the
   gate and an invented value each fail the relevant check.
3. `codex models bench <id> --suite verify --json` with no model → typed unavailable; with the
   stub → writes `state/models/bench/<id>.json` and an audit record; `--combo minimal` reports
   the binding set.
4. `models/findings.md` / `benchmarks.md` structured with dated/sourced rows; `tests/M3.5-EXIT.md`
   rows updated.
5. `cargo fmt --check`, `clippy --workspace --all-targets -- -D warnings`, `cargo test
   --workspace --no-fail-fast` green; exit doc; record D0333; `## ACK` / `## RESULT`; commit +
   push `main`.

Executor: **development** session (sequential, `main`); persona per `AGENTS.md`.

## ACK

## RESULT
