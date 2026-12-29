---
id: "D28"
type: "dec"
title: "NG1's door left open: `MountResolver` and `ChangeSource` stay object-safe and registered a"
status: "open"
defined_in: "§E.1"
status_cell: "pending"
reason: "C1: non-goal for now, but \"it may actually be extended in the future\""
reversal: "Close the seam if it costs measurable indirection in the hot read path"
refs: ["3.u2"]
---

NG1's door left open: `MountResolver` and `ChangeSource` stay object-safe and registered at start-up so a FUSE/kernel/out-of-process projection is a later drop-in
