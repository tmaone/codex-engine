---
id: "D5"
type: "dec"
title: "Write-behind: 25 ms coalescing window, ≤ 250 ms bounded commit; atomic replace after copyi"
status: "agreed"
defined_in: "§E.0"
status_cell: "agreed, flexible (r12)"
reason: "T4's \"async … but sort of immediately\" becomes a number; V36 shows metadata must be copied before rename; mtime-based suppression fails under event coalescing"
reversal: "If commit p99 exceeds budget under load, drop coalescing to per-op (more renames, simpler)"
refs: ["9.2", "M.5"]
---

Write-behind: 25 ms coalescing window, ≤ 250 ms bounded commit; atomic replace after copying metadata; verify-after-write; self-suppression by content hash
