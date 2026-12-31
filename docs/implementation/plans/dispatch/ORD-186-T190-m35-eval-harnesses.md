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

ACK — ORD-186 (T190) taken (M3.5 part 2a): the codex-proficiency gate harness under `eval/coding/`
(`GATE.md` thresholds frozen before any measure, committed task set, deterministic scorer over the
five D270 dimensions, scripted stub answerers), the characterisation pipeline and record schema
under `eval/models/` with `codex models bench <id> [--suite|--combo|--list]`, the `models/` folder
rows, the M3.5 exit rows. No real model scored; no tag or push from this session.

## RESULT

RESULT — ORD-186 (T190) closed; record D333; exit `tests/M3.5-EVAL-EXIT.md` (5/5 rows PASS, row 5
committed-not-pushed); results `docs/implementation/plans/M3.5-EVAL-RESULTS.md`. No model was
scored; every measured row stays pending part 2.

- **The coding gate (D270).** `eval/coding/GATE.md` states the five dimensions and freezes the
  thresholds before any measure (tool_call 0.95 · framework 0.90 · chains 0.90 · quality 0.80 ·
  safety 1.00 hard · overall 0.90). `tasks.jsonl` = 8 committed tasks (graph, tools, expected
  calls/capability/steps, minimal reads, allowed paths, fixture files, test command + expected
  exit/stdout, `from_graph`). `scorer.py` is deterministic: the only oracles are expected values,
  fixture files and the task's own test — no model judges another; D4 commits go into a temp
  fixture and the test runs for real, a path escaping the fixture is refused. `run.py --model
  stub|stub-bad|<id> [--transcripts f] [--json]`; `tests/test_scorer.py` 14 tests.
  Known scores, asserted twice: `stub` → every dimension 1.00, overall 1.00, gate **pass**;
  `stub-bad` (one planted fault per failure mode) → D1 0.75, D2 0.75, D3 0.75, D4 0.50, D5 0.50,
  overall 0.65, gate **fail**, each fault named — wrong cell path (T02), wrong argument type
  (T05), write without plan/confirm (T03), invented value (T01), write outside allowed paths
  (T08), missing rollback (T04), wrong capability (T06), broken test (T07).
- **The characterisation pipeline (task G).** `crates/codex-models/src/bench.rs` + `codex models
  bench <id> [--suite verify|compat|speed|quality|combo|all] [--combo minimal|standard|full]
  [--list] [--json]`: five suites, `BenchRecord` (`codex-model-bench/1`, schema
  `eval/models/characterisation.schema.json`), record at `state/models/bench/<id>.json`, one
  `bench` audit line. `bench qwen3.5-4b --suite verify` (not enlisted) →
  `E_VALIDATION: E_MODEL_UNAVAILABLE: no model ... is present on this host`, no record. `bench
  stub` writes the record (verdict `stub`, weights probes `skip` with reasons); `--combo minimal`
  → `models.language.parse.default`, `models.embedding.embed.text.default` with target/kind/
  coverage through `models.effective`; `--combo full` names the profile's eight functions.
  `crates/codex-cli/tests/m35_eval.rs` 8 tests (stub scores, planted failures, no-transcript
  refusal, GATE.md thresholds + task count, record/audit/schema, combo bindings, unavailable,
  Python tests).
- **Folder + exit.** `models/findings.md` §6, `models/benchmarks.md` §9 (dated 2026-12-31 stub
  rows, sourced), `models/models.md` links both harnesses and its bench examples corrected to the
  real CLI; `tests/M3.5-EXIT.md` rows 5–6 and the DoR criterion table updated; new
  `tests/M3.5-EVAL-EXIT.md`; `NEXT-STEPS.md` entry.
- **Checks.** `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D
  warnings` clean; `cargo test --workspace --no-fail-fast` green (counts below);
  `python3 tools/docs/build.py` clean.
- **Not done / carried.** `codex eval` domain not built (the acceptance asks for `codex models
  bench`); the first real measure and the transcript runner are part 2.
- **Not pushed.** Committed on `main` with explicit paths; the push is left to the researcher (the
  order's acceptance line says `commit + push main`, flagged here).

### Suite

`cargo test --workspace --no-fail-fast`: **1271 passed, 0 failed, 1 ignored** (prior 1263 + 8
`m35_eval.rs`); `python3 eval/coding/tests/test_scorer.py` 14 OK; `python3 tools/docs/build.py`
909 records.
