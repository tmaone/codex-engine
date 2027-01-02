# ORD-218 — T222: the MoE cache tier in the tuner — measure `--moe-cache-fit` and the explicit `--moe-cache-*` flags on Qwen4-35B-A3B and Inkling-2-Mini, then make it a tuner dimension

status: queued · milestone: evaluation programme B + tuner (owner option 2027-01-02) · refs: D0369,
2-R98, 2-R103 §5, ORD-209 (T213 tuner), ORD-216 (T220), EVAL-ENGINES-RESULTS.md

**Owner (2027-01-02):** "the `--moe-cache-fit` … may potentially increase the tokens per second by
caching MoE experts in ram as per their use, dunno if you had considered it?"
**Protocol D0366 applies** (troubleshoot, HF token, the latest llama.cpp full build, one GPU run at
a time, every number recorded).

## Goal

1. **Measure the cache tier on our host** (Apple M1 16 GB, 15 GB wired limit; llama.cpp v1.3.0
   full build, 1.3.0-dev f1abd29 — it advertises `--moe-cache-fit`, `--moe-cache-mib`,
   `--moe-cache-host-mib`, `--moe-cache-cpu-share`; docs/moe-cache.md):
   - models: **Qwen4-35B-A3B** (IQ2_S, the 16 GB working set) and **Inkling-2-Mini** (IQ3_S
     11.43 GB).
   - arms: baseline (today's profile: `--n-cpu-moe` / the tuner profile) · `-cmoe` +
     `--moe-cache-fit` · `--moe-cache-mib` ladder (e.g. 2048 / 4096 / 8192 MiB with `-cmoe`, the
     cache slot rule `min(n_ubatch*n_expert_used, n_expert)` per layer group and `-ub`/`-np` ≤ 32
     respected — context creation fails otherwise) · `--moe-cache-cpu-share` at 0 vs > 0.
   - measures: decode tok/s at 4K and 8K context (llama-bench AND a llama-server request, the
     cache stats line — hit rate), prompt processing, RSS/wired, the coding-gate subset or the
     5-task gate subset for a quality sanity check; record the hit rate and the cache log line.
   - the honest caveat to test: on Apple Silicon the CPU buffers and Metal buffers are one
     unified RAM pool — the discrete-GPU gain (2.20× on an RTX 5090 per PR #29887) may shrink or
     vanish here. Record the number either way.
2. **Wire the dimension into the tuner** (`crates/codex-model-domain/src/tune.rs`, `domain.rs`,
   `codex models why|tune`): when the model is MoE and the engine advertises `--moe-cache-fit`, the
   derived profile includes the MoE-cache knobs (`moe_cache_fit` auto by default, explicit mib as
   the measured alternative), the args are emitted, recorded in the profile and audited; fallback
   off when the engine does not advertise the flag; tests (profile → args, why output, fallback).
3. **Docs**: `MOE-CACHE-RESULTS.md` (or a section of `EVAL-ENGINES-RESULTS.md`), D0369 amended
   with the numbers (or D0370 if the decision changes), `tests/MOE-CACHE-EXIT.md`, `NEXT-STEPS.md`,
   `benches/M3.5.md`, INDEX row 45.

## Scope

`eval/**`, `crates/codex-model-domain/**`, `crates/codex-models/**`, `crates/codex-cli/**`
(tune/why output only if needed), `docs/implementation/plans/**`, `docs/implementation/records/**`,
`tests/MOE-CACHE-EXIT.md`, `docs/implementation/index/**`, weights under `/Volumes/ext/models`.

## Acceptance

1. The cache tier measured on both MoE models with the arms above; the numbers and the hit rate
   recorded; a verdict (adopt into the tuner profile / adopt only for discrete GPUs / no gain on
   unified memory — recorded).
2. The tuner emits the chosen MoE-cache args under the verdict's condition, with a fallback and a
   test; `codex models why` explains it.
3. fmt/clippy/tests green; docs build + check; record; ACK/RESULT; commit on `main`.

Executor: **development** session (sprint 3); persona per `AGENTS.md`.

## ACK

## RESULT
