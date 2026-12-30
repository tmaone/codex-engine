---
id: "D241"
type: "dec"
title: "M1.5 benches: parse 57.8 µs p50, parse+evaluate 464 µs p50, codex run spawn floor 2.82 ms p50 (2.9 MiB RSS), exit script end-to-end 65 ms p50 with the durable write included; no spec budget — baseline for M2/M3"
status: "agreed"
defined_in: "Annex I"
reason: "M1.5-RESULTS.md (ORD-118)"
refs: ["I", "8.7"]
---

`benches/M1.5.md` + `crates/codex-lang/examples/m15_bench.rs` (release in-process harness, fake host) + `benches/m15_bench.sh`/`m15_prep.sh` + raw JSON `benches/results/m15-macos-*`. Host: Apple M1, 8 CPUs, macOS 27.3.1, rustc 1.101.0, release, load 8.45 during the run (p95/p99 noisy — recorded as a limit). In-process: parse-only 57.83 µs p50 (p95 132.97, p99 147.14); parse+evaluate 463.88 µs p50 (p95 524.71, p99 595.46). `codex run` one-line script (hyperfine 30 runs / 5 warm-up): 2.82 ms p50 (p95 3.45), RSS 2.9 MiB — process start + clap + print dominates. Exit script end-to-end with the write included: 65.06 ms p50 (p95 77.19), RSS 5.7 MiB (the M1 commit ~41 ms and the `ls` child dominate). Step rate 39.45 M steps/s; binary 5.51 MiB. No spec budget exists for M1.5; this is a baseline. Note: `--dry-run` exit-script row is not usable because dry-run external calls return an empty placeholder (OPEN-ITEMS).
