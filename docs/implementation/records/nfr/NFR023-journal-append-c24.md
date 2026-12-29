---
id: "NFR23"
type: "nfr"
title: "Journal append (C24)"
status: "agreed"
defined_in: "§C"
target: "step → memory ≤ 200 µs p95; batch flush ≤ 250 ms after a step; no fsync on the interactive path except at commit and close"
measured_at: "bench with a 1 kHz step generator"
refs: ["22.5", "M.6"]
---

Journal append (C24) — step → memory ≤ 200 µs p95; batch flush ≤ 250 ms after a step; no fsync on the interactive path except at commit and close
