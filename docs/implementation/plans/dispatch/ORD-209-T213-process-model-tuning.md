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

## RESULT
