---
id: "Q122"
type: "q"
title: "`E_CONFLICT_POST_COMMIT` is named in §24.5 step 8 but is not in the §17.3 code table — add the code or reword §24.5?"
status: "closed"
decides: "closed — D325 (researcher triage, owner delegation 2026-12-31)"
defined_in: "§24.5"
refs: ["17.3", "29.4"]
---

§24.5 step 8 says a post-rename hash mismatch emits `overwritten_by_other` + `E_CONFLICT_POST_COMMIT` with the snapshot handle; §29.4 instead says `E_VERIFY` after rename is reported as `overwritten_by_other`; the §17.3 table has neither `E_CONFLICT_POST_COMMIT` nor an equivalent. M1 emits `E_CONFLICT` with a message starting `overwritten_by_other:` and the snapshot handle in the hint (D230). Decide at the next spec round: add the code to §17.3 or reword §24.5 to `E_CONFLICT`.

**Answer.** Closed by D325 — reword §24.5 to `E_CONFLICT` + `overwritten_by_other:` (as M1 emits, D230)..
