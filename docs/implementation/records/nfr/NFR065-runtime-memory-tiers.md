---
id: "NFR65"
type: "nfr"
title: "Runtime memory tiers"
status: "agreed"
defined_in: "§C"
target: "soft targets: `slim` 400–700 MB, `standard` 2.0–2.5 GB, `max` 4–5 GB including a local LLM; aim, report, degrade in order, never a hard gate"
measured_at: "resident-set sample after 5 min; `model.degraded` events"
refs: ["34.15", "G.1", "N.0", "N.2"]
---

Runtime memory tiers — soft targets: `slim` 400–700 MB, `standard` 2.0–2.5 GB, `max` 4–5 GB including a local LLM; aim, report, degrade in order, never a hard gate
