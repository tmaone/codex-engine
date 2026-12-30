# M2 — Discovery (lexical + fuzzy): results and research sign-off

**Milestone:** M2 (Annex D) · **Closed:** 2026-12-30 · **Sign-off:** researcher ·
**Orders:** ORD-119 … ORD-124b (+ ORD-125 exit doc) · **Records folded:** D243–D250 ·
**Tests:** 640 green (macOS host; CI ubuntu + macOS + docs) · **DoR:** `M2-DoR.md` ·
**Exit checklist:** `tests/M2-EXIT.md` · **Bench:** `benches/M2.md` · **Eval:** `eval/recall/`

## 1. Verdict

M2 is met, with **one requirement honestly partial** and one label corrected. Two of the three
retrieval tiers are real and measured: **fuzzy** (nucleo 0.3.1 ordered-subsequence + a bounded
Damerau edit pass with separator folding, over a sorted path dictionary with a lazy char-posting
prefilter) and **lexical** (tantivy 0.27 BM25F over path/key/value/desc), both through one
`codex recall` CLI returning §25.1 cards; every chunk passes `codex-redact` before indexing and
P8 holds across the index, dictionary, stored documents and cards. The 250-query set
(100 fuzzy / 80 lexical / 70 semantic) is versioned under `eval/recall/`; the pre-stated gates
pass after one recorded miss round (T124: fuzzy recall@10 0.90 and 300k fuzzy latency 17.6 ms
FAIL → T124b fixes, thresholds and query set untouched: fuzzy recall@10 **1.0000**, 300k p50
**0.0204 ms** / p95 **0.4497 ms**; lexical 0.9750 / 0.9625 / 0.9365). The partial: **R25** — the
hybrid requirement also names dense vectors and fusion, which are M3; M2 enables fuzzy + lexical
and the 70 semantic queries wait in the set. The label correction: the M2-DoR header called the
names requirement "R18"; in §B.4 **R18 is `pkg.search`** (M5) — the DoR now reads **R20**
(descriptions indexed as text), the names evidence lives in R27's `cell_path` and the recall
tests (`tests/M2-EXIT.md` note 1).

## 2. Exit criteria (M2-DoR §5) → evidence

| # | criterion | evidence | state |
|---|---|---|---|
| 1 | `codex recall` returns §25.1 cards for both routes; fuzzy first on path-like queries; dedupe/group with `more` | `crates/codex-index/tests/recall.rs`, `crates/codex-cli/tests/recall_cli.rs` (tests/M2-EXIT.md Table A row 1) | ✅ |
| 2 | 250-query set: fuzzy clears its gate, lexical clears its gate; semantic marked not-enabled | `benches/M2.md` T124b gates: fuzzy 1.0000/1.0000/1.0000; lexical 0.9750/0.9625/0.9365; `eval/recall/run.sh` `overall: PASS` exit 0 | ✅ |
| 3 | planted secrets absent from index, dictionary, cards; masked previews only | `crates/codex-index/tests/p8_index.rs`, `crates/codex-redact/tests/p8.rs`; armed run `secrets_checked=5 … ok=true` | ✅ |
| 4 | Annex I latency rows met or miss recorded | fuzzy 300k p50 0.0204 ms / p95 0.4497 ms (≤5/≤15) PASS; lexical p50 0.969 / p95 2.28 ms (fixture scale, noted) | ✅ |
| 5 | fmt/clippy/test green; docs check; `tests/M2-EXIT.md` | 640 tests; fmt/clippy clean; check.py only the known `Q01`; `tests/M2-EXIT.md` | ✅ |

## 3. Tasks → commits

| task | commit | what landed |
|---|---|---|
| T119 | `b887d25` | `codex-redact`: SecretScrubber (value shapes, key names, denylist paths, mask, scrub), P8 tests; GH013 push-protection fix (fixtures built at runtime) |
| T120 | `6020fb6` | `codex-index` part 1: `Card`, `PathDictionary`, nucleo 0.3.1 `fuzzy_match`, `classify` (§25.3) |
| T121 | `d8e416b` | node sources: `ConfigFileSource` (fish/TOML/JSON via `codex-formats`, redaction), `FnSource` (`fn.user.*`), `EnvSource`/`BinSource`/`FsRootSource`; `IndexNode` caps (preview 120 chars, text 4 KB) |
| T122 | `42ef45c` | tantivy 0.27 schema v1 (boosts key 4.0 > path_segments 3.0 > path 2.0 > value_text 1.0 > desc 0.5), `IndexLayout` + `meta.json`, blue-green build, lexical seam, `codex index rebuild|status` |
| T123 | `fa1d06f` | recall engine (literal/prefix/name-ish/natural routing, merge, `more` collapse >3 per source, hints), schema v2 (`cell_path_exact`), `codex recall` CLI |
| T124 | `9318b7b` | corpus (30 files, 796 cells), 250-query set, `recall_eval` runner + `run.sh`, P8 index test, `benches/M2.md` — **two gate misses recorded** (fuzzy recall@10 0.90; 300k p50 17.59 / p95 23.53 ms) |
| T124b | `3839ef6` | OSA distance ≤ 2 with separator folding, score band 3/2/1 (only without a subsequence hit), lazy prefilter (char masks, 64 postings, segment buckets, cap 20 000, min 3 chars); gates PASS |
| T125 | `9cb5164` | `tests/M2-EXIT.md`; README discovery section |

## 4. Numbers (T124b, macOS arm64 M1, release; load ≈7 recorded)

| measure | value |
|---|---:|
| corpus | 30 files baseline / 34 armed; 796 / 807 nodes; 15 secret nodes armed; 807 dict paths |
| index build (armed) | 234.9 ms |
| fuzzy (forced) recall@5 / @10 / MRR | 1.0000 / 1.0000 / 1.0000 |
| lexical (forced) recall@5 / @10 / MRR | 0.9625 / 0.9750 / 0.9365 |
| fuzzy query latency (fixture) p50 / p95 | 1.235 / 1.644 ms |
| fuzzy 300k dict: p50 / p95 (gate aggregate) | 0.0204 / 0.4497 ms (researcher re-run: 0.041 / 0.223) |
| prefilter: build / memory | 214.7 ms / 66.8 MiB (paths 23.7 MiB; total 90.5 MiB; 7.6 M u32 postings) |
| short-query fallback (`ab`, 300k) p50 / p95 | 19.2 / 42.9 ms (full scan; excluded from the gate aggregate, recorded) |
| lexical latency p50 / p95 (fixture) | 0.969 / 2.28 ms |

## 5. Decisions folded (D243–D250)

- **D243** `Card` per §25.1 (`match` serialised as `match`, `more` omitted when None; 16-hex card
  `hash`, full 64-hex fast field; `hint` never executed), `MatchKind` (`Hybrid` reserved for M3).
- **D244** tantivy schema v2 + boosts + `meta.json` + `E_INDEX_VERSION` (schema v1→v2 for
  `cell_path_exact`; `SCHEMA_VERSION` 2, `CHUNKER_VERSION` 1, `embed_model: null`).
- **D245** index layout (`CODEX_CACHE_DIR` → `XDG_CACHE_HOME/codex` → `~/.cache/codex`; 0700 dirs,
  0600 atomic meta) and blue-green build (temp sibling + swap; failure leaves old intact);
  `codex index rebuild|status` bounded host node list.
- **D246** node sources: caps, tier mapping, desc templates, ops from `Caps`, secret handling,
  `fn.user.*` from the registry, shallow `fs` root.
- **D247** recall engine: routes (`LiteralPath` → exact card; prefix → fuzzy restricted; name-ish →
  lexical + fuzzy merged, winner's `match`; natural language → lexical; flag/package fall through
  to lexical), merge/tie rules, `more` collapse on >3 per source, hint templates, shell-view alias
  fallback, `--route semantic` refused (M3), errors.
- **D248** evaluation: corpus, 250-query set rules, runner modes (forced fuzzy/lexical/auto),
  metrics, pre-stated gates (unchanged through the miss round), P8 sweep.
- **D249** fuzzy quality + speed: OSA ≤ 2 with separator folding over the last two dot segments,
  length window + char-mask reject, edit band 3/2/1 only without a subsequence hit; lazy prefilter
  (char masks, 64 postings, segment length buckets, cap 20k, min 3 chars, full-scan fallback);
  determinism/tie-break unchanged.
- **D250** M2 sign-off: met; R25 partial (two of three tiers; semantic M3); R20 in, R18 corrected
  to M5; carried-forward items recorded.

## 6. Carried forward (OPEN-ITEMS)

- **Semantic tier** (embeddings, vector store, RRF fusion, rerank) — M3; the 70 semantic queries
  are already in the set.
- **R18 `pkg.search`** — M5 (package catalogues, `package_desc` field stays empty in M2).
- **`epoch` / `stale`** — 0 / false on every doc and card in M2; threading graph epochs is later.
- **Short-query fuzzy fallback** (1–2 chars full scan, ~19 ms at 300k) — candidate index for short
  queries later.
- **Lexical scale** — fixture-only measurement; a larger lexical bench when a bigger corpus exists.
- **`codex get fn.user.<name>`** and recall indexing beyond the registry nodes — still open from
  M1.5 hand-off (`FnSource` indexes the `fn.user.*` nodes).
- **`FlagLookup` / `PackageIntent`** shapes fall through to lexical (flag seed M6; pkg M5).
- M1.5 items still open (`parse_lang` clean-hour fuzz, `each`, `--dry-run` placeholder, Q124,
  M1 >60 KB gate time).

## 7. Next

M3 — semantic retrieval (§25.2 dense tier, vector store, fusion, rerank; the 70 semantic queries
wait). Network: M9.0 in Annex D (Ring 4, SR-14 + SR-15), not ordered.
