# `eval/semantic/engine-floors.md` — the measured engine floor per lever (ORD-215 / T219)

The floor G3a refers to (D0364): the resident memory a semantic engine **retains after its
session has been dropped**, measured on this host. Numbers: `benches/results/engine-floors.json`
(schema `codex-engine-floors-v1`); probe: `crates/codex-index/examples/mem_probe.rs` driven by
`eval/semantic/floor_probe.sh` (one lever per process, clean baseline) and
`eval/semantic/llama_floor.sh` (llama.cpp).

Host: Apple M1 (`Macmini9,1`), 16 GB, macOS 27.3.1. Model: `bge-small-en-v1.5`
`/Volumes/ext/models/bge-small-en-v1.5/model.onnx` (133 MB), ONNX Runtime 2.0.0-rc.15; llama.cpp
`1.3.0-dev (build 1, commit f1abd29)` with `bge-small-en-v1.5-f16.gguf` (the same model), 384
dims. Measured 2027-01-01.

## ONNX Runtime session levers (in-process, one process per lever)

Each run: environment → session → one 8-token inference → RSS loaded → drop session → 2 s →
RSS after drop. Baseline RSS ≈ 14.4 MB; warm = loaded; the **floor** is the RSS after the session
is dropped (retained = floor − baseline).

| lever | mechanism / flags | warm RSS (MB) | floor after drop (MB) | retained (MB) |
|---|---|---:|---:|---:|
| `auto` | no device pinning — the shipped default device selection (CPU + CoreML NPU + CoreML GPU), 4 threads | 578.6 | **531.9** | 517.5 |
| `cpu` | CPU execution provider pinned (`with_devices(CPU…)`), 4 threads, default session options | 209.3 | **209.3** | 194.9 |
| `cpu-noarena` | CPU pinned + `CPUExecutionProvider.use_arena=0` | 209.1 | **209.0** | 194.7 |
| `cpu-threads1` | CPU pinned + `intra_op` threads = 1 | 209.1 | **209.2** | 194.8 |
| `cpu-threads1-nospin` | CPU pinned + 1 thread + `session.intra_op.allow_spinning=0` | 209.3 | **209.3** | 194.9 |
| `cpu-noarena-threads1-nospin` | CPU pinned + arena off + 1 thread + spinning off | 209.2 | **209.3** | 194.8 |

**Reading**: the floor is set by the execution-provider choice alone — pinning CPU drops the
retained memory from 531.9 MB to ~209 MB (−61 %, −323 MB) and is also the documented posture
(CPU execution provider, M3-DoR D1 / §30.5). Arena off, one thread and spin-wait off change
nothing beyond noise (209.0–209.3 MB): the memory is the ORT CPU allocator's retained pool, not
the arena or the thread pool. **Adopted lever: CPU-only pinning** (`OrtConfig.cpu_only`, default
`true`); arena off / threads=1 / spin off are rejected as floor levers and not exposed.

## llama.cpp embeddings (separate process)

`llama-server --embeddings -m bge-small-en-v1.5-f16.gguf -c 512 -b 512 -ub 512 -ngl 99 -t 4`:
warm 174.2 MB, 176.9 MB after one embedding (384 dims), **0 MB after stop — the process
exits** and its resident memory is the OS's again. The mechanism is the process boundary: an
idle timeout that stops the server returns the whole footprint.

## Sidecar-with-idle-exit (ORT in a child process that exits after the idle window)

Not measured — an option recorded in D0364, not required by ORD-215. It would reach the same
0 MB post-exit floor as llama.cpp by moving the ORT session out of the parent process.

## What G3a uses

G3a's floor is the **CPU-pinned ORT session floor: 209.3 MB** (`cpu` lever; the adopted
configuration). G3a threshold = floor + 64 MiB = **273.3 MB** (in MiB: 209.26 + 64). The
unpinned default (531.9 MB) is not the floor any more: the embedder no longer uses it.
