---
id: "D34"
type: "dec"
title: "Micro-panes are declared as trigger rules (TOML, `when`/`show` over cells), deduplicated b"
status: "agreed"
defined_in: "§E.1"
status_cell: "agreed (design round)"
reason: "C19: the value is instant visual attribution; the failure mode is nagging, so the rules have budgets"
reversal: "If users find them noisy, flip the default to opt-in per rule family (Q21)"
refs: ["21.6", "F"]
---

Micro-panes are declared as trigger rules (TOML, `when`/`show` over cells), deduplicated by `(rule, subject)`, never focus-stealing, default-on with a suppress list and a per-rule cooldown
