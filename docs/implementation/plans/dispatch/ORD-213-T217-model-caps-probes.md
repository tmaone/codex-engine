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

ACK 2027-01-02 — ORD-213 (T217, E4 MODEL_CAPS probes) accepted. Delivered: `crates/codex-models/src/caps.rs`
(record + provenance + `verify_hash`), `codex models caps <id> [--json]` (client + daemon `run_caps`),
placement union (`jobs.rs`), probe `eval/caps/probe_caps.py`, measured records for qwen3.5-2b, qwen3.5-4b
and the qwen4-35b-a3b candidate, `MODEL-CAPS-RESULTS.md`, `D0362`, `tests/MODEL-CAPS-EXIT.md`.

## RESULT

1. `codex models caps qwen3.5-2b --json` → caps with provenance (host `h1:be394b0367d90825`, engine
   `llama.cpp 1.3.0-dev (build 1, commit f1abd29)`, model `m1:94edf98b581d2e45`, `provenance_verified:
   true`): ctx 32768, grammar true, json_schema true, structured_output true, tools true (0.375),
   gate_overall 0.375 (FAIL), pp512 548.11 t/s, tg128 38.89 t/s, tuner pp8 189.365 t/s, RSS 1498.7 MB,
   quant Q4_K_M, arch qwen35.
2. qwen3.5-4b (m1:bd4d32ee56b0a65f): ctx 32768, grammar/json_schema true, tools true (0.125), gate
   0.0875 FAIL, pp512 213.59, tg128 19.04, tuner pp8 86.985, RSS 3035.9 MB.
3. qwen4-35b-a3b candidate (m1:9d099f7fdfe91150, file_type_28 IQ2_S): ctx 16384 (ladder capped),
   grammar/json_schema true, tools true (0.4375), gate 0.65 FAIL, pp512 168.63, tg128 17.31, tuner
   pp8 51.76, RSS 12226.4 MB; roster state unchanged (candidate).
4. Placement (ORD-205) local `NodeCaps.models` now unions `codex_models::caps::list_ids()`; a missing
   caps record is `E_NOT_MEASURED` naming the expected path and the probe.
5. Gates: fmt ✓, clippy ✓, cargo test workspace ✓, docs build ✓. Commit on `main`; push pending (the
   remote-write guard leaves the push to the owner).
6. Carried: ctx beyond the ladder caps, thinking-on structured output (probes ran reasoning off),
   server RSS, non-default variants — listed in `tests/MODEL-CAPS-EXIT.md` Table B.
