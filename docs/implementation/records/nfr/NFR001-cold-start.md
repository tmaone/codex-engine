---
id: "NFR1"
type: "nfr"
title: "Cold start"
status: "agreed"
defined_in: "§C"
target: "daemon: skeleton answering `resolve env.PATH` in ≤ 80 ms p50 · CLI one-shot `get env.PATH` ≤ 25 ms wall"
measured_at: "process start → first response"
refs: ["6.4", "7.14", "B.1", "G.1", "M.5", "M.6", "M.7", "M.9"]
---

Cold start — daemon: skeleton answering `resolve env.PATH` in ≤ 80 ms p50 · CLI one-shot `get env.PATH` ≤ 25 ms wall
