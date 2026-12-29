---
id: "D134"
type: "dec"
title: "Runtime memory tiers are soft targets — slim 400–700 MB, standard 2.0–2.5 GB, max 4–5 GB i"
status: "agreed"
defined_in: "§E.1"
status_cell: "agreed (r15)"
reason: "round 15"
reversal: "If measured resident sets diverge, re-fit the numbers; a tier that cannot be met degrades, not fails"
refs: ["25.6", "26.8", "30.6", "34.15", "B.6", "G.1", "I.5", "I.6", "N.0", "N.2"]
---

Runtime memory tiers are soft targets — slim 400–700 MB, standard 2.0–2.5 GB, max 4–5 GB including a local LLM — with graceful degradation and no hard OOM gate; max may become the default when NL fidelity warrants
