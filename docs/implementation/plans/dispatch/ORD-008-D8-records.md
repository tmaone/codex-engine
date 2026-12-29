# ORD-008 — D8: M0 results, notes and exit-criteria sign-off

status: queued for the development session · milestone: M0 · refs: M0-DoR D8 + §5 risks + §7
exit criteria

## Goal
Close M0 on paper: one results file with the evidence; the research session then folds records.

## Scope (allowed paths)
`docs/implementation/plans/M0-RESULTS.md` (new), this order file, the Done line of `plans/NEXT-STEPS.md`.

## What to write in `M0-RESULTS.md`
- Exit-criteria table from M0-DoR §7: criterion → status → evidence (command + result, commit, bench
  numbers from `benches/M0.md`).
- Decisions taken where the spec was silent (DoR §5): JSON output shape, `fs.~` child semantics,
  cold-cache measurement method, grammar-subset boundary — each as a short record-ready paragraph
  with rationale and date.
- What was NOT done / next (M1 preview), open questions for the research session.
- Run `python3 tools/docs/check.py` (report only; do not edit records/spec — the research session folds).

## Acceptance
`M0-RESULTS.md` written; append `## ACK` / `## RESULT`; commit + push branch; task complete.

Executor: the **development** session (formerly implementation), working sequentially in the main checkout on branch `main`; persona per repo `AGENTS.md` (name your principal mode(s) first line); commit + push `main`. Kanban is the ledger only; the researcher verifies and folds.

Env: host macOS arm64, cargo 1.101; ultra GPU job running (do not touch); Lima VMs stopped except when this order says otherwise; colima/dockhand running (do not touch); repo main includes T2 merged (`a6edc8e`) and this order.
