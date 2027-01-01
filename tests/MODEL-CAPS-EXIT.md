# MODEL-CAPS-EXIT — T217 (ORD-213) — exit

Date: 2027-01-02 · Order: ORD-213 (T217) · Record: D0362 · Results:
`docs/implementation/plans/MODEL-CAPS-RESULTS.md` · Probe: `eval/caps/probe_caps.py` · Store:
`<state>/models/caps/<id>.json` · Code: `crates/codex-models/src/caps.rs`,
`codex models caps` (client + daemon `run_caps`), placement union in
`crates/codex-daemon/src/verbs/jobs.rs`.

## Acceptance (ORD-213) — Table A

| # | Criterion | Verdict | Evidence |
|---|---|---|---|
| 1 | each cap a value with provenance (host, engine version, model hash) on this host | **PASS** | records qwen3.5-2b / qwen3.5-4b / qwen4-35b-a3b; every `CapValue` carries `probe` + `host` + `engine` + `model_hash` + `measured_at`; `verify_hash` compares the stored `m1:` hash to the file on disk (`provenance_verified: true`) |
| 2 | context length | **PASS** | `ctx` 32768 (2b, 4b), 16384 (qwen4, ladder capped); probe ladder records each tried size in the note |
| 3 | grammar-constrained output | **PASS** | `grammar` true for all three (`llama-cli --grammar` GBNF, reasoning off, JSON object parsed) |
| 4 | tool/function-call support | **PASS** | `tools` true (protocol tool-call steps; `tool_call_validity` 0.375 / 0.125 / 0.4375) |
| 5 | structured output | **PASS** | `json_schema` true (all three, `llama-cli -j`, reasoning off); `structured_output` = grammar ∨ schema |
| 6 | throughput (pp/tg) | **PASS** | `pp_tok_s`, `tg_tok_s` (`llama-bench -p 512 -n 128 -r 2`) and the tuner's `tuner_pp8_tok_s`, labelled as different probes |
| 7 | memory, quant | **PASS** | `memory_rss_mb` (peak RSS at ctx 4096: 1498.7 / 3035.9 / 12226.4 MB), `quant`/`arch`/`size_bytes` from the GGUF header |
| 8 | `codex models caps <id> --json` returns the measured caps with provenance | **PASS** | run against the default state root (`~/.local/state/codex`): JSON with `caps` + `provenance_verified`; text mode prints the same; missing id → `E_NOT_MEASURED` with the expected path |
| 9 | scheduler filter of ORD-205 reads them | **PASS** | `placement_candidates` local `NodeCaps.models` = `model::models()` ∪ `codex_models::caps::list_ids()` |
| 10 | fmt/clippy/tests green; exit doc; record D0362; ACK/RESULT; commit + push `main` | **PASS (push pending)** | fmt ✓, clippy ✓, tests ✓ (see commit), docs build ✓; record `D0362-t217-model-caps.md`; dispatch ACK/RESULT; commit on `main`; push refused by the remote-write guard — owner action |

## Table B — carried

| item | state | reason |
|---|---|---|
| ctx beyond 32768 (2b/4b) or 16384 (qwen4) | not probed | ladder ceilings set for probe time; 262K model maximum is roster-declared, not measured |
| thinking-on structured output | not a separate cap | probes ran `--reasoning off`; thinking-on run produced a preamble and no JSON inside 64 tokens (note kept in the record) |
| memory of the server (RSS of `llama-server`) | not measured here | peak RSS of `llama-cli` at ctx 4096 is the recorded cap; GPU-side memory is not in RSS |
| other variants (Q8_0 for 4b etc.) | not probed | one measured record per model id (its default variant) |
| provenance of gate numbers | inherited | gate JSON paths recorded in `note`: `/tmp/t214-gate.json`, `/tmp/t215-gate-4b.json`, `/tmp/qwen4-gate.json` (same engine build and host) |
