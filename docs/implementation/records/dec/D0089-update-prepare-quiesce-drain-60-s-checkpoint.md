---
id: "D89"
type: "dec"
title: "Update = prepare → quiesce/drain (60 s, checkpoint, defer if not converged) → handoff → ve"
status: "agreed"
defined_in: "§E.1"
status_cell: "agreed (design round)"
reason: "C53c"
reversal: "If a job must not be checkpointed, defer"
refs: ["M.5"]
---

Update = prepare → quiesce/drain (60 s, checkpoint, defer if not converged) → handoff → verify (10 s/5 s) → commit/rollback; two generations
