# ORD-101 — T101: `codex-formats` core + the JSON adapter

status: queued for the development session · milestone: M1 · refs: M1-DoR D1 + D2 + T101; spec
§7.3 (Adapter trait, the format contract, capability table), §24.1 (Op), §24.3 (Patch, Anchor),
§24.4 (W1–W7 enums), §29.1 (crate names)

## Goal
The adapter layer begins: the §7.3 `Adapter` trait and the shared write types in a new crate
`codex-formats`, plus a **complete JSON adapter** (parse → CST-lite with spans, anchored plan for
`set` / `+=` / `-=`, byte-exact splice, W1–W7 `validate`). No filesystem writes in this task.

## Scope (allowed paths)
`crates/codex-formats/**`, root `Cargo.toml` / `Cargo.lock`, this order file, one line in
`plans/NEXT-STEPS.md`.

## What to build (M1-DoR D1, D2)

- **Crate** `codex-formats` (workspace member; §29.1 name; `codex-proto` path dep). No `unsafe`.
- **Shared types** (public, rustdoc'd):
  - `Op { Set, SetAppend, SetRemove, Rollback }` (§24.1); `SetAppend`/`SetRemove` refused with
    `E_UNSUPPORTED_OP` where the target is not a list/map.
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
    `codex_proto::CodexError` with the §17.3 codes: `E_PARSE`, `E_UNSUPPORTED_FORMAT`,
    `E_UNSUPPORTED_OP`, `E_NOT_FOUND`, `E_ANCHOR_GONE`, `E_VALIDATION`, `E_TOO_LARGE`, `E_ENCODING`.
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

## ACK
