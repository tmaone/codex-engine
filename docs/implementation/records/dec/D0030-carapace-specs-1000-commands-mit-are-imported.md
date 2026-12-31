---
id: "D30"
type: "dec"
title: "Carapace specs (~1000 commands, MIT) are imported at build time as a switch-schema source,"
status: "agreed"
defined_in: "§E.1"
status_cell: "agreed (design round)"
reason: "Survey §4.3: recipes cover only the top ~30; carapace already encodes typed flags with descriptions for most commands, avoiding heuristics"
reversal: "If spec quality is too uneven for type mapping, keep it for completion only"
refs: ["8.6", "G.1", "M.3"]
---

Carapace specs (~1000 commands, MIT) are imported at build time as a switch-schema source, after authored recipes and before `--help` parsing
