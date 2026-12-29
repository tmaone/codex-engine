### I.2 Targets by operation

| Operation | p50 | p99 | Notes |
|---|---|---|---|
| daemon cold → first `resolve env.PATH` | ≤ 80 ms | ≤ 250 ms | includes process start and skeleton |
| CLI `get env.PATH` | ≤ 25 ms | ≤ 60 ms | process start → exit |
| cached `@value` inside daemon | ≤ 1 ms | ≤ 5 ms | no parse |
| first parse, 50-line fish/TOML | ≤ 5 ms | ≤ 15 ms | adapter + AST |
| `children` of a 5,000-entry dir | ≤ 20 ms | ≤ 60 ms | listing only, no stat spam |
| mutate ack | ≤ 5 ms | ≤ 15 ms | validation included |
| commit (ack → verified) | 30–60 ms | ≤ 250 ms | coalescing window 25 ms |
| `recall` fuzzy-only | ≤ 5 ms | ≤ 15 ms | 300k paths |
| `recall` lexical | ≤ 15 ms | ≤ 40 ms | tantivy |
| `recall` hybrid (warm model) | ≤ 90 ms | ≤ 200 ms | one query embed + scan + RRF |
| `recall` hybrid (cold model) | — | ≤ 2.5 s | first load of the ONNX session |
| rerank 25 docs | ≤ 120 ms | ≤ 300 ms | optional, off by default |
| index build, 300k nodes | background, hours | — | why §25.6 prioritises |

These are **targets to be demonstrated**, not measurements: the first milestone carries a
`benches/` harness and the numbers are replaced by readings at M1 (criterion, M1 mac + an x86
Linux box). Where a target is missed, the target is amended with the measurement next to it, not
quietly relaxed.
