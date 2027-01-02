---
id: "D369"
type: "dec"
title: "The MoE cache tier as a tuner dimension — --moe-cache-fit (llama.cpp b13435, PR #29887) and the explicit --moe-cache-* flags on MoE models (Qwen4-35B-A3B, Inkling-2-Mini)"
status: "agreed"
defined_in: "§30.16 tuner; §30.14 variants; 2-R98 (MoE placement); 2-R103 §5; ORD-209 (T213) tuner; owner option 2027-01-02"
reason: "owner pointed at llama.cpp --moe-cache-fit (MoE experts cached in RAM/device); the tuner (tune.rs) today searches only n_cpu_moe, and domain.rs holds moe_cache_mib/host_mib/cpu_share overrides — the auto flag and the cache tier have never been measured on our host; our full llama.cpp v1.3.0 build advertises the flag (checked in llama-server --help 2027-01-02)"
refs: ["2-R98", "2-R103", "D359", "D365", "D367"]
---

## What the engine offers (llama.cpp docs/moe-cache.md, tools/cli/README.md; web checked 2027-01-02)

- `--moe-cache-mib N` — GPU cache size (MiB) for the MoE experts kept in the CPU (default 0, off).
- `--moe-cache-host-mib N` — host RAM tier (MiB) between the device cache and the model files, for
  models that do not fit in RAM.
- `--moe-cache-cpu-share F` — share (0–1) of the cache misses the CPU computes from the host
  experts once the cache is full (default 0).
- `--moe-cache-fit` — **new in build b13435 (17 Dec 2026, PR #29887)**; the stable v1.2.0 (b13368)
  lacks it. It picks every MoE-cache argument not given, from the free memory and the CPUs:
  the experts kept in the CPU, `--moe-cache-mib`, `--moe-cache-host-mib`, `--load-mode`,
  `--threads`, `--threads-batch`, `--ubatch-size`, `--batch-size`.
- Constraints (docs/moe-cache.md): with a cache the scheduler cannot read the CPU buffer, so every
  ubatch goes through the cache — `-ub` and `-np` at most 32, a cache with
  `min(n_ubatch*n_expert_used, n_expert)` slots per group of layers, cache size above 0, or context
  creation fails; CPU extra buffer types (repacked weights) cannot be read back and are not cached.
- Published third-party result: RTX 5090, `-cmoe --moe-cache-mib 19000` → 67.8 tok/s, 2.20× over
  the `--fit` baseline, 89 % hit rate (xerj.org, 2026-12-18, citing PR #29887); on an 8 GB RTX
  3070 it works only together with `-cmoe` (lowvramlab.com, 2026-12-17). These are discrete-GPU
  numbers where the cache saves PCIe uploads.

## Our state and the decision

- Our full build (`~/.hermes/tools/llama.cpp-v1.3.0/build-full`, 1.3.0-dev build 1 f1abd29) lists
  all four flags in `llama-server --help` (checked 2027-01-02).
- The tuner (`crates/codex-model-domain/src/tune.rs`) searches only `--n-cpu-moe`; the domain
  override knobs `moe_cache_mib`, `moe_cache_host_mib`, `moe_cache_cpu_share` exist in
  `domain.rs`; `--moe-cache-fit` is not wired and the cache tier has not been measured.
- **Decision**: the MoE cache tier becomes a tuner dimension — `moe_cache` (auto-fit when the
  engine advertises `--moe-cache-fit` and the model is MoE; explicit mib values as the measured
  alternative), recorded in the derived profile and `codex models why`, with a fallback (off) when
  the engine does not advertise it. It is adopted on a **measured** profile only — on Apple
  Silicon the experts, the CPU buffers and the Metal buffers are the same unified RAM, so there is
  no PCIe upload to save; the gain may be small or zero on this host, and that finding is recorded
  either way (owner: "measure, don't judge from vendor claims"). Measured in ORD-218 (T222).
