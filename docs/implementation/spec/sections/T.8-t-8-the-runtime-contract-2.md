### T.8 The runtime contract (`2-R35`)

71 authored intents over 3 hosts (63 single-turn + 8 multi-turn), ground truth derived from the
graph: 54 answerable, 13 unavailable (11 `short-<letter>` gaps, 2 real implementation
differences), 4 refuse. Prompt: P2-style preamble + host/session permission summary + candidate
cards + optional last-3-turn history, median 1,959 tokens.

| Metric | per-turn grammar | unconstrained JSON | Δ |
|---|---:|---:|---:|
| slot accuracy | **72.2 %** | 55.6 % | +16.6 pp |
| end-to-end, all 71 | **53.5 %** (38) | 40.8 % (29) | +12.7 pp |
| end-to-end, 54 answerable | **70.4 %** (38) | 53.7 % (29) | +16.7 pp |
| value cases | 11/13 | 3/13 | — |
| program / operation accuracy | 83.3 / 77.8 % | 83.3 / 75.9 % | — |
| false-ok on unavailable/refuse (17) | **94.1 %** | 94.1 % | 0 |
| grammar-illegal operations | **0** | 1 | — |

By-construction checks: 13/13 unavailable labels rejected, 17/17 error-branch acceptances, 53/53
gold accepted when the candidate set holds the program, 0/9 when retrieval missed it (the grammar
is exactly as complete as the candidate set). Cost: retrieval 3.8 ms, compile 12.2 ms (64 branches,
26.7 KB), prefill 3,222 ms, generation 1,827 ms, turn 5,322 ms (with state reuse the prefill drops
to ~0.09 s, T.4). Property order is a grammar decision (declare `args` in fill order).

Failures: **retrieval** 87 % program hit at k=5 (the misses never name the program: `cat`, `grep`,
`tar`); **the 2B never refuses** (0/4 ambiguous, 16/17 unavailable/refuse answered with a call);
**gratuitous options** on simple intents (0/7); history N=0 → N=3 moves 4/8 → 5/8 in both modes
with **1 stale-copy** (gold prior turns only). The F1 label map blocks 11/71 (76.1 % → 91.5 %
with the short-label map).
