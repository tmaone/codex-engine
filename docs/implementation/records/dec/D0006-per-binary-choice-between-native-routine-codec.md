---
id: "D6"
type: "dec"
title: "Per-binary choice between native routine, codec, and generic CommandProxy — never a global"
status: "agreed"
defined_in: "§E.0"
status_cell: "agreed (r12)"
reason: "The two branches in T3 have opposite costs: a flag parser benefits from capture, a directory walk does not"
reversal: "If the generic proxy becomes the bottleneck, invert to native-first"
refs: ["7.6", "A", "F"]
---

Per-binary choice between native routine, codec, and generic CommandProxy — never a global choice (resolves Q1)
