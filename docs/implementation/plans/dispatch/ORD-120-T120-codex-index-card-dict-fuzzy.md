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

Accepted and implemented on branch `main` (development session, sequential). Persona: Principal
Rust Architect (crate boundaries, serde card, sorted dictionary with atomic 0600 write, no
`unsafe`, no `unwrap`/`expect` in library code) + Principal AI Architect (nucleo config, fuzzy
tie-break/prefix routing and §25.3 query-shape table).

## RESULT

Added `crates/codex-index` (`lib.rs`, `card.rs`, `dict.rs`, `fuzzy.rs`, `query.rs` and
`tests/{card,dict,fuzzy,query}.rs`), root workspace member, `Cargo.lock`. Dependencies:
`nucleo-matcher = "0.3.1"` (lock resolves transitive `unicode-segmentation 1.14.0`),
`serde`/`serde_json` (already used in the workspace) and `codex-proto` (for `CodexError`);
`blake3` was not needed (no hashes computed in T120). No `unsafe`; no `unwrap`/`expect` in library
code; no literal secret-shaped strings in tests.

### Card (`card.rs`)

`Card` is `Debug + Clone + PartialEq + Eq + Serialize + Deserialize` with exactly the §25.1
fields in spec order: `rank: u32`, `match_kind: MatchKind` serialized as JSON `match` (the Rust
field is `match_kind` because `match` is a keyword, matching the workspace's `ty` → `"type"`
precedent), `cell_path`, `tier`, `kind`, `value_preview`, `value_type`, `source`, `hash`, `desc`,
`desc_origin`, `ops`, `hint`, `stale`, `epoch`, and last `more: Option<usize>` with
`#[serde(default, skip_serializing_if = "Option::is_none")]`. `MatchKind { Fuzzy, Lexical,
Semantic, Hybrid }` is `#[serde(rename_all = "lowercase")]` plus `as_str()`. Documented that
`hint` is a string for a human/model to read and is never executed (§19.3, §25.1). Golden test
parses the §25.1 example, asserts every field and the absent-`more` JSON, and exercises
`more: Some(4)`.

### PathDictionary (`dict.rs`)

Sorted, deduplicated `Vec<String>`. `from_paths` sorts/dedupes; `insert(&str) -> bool` and
`remove(&str) -> bool` maintain order by binary search and dedupe; `len`, `is_empty`,
`contains`, `as_slice`; `prefix(&str) -> &[String]` returns the contiguous range by binary search
(`partition_point` lower bound + `starts_with` upper bound). `write(&Path)` writes newline-
delimited sorted paths with a trailing newline (empty dictionary → empty file), to a sibling temp
file created `create_new` mode `0600` (Unix), `sync_all`, atomic `rename` onto the target, best-
effort parent directory sync; errors are coded (`E_NOT_WRITABLE` / `E_DIR_NOT_WRITABLE`), temp
files are removed on failure. `read(&Path)` parses `str::lines()` and **validates strictly
increasing order** (duplicates and blank lines refused): a not-strictly-sorted file returns
`E_VALIDATION` (`UNSORTED_ERROR_CODE = ErrorCode::Validation`, message names the path and line)
— never silently sorted; a missing file is `CodexError::NotFound`, other read errors
`E_UNAVAILABLE`. Paths are sorted by Rust `String` order (bytewise Unicode scalar order).

### Fuzzy (`fuzzy.rs`)

`fuzzy_match(&PathDictionary, &str, limit) -> Vec<FuzzyHit { path: String, score: u32 }>`.
`nucleo-matcher 0.3.1`, `Config::DEFAULT` with `ignore_case = true`, `normalize = true`,
`prefer_prefix = false`; the needle is preprocessed with `chars::to_lower_case` +
`chars::normalize` as nucleo requires (the haystack is normalized by the matcher). **Case
decision:** matching is case-insensitive for every query (nucleo's `Config::DEFAULT`; no
smart-case uppercase sensitivity — recorded choice).

- **Empty-query rule:** `query.trim().is_empty()` (including `""` and whitespace-only) returns
  `Vec::new()`; `limit == 0` also returns empty.
- **Exact literal rule:** binary-search the dictionary first; an exact entry is returned alone
  with `score = u32::MAX` (literal-path short-circuit; the caller resolves it via
  `classify → LiteralPath`).
- **Path-like prefix rule:** a query containing `.`, `/` or `[` first filters to
  `dict.prefix(query)` (sorted prefix range); if that range is empty, a case-folded
  prefix scan over the dictionary is the fallback (so `SHELL.FISH.CONFIG` finds
  `shell.fish.config.*`). Only those entries are scored. Non-path queries score every path
  (`O(paths)`, §25.2 claim).
- **Tie-break:** score descending, then shorter path (Unicode scalar count) ascending, then
  lexicographic path ascending; output is truncated to `limit`. Stable across calls (tested).
- Nucleo default scoring; exact literal score sentinel above. Tests cover exact, prefix
  filtering, case-insensitive prefix, mid-segment (`config`, `processes`), typo
  (`wrker` → `worker_processes`), case (`WORKER`, mixed), unicode (`config.café` exact, `cafe`
  normalized, `CAFÉ`), empty/whitespace, limit, and stable ties (`ab.cd`/`ab.ce`/`ab.cf`,
  shorter-first `ab.ce` before `ab.ce.x`).

### Query shapes (`query.rs`)

`classify(query: &str, dict: &PathDictionary) -> QueryShape`; `is_path_like(query)` is true when
the query contains `.`, `/` or `[`. Precedence and table:

| query | shape | rule |
|---|---|---|
| `shell.fish.config.paths` (in dict) | `LiteralPath` | exact dictionary hit first — resolve, no search |
| `shell.fish.config` | `PathPrefix` | not literal; contains `.`/`/`/`[` → fuzzy filtered by prefix |
| `worker_processes` | `NameIsh` | one token, no spaces/markers → lexical + fuzzy |
| `where does my PATH get set` | `NaturalLanguage` | whitespace (also empty/whitespace-only) → semantic + lexical (M2 lexical) |
| `--cask` / `"--cask"` / `-prune` | `FlagLookup` | trimmed starts `--`; single `-` followed by `-` or ASCII letter (`-prune`); or a quoted string whose inner starts as a flag; M2 falls through to lexical (seed is M6) |
| `terminal file manager` | **not produced in M2** | `QueryShape::PackageIntent` variant exists for §25.3 completeness; `classify` has **no package heuristic** and never returns it (package metadata/corpus and detection are M5) |

Literal hit is checked before flags/path markers; flags before path-like; path-like before
natural language; a single token with no markers is `NameIsh`. Flag table tests include quoted
and double-dash forms, lone `-`, negative number `-1` (not a flag), quoted prose (not a flag).

### Tests / gates

29 new tests — `card` 3, `dict` 9 (incl. incremental insert/remove equality, prefix ranges,
unicode, 0600 mode, atomic replacement, E_VALIDATION unsorted/duplicate/blank, missing =
NotFound), `fuzzy` 10, `query` 7. `cargo fmt --all -- --check` clean; `cargo clippy --workspace
--all-targets -- -D warnings` clean; `cargo test --workspace` **590 passed, 0 failed** (561 prior
unchanged + 29 new); `python3 tools/docs/check.py` only the known `Q01` baseline. Committed on
`main`; push blocked by the unattended remote-write guard and reported to the user.
