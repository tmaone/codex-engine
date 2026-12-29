---
id: "D20"
type: "dec"
title: "History = content-addressed snapshots + per-cell re-application intents; `rollback` re-app"
status: "agreed"
defined_in: "§E.0"
status_cell: "agreed (r12)"
reason: "A byte revert would discard legitimate edits made after the write; re-application through the same gate keeps every write validated"
reversal: "None"
refs: ["24.0", "24.6", "A", "B.3", "M.5"]
---

History = content-addressed snapshots + per-cell re-application intents; `rollback` re-applies, it does not byte-revert
