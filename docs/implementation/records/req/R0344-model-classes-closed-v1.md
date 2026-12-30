---
id: "R344"
type: "req"
title: "Model classes closed in v1: language, coding, embedding, rerank — each with named functions mapped to the §30.2 roles; vision and audio reserved"
status: "folded"
defined_in: "§30.13"
priority: "P0"
status_cell: "SR-16"
refs: ['30.13', '30.2', '32.8']
---

Classes are closed in v1: `models.language` (functions `parse`=`llm.parse`, `companion`=`llm.companion`, `classify`=`classify.*`), `models.coding` (`code`, `terminal`), `models.embedding` (`embed.code`, `embed.text`), `models.rerank` (`shortlist`=`rerank.shortlist`). `models.vision` and `models.audio` are reserved names. Quality is the rung (§32.8), a profile — never a second class.
