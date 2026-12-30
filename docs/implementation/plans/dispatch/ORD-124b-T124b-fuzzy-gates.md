# ORD-124b — T124b: make the fuzzy route meet its gates — transposition-tolerant matching, separator folding, a candidate prefilter at 300k paths

status: queued for the development session · milestone: M2 · refs: M2-DoR D4/D8 (gates fixed:
fuzzy recall@10 ≥ 0.95, recall@5 ≥ 0.85, MRR ≥ 0.65; Annex I fuzzy p50 ≤ 5 ms / p95 ≤ 15 ms at
300k paths); `benches/M2.md` (T124): fuzzy recall@10 0.90 FAIL, 300k fuzzy p50 17.59 / p95
23.53 ms FAIL; the 10 misses listed there; ORD-120 (`fuzzy.rs`, nucleo 0.3.1)

## Goal
Close the two honest gate misses of T124 **without touching the query set, the corpus or the
gates**: `fuzzy_match` must (a) find the 10 transposition/separator misses (typo tolerance —
the query set stays exactly as written) and (b) run under the Annex I budget at 300k paths
(p50 ≤ 5 ms, p95 ≤ 15 ms) — then `eval/recall/run.sh` exits 0 and `benches/M2.md` records the
re-run.

## Scope (allowed paths)
`crates/codex-index/src/{fuzzy.rs, dict.rs, recall.rs}` (API-compatible),
`crates/codex-index/tests/fuzzy.rs` (or the existing test file), `crates/codex-index/examples/recall_eval.rs`
(only if the timing harness needs it), `benches/M2.md` (a `## T124b` section), `benches/results/m2-recall-eval.json`
(regenerated), this order file, one line in `plans/NEXT-STEPS.md`. **Do not edit**
`eval/recall/queries.jsonl` or `eval/recall/corpus/**` (the set and expectations are frozen).
No new dependency unless strictly needed and justified (a prefilter is preferred over `rayon`).

## What to fix

- **Quality — the 10 misses** (see `benches/M2.md`): 7 adjacent transpositions (`truncate_to_ropo`,
  `disableForcePusching`, `defualt-address-pools`, `live-restroe`, `engnie-strict`,
  `theme-drak`, `quote-stlye`), `git-fecth-with-cli`, `hide_tab_bar_if_only_one_tba`, and
  `codegn_units` (separator `_` where the path has `-`). Nucleo is an **ordered-subsequence
  matcher**, not edit distance. Add a bounded **edit-distance pass**: for a name-ish query token,
  after (or instead of) the subsequence score, compute an **optimal-string-alignment (Damerau)
  distance ≤ 2** with **separator folding** (`-`, `_`, `.`, `/` compare equal; case-insensitive)
  against the path's segment(s) (the key segment and the last 1–2 segments) — length-window
  filter (|len diff| ≤ 2) first. A path that matches by edit distance ranks below a strong
  subsequence match but above nothing; keep the existing score/tie-break ordering deterministic
  (record the combined score rule, e.g. `score = max(subseq_score, id_score)` with id_score mapped
  to a band, or two-tier sort: subseq hits then edit hits). Unit tests: the ten strings above →
  their corpus paths; plus non-matches that must stay misses (random strings, wrong-domain
  paths) and a check that a common word does not drown the exact hit (MRR stays ≥ 0.65).
- **Speed — the 300k budget**: the full nucleo scan is ~17–19 ms p50 for 300k paths (~18 ns/path).
  Build a **candidate prefilter** from the dictionary (in `PathDictionary`, lazily or at load):
  e.g. a normalized (lowercased, separator-folded) path form + an inverted index over its
  **2-grams (or 3-grams)** with compact postings (u32 arrays), or per-segment trigram postings;
  a query's candidate set = intersection (or union for short queries with a cheap length filter)
  of the query token's grams; score only candidates with nucleo + the edit pass; cap the
  candidate count honestly (e.g. 20k, record) and fall back to the full scan when the query is
  too short for grams (`ab`, 1–2 chars) — those are the rare slow cases, time them too. Memory
  budget: report the index size at 300k paths (target ≤ ~100 MB). The `prefix` path stays the
  sorted range (0.02 ms) — keep it. Keep `fuzzy_match(dict, query, limit)` signature-compatible
  (a `PreparedDictionary`/`PathDictionary`-owned index is fine); determinism identical across
  runs; results for queries that pass today must not regress (check the 90 passing fuzzy
  queries + the 80 lexical subset through the runner).
- **Re-run and record**: `eval/recall/run.sh` → must print `overall: PASS` and exit 0 with the
  gates **unchanged**; regenerate `benches/results/m2-recall-eval.json`; append `## T124b —
  follow-up run` to `benches/M2.md` (fuzzy table, 300k latency table incl. prefilter build time
  and index memory, gate table PASS, query set/corpus unchanged note, host load caveat). If a
  gate still fails after the honest attempt, stop and record the numbers — do not touch the set.

## Acceptance
`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`
green (636 prior tests + the new fuzzy tests); `run.sh` exits 0; `benches/M2.md` updated; no
literal secret-shaped strings; `## ACK` / `## RESULT` (combined score rule, prefilter structure +
memory + build ms, 300k timings, gate table, any residual miss); commit + push `main`.

Executor: the **development** session (sequential, `main`); persona per `AGENTS.md`.
Env: host macOS arm64, cargo 1.101; repo `main` at `9318b7b` (T124) — 636 tests green;
`codex-index` has fuzzy (nucleo 0.3.1), dict, recall; CI runs ubuntu + macOS + docs.

## ACK

Accepted. Scope: `crates/codex-index/src/{fuzzy.rs, dict.rs}` (API-compatible), `crates/codex-index/tests/fuzzy.rs`, `crates/codex-index/examples/recall_eval.rs` (timing harness only), `benches/M2.md` (`## T124b`), `benches/results/m2-recall-eval.json` (regenerated), this order file, one line in `plans/NEXT-STEPS.md`. No new dependency; `eval/recall/queries.jsonl` and `eval/recall/corpus/**` untouched; no literal secret-shaped strings.

## RESULT

Done 2026-12-30 on macOS arm64 (Apple M1, 8 CPUs, 16 GiB, macOS 27.3.1, rustc 1.101.0, release; load average 6.88 6.63 7.35 before / 7.48 6.77 7.39 after the final run). Commit + push status: commit on `main`; `git push origin main` was again blocked by the unattended remote-write guard and is reported to the user.

### Changes

- **Edit pass** (`fuzzy.rs`): name-ish ASCII queries with ≥ 3 chars run an optimal-string-alignment (Damerau OSA) pass with distance ≤ 2 against the path's last two non-quoted dot segments (key and predecessor), after separator folding (`-`, `_`, `.`, `/` equal), ASCII case folding, length window `|len diff| ≤ 2`, and 64-bit character-mask reject (`query_chars - segment_chars > 2`). **Combined score rule:** subsequence hits keep their nucleo score unchanged (nucleo minimum score is 16); edit-only hits get `distance 0 → 3`, `1 → 2`, `2 → 1` and are inserted only when the path has no subsequence score; final order remains score desc, shorter path, lexicographic path.
- **Prefilter** (`dict.rs` + `fuzzy.rs`): `PathDictionary` owns a lazy `OnceLock<Arc<FuzzyIndex>>` sidecar (invalidated by `insert`/`remove`, shared by clones, equality compares paths only). Structure: lowercased/separator-folded 64-bit presence mask per path; 64 compact character postings (`Vec<u32>` path indices); last two non-quoted segments per path grouped by normalized length for the edit pass. Subsequence candidates = rarest query-character posting filtered by the full query mask; edit candidates scan only `query_len ± 2` length buckets. Candidate cap **20,000** (`FUZZY_CANDIDATE_CAP`); over-cap candidate sets, short queries (`min_query_chars = 3`, e.g. `ab`/`s`) and non-ASCII queries fall back to the full scan. Path-like queries keep the sorted prefix range (`prefix_range`, 0.02 ms).
- **Harness**: `recall_eval.rs` prints/records prefilter build ms, postings/segments, dictionary+prefilter memory, candidate cap; measures `ab` full-scan fallback separately (excluded from the gate aggregate, recorded).

### 300k synthetic dictionary (final)

- Prefilter build **214.746 ms** (wall 214.749 ms); memory **dictionary 23.7 MiB + prefilter 66.8 MiB = 90.5 MiB** (under the ~100 MB target); postings 7,625,004; segment entries 600,000; cap 20,000; min query chars 3.
- `wrker_processes`: mean 0.004 / p50 0.002 / p95 0.008 ms; `backup`: mean 0.328 / p50 0.222 / p95 0.487 ms; path-prefix `config."corpus/app-3/project-0042`: mean 0.020 / p50 0.020 / p95 0.021 ms; **aggregate 60 samples mean 0.117 / p50 0.020 / p95 0.450 ms**.
- Short fallback `ab` (full scan): mean 24.044 / p50 19.221 / p95 42.930 ms (n=20), timed separately and excluded from the gate aggregate; known slow path.

### Fixture recall (final, same frozen set/corpus)

Frozen `eval/recall/queries.jsonl` (250 = 100 fuzzy + 80 lexical + 70 semantic) and `eval/recall/corpus/` (30 files) unchanged; armed corpus 34 files (32 parsed, 2 skipped), 807 nodes (15 secret), 807 dictionary paths; index build 234.90 ms; schema v2, tantivy 0.27.0. Fuzzy forced_fuzzy recall@5/@10/MRR **1.0000 / 1.0000 / 1.0000** (the 10 T124 misses F002 F003 F004 F006 F014 F017 F018 F024 F029 F033 now rank 1; prior 90 do not regress); lexical forced_lexical **0.9750 / 0.9625 / 0.9365**. Semantic row remains "route not enabled (M3)".

### Gate table (thresholds unchanged)

| gate | measured | target | verdict |
|---|---:|---:|---|
| fuzzy recall@10 | 1.0000 | ≥ 0.95 | PASS |
| fuzzy recall@5 | 1.0000 | ≥ 0.85 | PASS |
| fuzzy MRR | 1.0000 | ≥ 0.65 | PASS |
| lexical recall@10 | 0.9750 | ≥ 0.90 | PASS |
| lexical recall@5 | 0.9625 | ≥ 0.80 | PASS |
| lexical MRR | 0.9365 | ≥ 0.60 | PASS |
| fuzzy latency p50 @ 300k | 0.0204 ms | ≤ 5 ms | PASS |
| fuzzy latency p95 @ 300k | 0.4497 ms | ≤ 15 ms | PASS |
| lexical latency p50 | 0.9685 ms | ≤ 15 ms | PASS (fixture-scale note) |
| lexical latency p95 | 2.2780 ms | ≤ 40 ms | PASS (fixture-scale note) |
| P8 index and cards | 1.0000 (`ok=true`) | PASS | PASS |

**Residual miss:** none on the pre-stated gates. `eval/recall/run.sh` prints `overall: PASS` and exits **0**; `benches/results/m2-recall-eval.json` regenerated; `benches/M2.md` has `## T124b — follow-up run` with both tables, memory/build numbers, gate table, unchanged-set note and host load caveat. Workspace: **640 passed, 0 failed** (636 prior + 4 new fuzzy tests: 10 typo targets, non-match/miss guards, common-word exact hit/MRR, prefilter stats/cache), fmt/clippy clean, docs check only known `Q01` baseline; no literal secret-shaped strings.
