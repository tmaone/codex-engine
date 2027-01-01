---
id: "D364"
type: "dec"
title: "G3 re-baselined: idle RSS is judged against the engine's measured floor — two clauses (floor + 64 MiB; unload releases >= 60 % of warm), stated before re-measuring"
status: "agreed"
defined_in: "M3-DoR §4 (exit criteria: idle RSS); §30.6 idle unload; eval/semantic/GATE.md (the pre-stated gate, G3)"
reason: "T145 (ORD-179) G3 miss: 223.8 MB idle vs 60 MB, while the unload released 409.5 MB (64.7 % of warm 633.3 MB); ORT's retained state measures ~209 MB (bare CPU session 208.7 -> 209.3 MB after drop; second session +4 MB) — the 60 MB budget was below the runtime floor (eval/semantic/ort-rss-probe.md)"
refs: ["D326", "30.6", "25.8"]
---

**The miss stands recorded.** T145 measured idle RSS 223.8 MB against the pre-stated 60 MB
threshold: G1 PASS (+21.66 pp recall@5), G2 PASS (20.9 ms p50 warm), **G3 FAIL**. Nothing in
`benches/M3.md`, `benches/results/m3-semantic-idle-rss.json` or `tests/M3-EXIT.md` is edited by
this decision; the history keeps the miss with its number.

## What the measurement showed

- The idle unload **works**: warm 633.3 MB → 223.8 MB after the 300 s window fired
  (`loaded=false, loads=1, unloads=1, idle_unloads=1, observed_unload=true`) — **409.5 MB
  released, 64.7 % of warm**.
- What remains is the **runtime's floor**: a bare ONNX Runtime CPU session measures 14.5 →
  208.7 MB loaded → **209.3 MB after the session is dropped** (`eval/semantic/ort-rss-probe.md`);
  a second session adds only ~4 MB. The 223.8 MB idle = that ~209 MB floor + the index and heap
  (~15 MB).
- Therefore the 60 MB budget was **below the floor of the engine we use**, and assumed a library
  that returns memory it deliberately retains (arena, thread pool). 60 MB is reachable only
  across a process boundary (a sidecar that exits on idle), not inside one process.

## Decision — G3 re-baselined (stated before re-measuring)

G3 becomes two clauses, both checked on the same run:

- **G3a**: idle RSS after the unload **≤ the engine's measured floor + 64 MiB** — the floor is a
  measured fact per engine and recorded in the engine profile (`eval/semantic/engine-floors.md`),
  never guessed;
- **G3b**: the idle unload **releases ≥ 60 % of warm RSS** — the floor-independent check that the
  mechanism does its job (measured 64.7 %).

The intent of the gate is unchanged: when idle, the embedder's heavy state is gone. G3b tests the
mechanism; G3a bounds what remains at the engine's own floor plus a margin.

## Consequences

- `eval/semantic/GATE.md` gets a dated **Re-baseline 2027-01-01 (D0364)** section with the two
  clauses and the reason; the re-measuring run (ORD-215) follows it.
- **The engine posture**: ONNX Runtime stays the default embedder/reranker engine (established,
  feature-rich: execution providers, int8, dynamic shapes, thread control, ONNX exports for the
  models we evaluate; the same on Linux and Darwin); **llama.cpp** is the second engine (GGUF
  models, Metal, already the LLM engine); **MLX** optional on Darwin. The tuner (ORD-209) picks
  the engine per host/model and records its floor.
- **Memory levers to measure, not assume** (ORD-215): ORT `enable_cpu_mem_arena=false`, a
  single intra-op thread / no spin, and the sidecar-with-idle-exit variant; whichever lowers the
  floor is adopted; the 60 MB figure is retired as a target for an in-process engine.
- **Semantics first**: the vector quality is the first-order objective (E3a/E3b, ORD-212/214);
  the idle-RSS gate bounds the memory side and must not push the model choice down.
