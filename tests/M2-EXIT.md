# M2 Exit Checklist — Discovery (lexical + fuzzy)

**Milestone:** M2 · **Date:** 2026-12-30 · **Orders:** ORD-119 … ORD-124b (T119–T124b; this
closing document is ORD-125/T125) · **Host:** macOS arm64, Apple M1, 8 CPUs, 16 GiB, macOS
27.3.1 (build 26C91), rustc 1.101.0.

**Tests:** 640 passed, 0 failed (`cargo test --workspace`). **Schema:** v2, tantivy 0.27.0.
**Bench:** [`benches/M2.md`](../benches/M2.md) (T124b final run; raw JSON
[`benches/results/m2-recall-eval.json`](../benches/results/m2-recall-eval.json)).
**Evaluation:** [`eval/recall/queries.jsonl`](../eval/recall/queries.jsonl) (250 = 100 fuzzy +
80 lexical + 70 semantic), corpus [`eval/recall/corpus/`](../eval/recall/corpus/) (30 files,
796 cells baseline; 807 armed with run-time planted secrets), runner
[`eval/recall/run.sh`](../eval/recall/run.sh).

This file maps M2-DoR §5 (exit criteria 1–5) and the M2-closed requirements (M2-DoR B.4) to
concrete tests, commands, files and measurements. No code, query set or corpus is changed by
this checklist. Every evidence name below resolves in the tree at this milestone.

## Table A — M2-DoR §5 exit criteria

| # | Exit criterion (M2-DoR §5) | Evidence (tests / commands / files) |
|---|---|---|
| 1 | `codex recall` returns §25.1 cards on the fixture corpus for both routes; fuzzy fires first on path-like queries; dedupe/group with `more` works. | **Index/engine tests** (`crates/codex-index/tests/recall.rs`): `literal_path_returns_one_exact_card_without_search`, `card_for_path_is_exact_and_caps_preview_at_80`, `prefix_routes_to_fuzzy_restricted_by_prefix`, `name_ish_merges_lexical_and_fuzzy_without_duplicates`, `natural_language_routes_to_lexical_and_answers_path`, `typo_is_found_by_fuzzy_and_route_override_separates_stages`, `five_hits_under_one_file_collapse_to_one_card_with_more_4`, `route_used_errors_and_empty_query`, `shell_view_fish_aliases_resolve_literal_and_prefix_queries`, `two_runs_produce_identical_order`. **CLI tests** (`crates/codex-cli/tests/recall_cli.rs`): `recall_json_and_table_surfaces_work_after_rebuild`, `collapse_more_route_overrides_and_no_results_note`, `recall_before_rebuild_is_not_found_and_semantic_is_validation`. **Card shape** (`crates/codex-index/tests/card.rs`): `card_golden_shape_round_trips_and_omits_more_when_none`, `more_is_present_when_a_file_is_collapsed`, `match_kind_wire_names_are_lowercase`; implementation `crates/codex-index/src/recall.rs` (`recall`, `RouteTaken`, `Card::more`) and `card.rs`. |
| 2 | 250-query set: fuzzy clears its gate, lexical clears its gate (numbers in `benches/M2.md`, eval under `eval/recall/`); the semantic subset is marked not-enabled (M3). | **Final T124b gate rows** (`benches/M2.md` `## T124b — follow-up run`): fuzzy recall@5 **1.0000**, recall@10 **1.0000**, MRR **1.0000**; lexical recall@5 **0.9625**, recall@10 **0.9750**, MRR **0.9365**. **Runner:** `bash eval/recall/run.sh` prints `overall: PASS` and exits **0** (T124b); **300k fuzzy latency** p50 **0.0204 ms** / p95 **0.4497 ms**. **Semantic row:** `semantic: route not enabled (M3)` (70 queries; `eval/recall/README.md`, `benches/M2.md`, JSON `queries.subset_counts`). **Artifacts:** `eval/recall/queries.jsonl`, `eval/recall/corpus/`, `eval/recall/run.sh`, `crates/codex-index/examples/recall_eval.rs`, `benches/results/m2-recall-eval.json`. **History:** T124 recorded fuzzy recall@10 0.9000 (10 subsequence misses) and 300k fuzzy latency 17.59/23.53 ms FAIL; T124b's edit pass + lazy prefilter closed both, with the frozen query set/corpus and unchanged gates. |
| 3 | Planted secrets (value shapes + denylist files) are absent from the index, the dictionary and every card (`tests/` P8 test + an index-dump check); masked previews only. | **Index/card P8 test** (`crates/codex-index/tests/p8_index.rs`): `p8_secret_never_enters_index_dictionary_or_cards` (secret node flags/`••••••`/empty `value_text`; dictionary paths only; stored-document JSON sweep; every indexed field tokenised per field incl. raw `cell_path_exact` → zero hits; secret key name searchable/value not; embedded secret scrubbed to `<REDACTED:secret>`; `card_for_path`), `p8_denylisted_paths_and_config_source_secret_nodes` (`.netrc` + `.docker/config.json`). **Redaction core** (`crates/codex-redact/tests/p8.rs`): `positive_value_shapes_are_all_scrubbed`, `key_names_are_classified_case_insensitively_by_token`, `denylist_paths_return_the_reason`, `mask_preview_is_always_six_bullets`, `adversarial_long_inputs_are_linear_and_bounded`, `planted_secrets_are_scrubbed`. **Other surfaces:** `crates/codex-index/tests/index.rs::planted_secret_is_not_searchable_or_stored`, `crates/codex-index/tests/recall.rs::planted_secret_is_absent_from_every_card_field`, `crates/codex-cli/tests/recall_cli.rs::planted_secret_is_absent_from_cli_output`, `crates/codex-index/tests/nodes.rs::secret_key_whole_secret_and_embedded_secret_are_handled`, `crates/codex-index/tests/nodes.rs::denylisted_config_path_marks_all_nodes_secret`. **Armed runner line:** `armed=true secrets_checked=5 secret_nodes=15 planted_secret_nodes=7 planted_embedded_nodes=1 stored_docs=807 raw_index_files_checked=24 ok=true` (`benches/M2.md` P8 section; JSON `p8.ok=true`, `leaks=[]`). |
| 4 | Annex I latency rows met or the miss recorded with numbers (`benches/M2.md`). | **Fuzzy @ 300k paths** (T124b final): p50 **0.0204 ms** (target ≤ 5 ms) / p95 **0.4497 ms** (target ≤ 15 ms) — PASS; 300k synthetic dictionary `crates/codex-index/examples/recall_eval.rs` (`run_synthetic_fuzzy`), prefilter build 214.746 ms, memory 23.7 MiB paths + 66.8 MiB prefilter = 90.5 MiB. **Lexical:** p50 **0.9685 ms** (target ≤ 15 ms) / p95 **2.2780 ms** (target ≤ 40 ms) — PASS on the fixture corpus only (small-corpus caveat below). **Evidence:** `benches/M2.md` `## T124b — follow-up run` latency + gate tables; `benches/results/m2-recall-eval.json` `synthetic_fuzzy`, `lexical_latency`, `gates` (`gates_passed: true`); T124's recorded misses are superseded by the T124b PASS table. |
| 5 | `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` green; docs check clean; `tests/M2-EXIT.md` maps 1–4. | **Commands and results at this milestone:** `cargo fmt --all -- --check` → exit 0; `cargo clippy --workspace --all-targets -- -D warnings` → exit 0; `cargo test --workspace` → **640 passed, 0 failed** (test-result sums); `python3 tools/docs/check.py` → `records: 805` (M2 base before the SR-15 fold was 804; SR-15 is commit `b11ef47` now in HEAD, outside T125), `ids referenced without record: Q01`, `duplicate record ids: none` (the pre-existing Q01 baseline; no new undefined/duplicate IDs — see notes); `bash eval/recall/run.sh` → exit 0, `overall: PASS`; this file `tests/M2-EXIT.md` is the mapping of criteria 1–4. |

## Table B — requirements (M2-DoR B.4)

| Requirement | What M2 closes / provides | Evidence |
|---|---|---|
| **R18 — names** (label used in M2-DoR; cell paths/names) | `codex recall` returns cell paths/names on the card (`cell_path`), for literal, prefix, name-ish and lexical routes; the card's `cell_path` is the stable name carried through API and CLI table/JSON. | `Card.cell_path` in `crates/codex-index/src/card.rs`; `crates/codex-index/tests/recall.rs` tests `literal_path_returns_one_exact_card_without_search`, `card_for_path_is_exact_and_caps_preview_at_80`, `prefix_routes_to_fuzzy_restricted_by_prefix`, `name_ish_merges_lexical_and_fuzzy_without_duplicates`, `natural_language_routes_to_lexical_and_answers_path`, `typo_is_found_by_fuzzy_and_route_override_separates_stages`; CLI `crates/codex-cli/tests/recall_cli.rs::recall_json_and_table_surfaces_work_after_rebuild`; see **Discrepancy 1** below: current spec/records R18 is `pkg.search`, not names. |
| **R25 — two of three tiers** | Fuzzy (nucleo 0.3.1 ordered-subsequence + bounded Damerau edit pass) and lexical (tantivy 0.27 BM25F) are enabled and routed; dense vectors / semantic fusion are deferred to M3, with 70 semantic queries already frozen in the evaluation set. | `crates/codex-index/src/fuzzy.rs` (`fuzzy_match`, `FUZZY_CANDIDATE_CAP`, `FUZZY_PREFILTER_MIN_CHARS`, `FUZZY_EDIT_DISTANCE_MAX`) and tests `crates/codex-index/tests/fuzzy.rs` (incl. `corpus_typos_and_separator_mismatch_find_their_cells`, `common_words_do_not_drown_the_exact_segment_hit`, `prefilter_stats_cover_the_dictionary_and_cache`); `crates/codex-index/tests/index.rs::lexical_search_answers_value_and_key_words_with_card_fields`; `crates/codex-index/src/recall.rs` route tests; `benches/M2.md` T124b fuzzy + lexical gate rows; semantic marked `route not enabled (M3)` in `eval/recall/queries.jsonl` (70 lines) and runner output. R25's record names the full three-tier hybrid; M2 closes two tiers only (see Discrepancy 2). |
| **R27 — cards** | Every hit is the same §25.1 `Card` on both surfaces: `rank`, `match` (Rust `match_kind`), `cell_path`, `tier`, `kind`, `value_preview`, `value_type`, `source`, `hash`, `desc`, `desc_origin`, `ops`, `hint`, `stale`, `epoch`, and optional `more`; JSON uses `match` and omits `more` when `None`. | `crates/codex-index/src/card.rs` (`Card`); `crates/codex-index/tests/card.rs` (`card_golden_shape_round_trips_and_omits_more_when_none`, `more_is_present_when_a_file_is_collapsed`, `match_kind_wire_names_are_lowercase`); `crates/codex-index/tests/recall.rs` (`literal_path_returns_one_exact_card_without_search`, `card_for_path_is_exact_and_caps_preview_at_80`, `five_hits_under_one_file_collapse_to_one_card_with_more_4`, `two_runs_produce_identical_order`); CLI `crates/codex-cli/tests/recall_cli.rs` (`recall_json_and_table_surfaces_work_after_rebuild`, `collapse_more_route_overrides_and_no_results_note`). |
| **P8 — redaction for the index** | Planted value shapes and denylisted files never enter the index, dictionary or cards; secret previews are masked; stored documents, every indexed field and raw index files are swept; embedded secrets are scrubbed. | `crates/codex-index/tests/p8_index.rs` (`p8_secret_never_enters_index_dictionary_or_cards`, `p8_denylisted_paths_and_config_source_secret_nodes`); `crates/codex-redact/tests/p8.rs` (listed under criterion 3); `crates/codex-index/tests/index.rs::planted_secret_is_not_searchable_or_stored`; `crates/codex-index/tests/recall.rs::planted_secret_is_absent_from_every_card_field`; `crates/codex-cli/tests/recall_cli.rs::planted_secret_is_absent_from_cli_output`; armed runner P8 line in criterion 3. |

## Smoke block (human-runnable, temp HOME only)

Never point this at the real config. Build the binary once, then use a temp `HOME`,
`CODEX_CACHE_DIR` and `CODEX_CONFIG_HOME`:

```bash
cargo build --release -p codex-cli
WORK="$(mktemp -d)"
export HOME="$WORK/home" CODEX_CACHE_DIR="$WORK/cache" CODEX_CONFIG_HOME="$WORK/config"
mkdir -p "$HOME/.config/fish" "$CODEX_CONFIG_HOME"
printf 'set -gx WORKER_PROCESSES 4\nset -gx EDITOR vim\n' > "$HOME/.config/fish/config.fish"

./target/release/codex index rebuild --json
# expected shape: JSON stats object with counts (`nodes`, `secret_nodes`, `domains`,
# `dict_len`, …); the index is written under $CODEX_CACHE_DIR/index

./target/release/codex index status
# expected shape: text with `built_at:`, `schema_version: 2`, `chunker_version: 1`,
# `tantivy_version: 0.27.0`, and the counts; `--json` instead returns meta.json fields
# `schema_version`, `chunker_version`, `embed_model`, `built_at`, `counts`, `tantivy_version`

./target/release/codex recall worker_processes
# expected shape: table header `#  match  cell_path  value  source`; one row carrying
# `config."<…>/config.fish".WORKER_PROCESSES` and `match` fuzzy or lexical

./target/release/codex recall worker_processes --json
# expected shape: JSON array of §25.1 cards: `rank`, `match`, `cell_path`, `tier`, `kind`,
# `value_preview`, `value_type`, `source`, `hash`, `desc`, `desc_origin`, `ops`, `hint`,
# `stale`, `epoch` (and `more` only when a file's hits are collapsed)
```

The corresponding CLI tests are `crates/codex-cli/tests/index_cli.rs`
(`status_before_rebuild_is_not_found_with_rebuild_hint`,
`rebuild_json_then_status_json_round_trip`, `rebuild_and_status_text_surfaces`) and
`crates/codex-cli/tests/recall_cli.rs`; they use temp HOME/XDG/`CODEX_CACHE_DIR` and never
read the real config.

## Known limits (honest, from `benches/M2.md` and M2 scope)

Semantic retrieval is absent until M3: the 70 semantic queries are written down in
`eval/recall/queries.jsonl` but the route is not enabled and the runner reports "route not
enabled (M3)". The fixture corpus is small (807 armed docs), so the lexical p95 (2.2780
ms) is a fixture-corpus measurement only, not a scale claim; the Annex I fuzzy scale number
comes from the 300k synthetic dictionary. The 1–2 character fuzzy fallback deliberately
stays a full scan (`min_query_chars = 3`): `ab` measured p50 19.221 ms / p95 42.930 ms at
300k, timed separately and excluded from the gate aggregate. In M2 `epoch` is 0 on every
indexed document/card and `stale` is false (no graph-epoch threading yet). `FlagLookup`
falls through to lexical in M2 (the flag seed is M6) and `PackageIntent` is never produced
in M2 (package catalogues/`package_desc` are M5; query tests
`crates/codex-index/tests/query.rs::flag_lookups_cover_double_dash_single_dash_and_quotes`
and `package_intent_variant_exists_but_m2_never_returns_it`). `fn.user.*` routines beyond
the registry nodes are an M2 hand-off from M1.5: `FnSource` indexes the `fn.user.*` mounted
registry nodes (`crates/codex-index/src/fn_source.rs`,
`crates/codex-index/tests/nodes.rs::fn_source_exposes_routines_with_signature_desc_source_and_call_op`,
and `index_cli`/`recall` fixture paths), but `codex get fn.user.<name>` is still not a CLI
surface.

## Discrepancies / notes found while mapping

1. **R18 label vs record.** M2-DoR's header calls R18 "names"; the current spec §B.4 /
   `docs/implementation/records/req/R0018-pkg-search-terminal-file-manager-searches-what.md`
   defines **R18** as `pkg.search "terminal file manager"` (Discovery, package catalogue — M5), not names. Table B records the cell-path
   evidence for the "names" intent under M2-DoR's label; no normative record was edited
   here. The M2 card/name evidence is R27's `cell_path` and the recall tests.
2. **R25 partial closure.** R25's record describes the full hybrid (fuzzy + BM25 + dense
   vectors, §25); M2 enables two of three tiers (fuzzy + lexical) as stated in M2-DoR;
   semantic/vector fusion remains M3, with 70 semantic queries reserved.
3. **Docs check baseline.** `python3 tools/docs/check.py` prints `records: 805` after the
   SR-15 fold (`b11ef47`, outside T125; 804 at the T124b base), `ids referenced without
   record: Q01`, `duplicate record ids: none` and exits 1 on the pre-existing `Q01`
   baseline; the baseline is unchanged from T120–T124b and no M2 record ID was added or
   duplicated here. If "clean" requires exit 0, Q01 is the one open item.
4. **JSON timing regeneration.** `benches/results/m2-recall-eval.json` was regenerated in
   researcher verification commit `84c0441` after T124b; recall values and every gate
   verdict/P8 line are identical, while repeated latency/build samples differ slightly
   (e.g. fuzzy 300k p50 0.0407 ms in that JSON vs 0.0204 ms in the T124b final run quoted
   in `benches/M2.md`; both PASS). This document quotes `benches/M2.md` T124b as ordered;
   the raw JSON is the latest verification sample.
