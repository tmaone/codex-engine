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

Accepted and implemented on branch `main` (development session, sequential). Persona: Principal
Rust Architect (recall API, schema-version bump, typed errors, no `unsafe`/`unwrap`/`expect` in
library code) + Principal AI Developer (routing, merge, eval-ready `route_used`) + Principal
Database Architect (schema-2 exact lookup, index compatibility).

## RESULT

Added `crates/codex-index/src/recall.rs`, `crates/codex-index/tests/recall.rs`, CLI
`crates/codex-cli/src/recall_cmd.rs` + `cli.rs`/`main.rs` wiring, `crates/codex-cli/tests/recall_cli.rs`.
No new dependencies, no `unsafe`, no `unwrap`/`expect` in library code, no literal secret-shaped
strings (runtime-assembled planted secrets).

### Schema bump: `SCHEMA_VERSION = 2`

Added the indexed raw-tokenizer field **`cell_path_exact`** (`STRING` / raw tokenizer, one token
per cell path, not stored, not scrubbed as text; built from the already-scrubbed `cell_path`).
`FIELD_NAMES`/`SchemaFields`/`fields_of` include it, so a v1 cache is refused with
`E_INDEX_VERSION` (both versions in the message, rebuild hint) and `codex index rebuild` writes
v2. `meta.json` now has `schema_version: 2`; the two T122 CLI assertions and T122 schema
documentation were updated from 1 to 2 (all 617 prior tests remain, same count). The exact
lookup is `TermQuery::new(Term::from_field_text(cell_path_exact, path), Basic)`; `lexical_search`
T122 behaviour is unchanged (its new internal scored form feeds recall).

### Recall API (`recall.rs`)

- `RecallRoute { Auto, Fuzzy, Lexical }` (serde lowercase; default `Auto`).
- `RecallOptions { limit: usize (default 10), route: RecallRoute }` (Default, Copy, serde; New/
  with_limit/with_route; `From<&RecallOptions>` so `recall` accepts either value or reference).
- `recall<O: Into<RecallOptions>>(layout, query, options) -> Result<RecallResult, CodexError>`.
- `RecallResult { cards: Vec<Card>, route_used: Vec<RouteTaken>, total: usize }` (serde).
- `RouteTaken { Literal, Fuzzy, Lexical }` (wire strings `literal`/`fuzzy`/`lexical`).
- `card_for_path(layout, cell_path) -> Result<Option<Card>, CodexError>` — exact lookup through
  `cell_path_exact`; returns a `rank = 1`, `match = fuzzy`, 80-char-capped card with hint;
  `None` when absent; absent index `E_NOT_FOUND`, schema mismatch `E_INDEX_VERSION`.
- `hint_for(cell_path)` is public.

### Routing (`route_used`)

| route / shape | stages fired (`route_used`) | behaviour |
|---|---|---|
| explicit `--route fuzzy` | `[Fuzzy]` | dictionary only (`fuzzy_match`, exact dictionary hit resolved to its card) |
| explicit `--route lexical` | `[Lexical]` | BM25 only (lexical seam) |
| Auto `LiteralPath` | `[Literal]` | exact dictionary hit → `card_for_path` only, no search |
| Auto `PathPrefix` | `[Fuzzy]` | fuzzy restricted to the prefix |
| Auto `NameIsh` | `[Lexical, Fuzzy]` | lexical + fuzzy merged by `cell_path` |
| Auto `NaturalLanguage` | `[Lexical]` | lexical only (semantic is M3) |
| Auto `FlagLookup` | `[Lexical]` | M2 lexical fallback (the flag seed is M6) |
| Auto `PackageIntent` | `[Lexical]` | never produced by `classify` in M2; defensive fallback |

Shell-view fallback (convenience over canonical T121 cells): `shell.fish.config.<key>`,
`shell.fish.config.paths` (alias of `PATH`), `shell.fish.functions.<name>`,
`shell.fish.abbreviations.<name>`, `shell.fish.confd.<name>.<key>` resolve to the canonical
`config."<file>".<suffix>` cell when the alias itself is not in the dictionary; the returned card
carries the shell-view path, and a `shell.fish.*` prefix is fuzzy-matched over the synthesized
alias dictionary. An index with explicit shell paths behaves unchanged (fallback only when the
query is not a dictionary entry / normal fuzzy found nothing).

### Merge and tie rule (NameIsh)

Union by `cell_path`. Each stage candidate has its stage-local 1-based rank and score (nucleo
`u32` for fuzzy, tantivy BM25 `f32` for lexical); a duplicate keeps the better candidate under
the comparator `rank ascending`, then `score descending`, then shorter `cell_path` (Unicode
scalar count), then lexicographic `cell_path`. Final merged order is the same comparator. The
winner's route is the card's `match` (`Fuzzy` or `Lexical`); **`Hybrid` is never produced in M2**
(reserved for M3 semantic fusion). Explicit fuzzy hits remain `Fuzzy`; lexical hits `Lexical`.

### Collapse rule and `total`

Group key is the `source` file (strip trailing `:<line>:<col>` or `:<line>`; plain path-like
sources with `/`, `~`, or a config extension also count; origin labels `env`, `bin`, `fs` do
not). A group with **more than 3** hits (`COLLAPSE_THRESHOLD = 3`) collapses to its top-ranked
hit only, with `more = Some(group_len - 1)` — the number of additional collapsed hits, so 5
matching cells under one file → one card with **`more: 4`** (order test); groups of ≤3 and
non-file sources are kept as-is. Collapse happens after merge and before the `limit` truncation;
final cards are ranked 1..n after collapse/truncation. **`total` = the number of unique merged
`cell_path`s before file collapse and before the limit truncation** (5 in the collapse case;
`cards.len()` may be smaller). `limit == 0` returns empty cards/route/total 0 after index checks.
Empty/whitespace query → `E_VALIDATION` with message `empty query` (chosen over empty result).

### Card assembly

`rank` 1..n; `match` winning route; `tier`, `kind`, `value_type`, `source` (scrubbed stored
fields); `value_preview` capped at **80** Unicode scalar values (**79 + `…`** when cut;
`RECALL_PREVIEW_MAX_CHARS = 80`, secret mask `••••••` unchanged); `hash` stored 16-hex;
`desc`, `desc_origin`, `ops`; `stale = false`; `epoch` from the stored doc (0 in M2); `more` as
above. **Hint templates (generated strings, never executed):**

| domain | hint |
|---|---|
| `config`, `shell` | `codex get <cell_path> · codex set <cell_path> = …` |
| `fn` | `call <cell_path>(…)` |
| `env` | `codex get <cell_path>` (cell paths are already `env.<KEY>`) |
| `bin`, `fs`, other | `codex get <cell_path>` |

### Errors

Absent index → `E_NOT_FOUND` with message/hint `run `codex index rebuild`` (meta or dictionary
missing); schema mismatch / missing v2 fields → `E_INDEX_VERSION` with both versions and the
rebuild hint; empty query → `E_VALIDATION` (`empty query`); malformed query fallback as T122
(quoted retry then `E_PARSE`); I/O/tantivy failures → `E_UNAVAILABLE`.

### CLI (`codex recall`)

`codex recall <query> [--json] [--limit N] [--route auto|fuzzy|lexical]`; the query positional
allows hyphen values (`codex recall --cask …`). `--route semantic` parses and exits 1 with
`E_VALIDATION: semantic route is not enabled (M3)` (checked before touching the index).
Human table columns `#  match  cell_path  value  source` (preview as stored 80-capped, header
row, aligned, trailing whitespace trimmed). `--json` prints the cards array only (§25.1 JSON:
`rank`, `match`, …, `more` only when present). Default limit 10. Exit 0 with results; no results
→ empty stdout + one line `no matches` on stderr, exit 0; errors `CODE: message` on stderr,
exit 1. Reuses `recall`, so shell aliases work from the CLI too.

### Tests / gates

17 new tests: recall lib 2 (preview cap/source file key, hint table), `tests/recall.rs` 11
(literal exact, card_for_path + 80 cap, prefix fuzzy + collapse, shell alias literal/prefix,
NameIsh merge/dedupe, natural-language PATH, typo fuzzy + route overrides, 5-cell collapse
`more: 4`, errors/empty/schema mismatch, planted-secret absence, determinism), CLI
`tests/recall_cli.rs` 4 (absent/semantic, JSON/table, collapse/route/no-results/limit/flag
query, planted secret). `cargo test --workspace` **634 passed, 0 failed** (617 prior tests +
17 new); `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D
warnings` clean; `python3 tools/docs/check.py` only the known `Q01` baseline. Committed on
`main`; push blocked by the unattended remote-write guard and reported to the user.
