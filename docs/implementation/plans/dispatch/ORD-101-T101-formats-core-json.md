# ORD-101 — T101: `codex-formats` core + the JSON adapter

status: queued for the development session · milestone: M1 · refs: M1-DoR D1 + D2 + T101; spec
§7.3 (Adapter trait, the format contract, capability table), §24.1 (Op), §24.3 (Patch, Anchor),
§24.4 (W1–W7 enums), §29.1 (crate names)

## Goal
The adapter layer begins: the §7.3 `Adapter` trait and the shared write types in a new crate
`codex-formats`, plus a **complete JSON adapter** (parse → CST-lite with spans, anchored plan for
`set` / `+=` / `-=`, byte-exact splice, W1–W7 `validate`). No filesystem writes in this task.

## Scope (allowed paths)
`crates/codex-formats/**`, `crates/codex-proto/src/error.rs` (scope amendment 2026-12-29: **one**
additive change only — the generic `CodexError::Coded(ErrorPayload)` variant, its `Display`/`Error`
impls and its tests; nothing else in `codex-proto` changes), root `Cargo.toml` / `Cargo.lock`, this
order file, one line in `plans/NEXT-STEPS.md`.

## What to build (M1-DoR D1, D2)

- **Crate** `codex-formats` (workspace member; §29.1 name; `codex-proto` path dep). No `unsafe`.
- **Shared types** (public, rustdoc'd):
  - `Op { Set, SetAppend, SetRemove, Rollback }` (§24.1); `SetAppend`/`SetRemove` refused with
    `E_UNSUPPORTED` where the target is not a list/map (message names the op; `hint` may name one that fits).
  - `Anchor { kind: AnchorKind, selector: String }` — structural, e.g. `("object_member",
    "daemon.workers")`; offsets are never stored across calls.
  - `ByteRange { start, end }`, `Warning { MultiWriter { others: Vec<String> }, … }`,
    `Patch { file: PathBuf, base_hash: [u8; 32], anchor: Anchor, replacement: String, warnings:
    Vec<Warning>, result_hash: [u8; 32] }` (§24.3; `replace` is derived at commit from a fresh parse
    — expose `plan` returning the anchor + replacement, and a helper `resolve_range(&Document,
    &Anchor)`), `Caps { writable, comment_preserving, block_granular, needs_cst }`.
  - `Document`: a `DataValue`-level view plus a **CST-lite**: node kinds + byte spans for object,
    array, member (key span, value span), scalar; enough to splice one value's byte range and to do
    a token-level diff of everything else (W3).
  - `trait Adapter` exactly per §7.3: `id()`, `sniff(bytes, hint) -> Confidence`,
    `parse(bytes) -> Result<Document>`, `plan(&Document, &CellPath, Op, &DataValue) -> Result<Patch>`,
    `validate(old: &[u8], new: &[u8], &Patch) -> Result<()>`, `capabilities() -> Caps`; errors are
    `codex_proto::CodexError` carrying the **§17.3** codes from `codex_proto::ErrorCode`:
    `E_PARSE` (via the existing `CodexError::Parse`), `E_UNSUPPORTED_FORMAT`, `E_UNSUPPORTED`,
    `E_NOT_FOUND`, `E_ANCHOR_GONE`, `E_VALIDATION`, `E_TOO_LARGE`, `E_ENCODING` — the non-Parse
    codes through the generic `CodexError::Coded(ErrorPayload)` variant (scope amendment + `## Answer`).
  - `validate` implements **W1–W7** generically where the adapter can: W1 reparse, W2 semantic
    type-strict, W3 untouched-region token diff, W4 per-line endings preserved, W5 UTF-8 + BOM
    preserved, W6 parse cap default 4 MB, W7 left to `codex-write` (but the trait's contract is
    documented).
- **JSON adapter** (`id = "json"`):
  - `serde_json` with `preserve_order` for values; the **CST-lite** is our own minimal scanner
    (strings/escapes, numbers, literals, nesting, member key + value spans) — no reformatting ever.
  - `plan`: `Set` replaces the member value's bytes (or array element's bytes) with the exact
    serialisation of the new value; `SetAppend` appends to an array (`, <value>` before `]`);
    `SetRemove` removes the element with its comma (no dangling comma); target path = dotted object
    keys and `[i]` indices per `codex-proto` `CellPath`.
  - **Missing-key creation rule** for JSON, defined once and documented: append `"key": <value>` to
    the enclosing object before `}` using the object's existing indentation (detect from a sibling
    line; fall back to two spaces for pretty, none for minified), comma handling; the rule's exact
    bytes are in a test.
  - **JSONC refused**: a file with comments or trailing commas → `E_UNSUPPORTED_FORMAT` with the
    line/col of the comment (never "fixed").
  - `sniff`: first non-whitespace byte `{` or `[` (with hint extension `.json`).
- **Tests** (unit + fixture strings): set on minified and pretty JSON byte-exact; append/remove
  with/without trailing newline; nested keys; array indices incl. negative; unicode escapes and
  non-ASCII preserved; CRLF file keeps CRLF (W4); BOM file keeps BOM (W5); JSONC refusal; W2 type
  strict (`"4"` ≠ `4`); W3 untouched bytes identical; W6 cap; `E_ANCHOR_GONE` when the anchor key
  vanished between parse and re-resolve.

## Acceptance
`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`
green; no `unsafe`; `python3 tools/docs/check.py` no new findings; append `## ACK` / `## RESULT`
(decisions: JSON create-missing-key rule, CST-lite representation, `validate` split between trait
adapter checks and `codex-write`); commit + push `main`.

Executor: the **development** session, working sequentially in the main checkout on branch `main`;
persona per repo `AGENTS.md` (name your principal mode(s) first line); commit + push `main`.
Kanban is the ledger only; the researcher verifies and folds.

Env: host macOS arm64, cargo 1.101; ultra GPU job running (do not touch); Lima VMs stopped; repo
`main` at the M0 sign-off (`084be3f` + M1-DoR); M0 crates exist (`codex-proto`, `codex-graph`,
`codex-cli`); 181 tests green at dispatch.

## Answer (researcher, 2026-12-29) — how `codex-formats` expresses errors

Your reading was right on every point; the order was wrong in two places and is amended above.
Ruling, in order of authority:

1. **§17.3 is the only code catalogue.** `codex_proto::ErrorCode` already implements all 41 spec
   codes (`ALL`, `as_str`, `from_code`, `class()`, `is_retryable()`), including
   `E_UNSUPPORTED_FORMAT`, `E_UNSUPPORTED`, `E_VALIDATION`, `E_ANCHOR_GONE`, `E_TOO_LARGE`,
   `E_ENCODING`, `E_CONFLICT`, `E_UNSAFE_PATH`, `E_FORBIDDEN`, `E_MANAGED`, `E_NEEDS_ELEVATION`,
   `E_BUSY`, `E_NOT_WRITABLE`, `E_DIR_NOT_WRITABLE`. **There is no `E_UNSUPPORTED_OP`** — the spec
   has only `E_UNSUPPORTED`; use it when an op does not apply to the target/format (message names
   the op and the target; `hint` may name a supported op). Do not invent codes and do not add codes
   to `ErrorCode` (it is the spec's table).
2. **`CodexError` is the M0 typed subset** (Parse, NotFound, Ambiguous, UnknownDomain, NotMounted,
   NoFacet) — the six failures `codex-proto` itself produced — not the whole catalogue. Its doc
   comment ("plus the shared shape every later code converts to") means the shared shape is
   `ErrorPayload` (§17.3 wire payload: `code`, `message`, optional `path`, `span`, `hint`,
   `candidates`), not that every code gets an enum variant.
3. **Scope amendment** (allowed paths now include `crates/codex-proto/src/error.rs`): make exactly
   one additive change to `CodexError` in `codex-proto`:
   - a generic payload-carrying variant, e.g. `/// Any §17.3 code without its own variant above,
     carried as its wire payload.` `#[error("{0}")] Coded(ErrorPayload)`; adapt `code()`,
     `to_payload()`, `class()`/`is_retryable()` as they follow `code()`;
   - `impl fmt::Display for ErrorPayload` (`{message}`, plus ` at {span}` when `span` is `Some`,
     mirroring `ParseError`'s `"{message} {span}"`) and `impl std::error::Error for ErrorPayload`,
     which the variant's `Display` needs;
   - tests: for every `ErrorCode::ALL`, `CodexError::Coded(ErrorPayload::new(code, "…")).code() ==
     code`; the payload round-trips with `path`/`hint`/`candidates`/`span`; `to_payload()` is the
     same payload. Nothing else in `codex-proto` changes (no further variants, no `ErrorCode`
     edits, no change to existing variant behaviour).
4. **How `codex-formats` uses it:** adapters and helpers return `Result<T, CodexError>` — the one
   shared type — never a private error enum. `E_PARSE` uses the existing `CodexError::Parse`; every
   other code is `CodexError::Coded(ErrorPayload::new(code, msg).with_span(..).with_hint(..)
   .with_path(..).with_candidates(..))`. A crate-private `fn coded(code, msg) -> CodexError` helper
   is fine. `codex-write` will use the same path.
5. `M1-DoR.md` §2 is corrected the same way (`E_UNSUPPORTED_OP` → `E_UNSUPPORTED`).

Proceed with T101 as amended; record the variant name and the helper in `## RESULT`.

## ACK

Mode: **Principal Rust Architect** (libraries: typed errors, no `unwrap`/`expect` in library code,
no `unsafe`; JSON adapter only, no filesystem writes).

- (a) Build `crates/codex-formats`: the §7.3 `Adapter` trait + shared write types (`Op`, `Anchor`,
  `ByteRange`, `Warning`, `Patch`, `Caps`, `Cst`/`Node`/`Document`, `Confidence`) and the complete
  JSON adapter (CST-lite scanner, `set`/`+=`/`-=`/rollback plans, missing-key rule, JSONC refusal,
  W1–W6 `validate`), plus the one approved additive change in `crates/codex-proto/src/error.rs`
  (`CodexError::Coded(ErrorPayload)`, `Display`/`Error` for `ErrorPayload`, tests over
  `ErrorCode::ALL`).
- (b) Out of scope: `codex-write` (T104…T107), TOML/fish adapters (T102/T103), any filesystem
  write, any other `codex-proto` change, `data/`, the GPU job, Lima VMs.

Error handling follows the `## Answer` ruling: `Result<T, CodexError>`; `E_PARSE` is
`CodexError::Parse`; every other §17.3 code is `CodexError::Coded(ErrorPayload)`; `E_UNSUPPORTED`
(never `E_UNSUPPORTED_OP`) for ops that do not fit the target.

## RESULT

T101 done (2026-12-29). All acceptance checks green: `cargo fmt --check`; `cargo clippy --workspace
--all-targets -- -D warnings`; `cargo test --workspace` (226 tests: codex-formats 8 unit + 35
integration, codex-proto 88 unit incl. 2 new `Coded` tests + 7 props + 4 regressions, codex-graph
44 + 7, codex-cli 3 + 19 + 11); no `unsafe`; `python3 tools/docs/check.py` — only the known `Q01`
false positive.

### What landed

- `crates/codex-formats` (workspace member, `codex-proto` + `blake3` + `serde_json` with
  `preserve_order`): `lib.rs` (re-exports, error helpers), `op.rs` (`Op`), `anchor.rs`
  (`AnchorKind`, `Anchor`, `PathStep`, `SelectorStep`, `path_steps`, selector format/parse),
  `patch.rs` (`ByteRange`, `Warning`, `Patch`), `caps.rs` (`Caps`, `Confidence`), `document.rs`
  (`NodeKind`, `Node`, `Cst`, `Document`), `adapter.rs` (`trait Adapter`), `range.rs`
  (`resolve_range`), `bytes.rs` (`splice`, `content_hash`, W4 line-ending helpers), `json.rs`
  (`JsonAdapter`), `tests/json_adapter.rs` (35 tests).
- `crates/codex-proto/src/error.rs`: `CodexError::Coded(ErrorPayload)` with `#[error("{0}")]`,
  `impl Display for ErrorPayload` (`"{message}"`, plus `" at {span}"` when `span` is `Some`),
  `impl std::error::Error for ErrorPayload`; `code()` reads `payload.code`, `to_payload()` returns
  the payload clone, `class()`/`is_retryable()` follow `code()`; two tests
  (`coded_carries_every_error_code_with_its_payload`, `coded_payload_fields_round_trip_through_the_error`).
  Nothing else in `codex-proto` changed.
- `Cargo.toml` workspace member entry; `Cargo.lock`.

### Decisions (for the records)

- **Error variant and helpers.** `CodexError::Coded(ErrorPayload)` is the generic variant.
  `codex-formats::lib` exports `coded(code, msg)`, `coded_payload(payload)`, `parse_error(msg,
  span)` (`CodexError::Parse(ParseError)`), `error_at(code, msg, span)`, `error(code, msg)` and
  `payload(&err)`; adapters use only these. No private error enum. There is no `E_UNSUPPORTED_OP`:
  `+=`/`-=` on a target that is not a list or object (and non-concrete/root `set` targets) carry
  `E_UNSUPPORTED` with the op symbol and the target kind in the message.
- **CST-lite representation.** `Node { kind: NodeKind, span: ByteRange, key: Option<ByteRange>,
  name: Option<String>, children: Vec<Node> }`; kinds `Object`, `Array`, `Member`, `String`,
  `Number`, `Bool`, `Null`. Object span `{…}`, children = members in source order; Array span
  `[…]`, children = elements; Member span = opening quote of the key through the end of the value,
  `key` = key span with quotes, `name` = decoded key, `children` = `[value]`; scalars have no
  children. Spans are absolute offsets into `Document::bytes()` (a UTF-8 BOM is bytes `0..3`,
  parsed around and preserved). `Document` owns the bytes, the `DataValue` view and the `Cst`;
  `value_at_selector` reads the value view. Duplicate keys: value view and anchor resolution take
  the last member with that name.
- **Anchors and selectors.** `Anchor { kind, selector }`; selector = canonical path inside the
  document: keys joined by `.` (`daemon.workers`), indices `[i]`, a key not matching
  `[A-Za-z_][A-Za-z0-9_-]*` written as a JSON string; `""` is the document root. Six kinds:
  `object_member` (member value), `object_insert` (selector names the **enclosing object**; the
  range is its insertion point after the last member or after `{`), `object_member_remove`,
  `array_element`, `array_append` (selector names the array), `array_element_remove`. Selectors
  carry no offsets; `resolve_range` recomputes them and fails `E_ANCHOR_GONE`. Negative indices
  are canonicalised against the array before the anchor is built (`a[-1]` → `a[2]`).
- **JSON create-missing-key rule** (documented once in `json.rs` module docs, exact bytes in
  `create_missing_key_rule_exact_bytes` and the `append_and_remove_on_an_object_use_the_map_forms`
  tests). Object with members: last member `M`; if the whitespace between `M`'s end and `}` holds a
  line break (pretty), insert `,` + that line ending (`\r\n` if CRLF, else `\n`) + `M`'s line
  indent + `"key"` + the exact separator between `M`'s key and value (e.g. `": "`) + value; else
  (single line) insert the separator between the last two members verbatim (`", "` or `","`), or
  for a one-member object `", "` when `M`'s key/value separator contains a space else `","`, then
  `"key"` + separator + value. Empty object: right after `{` — if the inner whitespace has a line
  break, line ending + closing-brace indent + two spaces + `"key": ` + value (`{\n}` →
  `{\n  "k": 1\n}`, nested `{\n  }` → `{\n    "k": 1\n  }`); else `"key":` + value. Values are the
  compact `serde_json` serialisation of the `DataValue` (non-ASCII written as UTF-8, never `\u`).
  Array appends use the same style rule without keys (empty pretty array: closing-bracket indent +
  two spaces). Several entries at once (`+=` on an object) repeat the shape in order.
- **`+=` / `-=` (§24.1).** Target = the value the path names; the document root is a target for
  `+=`/`-=` (root `set` is refused as a whole-file write). `+=` on a list appends (duplicate →
  `Warning::NoOp`, empty replacement, warning, no write); `+=` on an object adds the value's
  entries (value must be an object; existing key → `E_VALIDATION` "map: use `=`"; non-object value
  → `E_UNSUPPORTED`). `-=` on a list removes the first equal element with its comma; `-=` on an
  object deletes the key named by a string value (absent → no-op warning; non-string value →
  `E_UNSUPPORTED`); `-=` on a scalar → `E_UNSUPPORTED`. No-op warnings anchor at an insert/append
  point with an empty replacement so `validate` still resolves the range and W3 holds unchanged.
- **Deletion ranges.** First/middle element or member: from the child's start to the next child's
  start (element + comma + spacing); last of several: from the previous child's end to this one's
  end (comma + element); a lone child: its own line when it sits alone on one (indent + line
  ending included), else its span. Never a dangling comma.
- **`validate` split.** Adapter (`validate(old, new, patch)`): W5 UTF-8 + BOM parity
  (`E_ENCODING`), W6 cap on old and new (`E_TOO_LARGE`), W1 both sides parse (`E_VALIDATION` on the
  new side, with span), W3 `new == splice(old, resolve_range(old_doc, anchor), replacement)`
  (every byte outside the ranged is pinned; the untouched token region is empty by construction),
  W4 line endings the replacement introduces must equal the ending of the line it lands on and a
  single-line file may not gain one, result hash == `blake3(new)`, W2 the anchored value in `new`
  equals the value the replacement carries, type-strict (`"4"` ≠ `4`; for `object_insert` the
  inserted entries are read back from the replacement itself; a removed key must be absent; a
  removed list element is checked by W3 because indices shift). `plan` additionally asserts the
  request-level W2 (`resolve(new_doc, target) == requested value`) by re-parsing its own spliced
  result, because §7.3's `validate` signature does not receive the target or the requested value.
  W7 (containment, managed files, elevation) and the gate's own request-level W2 belong to
  `codex-write` (T104).
- **JSONC and strictness.** `//`, `/* … */` anywhere outside a string and trailing commas before
  `}` or `]` → `E_UNSUPPORTED_FORMAT` with the comment's/comma's `line:col` span (never fixed,
  V56). Strict JSON only: double-quoted keys, no leading zeros, finite numbers, no raw control
  characters, no lone surrogates (surrogate pairs decode); nesting deeper than 128 is `E_PARSE`;
  invalid UTF-8 and UTF-16 BOMs are `E_ENCODING` (refused, not transcoded); parse cap 4 MB.
- **`sniff`.** First non-whitespace byte after an optional BOM `{` or `[` → `Strong`; extension
  hint `json`/`.json` → `Weak`; else `No`. `capabilities()` = writable, not comment-preserving, not
  block-granular, needs CST (the §7.3 JSON row).

### Notes / open

- `git push` is refused in this unattended run; the branch has the commits — push from the
  researcher's session or the owner's terminal.
- `HANDOFF`/`M1-DoR` still mention `E_UNSUPPORTED_OP` in older text; the amended order and
  `M1-DoR.md` §2 now say `E_UNSUPPORTED` (researcher's edit, commit 2a66348).
- `Patch` carries no target/value field (§24.3's shape), hence the W2 split above; if T104 wants
  the adapter to re-assert W2 itself it must pass the target alongside the patch.
- In-progress files of this task were committed by the researcher in 2a66348; this commit adds
  `json.rs`, the JSON tests, the `Coded` variant + tests and the wiring for the amended error type.
