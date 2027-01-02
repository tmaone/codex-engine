# EVAL-ENGINES results — Strata and Splash alongside llama.cpp (ORD-216 §8, owner request)

Status: in progress (2027-01-02). Measured on the reference host Apple M1 (`Macmini9,1`), 16 GB,
macOS 27.3.1. Benchmarks and prior engine baselines: `EVAL-LANDSCAPE-2027.md` §7, `benches/M3.5.md`.

## Engine availability on the reference host

| engine | version / source | headless CLI | runs on this host | verdict |
|---|---|---|---|---|
| llama.cpp (baseline) | 1.3.0-dev (build 1, f1abd29) full build, `~/.hermes/tools/llama.cpp-v1.3.0/build-full/bin` | yes | yes (llama-bench on this host: Inkling-2-Mini IQ3_S pp512 69.04 / **tg128 7.49 t/s**; Qwen4-35B-A3B pp512 168.63 / **tg128 17.31 t/s** from the T217 caps probe; tuner frontier numbers 11.2 / 52.2 are prompt-processing `-p 8 -n 0`, not generation; gates FAIL 0.55 / 0.65) | the slot's engine |
| **Splash** | 1.9.3 — `brew install incoai/tap/splash` → `/opt/homebrew/bin/splash` (Homebrew bottle, arm64_tahoe) | yes (`splash serve --model OWNER/REPO[:VARIANT] --model-dir PATH`, `list`, `remove`) | **no — refuses to start on this host** | cannot be measured on M1; recorded |
| **Strata LLM** | Terminal 0.1.101 — `install.sh` (signed feed; checksum + signature ok) → `~/.local/bin/strata`; per-shape engine downloaded to `~/.local/share/strata/components/shapes/<family>/engine/` | yes (`strata scan`, `launch --no-tui --yes`, `serve --profile`, `bench`, `tune`, `models`, `profile`, `--output json`) | **yes — serving Inkling-2-Mini** | headless works; decode ≈ llama.cpp tg128 (7.6 vs 7.49 t/s) |

### Splash — blocked by the hardware floor

Installed from the tap (1.9.3, arm64 macOS bottle). CLI accepts local GGUFs through
`--model-dir PATH` together with `--model ID` (without `--model` the parser refuses the
invocation: `the following arguments are required: --model`). With both given, the server refuses
to start:

```
error: Splash needs Apple GPU family 9 or newer (M3 or later) on macOS 26.4 or newer;
this Mac has Apple M1 (Apple GPU family 7) on macOS 27.3.1 (apple_gpu_family_9_required)
```

So Splash 1.9.3 has a hard floor of M3+/GPU family 9 — it cannot enter the engine comparison on
this 16 GB M1. Knobs it exposes for the record: `--kv-format {int8,bf16,nvfp4,q4_gs32_zpf16}`,
`--expert-memory`, `--max-context`, `--reasoning-effort`, `--thinking-token-budget`,
`--strict-thinking`, `--draft-model` (DFlash2), `--loop-adapter`, `--idle-release`, `--gpu-share`,
`--disable-ane`.

### Inkling-2-Mini on Strata (measured, headless)

`strata scan Inkling-2-Mini-GSQ-RCO-IQ3_S.gguf` → `inkling-2-mini GSQ-RCO-IQ3_S · found model
11.4 GB · missing vision 0.6 GB (optional) · can start`. Launch:
`strata launch --model-path …IQ3_S.gguf --context 4096 --tune skip --no-tui --yes --port 18322
--output json` → ok true, profile `launch-gsq-rco-iq3_s-4k`, engine
`…/components/shapes/inkling2/engine/0.1.101-macos-arm64-metal/strata-inkling`; `/health` →
`{"status":"ok","max_context":4096,"model":"inkling-2-mini-gsq-rco-iq3_s","family":"inkling2","loaded":true}`.
Startup ≈ 85 s on first launch (engine download 159 MB in `~/.local/share/strata` included).

| measure | Strata 0.1.101 (ctx 4096, tune skip) | llama.cpp 1.3.0 (`llama-bench -p 512 -n 128 -r 2 -ngl 99 -t 7 -fa on`; tuner 11.2 is the pp8 probe) |
|---|---:|---:|
| generation speed | **≈ 7.6 t/s marginal decode**; 128-token completion in 24.99 s → **5.1 t/s end-to-end**; 15-token request took 10.14 s (fixed overhead ~8 s dominates a short request) | **tg128 7.49 t/s**; pp512 69.04 t/s |
| thinking | on by default; reasoning tokens counted in `usage.completion_tokens_details.reasoning_tokens` (9/15, 17/30); launch has `--thinking on|off`, `--effort off|low|high|xhigh` (not yet run) | `--reasoning off` available (caps probe) |
| memory | engine process RSS **11.5–27.6 MB**, VSZ 517 GB (weights memory-mapped/streamed; RSS is not the whole picture — GPU/wired pages not measured) | runs on GPU, ctx fits 16 GB |
| coding gate | not yet run | FAIL 0.55 (16 tasks) |

First request (`Say hello in one short sentence.`, max_tokens 32): prompt 22, completion 30 (17
reasoning), text `Hello! Nice to meet you.`, finish stop. Second (`Reply with OK.`, max_tokens 16):
19 prompt / 15 completion (9 reasoning) in 10.14 s. Third (`List the numbers 1 to 40`, max_tokens
128): 29 prompt / 128 completion (41 reasoning), finish `length`, **24.99 s** → two-point marginal
decode (128−15)/(24.99−10.14) ≈ 7.6 t/s; a short request is dominated by ~8 s of fixed overhead
(first token / queue), which is why the 15-token request reads ≈1.5 t/s.

**Verdict (Inkling-2-Mini), corrected after the 128-token timing**: Strata runs headless on the
M1 and its decode rate (≈7.6 t/s marginal, 5.1 t/s end-to-end) **is on par with llama.cpp's
measured tg128 7.49 t/s** on the same IQ3_S file — not slower. (The earlier "≈1.5 tok/s vs 11.2"
comparison was wrong twice over: the 15-token request was overhead-dominated, and 11.2 is the
tuner's prompt-processing `-p 8 -n 0` figure, not generation.) llama.cpp remains the slot's
engine (mature, already integrated); Strata is a measured, headless-capable alternative with a
memory-mapped footprint (RSS 11.5–27.6 MB, VSZ 517 GB). (Strata's speed levers — expert VRAM
budget, MTP/DFlash drafting, KV format, tuning — are untuned here: the run was `--tune skip`.)

### Qwen4-35B-A3B on Strata

`strata scan Qwen4-35B-A3B-GSQ-RCO-IQ2_S-00001-of-00002.gguf` → found shard1 13.4 GB, found shard2
21.8 GB (the n-gram companion named as the second split), prepared model view
`trunk40-GSQ-RCO-IQ2_S.gguf` (12.9 GB), prepared expert table `expert-profile-40x256.bin`,
**"ready to start"**. Not served yet: the launch/serve, speed, memory and gate measurements for
Qwen4-35B-A3B on Strata are the next step (recorded in NEXT-STEPS).

## What remains for §8

- Strata on Qwen4-35B-A3B: launch, speed at 4K/8K, memory, thinking on/off + effort, the coding
  gate subset.
- Strata tuning knobs for both models (`--tune quick`, `--expert-vram`, `--kv`, `--mtp`/`--draft`,
  `--parallel`, budgets) — the measured Pareto profile.
- Splash: nothing measurable on this host (hardware floor M3+); a run on an M3+ Mac would fill it.
- Gate subset on Strata for Inkling (the llama.cpp gate is FAIL 0.55).
