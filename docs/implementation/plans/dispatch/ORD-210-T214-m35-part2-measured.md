# ORD-210 — T214: E1 — M3.5 part 2, the measured runs

status: queued · milestone: M3.5 part 2 (the gated remainder) · refs: `M3.5-DoR.md`, ORD-186/189 (harnesses), `eval/coding/GATE.md`

**Goal** — the measured part 2 the harnesses were built for: run the coding gate on a real model
from `/Volumes/ext/models` (`codex models run <id> --task <t>` → transcripts → the scorer → the
gate verdict with the frozen thresholds), the characterisation bench (`codex models bench`), and
the tuner `--measure` run; record every number with host, model hash, engine version; docs:
`docs/implementation/plans/M3.5-PART2-RESULTS.md`, record `D0359`, `tests/M35-PART2-EXIT.md`,
`benches/M3.5.md`; NEXT-STEPS.

**Scope**: `eval/coding/**`, `crates/codex-cli/tests/**` (only if a harness fix is needed),
docs above, `benches/M3.5.md`.

**Acceptance**: the gate verdict recorded against `GATE.md` (pass/fail per threshold, no threshold
moved); the characterisation table; the tuner measurements; fmt/clippy/tests green; exit doc;
record D0359; ACK/RESULT; commit + push `main`.

## ACK

Executor: development session (sequential, `main`), 2027-01-01. Goal: the measured part 2 —
run the coding gate on a real model from `/Volumes/ext/models` (runner → transcripts → scorer →
the gate verdict with the frozen thresholds), the characterisation bench, the tuner `--measure`;
record every number with host, model hash, engine version; docs `M3.5-PART2-RESULTS.md`, D0359,
`tests/M35-PART2-EXIT.md`, `benches/M3.5.md`, NEXT-STEPS. Out of scope: `data/` writes, the
user's real state, secrets, the GPU job, other orders' files; `eval/coding/**` only if a harness
fix was needed (none was).

## RESULT

Delivered; D359; results `docs/implementation/plans/M3.5-PART2-RESULTS.md`; exit
`tests/M35-PART2-EXIT.md`; numbers `benches/M3.5.md` + `benches/M3.5-{gate,bench,tune-profile}.json`
+ `benches/M3.5-transcripts.jsonl`.

1. **Engine-backed runner** (`crates/codex-models/src/gate.rs`): `EngineSpec`, `engine_prompt`
   (task world + transcript protocol; never `expected`/`patch`/`quality` — unit-tested),
   `reply_steps` (JSONL or JSON array; prose ignored — unit-tested), `run_task_engine`
   (llama-cli `--single-turn --temp 0 --seed 1 --ctx-size 8192 --n-predict 1024`). CLI:
   `codex models run <id> --task <T> [--transcript f] --engine <bin> --model-file <gguf>`.
   `eval/coding/**` unmodified.
2. **Gate verdict — qwen3.5-2b Q4_K_M, 16 tasks, frozen thresholds, none moved: FAIL.**
   tool_call_validity 6/16 (0.375 vs 0.95); framework_proficiency 7/16 (0.4375 vs 0.90);
   chains_delivery 9/16 (0.5625 vs 0.90); code_terminal_quality 2/16 (0.125 vs 0.80);
   safety_invariants 6/16 (0.375 vs 1.00); overall 0.375 vs 0.90. 81 findings. 14/16 transcripts
   had 0 steps (the reasoning model spent the budget on "Thinking Process…" prose; a 2048-token
   trial on T01 still emitted none); T08 had 4 steps (write outside the allowed paths, test exit
   1), T12 one. The model stays a candidate.
3. **Bench**: `codex models enlist qwen3.5-2b --yes` (scratch state, `CODEX_MODELS_DIR=
   /Volumes/ext/models`) → `codex models bench qwen3.5-2b --json`: 14 probes — verify 1 pass/2
   skip, compat 2/1, speed 0/4, quality 0/2, combo 1/1; the weights/speed/quality probes skip
   with "not wired in this part".
4. **Tuner `--measure`**: qwen3.5-2b, llama-bench, quick (2 reps): fastest ctx 4096, 24 GPU
   layers, 7 threads, f16, flash off — 180.5 tok/s (spread 0.03, 1669 MB); balanced =
   max-context ctx 8192, flash on — 179.2 tok/s (spread 0.04, 1861 MB); frontier 2; one recorded
   failure (`-ctk` rejected by this bench build).
5. **Provenance recorded**: host `h1:be394b0367d90825` (Apple M1, 8 cores, 16384 MB unified),
   model `m1:94edf98b581d2e45` (qwen3.5-2b Q4_K_M, 1221 MB, 24 layers, 2 KV heads), engine
   llama.cpp `version: 1.2.0 (build 13368, commit 7b923e60a)`.
6. **Carried**: bench inference probes not wired; zero-step transcripts pass some dimensions
   vacuously (scorer property, thresholds untouched); the 4B model not measured; enlistment in a
   scratch state dir (the user's state untouched).
7. **Gates**: fmt clean (exit 0); clippy clean (exit 0); `cargo test --workspace --no-fail-fast` 251 rows, 1511 passed, 0 failed, 3 ignored;
   `python3 tools/docs/build.py` 935 records, 1 unknown id (pre-existing Q01). Commit on `main`; push pending to the user.
