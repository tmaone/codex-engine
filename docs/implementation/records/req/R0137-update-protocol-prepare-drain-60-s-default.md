---
id: "R137"
type: "req"
title: "Update protocol: prepare → drain (60 s default, quiesce with RETRY, checkpoint) → hand off"
status: "folded"
defined_in: "§B.6"
priority: "P0"
status_cell: "C53c"
refs: ["G.1", "M.5"]
---

Update protocol: prepare → drain (60 s default, quiesce with RETRY, checkpoint) → hand off (manager-owned socket or SCM_RIGHTS; notify-reload; write-through-rename) → verify (10 s ready, 5 s health) → commit/rollback, two generations kept (§18.5)
