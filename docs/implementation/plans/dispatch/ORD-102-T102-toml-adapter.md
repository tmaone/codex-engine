# ORD-102 — T102: the TOML adapter (`toml_edit`)

status: queued for the development session · milestone: M1 · refs: M1-DoR D3 + T102; spec §7.3 (TOML
row, V19 caveats), §24.1, §24.3, §24.4; DEPENDENCIES.md pick `toml_edit 0.25.x`

## Goal
`codex-formats` gains a TOML adapter (`id = "toml"`) built on `toml_edit`, comment- and
whitespace-preserving like the JSON adapter: parse into the shared `Document`/CST-lite vocabulary,
plan `set` / `+=` / `-=` with anchored byte-exact splices, the missing-key rule, V19 caveats made
explicit, W1–W6 `validate`. No filesystem writes.

## Scope (allowed paths)
`crates/codex-formats/**`, root `Cargo.toml` / `Cargo.lock`, this order file, one line in
`plans/NEXT-STEPS.md`. **`codex-proto` is NOT in scope** — it already has everything (`ErrorCode`,
`ErrorPayload`, `CodexError::Coded`).

## What to build (M1-DoR D3)

- **Dependency**: `toml_edit = { version = "0.25", features = ["preserve_order"] }` — the only new
  dependency (no `toml` crate, nothing else).
- **`toml.rs`: `TomlAdapter`** (`pub`, exported from `lib.rs`, `id()` = `"toml"`), implementing the
  existing `Adapter` trait exactly as `JsonAdapter` does.
  - `parse`: `toml_edit` document → `Document` with the shared CST-lite `Node` vocabulary and byte
    spans (table headers / dotted keys / tables become `Object` + `Member` nodes rooted at the
    document object; inline tables/arrays are `Object`/`Array`; comments are trivia and never
    become nodes). The value view is `DataValue` (strings, ints, floats, bools, arrays, tables).
    Parsing never reformats and never panics: a syntax error is `E_PARSE` with a span
    (`line:col`), an invalid UTF-8 input / UTF-16 BOM is `E_ENCODING`, over the 4 MB cap is
    `E_TOO_LARGE`. Decide and record how TOML datetimes (offset/local date/time) map into
    `DataValue` (they have no `DataValue` type): e.g. kept as string scalars with the original
    source text and a documented rule that a `set` on such a cell replaces it with the requested
    scalar's TOML syntax.
  - `plan`: `Set` replaces the target value's bytes; `+=` appends to an array (inline and
    multi-line arrays: preserve the existing layout — a multi-line array keeps one element per
    line and its indentation/trailing comma style), `+=` on a table adds the value's entries
    (existing key → `E_VALIDATION` "map: use `=`", non-table value → `E_UNSUPPORTED`); `-=` removes
    an array element (never a dangling comma) or deletes a key named by a string value (absent →
    no-op warning; removing a whole `[table]` is `E_UNSUPPORTED`); `-=` on a scalar → `E_UNSUPPORTED`.
    `Set` on a scalar keeps the existing scalar's style where TOML has one (`"basic"` vs
    `'literal'` string, `"""`/`'''` multi-line): define the re-render rule for the new value and
    pin it in tests.
  - **Missing-key creation rule for TOML** (one documented function, exact bytes in a test): a
    missing key inside an existing table is inserted after the table's last key/value line with
    the table's existing indentation; a missing table is appended at EOF as `[table]` with the
    key under it; the file's final-newline convention is respected (create one if absent).
  - **V19 caveats made explicit**: detect the cases §7.3 V19 names (dotted-key reorder, trailing
    newline normalisation, table re-serialisation) and refuse with `E_VALIDATION` + a hint when
    the plan's re-parse would not hold W3; never silently reformat untouched bytes.
  - `validate`: reuse the generic W1–W6 helpers the JSON adapter built (W3 splice identity,
    W2 type-strict read-back, W4 line endings, W5 UTF-8/BOM, W6 cap); share them instead of
    duplicating; JSON tests must stay untouched and green.
  - `sniff`: extension hint `.toml` → `Weak`; content heuristic documented (a `[table]` header or
    `key = value` line at top level → `Weak`; nothing is `Strong` from content except a parseable
    document? choose and record). `capabilities()`: writable, comment-preserving, not
    block-granular, needs CST (§7.3 TOML row).
- **Tests** (`crates/codex-formats/tests/toml_adapter.rs`):
  - comments above/below/inside a table survive a `set` byte-for-byte; a realistic config
    (comments, blank lines, inline tables, arrays, `[section]`s) where one key changes → every
    other byte identical (golden byte test);
  - `set` string / integer / float / bool / array / inline table, inside `[table]`, dotted keys;
  - missing key in existing table, missing table at EOF, final-newline creation;
  - `+=` array append (inline + multi-line), `+=` table add, `-=` key, `-=` array element (first,
    middle, last, lone); refusals: `+=` on existing key, `-=` table, scalar `-=`, non-table value
    (`E_UNSUPPORTED`);
  - V19 refusals; W2 type-strict (`"4"` ≠ `4`, `4` vs `4.0`); W4 CRLF; W5 BOM; W6 cap;
    `E_ANCHOR_GONE` when the table/key vanished between parse and re-resolve;
  - datetimes: parse + the documented `set` rule.

## Acceptance
`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`
green (JSON tests unchanged); no `unsafe`; `python3 tools/docs/check.py` no new findings; append
`## ACK` / `## RESULT` (decisions: datetime mapping, string-scalar re-render rule, missing-key
rule, sniff heuristic, capabilities row); commit + push `main`.

Executor: the **development** session, working sequentially in the main checkout on branch `main`;
persona per repo `AGENTS.md` (name your principal mode(s) first line); commit + push `main`.
Kanban is the ledger only; the researcher verifies and folds.

Env: host macOS arm64, cargo 1.101; ultra GPU job running (do not touch); Lima VMs stopped; repo
`main` at `75e0652` (T101) — 226 tests green; `codex-formats` exists with the trait, CST-lite and
the JSON adapter.

## ACK
