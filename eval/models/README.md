# `eval/models/` — the characterisation pipeline (M3.5 task G, §30.16)

`codex models bench <id>` characterises a model in five probe suites and writes one record to
`state/models/bench/<id>.json` plus a `bench` line in `state/models/audit.jsonl`. The probe
definitions live in `crates/codex-models/src/bench.rs`; the record shape is
`characterisation.schema.json` here (asserted against the emitted record by
`crates/codex-cli/tests/m35_eval.rs`).

## The probe set

| suite | probes | pass means |
|---|---|---|
| `verify` | model identity; weights file present; weights sha256 matches the roster source | the variant is the one the roster names and its files hash as declared |
| `compat` | context window ≥ 8192; tool calls with typed arguments; the GGUF quantisation loads in the pinned runtime | the runtime contract holds for this variant |
| `speed` | load time to first token; decode tokens/s; prompt tokens/s; resident memory at the bound ctx | measured on the host, with the tuner's ctx and ngl |
| `quality` | the language extraction floors (§32.8: 2B standard, 4B thorough); the coding gate (D270, `eval/coding/`) | the class floors and the gate pass — deterministic oracles, never a model's judgement |
| `combo` | each binding cell the combo names: `models.<class>.<function>.default` → target, kind, coverage | every cell of the combo resolves |

Combos: `minimal` = language.parse + embedding.embed.text; `standard` = those plus
language.companion; `full` = the `full` enlistment profile's functions. `--combo <name>` reports
the binding set as `bindings` (and runs the `combo` suite).

## What is measured now, and what waits

This is the harness (M3.5 part 2a). The model is **not** here yet, so:

- `--model stub` — the deterministic stub model: no weights, no inference; every probe a fixed
  answer, the rest `skip` with the reason. Verdict `stub`. It exists to test the pipeline in CI.
- an enlisted real model — the probes that need a token stream come back `skip` ("not wired in
  this part (M3.5 part 2)"), the record's verdict is `pending`, and nothing is estimated.
- a model that is not enlisted — typed `E_MODEL_UNAVAILABLE` (non-zero exit), no record.

Part 2 fills the `speed`, `quality` and `verify`-hash rows with measured numbers and the
`models/benchmarks.md` table.

## Running

```sh
codex models bench stub --suite verify --json
codex models bench stub --combo minimal --json
codex models bench stub --json                 # all five suites
codex models bench --list --json               # the records written so far
codex models bench qwen3.5-4b --suite verify   # E_MODEL_UNAVAILABLE until the weights are here
```

Record path: `${CODEX_STATE_DIR:-$HOME/.local/state/codex}/models/bench/<id>.json` (macOS:
`~/Library/Application Support/codex/models/bench/<id>.json`); audit: `models/audit.jsonl`,
`action: "bench"`.
