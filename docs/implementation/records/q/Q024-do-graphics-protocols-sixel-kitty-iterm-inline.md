---
id: "Q24"
type: "q"
title: "Do graphics protocols (sixel, kitty, iTerm inline images) ever run in relay, or only in ha"
status: "closed"
decides: "closed — D319 (researcher triage, owner delegation 2026-12-31)"
defined_in: "§F"
status_cell: "handover only in v1; the relay refuses and offers the handover — pass-through would need the emulator to own cell-cursor placement of graphics, which is the one thing a relay cannot fake"
default: "handover only in v1; the relay refuses and offers the handover — pass-through would need the emulator to own cell-cursor placement of graphics, which is the one thing a relay cannot fake"
decides: "user"
refs: ["21.5"]
---

Do graphics protocols (sixel, kitty, iTerm inline images) ever run in relay, or only in handover?

**Answer.** Closed by D319 — handover only..
