---
id: "D37"
type: "dec"
title: "Inline value editing is schema-driven (type, enum, tags, docs above the value), staged as "
status: "agreed"
defined_in: "§E.1"
status_cell: "agreed (design round)"
reason: "C21: \"on the fly from the modal to the inline modification … backend available to the agent\""
reversal: "If a value has no schema, the free-text editor is shown with a warning, never a guessed type"
refs: ["21.9"]
---

Inline value editing is schema-driven (type, enum, tags, docs above the value), staged as a plan and committed through the write gate (§24); the same resolver calls back it for the agent
