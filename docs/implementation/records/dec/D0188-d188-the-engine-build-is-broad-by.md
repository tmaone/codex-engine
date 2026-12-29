---
id: "D188"
type: "dec"
title: "D188 — the engine build is broad by default; every knob is measured, not assumed (owner, 2"
status: "agreed"
defined_in: "§S.3"
status_cell: "agreed"
refs: ["30.7", "E.1", "T.11", "T.2"]
---

**D188 — the engine build is broad by default; every knob is measured, not assumed** (owner,
2026-12-24, round 21). The pinned `llama-cpp-2` build enables the useful surface rather than the
minimal set: `metal`, `common`, `llguidance`, `sampler`, `openmp`,
`dynamic-backends` (one binary across hosts), with `vulkan`/`mkl`/`opencl` only where a host
needs them; and the runtime knobs are swept and recorded: flash attention, KV quantisation
(`type_k`/`type_v`), KV/prefix reuse across turns, `n_batch`/`n_ubatch`, threads, mmap/mlock.
A knob that degrades quality or latency on our 150-doc set is disabled with the number recorded.
The **runtime adapter** (intent→slot, permission-boundary negatives, hard negatives — `H-neg`) is
trialled before v0.1: it was never tested (the closed `E-adapter` covered extraction only).

**Superseded in part in v3.6** (D189, D190, D195): the broad build measured as a no-op and one
hard failure — `sampler` is an empty feature, `openmp` is inert on macOS, `dynamic-backends` does
not build — so the build is the pinned set (`common`, `metal`, `llguidance`; `+openmp` on Linux),
the knob sweep is the measured profile of §30.7, and the runtime adapter closed no-go (§T.9).
