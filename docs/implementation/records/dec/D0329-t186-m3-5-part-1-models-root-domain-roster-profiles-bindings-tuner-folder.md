---
id: "D329"
type: "dec"
title: "T186 (ORD-182) M3.5 part 1 — the models root domain (CPU half): the roster seed + resolver, profiles and enlistment through the grant, the five binding cells with typed errors and node targets, the derived tuner (rule table, version, audit, overrides, why); typed model error codes carried on ModelError until the proto enum grows them; 85 % RAM tier budget"
status: "agreed"
defined_in: "30.13 models root; 30.14 roster; 30.15 enlistment and bindings; 30.16 host tuning; 30.7 the measured runtime profile"
reason: "ORD-182 (T186); SR-16 D258-D263, D265"
refs: ["30.6", "30.7", "30.13", "30.14", "30.15", "30.16"]
---

ORD-182 (M3.5 part 1) delivered; `tests/M3.5-EXIT.md`; `docs/implementation/plans/M3.5-A-D-RESULTS.md`.

- **Seventeenth root.** `models` joins `KNOWN_DOMAINS` (18 entries) and is mounted in the CLI host
  graph via `codex_graph::ModelsResolver`; the roster seed is `codex-models/data/roster.json`
  (4 adopted + 1 candidate `qwen4-35b-a3b`, pending gates; no measured number claimed).
- **Typed errors.** `E_MODEL_NOT_ENLISTED` (with the `codex models enlist …` hint) and
  `E_MODEL_UNAVAILABLE` are codes on `codex_models::domain::ModelError`, printed by the CLI under
  the `E_VALIDATION` wire code (the proto `ErrorCode` enum is outside this order's scope; a later
  order may add the variants).
- **Grants.** `enlist`, `unlist`, `bind`, `unbind` need `--yes` (consent) and audit every write
  in `<state>/models/audit.jsonl`; the state root holds `enlisted.json`, `bindings.json`,
  `tuning.json`.
- **Resolution.** function → class → `local.default` → `default`; no silent substitution; a node
  target resolves to a node path, is reported `served_locally: false` and `coverage: degraded`
  (serving is M9.0) — never an error. `models.enlisted.<id>` of a roster model that is not
  enlisted is a cell `{enlisted: false}`.
- **Tuner.** The budget is 85 % of host RAM; the largest fitting variant is picked by arithmetic;
  the §30.7 measured knobs plus MoE placement and the engram are derived; the engram moves to
  `ssd` when in-RAM would exceed the budget; the `tuning_version` is the BLAKE3 prefix of the
  profile + roster version + host RAM class; overrides from `[models.tuning.<id>]` win with
  `source = user`; `--measure` is part 2.
