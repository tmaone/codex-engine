# ENGINE-FLOOR results — T219 (ORD-215): engine floors and the G3 re-baseline measurement

Status: measured 2027-01-02 · Order: ORD-215 (T219) · Record: D0365 · Exit:
`tests/ENGINE-FLOOR-EXIT.md` · Decision re-baselining G3: D0364 · Gate: `eval/semantic/GATE.md`
(dated section "Re-baseline 2027-01-01 (D0364)") · Floors: `eval/semantic/engine-floors.md` +
`benches/results/engine-floors.json` · Bench: `benches/M3.md` § "Re-baseline run".

## 1. The dated re-baseline (in `eval/semantic/GATE.md`)

Written before the run: **G3a** — idle RSS after the unload ≤ the engine's measured floor + 64
MiB (floor measured per engine and lever, never guessed); **G3b** — the idle unload releases
≥ 60 % of warm RSS. G1, G2, the subset, the corpus, the metrics and the recorded T145 miss
(223.8 MB vs 60 MB) are untouched.

## 2. Engine floors measured (host Apple M1 `Macmini9,1`, 16 GB; ORT 2.0.0-rc.15; bge-small-en-v1.5 onnx
133 MB; one lever per process via `crates/codex-index/examples/mem_probe.rs` /
`eval/semantic/floor_probe.sh`; llama.cpp via `eval/semantic/llama_floor.sh`)

| lever | mechanism / flags | warm RSS MB | floor after drop MB | retained MB |
|---|---|---:|---:|---:|
| `auto` | no device pinning (CPU + CoreML NPU + CoreML GPU), 4 threads — the session as shipped before this order | 578.6 | 531.9 | 517.5 |
| `cpu` | CPU execution provider pinned (`with_devices(CPU…)`) | 209.3 | **209.3** | 194.9 |
| `cpu-noarena` | CPU pinned + `CPUExecutionProvider.use_arena=0` | 209.1 | 209.0 | 194.7 |
| `cpu-threads1` | CPU pinned + `intra_op` threads = 1 | 209.1 | 209.2 | 194.8 |
| `cpu-threads1-nospin` | CPU pinned + 1 thread + `session.intra_op.allow_spinning=0` | 209.3 | 209.3 | 194.9 |
| `cpu-noarena-threads1-nospin` | CPU pinned + arena off + 1 thread + spinning off | 209.2 | 209.3 | 194.8 |
| llama.cpp `--embeddings` | separate `llama-server` process, `bge-small-en-v1.5-f16.gguf`, `-c 512 -ngl 99 -t 4` | 174.2 (176.9 after an embed, 384 dims) | **0** (process stops) | 0 |
| sidecar-with-idle-exit (ORT in a child that exits) | option recorded in D0364 | — | **not measured** (option, not required) | — |

Read: the floor is the execution-provider choice alone: CPU pinning cuts the retained memory
from 531.9 MB to ~209 MB (−61 %); arena off, one thread and spin-wait off do not move the floor
beyond noise (209.0–209.3 MB). llama.cpp's floor is zero on exit because the engine is a
process.

## 3. Lever decision

**Adopted — CPU-only execution provider**, as the embedder's session option:
`OrtConfig.cpu_only` (default `true`; `OrtEmbedder::ensure_loaded` filters `env.devices()` to
`DeviceType::CPU` and calls `SessionBuilder::with_devices`). It clearly lowers the floor
(−323 MB, −61 %) and is the documented posture (M3-DoR D1 / §30.5 CPU execution provider). Test:
`crates/codex-models/tests/t142.rs::ort_default_config_pins_the_cpu_execution_provider`
(default config pins CPU; a CPU-pinned session loads and embeds with the real model when
present, 384 dims, unit L2). **Rejected as floor levers**: `use_arena=0`, `intra_op` threads=1,
`allow_spinning=0` (no floor change: 209.0–209.3 MB) — not exposed. The sidecar-with-idle-exit
design is recorded as an option, not built.

## 4. The re-measured run (thresholds pre-stated in GATE.md)

Scored run (`benches/results/m3-semantic-eval-rebaseline.json`, same frozen 218-query subset,
CPU-pinned session): G1 hybrid recall@5 − BM25 recall@5 **+21.66 pp** PASS (≥ 10); G2 hybrid warm
p50 **9.20 ms** PASS (≤ 90; was 20.91 ms with auto devices); cold 128.4 ms.
Idle run (`benches/results/m3-semantic-idle-rss-rebaseline.json`): warm **267.4 MB** (loaded),
the 300 s idle rule fired at 302 s (`loaded=false`, `loads=1`, `unloads=1`, `idle_unloads=1`),
idle **267.3 MB**. (The harness's own `gate.g3_idle_rss_mb` block in that JSON still prints the
retired 60 MB T145 check — `threshold 60, measured 267.3, pass false`; the G3a/G3b verdicts of
the re-baseline are the two rows below, from the same run's numbers and the pre-stated GATE.md
thresholds.)

| gate | threshold | measured | verdict |
|---|---|---:|---|
| G3a idle RSS ≤ floor + 64 MiB | 209.3 + 64 = 273.3 MB | 267.3 MB (margin 6.0 MB) | **PASS** |
| G3b unload releases ≥ 60 % of warm | ≥ 160.4 MB | 0.06 MB = 0.02 % | **FAIL** |

**The re-baselined gate FAILS on G3b, recorded as a miss with the number; no threshold was
changed.** Why: with the CPU EP the ORT allocator's retained pool *is* the session memory
(loaded ≈ dropped ≈ 209 MB), so an in-process unload releases nothing measurable; in T145 the
unpinned session released 64.7 % (the CoreML EPS' 409 MB) but sat on a 531.9 MB floor and cost
20.9 ms p50. A ≥ 60 % release with a low floor is a process-boundary property: the llama.cpp
embedding server measured 174.2 → 176.9 MB while serving → 0 MB after stop. The sidecar-with-
idle-exit variant (ORT child process that exits on idle) is the recorded path to the same
property for the ORT engine; it was not built here (option, not required).

## 5. Delivered

`eval/semantic/GATE.md` (dated re-baseline section), `eval/semantic/engine-floors.md`,
`benches/results/engine-floors.json`, `benches/M3.md` (re-baseline run), this results doc, record
D0365, `tests/ENGINE-FLOOR-EXIT.md`, dispatch ACK/RESULT, NEXT-STEPS;
`crates/codex-index/examples/mem_probe.rs`, `eval/semantic/floor_probe.sh`,
`eval/semantic/llama_floor.sh`, `eval/semantic/run.sh` (CODEX_M3_OUT override so the T145 raw
files are preserved), `crates/codex-models/src/ort_embedder.rs` (cpu_only lever + test),
`crates/codex-index/Cargo.toml` (ort dev-dependency for the probe).
