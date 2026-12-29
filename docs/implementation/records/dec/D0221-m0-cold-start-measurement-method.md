---
id: "D221"
type: "dec"
title: "M0 cold-start measurement method: fresh process per sample, warm page cache, 20 runs + 3 warmup, p50/p95 linear interpolation from hyperfine JSON"
status: "agreed"
defined_in: "§I.2"
reason: "M0-RESULTS.md §4 (ORD-006, ORD-007); benches/M0.md"
refs: ["29.4"]
---

Cold means a **fresh process per sample** executed directly by hyperfine (no shell), 20 measured runs after 3 warmup runs; the OS page cache is warm after warmup and process spawn is included; caches were not dropped (needs root on macOS; Lima has no simple knob). p50/p95 are linear interpolation between closest ranks over the 20 sorted samples, computed from hyperfine's JSON export (`--export-json`), not from hyperfine's summary. Budget reading: Annex I.2 "daemon cold → first `resolve env.PATH` ≤ 80 ms p50" is the target quoted by the M0 exit criterion; this bench measures the CLI process end-to-end (`benches/M0.md`). Host not idle (ultra job load ~6) → numbers pessimistic; the VM was idle. A same-tree 1000-file fixture is reported beside the two budget commands because the two hosts' `$HOME`s differ (739 vs 160 lines at depth 2). Rationale: DoR §5 risk 3 (warm/cold cache); reproducible with `benches/m0_bench.sh` + `pcts.py`.
