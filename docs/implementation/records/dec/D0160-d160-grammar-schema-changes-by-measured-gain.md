---
id: "D160"
type: "dec"
title: "D160 — grammar/schema changes, by measured gain over cost (20 hard docs, 2B, P2): closed-w"
status: "agreed"
defined_in: "§R"
status_cell: "agreed"
refs: []
---

**D160 — grammar/schema changes, by measured gain over cost** (20 hard docs, 2B, P2):
closed-world name gate → invented 0.0 % at −0.1 recall, 0 ms (adopt, always); enum-constrained
names → 0.1 % invented but −4.7 recall (do not adopt; the gate is cheaper); name-first two-pass →
−12.3 recall, 2.6× latency (reject); `kind` enum field → +53 % latency, −6.3 recall (reject);
tighter caps → −16.5 recall (reject); chunking long docs → 47.9 → 86.1 recall on the 9 long docs
at 4.3× latency (adopt for docs over the window). A whitespace loop (`\s*` unbounded) is the one
grammar-side runaway: bound whitespace to ≤ 8 in the GBNF (≤ 4 empties lists).
