# ORD-146 — T151: `pkg.search` — offline text search over the store (name/summary/description/categories/keywords), named source in results; `pkg.default` per host (brew on macOS, apt on Debian); docs update

status: queued for the development session · milestone: M8.0 (fifth task) · refs: M8.0-DoR D5,
D9; spec §13.5 (package catalogues: the normalised record; queries read the store only),
§13.9 (maintenance: the refresh jobs), §13.6 (popularity within its ecosystem; the score
falls back to fit and maintenance), R172–R173; ORD-143 (`codex-pkg` store + domain),
ORD-144 (ranking explanation), ORD-145 (nix sweep), ORD-149 (CI green at `b868e7a`, 833 tests);
this repo at `0b2af03` (T150) + docs `9545ca4` — **849 tests green**

## Goal
`codex pkg search "<text>" [--manager <mgr>] [--limit N] [--json]` searches the **store only** (no
network, no live manager calls) over `name`, `summary`, `description`, `categories[]`,
`tags[]` (if present) with case-insensitive, word-boundary-aware matching; results are ranked
by the ranking function (fit → popularity → maintenance → licence → size with the
redistributed weights; the explanation is included per candidate), the **source manager is
named** in every hit. `pkg.default` on this host is **brew** (macOS); on the Debian VM it is
**apt**; the default is used when `--manager` is omitted. The CLI output prints the ranked
list with the explanation (one line per hit) and `--json` gives the full candidate objects.

## Scope (allowed paths)
`crates/codex-pkg/src/{search.rs, lib.rs, domain.rs}`, `crates/codex-cli/src/{pkg_cmd.rs,
cli.rs, main.rs}`, `crates/codex-pkg/tests/search.rs`, `crates/codex-cli/tests/pkg_cli.rs`,
this order file, one line `plans/NEXT-STEPS.md`, `README.md` (short). No `unsafe`; no
`unwrap`/`expect` in library code; **no network**; manager commands not invoked here (only
store reads).

## What to build

- **`codex-pkg::search`** (in `search.rs`):
  - `SearchRequest { query, manager?: Manager, limit: usize (default 10, max 100) }` →
    `SearchResponse { candidates[], source_manager, total_hits }`.
  - The query is tokenised into lower-case words (split on non-alphanumeric, drop stop words if
    desired — record the rule). Each record in the store is scored by a **text match score**
    (simple TF on name/summary/description/categories/tags; name exact = 3.0, name prefix =
    2.0, name contains = 1.0, summary/description word = 0.5, category/tag = 0.8) — this
    score becomes the `fit` input for the ranker (normalised 0..1 across the candidate set).
  - If `manager` is given, only that store is searched; if omitted, **all** stores are searched
    and results merged (the ranker's `manager` field names the source). The `pkg.default`
    resolver is used only as a hint for the CLI output (e.g. "searched brew, nix, debian —
    default: brew") — it does not limit the search unless `--manager` is passed.
  - The ranker (`rank.rs`) is reused with the computed `fit` + existing `popularity`,
    `maintenance`, `licence`, `size`; the `weights_used` and `missing` reflect what the store
    carries (popularity missing for nix → redistributed; size missing → redistributed).
  - Results are trimmed to `limit` and returned with `explanation` per candidate.

- **CLI** (`codex pkg search "<text>" [--manager] [--limit] [--json]`):
  - `--json` prints the full `SearchResponse` (candidates with all ranking fields, including
    `explanation`).
  - Default prints a table: `name | manager | version | score | explanation` (truncated to 80
    cols), with a header line naming the source(s) searched and the default manager.
  - `codex pkg search` without arguments prints usage (not a full search).

- **`pkg.default`** (resolver cell, also exposed as `codex pkg default --json`):
  - macOS → `brew`; Debian/Ubuntu → `apt`; Arch → `arch`; Alpine → `alpine`; NixOS → `nix`;
    fallback → `brew` if present else first available (the logic is a simple host-detection
    table recorded in the module doc). On this host the default is brew; on the Debian VM it
    is apt. The default is used by the CLI when `--manager` is omitted (only for the "default:"
    hint, not to restrict the search).

- **Tests** (fixtures, no network):
  - Store with a known set of records (brew, nix, debian, arch, alpine) → search finds
    expected hits; ranking uses the `fit` text score; missing popularity redistributes;
    explanation string present; `--manager` limits the store; `--limit` caps; `pkg.default`
    cell matches the host; empty query → usage.

## Acceptance
`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace
--no-fail-fast` green (849 prior tests unchanged); no `unsafe`; no literal secret-shaped
strings; `## ACK` / `## RESULT` (the text match scoring table, the default manager table,
explanation sample); commit + push `main`.

Executor: the **development** session (sequential, `main`); persona per `AGENTS.md`.
Env: host macOS arm64, cargo 1.101; repo `main` at `0b2af03` + docs `9545ca4` — 849 tests
green; `codex-pkg` store + refresh + domain + CLI + seed exist; CI ubuntu + macOS + docs
(CI runner has no nix/apt/pacman/apk — tests fixture-driven).

## ACK
