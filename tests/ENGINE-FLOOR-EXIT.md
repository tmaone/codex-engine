# ENGINE-FLOOR-EXIT — T219 (ORD-215) — exit

Date: 2027-01-02 · Order: ORD-215 (T219) · Record: D0365 · Results:
`docs/implementation/plans/ENGINE-FLOOR-RESULTS.md` · Gate: `eval/semantic/GATE.md` (dated
section) · Floors: `eval/semantic/engine-floors.md`, `benches/results/engine-floors.json` ·
Bench: `benches/M3.md` (re-baseline run) · Probe: `crates/codex-index/examples/mem_probe.rs`,
`eval/semantic/floor_probe.sh`, `eval/semantic/llama_floor.sh`.

## Acceptance (ORD-215) — Table A

| # | Criterion | Verdict | Evidence |
|---|---|---|---|
| 1 | dated re-baseline section in `eval/semantic/GATE.md` with G3a and G3b, G1/G2 untouched | **PASS** | `GATE.md` "Re-baseline 2027-01-01 (D0364)": G3a ≤ measured floor + 64 MiB, G3b ≥ 60 % of warm released; G1/G2 table unchanged, T145 miss unchanged |
| 2 | engine-floor table with a number per lever ("not measured" where not) | **PASS** | `engine-floors.md` + `engine-floors.json`: ORT auto 531.9, cpu 209.3, cpu-noarena 209.0, cpu-threads1 209.2, cpu-threads1-nospin 209.3, cpu-noarena-threads1-nospin 209.3 MB; llama.cpp 174.2 warm → 0 after stop; sidecar-with-idle-exit **not measured** (option) |
| 3 | G3a and G3b verdicts from the one re-measured run, thresholds pre-stated | **PASS** | thresholds in GATE.md before the run; idle run (`m3-semantic-idle-rss-rebaseline.json`): warm 267.4, idle 267.3, unload at 302 s → **G3a PASS** (≤ 273.3 MB, margin 6.0 MB), **G3b FAIL** (0.02 % released < 60 %); recorded as a miss, no threshold changed. G1 +21.66 pp PASS, G2 9.20 ms PASS (`m3-semantic-eval-rebaseline.json`) |
| 4 | a lever adopted or rejected with the reason; tests for an adopted option | **PASS** | **adopted CPU-only EP pinning** (`OrtConfig.cpu_only` default true, `with_devices(CPU…)`) — floor −323 MB; test `ort_default_config_pins_the_cpu_execution_provider` (t142), passes. Arena off / threads=1 / spin off rejected (209.0–209.3 MB, no floor change). Sidecar option recorded, not built |
| 5 | fmt/clippy/tests green; exit doc; record D0365; ACK/RESULT; commit + push `main` | **PASS (push pending)** | fmt ✓, clippy ✓, tests ✓ (see commit), docs build ✓; record `D0365-t219-engine-floors.md`; dispatch ACK/RESULT; commit on `main`; push refused by the remote-write guard — owner action |

## Table B — carried

| item | state | reason |
|---|---|---|
| sidecar-with-idle-exit (ORT child process) | not measured / not built | option, not required by ORD-215; llama.cpp's 0 MB after stop demonstrates the process-boundary property |
| G3b under CPU pinning | **FAIL** (0.02 % released) | ORT CPU allocator retains the pool in-process; recorded miss, thresholds unchanged |
| llama.cpp floor at other quantisations / models | not measured | bge-small-en-v1.5-f16 (the same model as the ONNX sidecar) is the comparable probe |
| warm latency under unpinned devices | recorded from T145 (20.91 ms) | not re-run (the lever changed the session) |
