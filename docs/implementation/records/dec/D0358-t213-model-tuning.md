---
id: "D358"
type: "dec"
title: "T213 (ORD-209) — process model tuning: the general tuner (host facts + GGUF header + engine probe → feasibility with fallbacks → warmup/reps measurement, gains only above the measured noise → the Pareto set fastest-usable / balanced / max-context + frontier) caches a Profile by (host fingerprint, model hash, engine version) with a per-knob fallback chain and failsafes; codex models tune [--quick|--full] [--model-file] [--engine] [--bench] [--apply] and models profiles list|show; models serve records the applied profile for the live host fingerprint"
status: "agreed"
defined_in: "2-R103 §1–§2; §30.16 (the tuner); ORD-209"
reason: "ORD-209 (T213) delivered; tests/MODEL-TUNING-EXIT.md; results docs/implementation/plans/MODEL-TUNING-RESULTS.md; this host's profile docs/implementation/plans/benches/HOST-PROFILE.md"
refs: ["2-R103", "D0354"]
---

The implementation of ORD-209 / T213.

1. **The tuner** (`crates/codex-model-domain/src/tune.rs`, re-exported as `codex_models::tune`):
   host facts (`domain::host_facts`, now with `cpu_model` + `os`), the GGUF header
   (`gguf_facts`/`parse_gguf`, arrays skipped; hash `m1:` of the header prefix + size + arch +
   file type), the engine probe (`probe_engine`: `--version` version/build line, `--help` flags,
   and valued flags).
2. **Fingerprint**: `host_fingerprint` = `h1:<16 hex>` over `cpu|cores|ram|gpu|unified|gpu_mem`;
   disk churn and the source label do not move it; RAM or core count does.
3. **Feasibility**: `kv_bytes`, `estimate_mb` (weights + KV + 256 MB), `memory_budget_mb`,
   `feasible`, `fallbacks_for` (ctx halved, KV q8, MoE CPU offload, the last-resort point). An
   infeasible or failed candidate is a recorded `Outcome` with a fallback, not a failure.
4. **Measurement**: `Protocol { warmup, reps }` (quick 1+2, full 1+3), `mean_spread`, acceptance
   only above the measured noise (`mean > incumbent × (1 + max spread)`); candidates are defaults
   then one knob at a time; `knobs.args` drops flags the engine lacks and values the valued ones;
   `run_engine` (tok/s line) or `run_bench` (llama-bench `-p 8 -n 0`, t/s table).
5. **Pareto**: `pareto` → fastest-usable, max-context (≥ 0.6 × fastest speed), balanced
   (ctx × speed product), and the non-dominated frontier.
6. **Profile cache**: `state/models/profiles/<fp>-<hash>-<version>.json`, key
   `<fp>|<hash>|<version>`; a second tune reuses a cached measured profile without re-measuring;
   `measure = false` when no candidate survived, so a failed measurement is not cached as measured.
7. **Fallbacks**: `fallback_chain` = three Pareto points + failsafe down-shifts (kv q8, ctx
   halved, CPU-only, last-resort); `start_with_fallbacks` walks it on a failed start;
   `apply_profile`/`applied_profile` (`state/models/profiles/applied.json`), and `models serve`
   records the applied profile only while the live host fingerprint matches.
8. **CLI**: `codex models tune <id> [--quick|--full] [--model-file] [--engine] [--bench]
   [--apply] [--json]`; `codex models profiles list|show`; without `--model-file` the derived
   tuning profile is unchanged.
9. **This host**: measured profile in `docs/implementation/plans/benches/HOST-PROFILE.{md,json}`
   (llama-bench 1.2.0 build 13368 on Apple M1, 8 cores, 16384 MB; embeddinggemma-300m GGUF header;
   fastest ctx 4096 CPU-only 1055.6 tok/s, max-context ctx 8192 Metal 665.8 tok/s; one recorded
   failure: this bench build rejects `-ctk`).
10. **Deviations**: the tuner sits in `codex-model-domain` (the crate owning `HostFacts`/state);
    the verbs in `codex-daemon/src/verbs/models.rs`. **Carried**: no built-in engine launch — serve
    records the profile, the failed-start fallback is the `start_with_fallbacks` helper; the KV
    estimate does not model MoE offload savings.
