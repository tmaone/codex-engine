# QWEN4-35B-RESULTS — the unsloth Qwen4-35B-A3B assessment (T215 / ORD-211)

Date: 2027-01-01 · Record: D360 · Exit: `tests/QWEN4-35B-EXIT.md` · Notes:
`models/qwen4-35b/NOTES.md` · Model dir: `/Volumes/ext/models/qwen4-35b`.

## Verdict

**Blocked — the model cannot load on this host; no number was measured.** The IQ2_S GGUF in the
volume is split 1 of 2 (`…-00001-of-00002.gguf`, 13,386,391,840 B) and the second shard
(`…-00002-of-00002.gguf`) is not on the machine — llama.cpp asks for it by name and fails. The
`ngram/Qwen4-35B-A3B-ngram-Q8_0.gguf` companion (21.76 GB) is itself split index 1 and cannot
load alone either. **Recommendation: keep as `candidate` — do not adopt.** Adoption needs the
complete weights, a measured run, the gate, and (for a full-GPU run) the owner raising
`iogpu.wired_limit_mb` from 13824.

## What was recorded

| item | value |
|---|---|
| model dir | `/Volumes/ext/models/qwen4-35b/` — part 1 13,386,391,840 B (sha256 `d7d93422…af11`), `ngram/…-ngram-Q8_0.gguf` 21,760,487,616 B, **part 2 absent** |
| GGUF header (part 1) | arch `qwen4exp` (SSM + MoE), 41 blocks, 4 heads, 2 KV heads, embedding 2048, file type 28 (IQ2_S), `general.license = apache-2.0` |
| model hash | `m1:9d099f7fdfe91150` — of part 1 only (the model is incomplete) |
| licence (from the card / metadata) | **Apache-2.0** (`general.license` in the GGUF metadata; roster `qwen4-35b-a3b` licence Apache-2.0) |
| host | Apple M1, 16,384 MB unified RAM, 8 cores, `iogpu.wired_limit_mb = 13824`, host fingerprint `h1:be394b0367d90825` |
| engine | llama.cpp `/opt/homebrew/bin/llama-cli`, `version: 1.2.0 (build 13368, commit 7b923e60a)` |
| load attempt | exit 1: `gguf_init_from_file: failed to open GGUF file '…-00002-of-00002.gguf' (No such file or directory)` → `failed to load GGUF split` |
| fallback attempt | `--n-gpu-layers 0 --n-cpu-moe 20 --ctx-size 1024`: same error — the tuner's fallback chain (ctx, KV quant, MoE offload, CPU-only) cannot repair a missing shard |
| ngram attempt | `ngram/…-ngram-Q8_0.gguf`: `illegal split file idx: 1 … model must be loaded with the first split` |

No speed, memory, context or quality number exists for Qwen4-35B on this host: **nothing is
claimed**.

## Troubleshooting (the failure was worked, not called a failure)

1. `find /Volumes/ext -name "*Qwen4*00002*"` → nothing; the HF download cache holds only part 1's
   lock/metadata (no part-2 lock, so it was never fetched here), and the cached repo tree lists
   only `-00001-of-00002.gguf` for every quant — the second shard is either unpublished or
   offline; the owner is asked.
2. The ngram companion: tried alone, refused (split index 1) — its first split is absent.
3. Fallback chain per the tuner: CPU-only + `--n-cpu-moe` cannot help (the loader fails before
   any placement decision: the shard file is absent).
4. Host fit for the day it arrives: part 1 alone is 12.47 GiB against `iogpu.wired_limit_mb =
   13.5 GiB`; with part 2 the weights exceed the wired limit — a full-GPU run needs the owner to
   raise `iogpu.wired_limit_mb`, else `--n-cpu-moe` CPU offload. The tuner's estimate on the
   part-1 header (12,767 MB weights + ~1.7 GB KV at ctx 4096 f16 + 256 MB) fits the 16 GB RAM.
5. **Owner asks**: (a) bring `Qwen4-35B-A3B-GSQ-RCO-IQ2_S-00002-of-00002.gguf` on the volume;
   (b) raise `iogpu.wired_limit_mb` from 13824 if a full-GPU measurement is wanted.

## Comparison (measured on the same host/engine, 2027-01-01)

| model | quant | measured speed (llama-bench `pp8`, quick, 2 reps) | coding gate | verdict |
|---|---|---|---|---|
| Qwen3.5-2B (1.28 GB) | Q4_K_M | fastest ctx 4096 flash off **180.5 tok/s** (spread 0.03); ctx 8192 flash on 179.2 tok/s (spread 0.04) — `m1:94edf98b581d2e45` | 16 tasks: overall **0.375 FAIL** (all five dimensions below threshold; 14/16 transcripts 0 steps) — T214 | gate fail; candidate |
| Qwen3.5-4B (2.61 GB) | Q4_K_M | fastest ctx 4096 flash off **87.3 tok/s** (spread 0.00); ctx 8192 flash on 85.9 tok/s (spread 0.01) — `m1:bd4d32ee56b0a65f` | subset T01/T08/T12 run: all three 0 steps (the model spent the 1024-token budget reasoning); scorer over the 16-task set from that subset: overall **0.0875 FAIL** | gate fail; candidate |
| Qwen4-35B-A3B | IQ2_S | **not measured** — part 2 missing | not run | blocked; keep candidate |

The 2B/4B numbers are the same harness, host and engine as the Qwen4 attempt (llama.cpp 1.2.0
build 13368, Apple M1, tune profiles cached in the scratch state dir; T214's numbers in
`benches/M3.5.md`). Both Qwen3.5 models are reasoning models that spent the transcript budget on
thinking; the 4B subset is a 3-task sample, not a full gate run (the scorer still divides by 16).

## Recommendation

**Keep `qwen4-35b-a3b` as `candidate`; do not adopt.** Reasons: the model is incomplete on this
host (part 2 missing — nothing can be loaded), so no speed, memory, context, licence-compliance
run, bench or gate measurement exists; the licence is Apache-2.0 (compatible), the roster entry
is `candidate` with classes language+coding — the capability question is open, not answered. The
next step is the owner bringing the second shard (and deciding on the wired limit); then the
same three runs as T214/T215 (tuner `--measure`, bench, gate) settle adopt-or-not.

## Carried

- No measurement of Qwen4-35B-A3B of any kind (speed, memory, context, quality) — blocked.
- The ngram companion is a split (index 1) and unused; its intended role (speculative decoding /
  ngram draft) is not assessed.
- The 4B gate entry is a 3-task subset scored over the 16-task set (0.0875), not a full run; the
  2B figure (0.375, full 16 tasks) is the only complete coding-gate verdict in the programme.
- `iogpu.wired_limit_mb` was not raised by this session (owner action); the host state is
  unchanged.
