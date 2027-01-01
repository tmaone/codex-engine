# ORD-211 — T215: E2 — the unsloth Qwen4-35B assessment

status: queued · milestone: evaluation programme B · refs: 2-R103 §3, `/Volumes/ext/models/qwen4-35b` (Qwen4-35B-A3B-GSQ-RCO-IQ2_S + ngram)

**Goal** — assess the model the owner named (unsloth Qwen4-35B, the files under
`/Volumes/ext/models/qwen4-35b`): run it on this host (llama.cpp; `--n-cpu-moe` / `--fit` per the
2026 flags; ask the owner to raise `iogpu.wired_limit_mb` from 13824 if the probe needs it), measure
prompt/gen speed, memory, context, quality on our tasks (coding gate subset, grammar/tool probes),
compare against Qwen3.5-4B/2B; decide adopt/keep-as-candidate; a failed run is troubleshot with the
tuner's fallback chain before it is called a failure (owner stance). Docs:
`docs/implementation/plans/QWEN4-35B-RESULTS.md`, record `D0360`, `tests/QWEN4-35B-EXIT.md`.

**Scope**: `eval/**`, `models/**` (notes), `docs/implementation/plans/QWEN4-35B-RESULTS.md`,
record `D0360`, `tests/QWEN4-35B-EXIT.md`, NEXT-STEPS.

**Acceptance**: numbers recorded with host + model hash + flags; the adopt/not recommendation with
reasons; the licence recorded from the card; fmt/clippy/tests green; exit doc; record D0360;
ACK/RESULT; commit + push `main`.

## ACK

## RESULT
