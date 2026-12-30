---
id: "D250"
type: "dec"
title: "M2 sign-off: met — fuzzy + lexical tiers, cards, redaction (P8), gates PASS after one recorded miss round; R25 partial (dense/fusion = M3); M2-DoR R18 label corrected to R20; carried-forward items recorded"
status: "agreed"
defined_in: "Annex D"
reason: "M2-RESULTS.md"
refs: ["J.1", "25.8"]
---

M2 closed 2026-12-30 (researcher sign-off `M2-RESULTS.md`; 640 tests green; records D243–D250; exit checklist `tests/M2-EXIT.md`; bench `benches/M2.md`; eval `eval/recall/`). All five M2-DoR exit criteria met: (1) `codex recall` cards for both routes, fuzzy first on path-like queries, `more` collapse; (2) 250-query gates PASS (fuzzy 1.0000/1.0000/1.0000; lexical 0.9750/0.9625/0.9365) with thresholds, query set and corpus unchanged through the T124→T124b miss round; (3) P8 across the index, dictionary, stored docs and cards; (4) Annex I latency rows met (fuzzy 300k p50 0.0204 / p95 0.4497 ms; lexical fixture-scale 0.97 / 2.28 ms, noted); (5) fmt/clippy/test green, docs check only the known `Q01`. Requirements: R20 in (descriptions indexed), R27 in (cards), R25 **partial** — two of three tiers enabled, dense vectors and fusion are M3 (70 semantic queries reserved in the set); the M2-DoR header's "R18 (names)" was a mislabel (R18 is `pkg.search`, M5) and now reads R20. Carried to OPEN-ITEMS: semantic tier (M3), R18/pkg search (M5), `epoch`/`stale` threading, short-query fuzzy fallback, lexical scale bench, `codex get fn.user.<name>` and recall indexing beyond registry nodes, FlagLookup/PackageIntent fall-through (M6/M5), M1.5 open items.