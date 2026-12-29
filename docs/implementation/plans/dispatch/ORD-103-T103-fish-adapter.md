# ORD-103 — T103: the fish adapter (tree-sitter-fish), the comment-preserving write

status: queued for the development session · milestone: M1 · refs: M1-DoR D4 + T103; spec §7.3 (fish
row, V38: tree-sitter-fish community grammar 3.6.0, block-granular `set`/`function`/`abbr`), §24.1,
§24.3, §24.4, §7.2 example `shell.fish.config.paths = [...]`

## Research note (researcher, 2026-12-29)

The spec already makes the parser choice: §7.3 fish row = `tree-sitter-fish`, comment-preserving,
block-granular (`set`, `function`, `abbr`), "community grammar, 3.6.0 (V38)". Checked live:
crates.io `tree-sitter-fish 3.6.0` (published 2025-06-13, 278.9k downloads, MIT, deps: `tree-sitter
>= 0.22.0`, build-dep `cc 1`); repo `ram02z/tree-sitter-fish` pushed 2026-08-24, master at 3.7.0,
52★, 12 open issues, not archived. Local `fish` 4.10.0 at `/opt/homebrew/bin/fish`, data dir
`/opt/homebrew/Cellar/fish/4.10.0/share/fish` (a real corpus for the spike).
**Decision:** use `tree-sitter = "0.27"` + `tree-sitter-fish = "3.6.0"` (the §7.3 V38 pick; no
hand-rolled CST). The gate is now a **measured spike**, not a choice: parse the host's fish share
`functions/` corpus, record clean-parse vs ERROR/MISSING counts in `## RESULT`, keep a small
hand-written fixture set in `tests/fixtures`/tests (do not copy fish's GPL files into the repo).

## Goal
`codex-formats` gains a fish adapter (`id = "fish"`) that rewrites a fish config statement without
touching a single other byte: `set` assignments, `fish_add_path` lines, `function` and `abbr`
blocks. A `PATH` edit that changes one element keeps every comment, blank line, quoting style and
order intact. No filesystem writes.

## Scope (allowed paths)
`crates/codex-formats/**`, root `Cargo.toml` / `Cargo.lock`, this order file, one line in
`plans/NEXT-STEPS.md`. `codex-proto` / `codex-write` are NOT in scope.

## What to build (M1-DoR D4)

- **Dependencies**: `tree-sitter = "0.27"`, `tree-sitter-fish = "3.6.0"` (C grammar via `cc`;
  MIT). These are the only new dependencies.
- **`fish.rs`: `FishAdapter`** (`pub`, `id() = "fish"`), implementing the existing `Adapter` trait.
  - **Value view** (the `Document`'s `DataValue`): a map of what the file sets —
    `set` variables as `List<String>` (fish variables are lists; one arg → a one-element list),
    `function` bodies as `String` (the block's source text, header → `end`),
    `abbr` definitions as `String` (the expansion). Only top-level statements and statements
    inside `if`/`begin` blocks at column-root count as global setters; a `set` inside a
    `function` body belongs to that function's text and is not a file variable. Document the exact
    rule in the module docs and pin it with tests.
  - **Anchors** (structural; offsets recomputed on re-parse):
    - `set [-flags] NAME value…` statements (flags parsed: `-g`/`-x`/`-U`/`-l`/`-e`/`--global`/
      `--export`/… accepting combined short flags): anchor = the statement's argv. `Set` replaces
      the value argv with the new list (flags kept as written); `+=` appends a word (skip if
      present → `Warning::NoOp`); `-=` removes the word (absent → `Warning::NoOp`).
    - `fish_add_path …` command lines: a writer of `PATH`; `+=` appends a literal path argument,
      `-=` removes it (`--unpath`? no: remove the given argument), `Set` refused `E_UNSUPPORTED`
      with a hint ("fish_add_path is append-only; edit the set statement or use +=/-=") unless the
      line carries only literal arguments, in which case define the rule explicitly and test it.
    - `function NAME … end` blocks and `abbr` lines: block-granular `Set` replaces the whole block's
      bytes (new source text must parse clean); creation of a missing function/abbr is
      `E_NOT_FOUND` in M1; `+=`/`-=` on them is `E_UNSUPPORTED`.
  - **Multiple writers of one variable in one file** (§24.3): collect every writer of `NAME`
    (`set … NAME`, `fish_add_path` for `PATH`); the **effective anchor is the last writer** in file
    order; earlier writers are returned in `Warning::MultiWriter { others }` with their `line:col`.
    A writer whose value contains a variable expansion, command substitution or is `set -e` is not
    rewritable: `E_AMBIGUOUS` with the candidate spans if it would be the effective writer, else
    only listed in `others`. A `set … NAME $NAME …` append-style line is never silently rewritten.
    Creation rule for a missing variable: append one line `set -gx NAME <values>` at EOF (leading
    newline if the file does not end with one; exact bytes in a test) — record the decision.
  - **Quoting** (the fish word rule, one documented function, exact in tests): bare when safe
    (non-empty, only `A-Za-z0-9_./:@%+,-`), else single-quoted `'…'` with `\'` and `\\` escaped
    (fish's single-quote escapes), falling back to `"…"` when the text contains a newline
    (escaped `\n`); never introduce `$` expansion or `()` substitution in a written value
    (a literal `$` is quoted so fish does not expand it).
  - **Parse strictness (the measured spike decides the rule)**: parse with `tree-sitter-fish`;
    any `ERROR`/`MISSING` node → `E_PARSE` with the first error's `line:col`, unless the spike
    shows real files need the **tolerant-outer** rule (ERROR nodes allowed outside the edited
    statement's subtree; the edited statement is error-free; W3 pins every other byte/token).
    Measure on `/opt/homebrew/Cellar/fish/4.10.0/share/fish/functions/*.fish` (and `conf.d`):
    count files, clean parses, files with ERROR/MISSING; record the numbers and the chosen rule in
    RESULT. Refuse `E_UNSUPPORTED_FORMAT` for a non-UTF-8 / UTF-16 file, `E_ENCODING` for invalid
    UTF-8 (W5), `E_TOO_LARGE` over 4 MB (W6).
  - **`validate`**: the shared W1–W6 helpers (W1 reparse clean under the chosen rule, W3 splice
    identity `new == splice(old, range, replacement)` + token diff outside, W4 line endings, W5, W6,
    W2 type-strict read-back from the fish value view).
  - **`sniff`**: extension `.fish` → `Weak`; content heuristic documented (e.g. a `set `/`function `/
    `if `/`end`/`#!`-fish line → `Weak`; never `Strong` from a single line). `capabilities()` =
    the §7.3 fish row: writable, comment-preserving, block-granular, needs CST.
- **Tests** (`crates/codex-formats/tests/fish_adapter.rs`) — the M1 exit line lives here:
  - **`PATH` comment-preservation golden**: a realistic `config.fish` (header comments, blank
    lines, `if status is-interactive … end`, a function, an abbr, `set -gx PATH` twice,
    `fish_add_path ~/.local/bin`, foreign lines) — change one PATH element with `set` on the
    effective writer and with `+=`/`-=`; assert **every comment line and every other byte
    identical** (golden byte test) and `Warning::MultiWriter` listing the other writer's line:col;
  - quoting matrix (`~` (`$HOME` not needed), spaces, `'`, `\`, `$`, `*`, unicode, newline, empty
    string); flags preserved (`-gx` vs `-Ux`); `set -e` refusal; `+=`/`-=` duplicates and no-ops;
  - function block `Set` (replace body comment intact outside), abbr `Set`, creation refused
    `E_NOT_FOUND`; append-style `$PATH` writer → `E_AMBIGUOUS`/`E_UNSUPPORTED` as specified;
  - missing-variable creation exact bytes (existing file without final newline, with final
    newline); CRLF/BOM; W1 error span; W2 type-strict; W6 cap;
  - a small hand-written fixture corpus under `tests/fixtures/fish/` (not fish's GPL files).
- **Spike numbers** in `## RESULT` (corpus size, clean parses, ERROR/MISSING counts, rule chosen).

## Acceptance
`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`
green (JSON + TOML tests unchanged); no `unsafe`; `python3 tools/docs/check.py` no new findings;
append `## ACK` / `## RESULT` (decisions: quoting rule, creation rule, multi-writer rule, strictness
rule + spike numbers, capabilities row); commit + push `main`.

Executor: the **development** session, working sequentially in the main checkout on branch `main`;
persona per repo `AGENTS.md` (name your principal mode(s) first line); commit + push `main`.
Kanban is the ledger only; the researcher verifies and folds.

Env: host macOS arm64, cargo 1.101, fish 4.10.0 at `/opt/homebrew/bin/fish`; ultra GPU job running
(do not touch); Lima VMs stopped; repo `main` at `1b785c4` (T102) — 257 tests green.

## ACK
