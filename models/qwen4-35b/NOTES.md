# Qwen4-35B-A3B (unsloth, `/Volumes/ext/models/qwen4-35b`) — assessment notes (T215 / ORD-211, 2027-01-01)

Status: **blocked on this host — the model's second shard is missing.** No speed, memory,
context or quality number was measured; nothing is claimed.

## Inventory (as found on 2027-01-01)

| path | size | what |
|---|---:|---|
| `Qwen4-35B-A3B-GSQ-RCO-IQ2_S-00001-of-00002.gguf` | 13,386,391,840 B (12.47 GiB) | split **1 of 2** of the IQ2_S quant (the HF metadata for it matches: `lfs_size` 13386391840, sha256 `d7d93422…af11`) |
| `ngram/Qwen4-35B-A3B-ngram-Q8_0.gguf` | 21,760,487,616 B | an **ngram companion**, itself split **index 1** (llama.cpp: `illegal split file idx: 1 … model must be loaded with the first split`) — its first split is absent too |
| `.cache/huggingface/…` | — | HF cache: only part 1's download metadata/lock; no part-2 lock or metadata; the cached repo tree lists only `-00001-of-00002.gguf` for every quant |

No part-2 file exists under `/Volumes/ext` (`find /Volumes/ext -name "*Qwen4*00002*"` → nothing).

## GGUF header (from part 1, read-only; `codex models tune qwen4-35b-a3b --model-file … --quick` with no engine)

arch `qwen4exp` (hybrid SSM + MoE: `qwen4exp.ssm.*`, `qwen4exp.expert_count/used_count` keys in the
header), 41 blocks, 4 heads, 2 KV heads, embedding 2048, `general.license = apache-2.0`, file type
28 (IQ2_S; outside the tuner's quant table → `file_type_28`), part-1 file size 13,386,391,840 B,
file hash `m1:9d099f7fdfe91150` (of part 1 — **not** a hash of the model).
Roster: `qwen4-35b-a3b`, state `candidate`, family qwen4, 35b total / 3b active, context 32768,
licence Apache-2.0, classes language+coding, roles llm.parse/llm.companion/classify/code/terminal.

## Load attempts (llama.cpp `/opt/homebrew/bin/llama-cli`, `version: 1.2.0 (build 13368, commit 7b923e60a)`)

| attempt | flags | outcome |
|---|---|---|
| 1 | `--ctx-size 4096 --n-gpu-layers 99 --flash-attn on --single-turn` | exit 1: `gguf_init_from_file: failed to open GGUF file '…/Qwen4-35B-A3B-GSQ-RCO-IQ2_S-00002-of-00002.gguf' (No such file or directory)` → `llama_model_loader: failed to load GGUF split from …00002-of-00002.gguf` |
| 2 | fallback: `--n-gpu-layers 0 --n-cpu-moe 20 --ctx-size 1024` (tuner fallback chain: CPU + MoE offload) | exit 1, identical missing-split error |
| 3 | `ngram/Qwen4-35B-A3B-ngram-Q8_0.gguf` alone | exit 1: `illegal split file idx: 1 … model must be loaded with the first split` |

Troubleshooting conclusion: the failure is a missing file (`…-00002-of-00002.gguf`), not a memory
or flag problem; the tuner's fallback chain (ctx, KV quant, MoE offload, CPU-only) cannot repair
an absent shard. The ngram companion is equally incomplete.

## Host fit (for when the shard arrives)

Apple M1, 16,384 MB RAM, unified; `iogpu.wired_limit_mb = 13824` (13.5 GiB). Part 1 alone is
12.47 GiB; with part 2 the weights exceed the wired limit, so a full-GPU run would need the owner
to raise `iogpu.wired_limit_mb` (asked — see the results doc) and/or `--n-cpu-moe` CPU offload.
The tuner's feasibility estimate on the part-1 header alone (weights 12767 MB + 1.7 GB KV at ctx
4096 f16 + 256 MB) already sits inside the 16 GB RAM budget only with CPU offload of the experts.

## To unblock

1. Bring `Qwen4-35B-A3B-GSQ-RCO-IQ2_S-00002-of-00002.gguf` onto the volume (the HF repo listing
   cached here shows only part 1 — check with the owner whether the second shard was never
   published or only never downloaded).
2. Raise `iogpu.wired_limit_mb` from 13824 (owner) if a full-GPU measurement is wanted; else the
   measurement uses `--n-cpu-moe`.
3. Then: tuner `--measure` (`llama-bench --bench --quick`), `codex models bench`, the coding-gate
   subset.
