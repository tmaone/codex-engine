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
