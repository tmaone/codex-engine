---
id: "R224"
type: "req"
title: "Vector store segments are immutable and swapped atomically; delta lives in an in-memory/WA"
status: "folded"
defined_in: "§B.6"
priority: "P0"
status_cell: "C87-12"
refs: []
---

Vector store segments are immutable and swapped atomically; delta lives in an in-memory/WAL buffer; mmapped files are never mutated (§25.5)
