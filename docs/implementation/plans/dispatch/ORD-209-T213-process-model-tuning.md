# ORD-209 — T213: process model tuning — host facts in, the best knob set out (with fallbacks)

status: queued · milestone: M10.7 (owner direction 2027-01-01; 2-R103 §1–§2) · refs: 2-R103, §30.16 (tuner), `crates/codex-models/src/{bench.rs, domain.rs}`

**Goal** — `codex models tune <model> [--quick|--full] [--apply]`: the tuner as a general feature
(any host, any model, any engine), per 2-R103 §2:
1. **Inputs**: host facts (CPU model/cores, RAM, GPU + free VRAM/unified memory, OS, disk, memory
   bandwidth), model facts (GGUF header: layers, KV heads, quant, size), engine facts (binary,
   version, `--help` capability probe — flags move between builds).
2. **Feasibility first**: KV-memory estimate vs free memory (checked against the real allocation);
   a model that cannot load is a recorded outcome with its fallback (smaller ctx, KV quant, MoE
   CPU offload `--n-cpu-moe`), not a failure.
3. **Measure defaults, then one knob at a time**, gains only above measured noise (warmup,
   repetitions, spread); candidate failures survived; crash-safe.
4. **A Pareto set**: fastest-usable, balanced, max-context (+ the speed-vs-context frontier).
5. **Profile** = the knob set + per-knob fallback chain + failsafes; cached by `(host fingerprint,
   model hash, engine version)`; `codex models profiles list|show`; `models serve|run` read the
   profile for the current fingerprint and fall back down the chain on a failed start.
6. Docs: `docs/implementation/plans/MODEL-TUNING-RESULTS.md`, record `D0358`,
   `tests/MODEL-TUNING-EXIT.md`; a `benches/` section with this host's profile.

**Scope**: `crates/codex-models/**`, `crates/codex-cli/src/models_cmd.rs`,
`crates/codex-cli/src/help.rs`, `crates/codex-cli/tests/**`, docs above.

**Acceptance**: `codex models tune` on this host produces a profile with the three Pareto points;
the profile is reused on a second run without re-measuring; a forced failed start falls back; the
host fingerprint changes when RAM/cores change; fmt/clippy/tests green; exit doc; record D0358;
ACK/RESULT; commit + push `main`.

## ACK

Executor: development session (sequential, `main`), 2027-01-01. Goal: the general tuner —
host facts, model facts (GGUF header), engine facts (`--help` probe) → feasibility first (with
fallbacks: smaller ctx, KV quant, MoE CPU offload) → defaults measured then one knob at a time,
gains only above measured noise, failures survived and recorded → the Pareto set (fastest-usable,
balanced, max-context + frontier) → a profile cached by (host fingerprint, model hash, engine
version) with a per-knob fallback chain and failsafes; CLI `codex models tune <model>
[--quick|--full] [--apply]`, `codex models profiles list|show`; `serve` reads the applied profile.
Docs: `MODEL-TUNING-RESULTS.md`, D0358, `tests/MODEL-TUNING-EXIT.md`, a `benches/` section with
this host's profile. Out of scope: `data/` writes (the GGUF header was read only), secrets, the
GPU job, other orders' files.

## RESULT

Delivered; D358; results `docs/implementation/plans/MODEL-TUNING-RESULTS.md`; exit
`tests/MODEL-TUNING-EXIT.md`; host profile `docs/implementation/plans/benches/HOST-PROFILE.{md,json}`.

1. **Tuner** (`crates/codex-model-domain/src/tune.rs`, re-exported as `codex_models::tune`):
   `host_fingerprint` (`h1:` over cpu/cores/ram/gpu/unified/gpu_mem), `gguf_facts`/`parse_gguf`
   (GGUF header: arch, layers, head counts, dim, file type → quant, size; `m1:` hash),
   `probe_engine` (`--version`/`--help` → flags and valued flags), `Knobs` + `args` (drops flags
   the build lacks, values the valued ones), `kv_bytes`/`estimate_mb`/`feasible`/`fallbacks_for`,
   `candidates`/`measure`/`mean_spread`/`Protocol`, `pareto` (fastest-usable ≥ 0.6 rule,
   balanced, max-context, non-dominated frontier), `Profile` + `save_profile`/`load_profiles`/
   `profile_for`, `fallback_chain`/`start_with_fallbacks` (failed start falls back),
   `apply_profile`/`applied_profile`.
2. **CLI**: `codex models tune <id> [--quick|--full] [--model-file <gguf>] [--engine <bin>]
   [--bench] [--apply] [--json]`; `codex models profiles list|show [--json]`; without
   `--model-file` the derived profile is unchanged; `models serve` records the applied profile
   when the live host fingerprint matches.
3. **This host**: measured profile on Apple M1 (8 cores, 16384 MB unified) with a real GGUF
   header (`embeddinggemma-300m`) and `llama-bench` 1.2.0 build 13368: fastest ctx 4096 CPU-only
   1055.6 tok/s (spread 0.04), balanced = max-context ctx 8192 Metal 665.8 tok/s (spread 0.12),
   frontier 2 points, one recorded failure (`-ctk` rejected by that bench build).
4. **Tests**: 9 unit tests (`codex-model-domain` `tune::tests`) + 3 CLI tests
   (`crates/codex-cli/tests/model_tuning.rs`): measurement + Pareto + cache reuse (no re-measure
   on the second run), RAM/cores move the fingerprint (3 hosts → 3 profiles), infeasible model =
   recorded outcome with fallback.
5. **Carried**: no built-in engine launch — `serve` records the profile and chain, the
   failed-start fallback is the unit-tested `start_with_fallbacks`; the host's models are
   embedding models so the host measurement used `--bench`.
6. **Gates**: fmt clean (exit 0); clippy clean (exit 0); `cargo test --workspace --no-fail-fast` 251 rows, 1509 passed, 0 failed, 3 ignored;
   `python3 tools/docs/build.py` 934 records, 1 unknown id (pre-existing Q01). Commit on `main`; push pending to the user.
