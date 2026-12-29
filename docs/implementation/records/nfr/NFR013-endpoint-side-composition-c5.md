---
id: "NFR13"
type: "nfr"
title: "Endpoint-side composition (C5)"
status: "agreed"
defined_in: "§C"
target: "a value op over a 100k-item set costs no per-item round trip: filter/sort/take on 100k rows at the endpoint ≤ 100 ms p50, after one stream; pages of 500"
measured_at: "endpoint bench against a 100k listing"
refs: ["4.2", "G.1", "M.5"]
---

Endpoint-side composition (C5) — a value op over a 100k-item set costs no per-item round trip: filter/sort/take on 100k rows at the endpoint ≤ 100 ms p50, after one stream; pages of 500
