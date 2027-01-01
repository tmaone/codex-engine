# ORD-215 — T219: engine floors and the G3 re-baseline measurement

status: queued · milestone: M3 (the semantic tier's memory gate, re-baselined) · refs: D0364 (the decision),
`eval/semantic/ort-rss-probe.md`, `benches/results/m3-semantic-idle-rss.json`, ORD-179 (T145), ORD-209 (the tuner)

**Why:** T145's G3 (idle RSS ≤ 60 MB) measured 223.8 MB while the idle unload released 409.5 MB
(64.7 % of warm 633.3 MB). The remainder is ONNX Runtime's retained floor (~209 MB, measured by
`eval/semantic/ort-rss-probe.md`). D0364 re-baselines G3 into two clauses — **G3a** idle RSS ≤
the engine's measured floor + 64 MiB; **G3b** the idle unload releases ≥ 60 % of warm RSS — and
asks for the floors to be measured per engine and per lever. This order states the thresholds
before the run and then measures once.

## Goal

1. **The dated re-baseline** — append to `eval/semantic/GATE.md` a section "Re-baseline 2027-01-01
   (D0364)" stating G3a and G3b and the reason. G1/G2 and the recorded 60 MB miss are unchanged.
2. **Engine floors** (`eval/semantic/engine-floors.md` + `benches/results/engine-floors.json`),
   measured on this host (M1, 16 GB), per lever:
   - ORT CPU default session (the ~209 MB baseline — reproduce it);
   - ORT `enable_cpu_mem_arena=false`;
   - ORT intra-op threads = 1 (and the spin-wait `session.intra_op.allow_spinning=0` if the
     binding exposes it);
   - the **sidecar-with-idle-exit** variant: the embedder in a child process that exits after the
     idle window — the parent's idle RSS (option only; not required);
   - llama.cpp embeddings floor if a small GGUF embedder is present (else "not measured", stated).
   Record per lever: warm RSS, post-unload RSS, the floor, and the flag/mechanism.
3. **The re-measured run** — the idle run under G3a/G3b (one run; thresholds pre-stated in this
   order): G3a verdict (idle RSS vs floor + 64 MiB), G3b verdict (released % of warm); numbers
   into `benches/M3.md` and the record.
4. **Adopt a lever only if it clearly lowers the floor** (e.g. arena off), as the embedder's
   session option, with tests; the sidecar design is recorded as an option, not required. The
   semantic model choice is untouched (E3a/E3b, ORD-212/214).
5. **Deliverables**: `eval/semantic/GATE.md` (dated section), `eval/semantic/engine-floors.md`,
   `benches/results/engine-floors.json`, `benches/M3.md`, `docs/implementation/plans/ENGINE-FLOOR-RESULTS.md`,
   record `D0365`, `tests/ENGINE-FLOOR-EXIT.md`, NEXT-STEPS.

## Scope

`eval/semantic/**`, `crates/codex-models/src/**` (session options only if a lever is adopted),
`crates/codex-index/examples/mem_probe.rs`, `benches/M3.md`, `benches/results/**`,
`docs/implementation/plans/ENGINE-FLOOR-RESULTS.md`,
`docs/implementation/records/dec/D0365-*.md`, `tests/ENGINE-FLOOR-EXIT.md`,
`docs/implementation/plans/NEXT-STEPS.md`, `docs/implementation/index/**`.

## Acceptance

1. The dated re-baseline section in `eval/semantic/GATE.md` with G3a and G3b (G1/G2 untouched).
2. The engine-floor table with a number per lever (and "not measured" where it was not).
3. G3a and G3b verdicts from the one re-measured run, thresholds pre-stated.
4. A lever adopted or rejected with the reason; tests for an adopted option.
5. fmt/clippy/tests green; exit doc; record D0365; `## ACK` / `## RESULT`; commit + push `main`.

Executor: **development** session (sprint 3); persona per `AGENTS.md`.

## ACK

## RESULT
