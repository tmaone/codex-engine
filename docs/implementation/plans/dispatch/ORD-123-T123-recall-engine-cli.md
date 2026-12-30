# ORD-123 — T123: the recall engine (fuzzy + lexical) and `codex recall`

status: queued for the development session · milestone: M2 · refs: M2-DoR D3/D4/D8 (§25.1 card,
§25.2 two stages, §25.3 query shapes, §25.4 layout); ORD-120 (dict/fuzzy/classify), ORD-122
(schema/build/lexical seam); §14.x ops/hints table in §25.1

## Goal
The user-facing retrieval seam: `recall(layout, query, options) -> RecallResult` in `codex-index`
that routes a query by shape (`classify` + the dictionary) into the **literal-path**, **fuzzy**
and **lexical** stages, merges and ranks, collapses a file's hits into `more`, assembles §25.1
`Card`s with a `hint`, and the CLI `codex recall <query> [--json] [--limit N] [--route auto|fuzzy|lexical]`.
No semantic route (M3), no evaluation set yet (T124).

## Scope (allowed paths)
`crates/codex-index/**`, `crates/codex-cli/src/{recall_cmd.rs, cli.rs, main.rs}`,
`crates/codex-cli/tests/recall_cli.rs`, this order file, one line in `plans/NEXT-STEPS.md`.
May bump `SCHEMA_VERSION` to 2 if you add an exact-path lookup field (see below).

## What to build

- **Exact-path lookup** (`card_for_path(layout, cell_path) -> Result<Option<Card>, CodexError>`):
  add an indexed `cell_path_exact` field (raw tokenizer, one token per path) to the schema and
  bump `SCHEMA_VERSION` to 2 (the index is a cache; a rebuild is expected — record the bump), or
  find an equivalent without schema change: state which. Needed by the literal path and by each
  fuzzy hit.
- **`recall.rs`**:
  - `RecallRoute { Auto, Fuzzy, Lexical }` (semantic is M3 — `--route semantic` is an
    `E_VALIDATION` with "semantic route is not enabled" until M3).
  - `RecallOptions { limit: usize (default 10), route: RecallRoute }`.
  - `RecallResult { cards: Vec<Card>, route_used: Vec<RouteTaken>, total: usize }` (record the
    shape; `route_used` names which stages fired for the query, for the eval harness).
  - **Routing** per §25.3 with the dictionary in hand: `LiteralPath` (exact dictionary hit) →
    the exact card only (no search); `PathPrefix` → fuzzy restricted to the prefix; `NameIsh` →
    lexical **and** fuzzy, merged; `NaturalLanguage` → lexical only; `FlagLookup` → lexical,
    recorded as M2 fallback. `--route` overrides the classifier (fuzzy = dictionary only;
    lexical = BM25 only) — used by T124's per-gate measurement.
  - **Merge** (NameIsh): union by `cell_path`, keep the better rank; the `match` field records the
    winning route (`Fuzzy`/`Lexical`), `Hybrid` is **reserved** for a semantic fusion (M3) and is
    never produced in M2. Ties: higher score, then shorter `cell_path`, then lexicographic.
  - **Collapse**: hits that share a `source` file (a config file path, ignoring `:line:col`) and
    exceed **3** collapse into one card — the top-ranked of the group — with `more: Some(n)` where
    `n` = the number of collapsed hits (the spec's "four ways → one card, `more: 4`"). Record
    the rule and its effect on `total`.
  - **Card assembly**: `rank` 1..n after merge/collapse; `match`; `tier`; `kind`; `value_preview`
    (well under the 120 cap — e.g. 80 chars, record); `value_type`; `source`; `hash` (16-hex);
    `desc`; `desc_origin`; `ops`; `hint` (generated, never executed — templates per domain, e.g.
    config: `codex get <cell_path> · codex set <cell_path> = …`; fn: `call <cell_path>(…)`;
    env: `codex get env.<KEY>`; record the table); `stale: false` (M2 has no staleness), `epoch`
    from the doc (0 in M2); `more` as above.
  - **Errors**: missing index → `E_NOT_FOUND` + "run `codex index rebuild`"; schema mismatch →
    `E_INDEX_VERSION`; empty query → `E_VALIDATION` ("empty query") or empty result — pick and
    record.
- **CLI `codex recall <query>`**: default human table (limit 10) — columns: `#`, `match`,
  `cell_path`, `value` (preview), `source`; `--json` prints the cards array (the §25.1 JSON
  shape, `more` when present); `--limit N`; `--route auto|fuzzy|lexical`; exit 0 with results,
  exit 1 on error in the usual `CODE: message` form; no results → nothing on stdout + a
  one-line note on stderr (record).
- **Tests** (`crates/codex-index/tests/recall.rs`, `crates/codex-cli/tests/recall_cli.rs`):
  build a fixture index (T121 fixtures + a couple more config cells); `shell.fish.config.PATH`
  (exact) → one literal card; `shell.fish.config` prefix → fuzzy restricted; `worker_processes`
  name → lexical + fuzzy merged, no duplicate `cell_path`; `where does my PATH get set` → lexical;
  typo `wrker_processes` → fuzzy hit; a file with 5 matching cells under one source with a
  query matching all → one card `more: 4`; `--json` card validates field names (`match`,
  `more` presence); `--route lexical` excludes fuzzy-only hits and vice versa; planted secret
  absent from every card field; absent index → `E_NOT_FOUND` + hint; `--route semantic` →
  `E_VALIDATION`; two runs produce identical order.

## Acceptance
`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`
green (617 prior tests unchanged); no `unsafe`; no literal secret-shaped strings; `## ACK` /
`## RESULT` (schema bump or not, merge/tie rule, collapse rule, `total` semantics, hint table,
preview cap, empty-query decision); commit + push `main`.

Executor: the **development** session (sequential, `main`); persona per `AGENTS.md`.
Env: host macOS arm64, cargo 1.101; repo `main` at `42ef45c` (T122) — 617 tests green;
`codex-index` has card/dict/fuzzy/query/node/sources/schema/layout/build/lexical;
`codex index rebuild|status` exist; CI runs ubuntu + macOS + docs.

## ACK
