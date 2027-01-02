---
id: "D365"
type: "dec"
title: "T219 (ORD-215) — engine floors measured per lever and the G3 re-baseline run: CPU-only EP pinning adopted (floor 531.9 → 209.3 MB, warm p50 20.9 → 9.2 ms); re-baselined gate G3a PASS (267.3 ≤ 209.3 + 64 MiB), G3b FAIL (0.02 % released) — recorded miss, no threshold change"
status: "agreed"
defined_in: "ORD-215 (T219); D0364 (G3 re-baseline); eval/semantic/GATE.md; ORD-179 (T145); ORD-209"
reason: "ORD-215 (T219) delivered: GATE.md dated section (G3a/G3b), engine floors per lever (bench/results/engine-floors.json), CPU-pin lever adopted in OrtConfig with test, re-measured idle run and scored run with pre-stated thresholds; G3b FAIL recorded with the number; docs/implementation/plans/ENGINE-FLOOR-RESULTS.md; tests/ENGINE-FLOOR-EXIT.md"
refs: ["D364", "D326", "D270"]
---

T219 (ORD-215) — engine floors and the G3 re-baseline measurement.

1. **Re-baseline stated before the run** (`eval/semantic/GATE.md`, "Re-baseline 2027-01-01
   (D0364)"): G3a idle RSS ≤ measured engine floor + 64 MiB; G3b the idle unload releases ≥ 60 %
   of warm RSS; G1/G2 and the T145 miss (223.8 MB vs 60 MB) unchanged.
2. **Floors per lever** (`eval/semantic/engine-floors.md`, `benches/results/engine-floors.json`,
   `mem_probe.rs` one lever per process; host Apple M1 16 GB, ORT 2.0.0-rc.15, bge-small onnx):
   `auto` (CPU+CoreML NPU/GPU) loaded 578.6 → after drop **531.9 MB**; `cpu` 209.3 → **209.3 MB**;
   `cpu-noarena` 209.0; `cpu-threads1` 209.2; `cpu-threads1-nospin` 209.3;
   `cpu-noarena-threads1-nospin` 209.3. The floor is the EP choice alone. llama.cpp
   `--embeddings` (bge-small-en-v1.5-f16): 174.2 → 176.9 while serving → **0 MB after stop**
   (separate process). Sidecar-with-idle-exit: not measured (option).
3. **Lever adopted**: CPU-only EP pinning — `OrtConfig.cpu_only`, default `true`, session built
   with `with_devices(CPU devices)`; test
   `ort_default_config_pins_the_cpu_execution_provider` (t142). Rejected as floor levers: arena
   off, 1 thread, spinning off (no floor change).
4. **Re-measured run** (CPU-pinned): scored — G1 +21.66 pp PASS, G2 p50 **9.20 ms** PASS (was
   20.91), cold 128.4 ms (`m3-semantic-eval-rebaseline.json`). Idle — warm 267.4 MB, unload at
   302 s (loads 1 / unloads 1 / idle_unloads 1, loaded=false), idle **267.3 MB**
   (`m3-semantic-idle-rss-rebaseline.json`): **G3a PASS** (≤ 273.3 MB, margin 6.0 MB), **G3b
   FAIL** (0.06 MB released = 0.02 % < 60 %). The re-baselined gate FAILS on G3b — recorded as a
   miss, no threshold changed.
5. **Why** — the CPU-pinned ORT allocator's retained pool is the session memory (loaded ≈
   dropped ≈ 209 MB), so an in-process unload releases nothing; T145's unpinned session passed
   G3b (64.7 %) only because 409 MB of CoreML memory was released on top of a 531.9 MB floor.
   ≥ 60 % release with a low floor is a process-boundary property (llama.cpp server 0 MB after
   stop; sidecar-with-idle-exit = the ORT option, not built).
6. **T145 raw files preserved** (`run.sh` got `CODEX_M3_OUT`; re-baseline written to the
   `*-rebaseline.json` files).
