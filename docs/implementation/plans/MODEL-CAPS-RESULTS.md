# MODEL_CAPS results — T217 (ORD-213): E4 — MODEL_CAPS probes

Status: measured on this host · Order: ORD-213 (T217) · Record: D0362 · Exit:
`tests/MODEL-CAPS-EXIT.md` · Harness: `eval/caps/probe_caps.py` · Store:
`<state>/models/caps/<id>.json` (state root `~/.local/state/codex` by default) · Read back:
`codex models caps <id> [--json]`.

## What was built

- `crates/codex-models/src/caps.rs` — the `ModelCaps` record (`model`, `variant`, `model_file`,
  `size_bytes`, `quant`, `arch`, `host`, `engine`, `model_hash`, `measured_at`, `caps`) and, per
  cap, a `CapValue` (`value`, `probe`, `note`) that carries the same provenance (`host`, `engine`,
  `model_hash`, `measured_at`) flattened onto it; `save`/`load`/`list_ids` under
  `<state>/models/caps/<id>.json`; `verify_hash` re-reads the GGUF (`m1:<16 hex>` header + size)
  to flag a stale record. Unit tests: round-trip with per-cap provenance, path-escape refusal,
  missing file = `None`.
- `codex models caps <id> [--json]` (CLI + daemon handler `run_caps`): prints the record; with
  `--json` adds `provenance_verified` (stored model hash vs the file on disk). A missing record is
  `E_NOT_MEASURED` naming the expected path and the probe script.
- Scheduler filter of ORD-205 (`codex-daemon/src/verbs/jobs.rs`): local `NodeCaps.models` is now
  `codex_netnode::model::models()` **union** the ids with a measured `MODEL_CAPS` record, so a job
  needing one of the measured models by roster id can be placed on this node.
- `eval/caps/probe_caps.py` — the probe: per model, tuner profile facts (`arch`, `quant`,
  `size_bytes`, hash), context ladder via `llama-cli -c <n> -n 1`, grammar JSON via
  `--grammar` GBNF, JSON schema via `-j`, throughput via `llama-bench -p 512 -n 128 -r 2`, peak
  RSS via `/usr/bin/time -l`, and the coding-gate numbers from the transcript scorer JSON.

## Measured caps (host Apple M1 16 GB, `h1:be394b0367d90825`; engine llama.cpp `1.3.0-dev (build 1,
commit f1abd29)` full build; host fingerprint and engine version are stored in every record)

| cap | qwen3.5-2b Q4_K_M (adopted) | qwen3.5-4b Q4_K_M (adopted) | qwen4-35b-a3b GSQ-RCO-IQ2_S (candidate) |
|---|---:|---:|---:|
| model hash | `m1:94edf98b581d2e45` | `m1:bd4d32ee56b0a65f` | `m1:9d099f7fdfe91150` |
| size bytes | 1,280,835,840 | 2,740,937,888 | 13,386,391,840 (+ n-gram 21.76 GB companion) |
| arch / quant | qwen35 / Q4_K_M | qwen35 / Q4_K_M | qwen4exp / file_type_28 (IQ2_S) |
| ctx (measured) | **32768** (loads + generates; probe 8K/16K/32K ok) | **32768** (8K/16K/32K ok) | **16384** (4K/8K/16K ok; ladder capped at 16K) |
| grammar (GBNF JSON) | true | true | true |
| json_schema (`-j`) | true | true | true |
| structured_output | true | true | true |
| tools (protocol tool calls) | true (tool_call_validity 0.375) | true (0.125) | true (0.4375) |
| gate overall (coding 16-task) | 0.375 FAIL | 0.0875 FAIL | 0.65 FAIL |
| pp512 (llama-bench) t/s | 548.11 | 213.59 | 168.63 |
| tg128 (llama-bench) t/s | 38.89 | 19.04 | 17.31 |
| tuner pp8 t/s (frontier) | 189.365 | 86.985 | 51.76 |
| peak RSS at ctx 4096 (MB) | 1498.7 | 3035.9 | 12226.4 |

Read: both adopted language models support grammar-constrained and JSON-schema-constrained output
and protocol tool calls at 32K context; the 2B is ~2.6× the 4B on prompt processing and ~2× on
generation; the gate still FAILs for both (thresholds unchanged from `eval/coding/GATE.md`).

## Notes on the probes (qualifications stored in each `cap.note`)

- Throughput has two probes: `pp_tok_s`/`tg_tok_s` are `llama-bench -p 512` / `-n 128 -r 2`;
  `tuner_pp8_tok_s` is the tuner's own frontier figure (`llama-bench -p 8 -n 0`) — they measure
  different prompt lengths and are both kept, labelled. Peak RSS is `llama-cli` at ctx 4096 with
  the default 99 GPU layers (the GPU-side memory is not in RSS).
- Grammar and JSON-schema probes were run with `--reasoning off`: with reasoning on, the 2B emits a
  thinking preamble and the 64-token window ended before the constrained JSON. `--grammar` is
  line-oriented (GBNF rules need a newline; `;` on one line is a parse error and aborts the CLI).
- The context cap is the largest value of the probe ladder that loaded and generated (one token),
  with the tuner's `max_context` recorded in the note; it is not an extrapolated maximum.
- `tools` is true when the coding-gate transcripts contain valid protocol tool-call steps
  (`tool_call_validity > 0`); gate numbers come from the frozen 16-task coding gate.

## qwen4-35b-a3b (candidate, not adopted)

Measured the same way (record `qwen4-35b-a3b.json`, hash `m1:9d099f7fdfe91150`, quant
`file_type_28` = IQ2_S, arch `qwen4exp`, size 13,386,391,840 B; the n-gram companion
`ngram/Qwen4-35B-A3B-ngram-Q8_0.gguf` has to be present as the second split, see
`QWEN4-35B-RESULTS.md`): ctx 16384 loads and generates (ladder capped at 16K; the tuner's
`max_context` is 8192); grammar and JSON-schema constrained output work; protocol tool calls
work (tool_call_validity 0.4375); coding gate FAIL 0.65; llama-bench pp512 168.63 t/s, tg128
17.31 t/s; tuner pp8 51.76 t/s; peak RSS at ctx 4096 12,226.4 MB (the 16 GB host is close to its
ceiling — the model plus its KV at 4096 already exceeds 12 GB of wired memory). It stays a
candidate (not adopted), so it is present in the store and listed by the placement filter but its
roster state is unchanged.

## Verdict

Every kept language model (qwen3.5-2b, qwen3.5-4b) and the 35B candidate have measured
`MODEL_CAPS` with provenance: 32K context, grammar-constrained and JSON-schema output, protocol
tool calls (gate numbers recorded, all FAIL), throughput from two probes and peak memory. Each
record's model hash is verified against the file when `codex models caps` prints it
(`provenance_verified` in `--json`). The placement filter reads the measured model ids; no
threshold, roster state or gate verdict was changed.
