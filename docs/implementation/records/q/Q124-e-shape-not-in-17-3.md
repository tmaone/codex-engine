---
id: "Q124"
type: "q"
title: "`E_SHAPE` (length mismatch, §8.14/§8.7 list ops) is not in the §17.3 code catalogue — add the code or reword to `E_TYPE`/`E_VALIDATION`?"
status: "closed"
decides: "closed — D325 (researcher triage, owner delegation 2026-12-31)"
defined_in: "§8.14"
refs: ["17.3", "8.7", "8.3"]
---

§8.14 ("Length mismatch is `E_SHAPE` with the two lengths"), §8.7's list vocabulary and §8.3's
comparison errors name **`E_SHAPE`** for shape/length mismatches, but §17.3's `ErrorCode` table
has `E_TYPE`, `E_ARG_TYPE`, `E_BUDGET`, `E_VALIDATION` and no `E_SHAPE` (T111 RESULT, 2026-12-30).
M1.5's evaluator keeps `EvalErrorCode::Shape` (`E_SHAPE` in messages) and, at the `codex-proto`
boundary, maps it to `ErrorCode::Validation` with an `E_SHAPE:` message prefix. Decide at the next
spec round: add `E_SHAPE` to §17.3 (and `codex_proto::ErrorCode`), or reword §8.14/§8.7 to an
existing code. (Related small item: §8.14 prose writes `kB`, the T110 lexer accepts `KB`/`PB`;
`Display` emits `KB` to stay re-parseable.)

**Answer.** Closed by D325 — add `E_SHAPE` to the table (the implementation keeps it)..
