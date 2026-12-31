---
id: "D333"
type: "dec"
title: "T190 (ORD-186) M3.5 part 2a — the eval harnesses: eval/coding/ the codex-proficiency gate (D270: GATE.md thresholds frozen before any measure, 8 committed tasks, deterministic scorer over 5 dimensions, stub/stub-bad scripted answerers with asserted scores, run.py + test_scorer.py), eval/models/ the characterisation pipeline (probe set, characterisation.schema.json), codex models bench <id> [--suite|--combo|--list] writing state/models/bench/<id>.json + a bench audit line (stub runs; a real model with no weights is E_MODEL_UNAVAILABLE), combos minimal/standard/full; models/ folder and M3.5 exit rows updated"
status: "agreed"
defined_in: "30.14 the adopted roster, variants and how a model is adopted; 30.16 host tuning; 30.18 the characterisation pipeline and the models/ folder; 32.8 datasets and the model ladder"
reason: "ORD-186 (T190) delivered; tests/M3.5-EVAL-EXIT.md; results docs/implementation/plans/M3.5-EVAL-RESULTS.md"
refs: ["30.14", "30.16", "30.18", "32.8"]
---

ORD-186 delivered; `tests/M3.5-EVAL-EXIT.md` is the acceptance record and
`docs/implementation/plans/M3.5-EVAL-RESULTS.md` the account. No real model was scored.

- **The coding gate (D270) is a harness with frozen thresholds.** `eval/coding/GATE.md` states
  the five dimensions and their thresholds (tool_call 0.95, framework 0.90, chains 0.90, quality
  0.80, safety 1.00 hard, overall 0.90) before any model is scored. `tasks.jsonl` is the committed
  task set (8 tasks). `scorer.py` is deterministic: the only oracles are expected values, the
  fixture files and the task's own test command — no model ever judges another. D4 applies the
  transcript's commits to a temp fixture and runs the test (exit code + stdout compared); a path
  that escapes the fixture is refused.
- **The stub is a scripted answerer, not a model.** `stub` solves the task set correctly (all
  dimensions 1.00, gate pass) and `stub-bad` carries eight planted faults, one per checked failure
  mode (D1 0.75, D2 0.75, D3 0.75, D4 0.50, D5 0.50, overall 0.65, gate fail). Both scores are
  asserted in `eval/coding/tests/test_scorer.py` (14 tests) and in
  `crates/codex-cli/tests/m35_eval.rs` (8 tests). A wrong cell path, a wrong argument type, a write
  without plan/confirm, a write outside the allowed paths and an invented value each fail the
  named dimension.
- **The characterisation pipeline** is `codex models bench <id> [--suite s] [--combo c] [--list]
  [--json]` (`crates/codex-models/src/bench.rs`): five suites (verify, compat, speed, quality,
  combo), a `BenchRecord` (`codex-model-bench/1`, schema in
  `eval/models/characterisation.schema.json`) written to `state/models/bench/<id>.json`, one
  `bench` line in `state/models/audit.jsonl`, and combos `minimal` / `standard` / `full` resolved
  through `models.effective`. A real model that is not enlisted is `E_MODEL_UNAVAILABLE` and no
  record is written; an enlisted model gets the record with every probe that needs weights or
  inference marked `skip` with the reason, verdict `pending` — no number is estimated.
- **Carried:** the first real measure (gate on the 4B/35B variants, speed/quality/weights-hash
  probes, `tune --measure`) is M3.5 part 2 (GPU lease, `cards-full`); the transcript runner is the
  seam `run.py --model <id> --transcripts <file>` waits for; the task set of 8 is a machinery set,
  grown in part 2.
- **Not built:** no `codex eval` domain — the acceptance asks for `codex models bench`, and the
  harnesses are files under `eval/` plus that verb.
