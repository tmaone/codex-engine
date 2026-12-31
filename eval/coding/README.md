# `eval/coding/` — the codex-proficiency gate (D270, §30.14)

A model is adopted for `models.coding` only after this gate. It scores the model as a member of the
codex process: tool calls and typed arguments, framework proficiency, chains and delivery, code and
terminal output against tests, and safety invariants.

| file | what it is |
|---|---|
| `GATE.md` | the five dimensions, the frozen thresholds, the stub's role, how to run |
| `tasks.jsonl` | the committed task set (8 tasks; one JSON object per line) |
| `scorer.py` | the deterministic scorer — the five dimension checks |
| `stub.py` | the scripted stub answerers (`stub`, `stub-bad`) |
| `run.py` | the runner: `--model stub|stub-bad|<id> [--transcripts f] [--json] [--out f]` |
| `tests/test_scorer.py` | the scorer's own tests (14): the known stub scores and every planted fault |

```sh
python3 eval/coding/run.py --model stub          # gate=pass, every dimension 1.00 (exit 0)
python3 eval/coding/run.py --model stub-bad      # gate=fail, the planted faults named (exit 1)
python3 eval/coding/run.py --model qwen3.5-4b    # E_MODEL_UNAVAILABLE (exit 2) — no runner yet
python3 eval/coding/tests/test_scorer.py         # 14 tests
```

A transcript is the runner's output for one task: `{"task": "T03", "steps": [...]}` — the step
kinds are documented at the top of `scorer.py`. In M3.5 part 2 the runner (llama.cpp behind
`codex models`) produces the transcripts and `run.py --model <id> --transcripts <file>` scores them;
nothing in this directory generates a transcript from a model, and none of it asks a model to
judge another.
