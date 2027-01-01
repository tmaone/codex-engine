# HOST-PROFILE — this host's tuning profile (T213 / ORD-209)

Recorded 2027-01-01 on the development host (Apple M1, 8 cores, 16384 MB unified memory, macOS
26.1 aarch64). The profile was measured by the general tuner against a real engine
(`/opt/homebrew/bin/llama-bench`, `version: 1.2.0 (build 13368, commit 7b923e60a)`) and a real
GGUF header (`data/emb/models/gemma-300m/embeddinggemma-300m-qat-Q8_0.gguf`, read-only: the header
only; `gemma-embedding`, 24 layers, 1 KV head, 4096 dim, Q8_0, 313 MB).

```
command:  codex models tune embeddinggemma-300m \
            --model-file data/emb/models/gemma-300m/embeddinggemma-300m-qat-Q8_0.gguf \
            --engine /opt/homebrew/bin/llama-bench --bench --quick
key:      h1:be394b0367d90825|m1:371c4acd1f3e02ce|version--1.2.0--build-13368--commit-7b923e60a
file:     state/models/profiles/h1_be394b0367d90825-m1_371c4acd1f3e02ce-version--1.2.0--build-13368--commit-7b923e60a.json
```

The measured Pareto set (`pp8` prompt processing, warmup 1 + 2 reps, spread = (max−min)/max):

| point | ctx | gpu layers | threads | kv | flash | tok/s | spread | estimate |
|---|---|---|---|---|---|---|---|---|
| fastest-usable | 4096 | 0 (CPU) | 7 | f16 | on | 1055.6 | 0.04 | 665 MB |
| balanced | 8192 | 24 (Metal) | 7 | f16 | on | 665.8 | 0.12 | 761 MB |
| max-context | 8192 | 24 (Metal) | 7 | f16 | on | 665.8 | 0.12 | 761 MB |

Frontier (2 points): ctx 4096 CPU-only at 1055.6 tok/s, ctx 8192 on Metal at 665.8 tok/s.

Fallback chain (per-knob, down the profile): ctx halved; KV q8; MoE offload (half, then all);
failsafe ctx 512 + KV q8 + MoE on the CPU. Failsafes carried: KV q8, ctx halved, CPU-only, MoE
offload, the last-resort point.

Recorded outcome (not a failure): the KV-q8 candidate failed for this engine build with
`invalid parameter for argument: -ctk` (llama-bench in build 13368 does not accept the flag in
that form) and was recorded with its fallback — the "flags move between builds" case, caught by
the probe and recorded per candidate.

Reading: on this model a small prompt-processing pass is faster on the CPU path than on Metal
(1055.6 vs 665.8 tok/s, the faster point's spread 4 %), and the usable context tops out at 8192
at 63 % of the fastest speed (the 0.6 usable floor keeps the 16384/32768 candidates out of
max-context). 300M embedding models are not a generative workload: `llama-cli -n 16` cannot run
them (`the current context does not support logits computation`), which is why the measurement
engine here is `llama-bench` (`--bench`: `-p 8 -n 0`).

The same host without an engine yields the feasibility-only profile (measured=false, the
defaults point: ctx 4096, 24 GPU layers, threads 7, kv f16, 665 MB estimate against a 16384 MB
budget).
