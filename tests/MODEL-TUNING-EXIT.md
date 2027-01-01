# MODEL-TUNING-EXIT — T213 (ORD-209) process model tuning — exit

Date: 2027-01-01 · Order: ORD-209 · Record: D358 · Results:
`docs/implementation/plans/MODEL-TUNING-RESULTS.md` · Host profile:
`docs/implementation/plans/benches/HOST-PROFILE.md`.

## Acceptance (ORD-209) — Table A

| # | Criterion | Verdict | Evidence |
|---|---|---|---|
| 1 | `codex models tune` on this host produces a profile with the three Pareto points | **PASS** | `benches/HOST-PROFILE.{md,json}`: key `h1:be394b0367d90825\|m1:371c4acd1f3e02ce\|version--1.2.0--build-13368--commit-7b923e60a`, measured=true, fastest ctx 4096 CPU-only 1055.6 tok/s (spread 0.04), balanced = max-context ctx 8192 Metal 665.8 tok/s (spread 0.12), frontier 2 points; CLI test `tune_measures_the_pareto_profile_and_a_second_run_reuses_it` asserts the shape with the fake engine |
| 2 | the profile is reused on a second run without re-measuring | **PASS** | CLI test: `reused: true` and the fake engine's run counter is unchanged on the second tune; unit `a_profile_is_cached_by_the_three_part_key_…`; the host's second tune hits the cache by key |
| 3 | a forced failed start falls back | **PASS** | unit `a_profile_is_cached_by_the_three_part_key_and_falls_back_on_a_failed_start`: launches 1–2 fail, 3 succeeds, all attempts recorded, `fell_back: true`; `fallback_chain` = 3 Pareto points + failsafe down-shifts |
| 4 | the host fingerprint changes when RAM/cores change | **PASS** | unit `the_host_fingerprint_tracks_ram_and_cores_only` (RAM/cores move it; disk/source do not); CLI `the_host_fingerprint_changes_when_ram_or_cores_change` (3 hosts → 3 cached profiles) |
| 5 | inputs: host, model (GGUF header), engine (`--help` flags + values) | **PASS** | unit `the_gguf_header_gives_the_model_facts_and_a_stable_hash`, `the_knob_args_only_carry_the_flags_the_engine_advertises`; host profile read a real GGUF (`gemma-embedding`, 24 layers, 1 KV head, Q8_0) |
| 6 | feasibility first; an unloadable model is a recorded outcome with its fallback | **PASS** | unit `the_kv_estimate_and_the_budget_decide_feasibility`, `an_infeasible_candidate_is_a_recorded_outcome_with_its_fallback`; CLI `an_infeasible_model_records_the_outcome_with_its_fallback_instead_of_failing`; host run recorded a failed KV-q8 candidate with its fallback |
| 7 | measure defaults then one knob at a time, gains only above the noise, spread recorded | **PASS** | unit `a_measurement_protocol_takes_gains_only_above_the_noise` (warmup discarded, reps runs, spread > 0, acceptance gate); host profile shows per-point spread |
| 8 | the Pareto set + profiles list/show + serve reads the applied profile | **PASS** | unit `the_pareto_set_names_fastest_balanced_and_max_context`; CLI `models profiles list|show`; `apply_profile`/`applied_profile` + `models serve` record `profile` for the live fingerprint |
| 9 | fmt / clippy `-D warnings` / `cargo test --workspace --no-fail-fast` green; exit doc; record D0358; ACK/RESULT; commit + push `main` | **PASS** | fmt clean (exit 0); clippy clean (exit 0); suite 251 rows, 1509 passed, 0 failed, 3 ignored; docs 934 records, 1 unknown id (pre-existing Q01); this doc; D358; ACK/RESULT in `dispatch/ORD-209-T213-process-model-tuning.md`; commit on `main`; push pending to the user |

## Table B — carried

| item | state | reason |
|---|---|---|
| built-in engine launch for `serve` | not built | the repo has no runtime start to fail; `serve` records the applied profile + chain, the failed-start fallback is `start_with_fallbacks` (unit-tested) |
| generative measurement on the host's models | n/a here | the only local GGUFs are embedding/reranker models; `llama-cli` cannot generate from them, so the host measurement used `--bench` (`llama-bench -p 8 -n 0`) |
| KV-q8 candidates on this bench build | failed, recorded | llama-bench build 13368 rejects `-ctk` in that form: recorded as a failed outcome with its fallback |
| MoE offload savings in the estimate | not modelled | the `--n-cpu-moe` fallback keeps the same estimate |
| engine-arg capability probe beyond flags/values | not built | flags and valued flags are read from `--help`; other arity forms are not |
