# ORD-006 — T6: benches — cold start ≤ 80 ms p95 on macOS + ubuntu-26.04 VM

status: queued for the development session · milestone: M0 · refs: M0-DoR D6 + T6; Annex
I.2 budget; exit criterion of M0

## Goal
Measure the two M0 commands cold and put the numbers in `benches/M0.md`.

## Scope (allowed paths)
`benches/**` (scripts + M0.md), this order file, one line in `plans/NEXT-STEPS.md`, small fixes in
`crates/**` only if a measurement exposes an obvious waste (record it).

## What to do
- Script: `hyperfine` (or criterion) over `codex get env.PATH --json` and
  `codex tree fs.~ --depth 2`; **cold** = fresh process per run; 20 runs; report p50/p95 and the
  exact command, build profile (release), host facts.
- macOS: this host. Linux: start `limactl start codex-ubuntu-26.04` (cargo 1.101 is provisioned in
  it), get the repo in the VM (`limactl shell …`; the home mount may expose `/Users/mds/codex-engine`
  directly — check; otherwise `tar` the repo *without* `data/` and untar inside), build release there,
  measure, then `limactl stop codex-ubuntu-26.04`.
- Report both hosts in `benches/M0.md`; if p95 > 80 ms on either, say why and what the next lever is.

## Acceptance
`benches/M0.md` with real numbers + commands; VM stopped afterwards; append `## ACK` / `## RESULT`;
commit + push `main`.

Executor: the **development** session (formerly implementation), working sequentially in the main checkout on branch `main`; persona per repo `AGENTS.md` (name your principal mode(s) first line); commit + push `main`. Kanban is the ledger only; the researcher verifies and folds.

Env: host macOS arm64, cargo 1.101; ultra GPU job running (do not touch); Lima VMs stopped except when this order says otherwise; colima/dockhand running (do not touch); repo main includes T2 merged (`a6edc8e`) and this order.
