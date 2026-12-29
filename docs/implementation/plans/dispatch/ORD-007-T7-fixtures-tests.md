# ORD-007 — T7: fixtures + integration / golden tests (+ M0 exit checklist)

status: queued for the development session · milestone: M0 · refs: M0-DoR D7 + T7 and §7
(exit criteria); R1, R2, R3 (files only), R10, R14, R28

## Goal
The M0 test corpus and the evidence for the exit checklist.

## Scope (allowed paths)
`crates/**/tests/**`, `crates/**/fixtures/**`, `tests/**` (repo fixtures), this order file, one
line in `plans/NEXT-STEPS.md`.

## What to do
- Fixture tree (files, dirs, symlinks, an opaque config file that must NOT be parsed — R3).
- Integration tests: `codex get env.PATH --json`, `codex get env.PATH@type`, `codex tree fs.~ --depth 2`,
  unknown domain (R1: domain exists, absent), missing facet, parse error → stable code + exit 1;
  golden JSON files checked in.
- Map each exit-criterion row of M0-DoR §7 to the test/command that proves it.
- No new production code unless a test exposes a genuine bug (record it).

## Acceptance
fmt / clippy -D warnings / test workspace green; append `## ACK` / `## RESULT`; commit + push `main`.

Executor: the **development** session (formerly implementation), working sequentially in the main checkout on branch `main`; persona per repo `AGENTS.md` (name your principal mode(s) first line); commit + push `main`. Kanban is the ledger only; the researcher verifies and folds.

Env: host macOS arm64, cargo 1.101; ultra GPU job running (do not touch); Lima VMs stopped except when this order says otherwise; colima/dockhand running (do not touch); repo main includes T2 merged (`a6edc8e`) and this order.
