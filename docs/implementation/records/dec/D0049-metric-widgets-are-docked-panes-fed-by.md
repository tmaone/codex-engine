---
id: "D49"
type: "dec"
title: "Metric widgets are docked panes fed by `@hist` ring cells, three views (`hist`, `gauge`, `"
status: "agreed"
defined_in: "§E.1"
status_cell: "agreed (design round)"
reason: "C32"
reversal: "If widgets should survive a restart with their history, persist the ring to the session file (rejected in Q32 by default)"
refs: ["21.14"]
---

Metric widgets are docked panes fed by `@hist` ring cells, three views (`hist`, `gauge`, `list`), sampled at 1 Hz only while a consumer exists, never persisted
