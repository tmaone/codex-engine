---
id: "D3"
type: "dec"
title: "`@facet` sigil; `.` for children only; quoted segments for names with dots, `@`, spaces"
status: "agreed"
defined_in: "§E.0"
status_cell: "agreed (r12)"
reason: "`folder.prev` (a child) vs `folder@prev` (metadata) must be distinguishable without lookahead; quoting covers files that contain the sigils"
reversal: "If completion makes quoting confusing, switch to a reserved `.meta.` namespace — cheap, the grammar is ours"
refs: ["25.9", "M.6"]
---

`@facet` sigil; `.` for children only; quoted segments for names with dots, `@`, spaces
