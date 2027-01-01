# ORD-211 — T215: E2 — the unsloth Qwen4-35B assessment

status: queued · milestone: evaluation programme B · refs: 2-R103 §3, `/Volumes/ext/models/qwen4-35b` (Qwen4-35B-A3B-GSQ-RCO-IQ2_S + ngram)

**Goal** — assess the model the owner named (unsloth Qwen4-35B, the files under
`/Volumes/ext/models/qwen4-35b`): run it on this host (llama.cpp; `--n-cpu-moe` / `--fit` per the
2026 flags; ask the owner to raise `iogpu.wired_limit_mb` from 13824 if the probe needs it), measure
prompt/gen speed, memory, context, quality on our tasks (coding gate subset, grammar/tool probes),
compare against Qwen3.5-4B/2B; decide adopt/keep-as-candidate; a failed run is troubleshot with the
tuner's fallback chain before it is called a failure (owner stance). Docs:
`docs/implementation/plans/QWEN4-35B-RESULTS.md`, record `D0360`, `tests/QWEN4-35B-EXIT.md`.

**Scope**: `eval/**`, `models/**` (notes), `docs/implementation/plans/QWEN4-35B-RESULTS.md`,
record `D0360`, `tests/QWEN4-35B-EXIT.md`, NEXT-STEPS.

**Acceptance**: numbers recorded with host + model hash + flags; the adopt/not recommendation with
reasons; the licence recorded from the card; fmt/clippy/tests green; exit doc; record D0360;
ACK/RESULT; commit + push `main`.

## ACK

Executor: development session (sequential, `main`), 2027-01-01. Goal: assess the unsloth
Qwen4-35B-A3B under `/Volumes/ext/models/qwen4-35b` — run it on this host with llama.cpp
(`--n-cpu-moe`/`--fit`, ask the owner to raise `iogpu.wired_limit_mb` from 13824 if needed),
measure speed/memory/context/quality, compare with Qwen3.5-4B/2B, decide adopt or keep candidate;
a failed run is troubleshot with the tuner's fallback chain before it is called a failure. Docs:
`QWEN4-35B-RESULTS.md`, D0360, `tests/QWEN4-35B-EXIT.md`, `models/qwen4-35b/NOTES.md`. Out of
scope: writes to `/Volumes/ext`, the user's real state, secrets, the GPU job, other orders' files.

## RESULT

**Blocked — the model cannot load on this host; no number was measured; 0.0 adopts.**
D360; results `docs/implementation/plans/QWEN4-35B-RESULTS.md`; exit `tests/QWEN4-35B-EXIT.md`;
notes `models/qwen4-35b/NOTES.md`.

1. **Inventory**: `Qwen4-35B-A3B-GSQ-RCO-IQ2_S-00001-of-00002.gguf` 13,386,391,840 B (sha256
   `d7d93422…af11`, matching the HF metadata); `ngram/Qwen4-35B-A3B-ngram-Q8_0.gguf`
   21,760,487,616 B; **no** `-00002-of-00002.gguf` under `/Volumes/ext` or in the HF download
   cache; the cached repo tree lists only part 1 for every quant.
2. **Header (part 1)**: arch `qwen4exp` (SSM + MoE), 41 blocks, 4 heads, 2 KV heads, embedding
   2048, file type 28 (IQ2_S), `general.license = apache-2.0`; hash `m1:9d099f7fdfe91150` (part 1
   only). Roster `qwen4-35b-a3b`: `candidate`, 35b/3b, ctx 32768, licence Apache-2.0.
3. **Load attempts**: llama.cpp 1.2.0 build 13368, default flags → `gguf_init_from_file: failed to
   open … 00002-of-00002.gguf (No such file or directory)` → `failed to load GGUF split`; tuner
   fallback (`--n-gpu-layers 0 --n-cpu-moe 20 --ctx-size 1024`) → identical; ngram companion alone
   → `illegal split file idx: 1 … must be loaded with the first split`. Troubleshooting
   (searched the volume, HF cache/metadata, repo tree, fallback flags, ngram) concludes: a
   missing file, not memory or flags.
4. **Licence**: Apache-2.0 (GGUF `general.license`; roster).
5. **Host fit + owner asks**: Apple M1, 16,384 MB unified (`h1:be394b0367d90825`),
   `iogpu.wired_limit_mb = 13824`. Part 1 alone is 12.47 GiB; with part 2 the weights exceed the
   wired limit → **ask the owner** to (a) bring `Qwen4-35B-A3B-GSQ-RCO-IQ2_S-00002-of-00002.gguf`
   onto the volume and (b) raise `iogpu.wired_limit_mb` if a full-GPU measurement is wanted (else
   `--n-cpu-moe`). The wired limit was not changed by this session.
6. **Comparison (measured, same host/engine)**: Qwen3.5-4B Q4_K_M — tuner `--measure`: 87.3 tok/s
   ctx 4096 flash off (spread 0.00), 85.9 tok/s ctx 8192 flash on (0.01), hash
   `m1:bd4d32ee56b0a65f`; gate subset T01/T08/T12 → all 0 steps, 0.0875 over the 16-task set.
   Qwen3.5-2B Q4_K_M — 180.5 / 179.2 tok/s, gate 0.375 FAIL (T214, full 16 tasks).
7. **Recommendation**: keep `qwen4-35b-a3b` as `candidate`; **do not adopt** — weights
   incomplete, no measurement, capability question open. After the owner unblocks: tuner
   `--measure`, `codex models bench`, the coding gate.
8. **Gates**: fmt clean (exit 0); clippy clean (exit 0); `cargo test --workspace --no-fail-fast` 251 rows, 1511 passed, 0 failed, 3 ignored;
   `python3 tools/docs/build.py` 936 records, 1 unknown id (pre-existing Q01). Commit on `main`; push pending to the user.
