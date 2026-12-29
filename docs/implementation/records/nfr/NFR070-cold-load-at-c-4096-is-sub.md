---
id: "NFR70"
type: "nfr"
title: "Cold load at `-c 4096` is sub-second on Metal for 0.8B (0.64–0.81 s measured) an"
status: "agreed"
defined_in: "§O.1"
refs: []
---

Cold load at `-c 4096` is sub-second on Metal for 0.8B (0.64–0.81 s measured) and 1.37–1.45 s CPU-only; first run after install pays a one-off Metal pipeline compile of ~9–10 s which `doctor`/`ensure` warms.
