# MODEL-TUNING-RESULTS — process model tuning: host facts in, the best knob set out (T213 / ORD-209)

Date: 2027-01-01 · Record: D358 · Exit: `tests/MODEL-TUNING-EXIT.md` · Refs: 2-R103 §1–§2,
§30.16 (the tuner).

## 1. What was built

`crates/codex-model-domain/src/tune.rs` (the general tuner) + the CLI surface in
`crates/codex-daemon/src/verbs/models.rs` and `crates/codex-client/src/cli.rs`, help rows in
`crates/codex-cli/src/help.rs`. `HostFacts` gained `cpu_model` and `os` (probed, `CODEX_MODELS_HOST_*`
overridable).

### Inputs

| input | source |
|---|---|
| host facts | `domain::host_facts()`: CPU model (`sysctl machdep.cpu.brand_string` → env), cores, RAM, GPU presence, unified memory, GPU memory, disk free, OS (`os-arch`) |
| host fingerprint | `tune::host_fingerprint` = `h1:<16 hex>` of blake3 over `cpu|cores|ram_mb|gpu|unified|gpu_mem_mb` — disk churn and `source` excluded; a RAM or core change moves it |
| model facts | `tune::gguf_facts(path)`: the GGUF header (arch, block_count, head_count, head_count_kv, embedding_length, general.file_type → quant, file size), arrays skipped; hash `m1:<16 hex>` of the header prefix + size + arch + file type |
| engine facts | `tune::probe_engine(binary)`: `--version` (a line with `version`/`build:`), `--help` → the `--flags` advertised and the valued ones (`[a\|b]` / `<value>` after the flag) |

### Feasibility first

- `kv_bytes(ctx, kv_quant)` = 2 (K+V) × layers × KV heads × head_dim × ctx × bytes/elem
  (f16 2, q8 1, q4 ½); `estimate_mb` = weights + KV + 256 MB runtime allowance;
  `memory_budget_mb` = GPU memory on a discrete GPU, else RAM (unified/CPU).
- Infeasible candidate → an `Outcome { outcome: "infeasible", reason, fallback }`: `fallbacks_for`
  names the next fitting step (ctx halved, KV q8, MoE CPU offload `--n-cpu-moe`, the last-resort
  ctx 512 + q8 + MoE-all).

### Measurement protocol

- `candidates(host, model, engine, mode)`: defaults, then one knob at a time (ctx ×2/×4/×8,
  gpu_layers 0/half, threads, kv q8, batch, ubatch, flash off, cpu_moe half) — `--quick` ×2 ctx
  and fewer threads; `--full` the wider grid. A flag the engine does not advertise is dropped
  (`knobs.args`), and a valued flag (`--flash-attn on`) gets its value.
- `measure`: warmup runs discarded, `reps` measured runs (quick 1+2, full 1+3); `mean` and
  `spread = (max−min)/max`; a candidate is accepted only when it fits the budget, survives and
  beats the incumbent by more than the measured noise (`mean > best × (1 + max(spread))`).
- A run is `run_engine` (a generating CLI: `tok/s` line) or `run_bench` (llama-bench: `-p 8 -n 0`,
  the `t/s` table column); failures are outcomes with a fallback, never a lost run.

### Pareto set

- `pareto(measurements)`: surviving points deduped by knob set; **fastest-usable** = max mean;
  **max-context** = max ctx among points at ≥ 0.6 × fastest speed; **balanced** = max of
  (ctx/ctx_max) × (speed/speed_max) among those; **frontier** = the non-dominated points
  (ctx ↑, speed ↑).

### Profile

- `Profile { key, host_fingerprint, model_hash, model_id, engine_version, engine_binary, host,
  model, measured, mode, protocol, fastest_usable, balanced, max_context, frontier, fallbacks,
  failsafes, outcomes, created }`; `key` = `<fingerprint>|<model hash>|<engine version>`;
  stored at `state/models/profiles/<fp>-<hash>-<version>.json` (one file per key).
- `profile_for(fp, hash, version)` looks up the cache; the CLI reuses a cached measured profile
  without re-measuring (or a derived one when no engine is named).
- `fallback_chain(profile)` = fastest, balanced, max-context, then the failsafe down-shifts (kv q8,
  ctx halved, CPU-only, the last-resort point); `start_with_fallbacks(profile, launch)` walks it
  on a failed start and records every attempt.
- `apply_profile(model, profile)` writes `state/models/profiles/applied.json`;
  `applied_profile(model, host)` returns it only while the live host fingerprint matches;
  `codex models serve` records the applied profile (fastest/balanced/max-context, fallbacks,
  failsafes) in its serving record.

## 2. CLI

```
codex models tune <id> [--quick|--full] [--model-file <gguf>] [--engine <bin>] [--bench]
                   [--apply] [--json]
codex models profiles list [--json]
codex models profiles show <key> [--json]
```

Without `--model-file` the command keeps its original behaviour: the derived tuning profile
(`domain::tune`). With it, the general tuner runs. `--engine` without `--bench` measures through
the engine CLI (`… tok/s`); `--bench` through the bench binary (`-p 8 -n 0`, `t/s` table).

## 3. This host's profile

`docs/implementation/plans/benches/HOST-PROFILE.md` + the profile JSON beside it: host
`h1:be394b0367d90825` (Apple M1, 8 cores, 16384 MB unified), model `m1:371c4acd1f3e02ce`
(embeddinggemma-300m, gemma-embedding, 24 layers, 1 KV head, Q8_0, 313 MB), engine llama-bench
`version: 1.2.0 (build 13368, commit 7b923e60a)`. Measured (quick, 2 reps):
fastest-usable ctx 4096 CPU-only 1055.6 tok/s (spread 0.04), balanced = max-context ctx 8192 on
Metal 665.8 tok/s (spread 0.12), frontier 2 points, 1 recorded failure (KV q8: this llama-bench
build rejects `-ctk` — recorded with its fallback), 4 fallback steps, 5 failsafes.

## 4. Acceptance (ORD-209)

| # | criterion | evidence |
|---|---|---|
| 1 | `codex models tune` on this host produces a profile with the three Pareto points | the measured run above (benches/HOST-PROFILE.md): fastest, balanced, max-context present; CLI test `tune_measures_the_pareto_profile_and_a_second_run_reuses_it` asserts the same shape with a fake engine |
| 2 | the profile is reused on a second run without re-measuring | the unit + CLI tests: the fake engine's run counter does not grow on the second tune (`reused: true`); the host's second tune hits the cache |
| 3 | a forced failed start falls back | unit `a_profile_is_cached_by_the_three_part_key_and_falls_back_on_a_failed_start`: the first two launches fail, the third succeeds, attempts recorded; `fallback_chain` has the three points plus the failsafe down-shifts |
| 4 | the host fingerprint changes when RAM/cores change | unit `the_host_fingerprint_tracks_ram_and_cores_only`; CLI `the_host_fingerprint_changes_when_ram_or_cores_change` (three hosts → three cached profiles) |
| 5 | fmt/clippy/tests green, exit doc, D0358, ACK/RESULT, commit + push | `tests/MODEL-TUNING-EXIT.md`, D358, dispatch ACK/RESULT, the T213 commit on `main` (push pending to the user) |

## 5. Carried and deviations

- **Scope deviations (necessary)**: the tuner lives in `crates/codex-model-domain/src/tune.rs`
  (the crate that owns `HostFacts`, `Tuning` and the models state dir — `crates/codex-models/src/domain.rs`
  does not exist; `codex-models` re-exports it as `codex_models::{domain, tune}`); the CLI verbs are in
  `crates/codex-daemon/src/verbs/models.rs` (there is no `crates/codex-cli/src/models_cmd.rs`).
- **Carried**: the engine is invoked as an external binary; there is no built-in runtime start to
  drive, so `serve` records the applied profile and its chain but does not launch an engine (the
  failed-start fallback is the `start_with_fallbacks` helper, exercised by unit test); a new engine
  version re-measures (keyed by version); the KV estimate ignores MoE offload savings in the
  `--n-cpu-moe` fallback estimate; `--measure` is now accepted only with `--model-file`.
