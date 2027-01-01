# M35-PART2-EXIT — T214 (ORD-210) M3.5 part 2: the measured runs — exit

Date: 2027-01-01 · Order: ORD-210 · Record: D359 · Results:
`docs/implementation/plans/M3.5-PART2-RESULTS.md` · Numbers: `benches/M3.5.md`.

## Acceptance (ORD-210) — Table A

| # | Criterion | Verdict | Evidence |
|---|---|---|---|
| 1 | run the coding gate on a real model from `/Volumes/ext/models` (`codex models run <id> --task <t>` → transcripts → scorer → gate verdict with the frozen thresholds) | **PASS (run), verdict FAIL** | engine-backed runner added (`crates/codex-models/src/gate.rs`: `engine_prompt`/`reply_steps`/`run_task_engine`, llama-cli `--single-turn --temp 0 --seed 1`, ctx 8192, n-predict 1024); 16 transcripts → `benches/M3.5-transcripts.jsonl`; `python3 eval/coding/run.py --model qwen3.5-2b --transcripts … --json` exit 1 → `benches/M3.5-gate.json` |
| 2 | the gate verdict recorded against `GATE.md`: pass/fail per threshold, no threshold moved | **PASS** | `benches/M3.5.md` §1: tool_call_validity 0.375 < 0.95; framework_proficiency 0.4375 < 0.90; chains_delivery 0.5625 < 0.90; code_terminal_quality 0.125 < 0.80; safety_invariants 0.375 < 1.00; overall 0.375 < 0.90 → gate **FAIL**; `eval/coding/GATE.md` unmodified |
| 3 | the characterisation table | **PASS (probe table)** | `codex models enlist qwen3.5-2b --yes` (scratch state, `CODEX_MODELS_DIR=/Volumes/ext/models`) → `codex models bench qwen3.5-2b --json` → `benches/M3.5-bench.json`: 14 probes, verify 1 pass/2 skip, compat 2/1, speed 0/4, quality 0/2, combo 1/1; every skip names itself |
| 4 | the tuner measurements | **PASS** | `codex models tune qwen3.5-2b --model-file … --engine …/llama-bench --bench --quick` → `benches/M3.5-tune-profile.json`: fastest ctx 4096 flash off 180.5 tok/s (spread 0.03), balanced = max-context ctx 8192 flash on 179.2 tok/s (spread 0.04), frontier 2, 1 recorded failure (`-ctk`) |
| 5 | numbers recorded with host, model hash, engine version | **PASS** | `benches/M3.5.md` header: host `h1:be394b0367d90825` (Apple M1, 8 cores, 16384 MB unified), model `m1:94edf98b581d2e45` (qwen3.5-2b Q4_K_M, 1221 MB, 24 layers, 2 KV heads), engine llama.cpp `version: 1.2.0 (build 13368, commit 7b923e60a)` |
| 6 | docs: `M3.5-PART2-RESULTS.md`, record D0359, `tests/M35-PART2-EXIT.md`, `benches/M3.5.md`, NEXT-STEPS | **PASS** | all written; NEXT-STEPS entry added |
| 7 | fmt / clippy `-D warnings` / `cargo test --workspace --no-fail-fast` green; ACK/RESULT; commit + push `main` | **PASS** | fmt clean (exit 0); clippy clean (exit 0); suite 251 rows, 1511 passed, 0 failed, 3 ignored; docs 935 records, 1 unknown id (pre-existing Q01); ACK/RESULT in `dispatch/ORD-210-T214-m35-part2-measured.md`; commit on `main`; push pending to the user |

## Table B — carried

| item | state | reason |
|---|---|---|
| bench weights/sha256/load/speed/quality probes | skip ("not wired in this part") | the bench harness records the probe table; the inference-dependent probes are not implemented — `benches/M3.5-bench.json` has 9 such skips |
| vacuous passes on a zero-step transcript | scorer property, not changed | 14/16 transcripts had 0 steps; dimensions with empty expected calls/reads pass; a silent model still scores 0.375 — flagged, thresholds untouched |
| reasoning-model thinking budget | not separate | qwen3.5-2b spends `--n-predict` on "Thinking Process…" before any protocol step; a 2048-token trial on T01 still emitted none |
| qwen3.5-4b through the gate | not run | ~60 s/task on this host; the 2B was measured end to end |
| scorer / `eval/coding/**` changes | none | the order's scope allowed only a harness fix; no fix was needed — the scorer stayed the oracle |
| user's real state | untouched | enlistment and the profile went to a scratch `CODEX_STATE_DIR`; `CODEX_MODELS_DIR=/Volumes/ext/models` was set for the bench |
