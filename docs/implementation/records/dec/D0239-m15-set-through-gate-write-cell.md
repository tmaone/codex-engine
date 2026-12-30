---
id: "D239"
type: "dec"
title: "M1.5 set through the gate: target source slice verbatim to write::resolve (quoted segments parsed), set on a bare identifier refused, value evaluated first, EvalValue → DataValue, Set/SetAppend/SetRemove, WriteOutcome, set_cell helper, one re-plan on E_CONFLICT, dry-run plans"
status: "agreed"
defined_in: "§8.5"
reason: "M1.5-RESULTS.md (ORD-116)"
refs: ["8.5", "24.5", "24.8"]
---

`set <addr> (=|+=|-=) expr` (T116) uses exactly the M1 CLI address grammar: the target's source slice (from the AST span, with the original source available) goes verbatim to `write::resolve`; quoted member segments after `.` are now parsed (plain string only) and the canonical writer quotes non-identifier segments. `set x = 1` on a bare identifier is refused (`E_VALIDATION` "`set` requires a cell address") — plain `x = 1` stays local assignment. The value is evaluated before address resolution and any write; `EvalValue → DataValue` (closures/non-data → `E_VALIDATION`, no write); a successful `set` yields `null`. Operators: `=` → `Op::Set`, `+=` → `Op::SetAppend`, `-=` → `Op::SetRemove`. `Host::write_cell` returns `WriteOutcome::{Committed, Unchanged, DryRun}`; the default host refuses ("writes are not available in this host"). `write.rs` exposes `pub(crate) fn set_cell(addr, op, value, dry_run, break_link)` = resolve → `plan_write` → `commit_options()` → `commit_request` with the CLI's one re-plan on `E_CONFLICT` (`should_replan`); `codex set`/`codex rollback` behaviour unchanged. Refusals keep their codes (`E_NOT_FOUND`, `E_UNSUPPORTED`, `E_VALIDATION` W2, `E_CONFLICT`, `E_MANAGED`, `E_PARSE`); `EvalErrorCode` gained `Parse`, `Unsupported`, `Conflict`, `NotFound`, `Budget` with wire round-trips. `--dry-run` prints the `render_plan` lines and commits nothing; `each` stays unimplemented.
