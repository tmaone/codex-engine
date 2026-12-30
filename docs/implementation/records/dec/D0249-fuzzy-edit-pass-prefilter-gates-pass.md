---
id: "D249"
type: "dec"
title: "M2 fuzzy fix (T124b): bounded OSA distance ≤ 2 with separator folding (band 3/2/1, only without a subsequence hit) + lazy char-posting prefilter (cap 20k, min 3 chars, full-scan fallback) — gates PASS: fuzzy 1.0000, 300k p50 0.0204 ms, prefilter 66.8 MiB"
status: "agreed"
defined_in: "§25.2"
reason: "M2-RESULTS.md (ORD-124b)"
refs: ["25.2", "I"]
---

Quality: for name-ish ASCII queries ≥ 3 chars a path without a nucleo subsequence hit is checked by optimal-string-alignment (Damerau) distance ≤ 2 against its last two non-quoted dot segments, with separator folding (`-`, `_`, `.`, `/` equal) and case folding, after a length window (|Δlen| ≤ 2) and a 64-bit char-mask reject (> 2 missing chars). Score rule: nucleo scores unchanged (minimum 16); edit-only hits get a band (distance 0 → 3, 1 → 2, 2 → 1); sorting stays score desc, shorter path, lexicographic. Speed: `PathDictionary` owns a `OnceLock<Arc<FuzzyIndex>>` sidecar (invalidated on insert/remove, shared by clones): folded 64-bit char masks, 64 compact char postings (u32), last-two-segment length buckets; candidate set = rarest query-char posting filtered by the full mask; edit scan reads only `len ± 2` buckets; cap 20 000 candidates; too-short (< 3) or non-ASCII queries and over-cap sets fall back to the full scan; prefix queries keep the sorted range (0.02 ms). Results (gates and query set unchanged): fuzzy forced recall@5/@10/MRR 1.0000 (the 10 misses rank 1; the 90 prior hits did not regress); 300k aggregate p50 0.0204 ms / p95 0.4497 ms (researcher re-run 0.041 / 0.223); prefilter build 214.7 ms, sidecar 66.8 MiB, paths 23.7 MiB, total 90.5 MiB, 7.6 M u32 postings; short-query fallback (`ab`) 19.2 ms p50, timed separately, excluded from the gate aggregate; lexical unchanged; P8 `ok=true`; `eval/recall/run.sh` exit 0, `overall: PASS`.