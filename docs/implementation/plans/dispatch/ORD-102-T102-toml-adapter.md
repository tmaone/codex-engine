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

Mode: **Principal Rust Architect** (with Principal AI Architect for the adapter/parser choices).
ACK delivered 2026-12-29 by the development session.

- In scope: `crates/codex-formats/**`, root `Cargo.toml` / `Cargo.lock`, this order file, one line
  in `plans/NEXT-STEPS.md`.
- Out of scope and untouched: `codex-proto`, every other crate, `docs/spec`, records, `data/`.
- Dependency: `toml_edit = "0.25"` — the `preserve_order` feature named in the order does not exist
  in 0.25 (its table ordering is intrinsic via an unconditional `indexmap` dependency); deviation
  recorded below.
- Shared across adapters instead of duplicated: `src/resolve.rs` (target resolution),
  `src/validate.rs` (`validate_common`, W1–W6), `src/range.rs` (`append_array_replacement`,
  `own_line_deletion_range`), `src/bytes.rs` (`indent_before`, `line_start_of`, `text_slice`,
  `check_line_endings` with an `allow_new_lines` argument).

## RESULT

Mode: **Principal Rust Architect**. `TomlAdapter` (`id = "toml"`) in
`crates/codex-formats/src/toml.rs`, exported from `lib.rs`; **257 tests green** (226 prior + 31
`tests/toml_adapter.rs`); JSON tests untouched and green. No `unsafe`; fmt/clippy clean;
`codex-proto` untouched.

### Dependency (deviation recorded)
`toml_edit 0.25` (locked `0.25.22+spec-1.1.0`) **has no `preserve_order` feature** — its features
are `debug, default, display, parse, serde, unbounded`, and `indexmap` is an unconditional
dependency of `toml_edit` (its `Table` is always insertion-ordered). The dependency line is
therefore `toml_edit = "0.25"`; nothing else was added.

### Shared (not duplicated)
- `src/resolve.rs` — `resolve_target(root, steps, target, create_chain)`: `Member`, `Element`,
  `MissingKey`, `MissingIndex`, `MissingChain`, `Root` (JSON now calls it too; `create_chain` is
  `false` for JSON, `true` for TOML).
- `src/validate.rs` — `validate_common(parse, cap, old, new, patch, allow_new_lines, semantic)`:
  W5 UTF-8/BOM, W6 cap, W1 reparse both sides, W3 splice identity, W4 line endings, result hash,
  then the adapter's W2. `allow_new_lines` is `false` for JSON (unchanged behaviour) and `true`
  for TOML: a line-oriented format may introduce its first line break (creating a final newline
  is a planned, hashed replacement), but a replacement mixing endings is refused; mixed endings in
  the file are preserved, never normalised.
- `src/range.rs` — `append_array_replacement` (already generalised for JSON) now handles the
  trailing-comma inline array (`[1, 2,]` + `3` → `[1, 2, 3,]`) and multi-line arrays (indent and
  line ending of the last element, one element per line, trailing-comma style kept, comma added
  when the source has none); `own_line_deletion_range` deletes a TOML multi-line element that owns
  its line (trailing comma + comment + newline) without touching the neighbour's comma.
- `table_insert` resolves through `toml::resolve_table_insert` → `table_insert_point`; `table_append`
  is a zero-length range at EOF.

### Decisions (as requested)
1. **Datetime mapping** — offset date-time, local date-time, local date and local time are read
   as `DataValue::Str` carrying the exact source text (`"1979-05-27T07:32:00Z"`, `"1979-05-27"`,
   `"07:32:00"`), CST node `String`. They are never reformatted. `set` on such a cell follows the
   string rule of the requested value: a string is written as a TOML string (the cell stops being
   a datetime), a number/bool as that scalar. Open point: no `DataValue` can express a datetime,
   so writing one back needs a proto-level decision later.
2. **String-scalar re-render rule** — a `set` writing a string into a string cell keeps the cell's
   quote style when TOML allows it: `"basic"` stays basic (escapes `"` `\` `\b` `\t` `\n` `\f`
   `\r`, other controls `\uXXXX`); `'literal'` stays literal unless the new text has `'`, a line
   break, or a control character other than tab; `"""…"""` stays multi-line basic only with a line
   break, no `"""` and no trailing `"` (`"""\n<text>"""`, `\` escaped); `'''…'''` stays multi-line
   literal only with a line break, no `'''`, no controls other than `\n`/`\t`, no trailing `'`.
   Else fallback to basic. Non-string cells and non-string values are canonical TOML (decimal
   ints, Rust float formatting with `inf`/`inf`/`nan`, `[a, b]`, `{ k = v }`); `null`, bytes,
   paths have no TOML form → `E_UNSUPPORTED`.
3. **Missing-key / missing-table rule** (one function `table_insert_point`, recomputed by
   `resolve_range` for `table_insert`): a missing key in an existing table is one line
   `{indent}{key} = {value}{ending}` after the table's last value line (after any trailing
   comment), using that line's indentation and the file's ending (CRLF if the file uses CRLF); a
   table with no value lines takes the line right after its header; the root's leading section
   inserts after its last value line, or before the first `[table]` header when it has only
   tables, or at EOF when empty; a missing final newline is created as part of the replacement. A
   missing table (chain or table value) is appended at EOF as `[path]` sections (scalars first,
   then nested `[path.sub]` sections depth-first in entry order), with a blank line before the
   first new section unless the file already ends with one. Missing keys inside an inline table
   become `, key = value` before `}` (sibling separator copied); a chain under an inline table is
   refused (`E_UNSUPPORTED` + hint). Keys are bare when `[A-Za-z0-9_-]+`, else quoted basic
   strings.
4. **Sniff heuristic** — hint `.toml`/`toml` → `Weak`. Content: bytes that parse as TOML and carry
   a TOML signature (a non-dotted `[table]`/`[[array]]` header, or a value that is a quoted string,
   boolean, float, array or inline table) → `Strong`; otherwise content that looks like a header
   line or a top-level `key = value` assignment (even unparseable) → `Weak`; else `No`. Plain
   `name = 1` lines stay `Weak` (so `.env`-like files are not claimed `Strong`).
5. **Capabilities row** (§7.3 TOML row): `writable: true, comment_preserving: true,
   block_granular: false, needs_cst: true`.
6. **V19 caveats** — all explicit `E_VALIDATION` + hint: creating in / `+=` / `-=` on a
   dotted-key table (dotted-key reorder); `set` on a `[table]`/dotted target, removing a whole
   `[table]`/`[[array-of-tables]]`, deleting a key that does not own its line (table
   re-serialisation / shared line); multi-line array whose last element line has a comment and no
   trailing comma on `+=`; no silent trailing-newline normalisation (creation only, inside the
   hashed replacement).
7. **`+=` / `-=`** — `+=` list append (inline and multi-line), duplicate → `Warning::NoOp`;
   `+=` table adds entries (existing key → `E_VALIDATION` "map: use `=`"; table-valued entry →
   `E_UNSUPPORTED` + hint; empty map → `E_VALIDATION`; non-object → `E_UNSUPPORTED`); `+=` on an
   inline table adds entries inside braces; `-=` list removes the first equal element (first,
   middle, last, lone, inline and multi-line); `-=` object deletes the key the string value names
   (inline or line); `-=` on a scalar or at a scalar member → `E_UNSUPPORTED`; absent keys and
   elements → `Warning::NoOp`, empty replacement.
8. **CST-lite** — root `Object` spans the file; `[table]` `Object` spans header → end of last
   value line; dotted-key table spans its members; inline table spans `{…}`; `[[x]]` is an
   `Array` of entry `Object`s; `Member` spans key start → value end, `key` range includes quotes;
   comments are never nodes.
9. **Tests** (31, `tests/toml_adapter.rs`): config golden byte test (one value changed, all other
   bytes identical), comments above/below/inside/trailing, every scalar kind, arrays/inline
   tables, dotted keys, quote-style matrix, creation (key in table / root / empty / comment-only /
   quoted key / no final newline / CRLF / missing table / nested sections), `+=`/`-=` matrix and
   refusals, inline tables, arrays of tables, datetimes, W2 type-strict (`"4"` ≠ `4`, `4` ≠
   `4.0`), W3/W4/W5/W6, `E_ANCHOR_GONE`, parse error span/line, sniff, capabilities, CST spans.
