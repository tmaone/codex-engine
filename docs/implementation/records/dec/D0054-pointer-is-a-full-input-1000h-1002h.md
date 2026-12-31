---
id: "D54"
type: "dec"
title: "Pointer is a full input: `?1000h?1002h?1006h` only (never crossterm's `EnableMouseCapture`"
status: "agreed"
defined_in: "§E.1"
status_cell: "agreed (design round)"
reason: "C36: keyboard first, mouse included"
reversal: "If any interference with text selection appears, `mouse = \"off\"` remains"
refs: ["21.17"]
---

Pointer is a full input: `?1000h?1002h?1006h` only (never crossterm's `EnableMouseCapture`, which adds `?1003h`), click on release in the same region, one z-ordered hit list, click raises within a layer, backdrop click is the modal's action
