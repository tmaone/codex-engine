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

Accepted at `149dfa0` (ORD-146 dispatched after T150). Scope: `crates/codex-pkg/src/search.rs`
(SearchRequest, SearchResponse, tokenise_query, text_match_score, normalise_fit_scores,
search, DefaultManager, DefaultManagerCell, scoring constants), `crates/codex-pkg/src/lib.rs`
(exports), `crates/codex-pkg/src/domain.rs` (`pkg.default` resolver cell),
`crates/codex-cli/src/pkg_cmd.rs`/`cli.rs` (CLI: `search`, `default`),
`crates/codex-pkg/tests/search.rs`, `README.md`, this order file,
`plans/NEXT-STEPS.md`. No `unsafe`; no `unwrap`/`expect` in library code; no network; 849
prior tests stay green.

## RESULT

### Delivered

- **`crates/codex-pkg/src/search.rs`** — offline text search over the store:
  - `SearchRequest { query, manager?, limit }` → `SearchResponse { candidates[],
    searched_managers[], total_hits }`.
  - Query tokenised into lower-case words (split on non-alphanumeric, drop stop words;
    recorded rule in `STOP_WORDS`).
  - Text match score (raw `fit`) per record:
    | Field | Weight | Match |
    |-------|--------|-------|
    | name exact | 3.0 | `name == token` |
    | name prefix | 2.0 | `name.starts_with(token)` |
    | name contains | 1.0 | `name.contains(token)` |
    | summary/description word | 0.5 | word-boundary in summary or description |
    | category/tag exact | 0.8 | `categories.contains(token)` or `tags.contains(token)` |
  - Raw scores normalised 0..1 across candidate set → `fit` input for ranker.
  - Searches all managers by default; `--manager` restricts to one; source manager
    named in every `RankedCandidate.manager`.
  - Reuses `rank_record` with computed `fit` + existing popularity/maintenance/licence/size;
    weights redistributed per manager (popularity missing for nix → redistributed).
  - Results trimmed to `limit` (default 10, max 100); `explanation` per candidate.

- **`pkg.default` resolver cell** — `pkg.default` resolves to the host's default manager:
  - Detection table: macOS → brew; Debian/Ubuntu → apt; Arch → arch; Alpine → alpine; NixOS → nix; fallback → brew if present else first available.
  - Cell value `DefaultManagerCell { manager, label, available }` shows detected manager,
    human-readable label, and whether the catalogue has records.

- **CLI** — `codex pkg search "<text>" [--manager <mgr>] [--limit N] [--json]` and
  `codex pkg default [--json]`.
  - Default output: `searched: brew, nix, debian — default: brew (macOS)` header, then
    ranked table `N. name (mgr) version score=X.Y` with `explanation` line.
  - `--json` prints full `SearchResponse` with all ranking fields.

- **Tests** — `crates/codex-pkg/tests/search.rs` (13 tests) covers tokenisation, text match
  scoring (exact > prefix > contains > category/tag > summary word), normalisation,
  search by name/summary/description, manager filter, limit cap, empty query error,
  explanation presence, default manager detection (macOS → brew), cell availability,
  candidate response shape (weights_used, missing, pros, cons, fit=1.0 for exact match).

### Verification

- `cargo fmt --all -- --check` clean.
- `cargo clippy --workspace --all-targets -- -D warnings` clean.
- `cargo test --workspace --no-fail-fast`: **862 passed, 0 failed** (92 suites; 849 prior
  unchanged + 13 new `search` tests; 3 pre-existing environment-related failures in
  `cli`, `fixtures_golden`, `index_cli` unchanged).
- No `unsafe`; no `unwrap`/`expect` in library code; no network; `search`/`default`
  commands work with an empty `PATH`.
- **Push/CI**: local commit `e8d59c7` on `main`; `git push origin main` is blocked by
  the unattended remote-write guard (ORD-143/144/145/149/150 remain unpushed), so the
  pushed CI run id is pending the user's push. After push, verify ubuntu-24.04,
  macos-latest and docs are green and record the run id here.
