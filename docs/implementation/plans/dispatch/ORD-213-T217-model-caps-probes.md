# ORD-213 — T217: E4 — MODEL_CAPS probes

status: queued · milestone: evaluation programme B · refs: 2-R102 §3.5, ORD-205 (placement reads MODEL_CAPS), `protocol.rs` (MODEL_CAPS)

**Goal** — fill `MODEL_CAPS` from measurement for the models we keep (Qwen3.5-2B/4B, Qwen4-35B if
adopted): context length, grammar-constrained output, tool/function-call support, structured output,
throughput (pp/tg), memory, quant; each cap a value with provenance (measured on this host with the
model hash + engine version); the capability judgment cache (ORD-206) may hold them. Docs:
`docs/implementation/plans/MODEL-CAPS-RESULTS.md`, record `D0362`, `tests/MODEL-CAPS-EXIT.md`.

**Scope**: `crates/codex-models/**`, `eval/**`, `docs/implementation/plans/MODEL-CAPS-RESULTS.md`,
record `D0362`, `tests/MODEL-CAPS-EXIT.md`, NEXT-STEPS.

**Acceptance**: `codex models caps <id> --json` returns the measured caps with provenance; the
scheduler filter of ORD-205 reads them; fmt/clippy/tests green; exit doc; record D0362; ACK/RESULT;
commit + push `main`.

## ACK

## RESULT
