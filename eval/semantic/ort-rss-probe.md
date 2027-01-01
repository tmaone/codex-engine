# `eval/semantic/ort-rss-probe.md` — why G3 misses (the ONNX Runtime memory probe, T145)

Evidence for the G3 miss recorded in `tests/M3-EXIT.md` and `docs/implementation/plans/M3-RESULTS.md`.
Measured 2027-01-01 on the reference host (Apple M1, 16 GB, macOS 27.3.1), bge-small-en-v1.5
`onnx/model.onnx` (133 MB, sha `828e1496…`), ort 2.0.0-rc.15, release build; RSS read with
`ps -o rss= -p <pid>`.

**The idle-RSS gate** (GATE.md): ≤ 60 MB after the embedder has idle-unloaded. The harness run
(`benches/results/m3-semantic-idle-rss.json`) measured **223.8 MB** after the 300 s unload was
observed (warm 633.3 MB, loads 1, unloads 1, 302 s). The probes below locate the remainder.

## Probe 1 — `OrtEmbedder` (the tier's own runtime, as shipped)

A scratch example calling `OrtEmbedder::from_env()` (removed after the probe; ort default device
selection, which is `CPU + CoreML NPU + CoreML GPU` on this host):

| step | RSS |
|---|---:|
| baseline | 5.6 MB |
| runtime created (no embed yet) | 6.0 MB |
| after the first embed (session built, 133 MB model) | **578.8 MB** |
| after 4 embeds | 578.8 MB |
| after `runtime.unload()` (session dropped; loaded=false, unloads=1) | **532.1 MB** |
| 2 s after the unload | 532.1 MB |
| after `drop(runtime)` + 2 s | 532.1 MB |

`unload()` drops the `Session` and the state says `loaded=false`, but the memory is not returned to
the OS: −46.7 MB of the +573 MB.

## Probe 2 — a bare ort session, CPU-only device selection, arena off, three sessions in a row

`Session::builder(env).with_intra_threads(4).with_devices(cpu_devices, [CPUExecutionProvider.use_arena=0])`,
one 8-token inference, then the session dropped:

| session | baseline | loaded | after run | after drop + 2 s |
|---|---:|---:|---:|---:|
| #1 | 14.5 MB | 208.7 MB | 209.4 MB | **209.3 MB** |
| #2 | 209.3 MB | 213.1 MB | 213.3 MB | 213.2 MB |
| #3 | 213.2 MB | 213.6 MB | 213.8 MB | 213.7 MB |

- CPU-only + arena off: ~194 MB retained after the session is dropped (vs ~573 MB with the default
  EP selection and arena on — the CoreML NPU/GPU devices are part of the default `env.devices()`).
- Session #2 adds only ~4 MB → the memory is a **process-wide retained pool**, not a per-session
  leak: it is reused by the next session, and it is never handed back to the OS while the process
  lives.
- `env.devices()` on this host: `["CPUExecutionProvider:CPU", "CoreMLExecutionProvider:NPU", "CoreMLExecutionProvider:GPU"]`.

## What this means

- The gate's miss (223.8 MB > 60 MB) is caused by ONNX Runtime retaining the session's memory in
  the process after the session is dropped — not by the tier's own structures (vector index
  mmap ≤ 10.2 MB, sidecar 1.5 MB in heap, the harness's 3,539 corpus strings ≈ 20 MB).
- Two separate findings for a follow-up order in `crates/codex-models` (outside ORD-179's scope):
  1. **the embedder does not pin the CPU EP** — `env.devices()` offers CoreML NPU/GPU and the
     session's default device list includes them, while M3-DoR D1 / §30.5 say CPU execution
     provider; pinning CPU-only (`with_devices(CPU…)` + `CPU::default().with_arena_allocator(false)`)
     cut the loaded session from ~573 MB to ~209 MB on this host;
  2. **`unload()` cannot return memory to the OS** with this ort build (the ORT pool is retained
     for the process lifetime). An idle RSS of ≤ 60 MB after an embedder has ever loaded needs
     either an unload that releases the ORT pool (not exposed by ort 2.0.0-rc.15) or the embedder
     in a short-lived worker that is stopped when idle.
