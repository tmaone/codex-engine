# ORD-120 — T120: `codex-index` (part 1) — the `Card`, the path dictionary, the nucleo fuzzy matcher, query-shape detection

status: queued for the development session · milestone: M2 · refs: M2-DoR D1/D3/D4; spec §25.1
(card), §25.2 (fuzzy first when path-like; dictionary is a sorted `Vec<String>`), §25.3 (query
shapes), §25.8 (evaluation later); ORD-119 RESULT (`codex-redact`)

## Goal
Create `crates/codex-index` with the pieces the rest of M2 stands on and **no tantivy yet**:
the §25.1 `Card` type, the sorted path dictionary (`paths.dict`), the nucleo-based fuzzy matcher
over that dictionary, and the query-shape classifier from §25.3. T121 adds the node source, T122
the tantivy schema/index, T123 the recall engine and CLI.

## Scope (allowed paths)
`crates/codex-index/**` (new crate), root `Cargo.toml` (members), `Cargo.lock`, this order file,
one line in `plans/NEXT-STEPS.md`. Dependencies: `nucleo-matcher` (latest stable — record the
version), `serde` + `serde_json` (already in the workspace); `blake3` only if needed. No `unsafe`;
no `unwrap`/`expect` in library code.

## What to build

- **`card.rs` — `Card`** (serde `Serialize`/`Deserialize`, `Debug`, `Clone`), exactly the §25.1
  fields: `rank: u32`, `match`: `MatchKind { Fuzzy, Lexical, Semantic, Hybrid }` (serde lowercase),
  `cell_path: String`, `tier: u8`, `kind: String`, `value_preview: String`, `value_type: String`,
  `source: String`, `hash: String`, `desc: String`, `desc_origin: String` (`"generated"` etc.),
  `ops: Vec<String>`, `hint: String`, `stale: bool`, `epoch: u64`, and `more: Option<usize>`
  (omitted from JSON when `None`; `more: n` when a file is collapsed — the collapsing happens in
  T123, the field lives here). A JSON golden test with the §25.1 example shape (field names,
  `match` values). Document that `hint` is a string for a human/model, never executed.
- **`dict.rs` — `PathDictionary`**: `Vec<String>` kept sorted; `from_paths(iter)`,
  `insert(&str)`/`remove(&str)` (incremental, dedupe), `len()`, `is_empty()`, `contains(&str)`,
  `prefix(&str) -> &[String]` (range via binary search), `write(path)` (newline-delimited, sorted,
  trailing newline, atomic temp+rename 0600), `read(path) -> Result<Self, CodexError>` (sorted
  check on read: a file that is not sorted is an error, not silently sorted — record the code).
  Test: incremental insert/remove sequence equals `from_paths` of the final set; round-trip;
  unicode paths.
- **`fuzzy.rs` — `fuzzy_match(dict, query, limit) -> Vec<FuzzyHit>`**: `nucleo-matcher` (or
  `nucleo`'s `Matcher`/`Config` — smart-case, case-insensitive, `normalize` as nucleo offers);
  score every path (O(paths) — the §25.2 claim), keep the top `limit` by score (ties: shorter path
  then lexicographic — record), return `FuzzyHit { path: String, score: u32 }` sorted desc. The
  §25.3 prefix rule: when the query is a path prefix/partial (contains `.` or `/` or `[`), first
  filter to entries with the matching prefix segment(s) and score those; a query that equals a
  dictionary entry exactly is a literal-path hit (no search — `classify` reports it, the caller
  resolves). Tests: exact, prefix, mid-segment, typo (`wrker` → `worker_processes`), case,
  unicode, empty query (returns nothing — record), limit, stability of ties.
- **`query.rs` — `classify(query) -> QueryShape`** per §25.3: `LiteralPath` (exact dictionary
  hit — the caller passes the dictionary), `PathPrefix` (contains `.`, `/`, `[` and is not a
  literal hit), `NameIsh` (one token, no spaces — lexical + fuzzy), `NaturalLanguage` (spaces),
  `FlagLookup` (query starts with `--` or is quoted flags — routed to the seed later; in M2 it
  falls through to lexical and is recorded as such), `PackageIntent` (record how you detect it or
  leave a `Pkg` variant that M2 never produces — decide and say so). A table test of the §25.3
  examples: `shell.fish.config.paths` (LiteralPath when in the dict), `shell.fish.config`
  (PathPrefix), `worker_processes` (NameIsh), `where does my PATH get set` (NaturalLanguage),
  `--cask` (FlagLookup).
- **`lib.rs`** re-exports; crate docs naming the M2 boundary (no tantivy, no semantic).
- **Note**: never write a literal secret-shaped string in tests (GitHub push protection, see
  ORD-119 RESULT note) — this task should not need any.

## Acceptance
`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`
green (561 prior tests unchanged); `## ACK` / `## RESULT` (decisions: nucleo version/config,
tie-break, empty-query rule, sort-check error code, classify table, any Pkg handling); commit +
push `main` (push-protection note: no literal secret shapes).

Executor: the **development** session (sequential, `main`); persona per `AGENTS.md`.
Env: host macOS arm64, cargo 1.101; repo `main` at `b887d25` (T119) — 561 tests green;
`codex-redact` exists; CI runs ubuntu + macOS + docs.

## ACK
