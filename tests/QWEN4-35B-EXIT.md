# QWEN4-35B-EXIT — T215 (ORD-211) Qwen4-35B-A3B assessment — exit

Date: 2027-01-01 · Order: ORD-211 · Record: D360 · Results:
`docs/implementation/plans/QWEN4-35B-RESULTS.md` · Notes: `models/qwen4-35b/NOTES.md`.

## Acceptance (ORD-211) — Table A

| # | Criterion | Verdict | Evidence |
|---|---|---|---|
| 1 | run the model on this host (llama.cpp; `--n-cpu-moe` / `--fit`; ask the owner to raise `iogpu.wired_limit_mb` from 13824 if the probe needs it) | **BLOCKED — cannot load** | `Qwen4-35B-A3B-GSQ-RCO-IQ2_S-00001-of-00002.gguf` is split 1 of 2; part 2 is absent (`find /Volumes/ext -name "*Qwen4*00002*"` → nothing; HF cache has only part 1's lock). llama.cpp exit 1: `gguf_init_from_file: failed to open … 00002-of-00002.gguf (No such file or directory)`; fallback `--n-gpu-layers 0 --n-cpu-moe 20 --ctx-size 1024` fails identically; the ngram companion alone is refused (`illegal split file idx: 1`) |
| 2 | measure prompt/gen speed, memory, context, quality on our tasks | **NOT MEASURED** | nothing loadable → no number exists; nothing claimed. Comparison measured instead: Qwen3.5-2B 180.5 tok/s ctx 4096 / 179.2 ctx 8192, gate 0.375 FAIL (T214); Qwen3.5-4B 87.3 tok/s ctx 4096 / 85.9 ctx 8192, gate subset 0.0875 FAIL |
| 3 | numbers recorded with host + model hash + flags | **BLOCKED (inventory + flags recorded)** | host `h1:be394b0367d90825` (Apple M1, 16 GB unified, `iogpu.wired_limit_mb = 13824`), engine llama.cpp 1.2.0 build 13368, part-1 hash `m1:9d099f7fdfe91150`, header (qwen4exp, 41 blocks, 4/2 heads, embd 2048, file type 28 = IQ2_S), every attempted flag list in `QWEN4-35B-RESULTS.md` §What was recorded |
| 4 | the adopt/not recommendation with reasons | **PASS** | keep `qwen4-35b-a3b` as `candidate`; do not adopt — weights incomplete, no measurement of any kind, licence Apache-2.0 (compatible), capability question open; unblock: owner brings part 2 (+ wired limit decision), then tuner `--measure`, bench, gate |
| 5 | the licence recorded from the card | **PASS** | `general.license = apache-2.0` in the GGUF metadata; roster `qwen4-35b-a3b` licence Apache-2.0 |
| 6 | "a failed run is troubleshot with the tuner's fallback chain before it is called a failure" | **PASS** | troubleshooting recorded: searched the volume for part 2, checked the HF download cache and repo tree, tried the ngram companion alone, tried CPU-only + `--n-cpu-moe` fallback; root cause is a missing file, not memory or flags; owner asks written |
| 7 | fmt / clippy / tests green; exit doc; record D0360; ACK/RESULT; commit + push `main` | **PASS** | fmt clean (exit 0); clippy clean (exit 0); suite 251 rows, 1511 passed, 0 failed, 3 ignored; docs 936 records, 1 unknown id (pre-existing Q01); this doc; D360; ACK/RESULT in `dispatch/ORD-211-T215-qwen4-35b-assessment.md`; commit on `main`; push pending to the user |

## Table B — carried / blocked on the owner

| item | state | reason |
|---|---|---|
| Qwen4-35B-A3B speed / memory / context / quality | blocked | part 2 (`…-00002-of-00002.gguf`) absent; also absent from the cached HF repo tree |
| ngram companion | blocked, unused | itself split index 1; first split absent |
| `iogpu.wired_limit_mb` | unchanged (13824) | owner action; needed for a full-GPU run once the weights are complete |
| owner asks | open | (a) bring part 2 on the volume; (b) raise the wired limit if a full-GPU measurement is wanted |
| Qwen3.5-4B gate | 3-task subset only (0.0875 over 16) | full 16-task run not done here; the 2B (0.375) is the only complete gate verdict |
