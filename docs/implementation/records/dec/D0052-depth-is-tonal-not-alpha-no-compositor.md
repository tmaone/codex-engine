---
id: "D52"
type: "dec"
title: "Depth is tonal, not alpha: no compositor alpha exists in a terminal, so \"shadow\" = blended"
status: "agreed"
defined_in: "§E.1"
status_cell: "agreed (design round)"
reason: "C33: \"not exactly shadows but a pleasing effect\""
reversal: "If themes want a shadow by default, flip `depth.edge` on in the default theme"
refs: []
---

Depth is tonal, not alpha: no compositor alpha exists in a terminal, so "shadow" = blended cells behind the scrim; SGR 2 only for inline secondary text; `depth.edge` shadow off by default
