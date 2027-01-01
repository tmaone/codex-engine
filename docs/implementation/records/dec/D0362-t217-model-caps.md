---
id: "D362"
type: "dec"
title: "T217 (ORD-213) — MODEL_CAPS filled from measurement with provenance: ctx, grammar, JSON schema, tool calls, throughput (pp512/tg128 + tuner pp8), peak RSS and quant per kept model; `codex models caps <id> [--json]`; placement reads the measured ids"
status: "agreed"
defined_in: "ORD-213 (T217); 2-R102 §3.5; ORD-205 placement reads MODEL_CAPS; protocol.rs MODEL_CAPS"
reason: "ORD-213 (T217) delivered: eval/caps/probe_caps.py measured qwen3.5-2b, qwen3.5-4b and the qwen4-35b-a3b candidate on this host (llama.cpp 1.3.0-dev f1abd29 full build, host h1:be394b0367d90825); records in <state>/models/caps/<id>.json; read by codex models caps; placement filter union; docs/implementation/plans/MODEL-CAPS-RESULTS.md; tests/MODEL-CAPS-EXIT.md"
refs: ["D270", "D0359", "D0361"]
---

MODEL_CAPS from measurement (T217 / ORD-213).

1. **Store** — `crates/codex-models/src/caps.rs`: `ModelCaps` (`model`, `variant`, `model_file`,
   `size_bytes`, `quant`, `arch`, plus `host`/`engine`/`model_hash`/`measured_at`) and per cap a
   `CapValue` (`value`, `probe`, `note`) carrying the same provenance; one JSON file per model
   under `<state>/models/caps/<id>.json`; `verify_hash` re-reads the GGUF (`m1:<16 hex>` header +
   size) and reports a stale record.
2. **Probe** — `eval/caps/probe_caps.py`: GGUF facts; context ladder (`llama-cli -c <n> -n 1`);
   grammar (`--grammar` GBNF, JSON object, reasoning off); JSON schema (`-j`, reasoning off);
   `llama-bench -p 512 -n 128 -r 2` (pp/tg); peak RSS (`/usr/bin/time -l`); gate numbers from the
   coding-gate scorer JSON (tools = `tool_call_validity > 0`).
3. **Measured** (Apple M1 16 GB, `h1:be394b0367d90825`, llama.cpp `1.3.0-dev (build 1, commit
   f1abd29)`):
   - qwen3.5-2b Q4_K_M (`m1:94edf98b581d2e45`): ctx 32768 (8K/16K/32K ok), grammar ✓, JSON schema
     ✓, tools ✓ (0.375), gate 0.375 FAIL, pp512 548.11 t/s, tg128 38.89 t/s, tuner pp8 189.365,
     RSS 1498.7 MB.
   - qwen3.5-4b Q4_K_M (`m1:bd4d32ee56b0a65f`): ctx 32768, grammar ✓, JSON schema ✓, tools ✓
     (0.125), gate 0.0875 FAIL, pp512 213.59 t/s, tg128 19.04 t/s, tuner pp8 86.985, RSS
     3035.9 MB.
   - qwen4-35b-a3b GSQ-RCO-IQ2_S (`m1:9d099f7fdfe91150`, candidate): ctx 16384 (ladder capped),
     grammar ✓, JSON schema ✓, tools ✓ (0.4375), gate 0.65 FAIL, pp512 168.63 t/s, tg128
     17.31 t/s, tuner pp8 51.76, RSS 12226.4 MB.
4. **Read paths** — `codex models caps <id> [--json]` (daemon `run_caps`; `--json` adds
   `provenance_verified`); scheduler placement (ORD-205) unions the measured caps ids into the
   local `NodeCaps.models`, so a job needing a measured model id can place here.
5. **Findings / limits** — the tuner's frontier `mean_tok_s` is a prompt-processing probe
   (`llama-bench -p 8 -n 0`), not generation: both are recorded and labelled separately; the
   grammar probe needs a line-separated GBNF and `--reasoning off` (with reasoning on the 2B's
   thinking preamble exhausts a short window before the constrained JSON); peak RSS is the
   `llama-cli` process at ctx 4096 (GPU memory is not in RSS). No gate threshold or roster state
   changed.
