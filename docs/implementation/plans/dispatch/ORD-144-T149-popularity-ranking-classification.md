# ORD-144 — T149: popularity, ranking, pros/cons and the capability classification with `capability.<cat>@candidates` (the dupe-finder query)

status: queued for the development session · milestone: M8.0 (third task) · refs: M8.0-DoR D6,
D7, D9; spec §13.6 (popularity is a field with a source and a date, normalised **within its
ecosystem**; the default weights **fit 0.45, popularity 0.20, maintenance 0.15, licence 0.10,
size 0.10** recorded in the explanation; `capability.dedupe.files@candidates` returns the ranked
candidates with pros/cons; the caveats), §13.7 (intent categories from our capability vocabulary,
specialisation path, evidence kept), §11.3 (the capability ↔ provider table: `dedupe.files` →
fclones, rmlint, jdupes, fdupes …); R167–R170; ORD-143 (`codex-pkg`: `CatalogueRecord`, store,
`pkg.*` domain), ORD-149 (CI green at `b868e7a`, 833 tests)

## Goal
Every catalogue record can carry a **popularity field with a source and a date**; candidates for
a capability are **ranked** by the recorded weighted score, each with **pros/cons** built from
evidence; and packages get **intent categories** from our capability vocabulary by a
deterministic classifier with its evidence kept. The dupe-finder query of the M8.0 exit —
`capability.dedupe.files@candidates` (plus `codex pkg candidates dedupe.files`) — returns the
ranked candidates with pros/cons.

## Scope (allowed paths)
`crates/codex-pkg/src/{popularity.rs, rank.rs, classify.rs, capability.rs (new modules),
record.rs?, domain.rs, lib.rs}`, `crates/codex-pkg/tests/*` (new `rank.rs`, `classify.rs`),
`crates/codex-cli/src/{pkg_cmd.rs, cli.rs, main.rs}`, `crates/codex-cli/tests/pkg_cli.rs`,
`crates/codex-pkg/vocabulary/*.json` (or `.toml` — record) for the recorded capability
vocabulary, `seed/pkg/*` re-generation if the ingest now reads analytics (the `--check` stays
green), `README.md`, this order file, one line `plans/NEXT-STEPS.md`. No `unsafe`; no
`unwrap`/`expect` in library code; no network.

## What to build

- **Popularity (`popularity.rs`)**: `Popularity { metric, value, window, source, date }`.
  Fill it **only from data the ingest already carries**: Homebrew's `formula.json` entries
  carry `analytics.install.{30d,90d,365d}` — take the 90-day install count as
  `{metric: "install", value, window: "90d", source: "brew-analytics", date: <provenance date>}`
  when present (record whether the harvested raw has it; absent → `None`). Nix: `None` (no
  per-package popularity, §13.6). Debian popcon / Arch AUR votes / Alpine: `None` unless a
  local file carries them (record the check; no network lookups). A **normalisation within
  the ecosystem**: `0..1` from the log of the value over the ecosystem's max (deterministic,
  recorded formula), never cross-ecosystem.
- **Ranking (`rank.rs`)**: inputs from the record + the query: `fit` (capability/keyword match
  0..1), `popularity` (the within-ecosystem score or missing), `maintenance` (deprecated → 0;
  else version present → 1.0 and a recorded note — the index carries no release date, so the
  score is coarsened honestly), `licence` (table: permissive MIT/Apache/BSD/ISC → 1.0,
  weak/strong copyleft → 0.5, unknown → 0.5, recorded), `size` (install size — not in the
  index → missing). **Missing inputs**: redistribute the weight proportionally across the
  present inputs and say so in the score (`weights_used`, `missing`). Default weights exactly
  0.45 / 0.20 / 0.15 / 0.10 / 0.10. The ranking explanation is part of the output (why A beat
  B), never hidden.
- **Pros/cons**: derived from evidence fields only, each item naming its evidence — e.g. pros:
  "in brew and nix", "installed", "popular (top 5 % of brew by 90-day installs)", "permissive
  licence (MIT)", "not deprecated", "light deps (2)"; cons: "deprecated", "copyleft licence
  (GPL-3.0)", "no popularity data (nix)", "no install size known", "single-manager". No
  invented claims; a missing field yields no line for it.
- **Classification (`classify.rs` + the vocabulary)**: a recorded **capability vocabulary**
  file (ids like `dedupe.files`, `format.json`, `serve.http`, `lint.markdown`,
  `convert.image`, `compress.archive` + specialisations `compress.archive.zip` …, seeded from
  §11.3's provider table and §13.7's examples, ~30–60 entries) with per-capability keyword /
  regex patterns and the specialisation relation. Deterministic rule classifier over
  name/summary/description (case-insensitive, word-boundary aware) → `categories[]` with an
  `evidence` map (`{category: [matched terms]}`); ambiguous → all matches recorded, no single
  winner; nothing matched → `categories: []`. The embedding/kNN classifier (§26.9) is M3.5+
  (recorded in M8.0-DoR D7) — do not build it here.
- **The capability query (`capability.rs` + CLI)**: `capability.<cat>@candidates` resolved
  through the get path from the **refreshed store** (fallback to the seed when the store is
  absent) → `[{name, manager, version, score, weights_used, missing[], pros[], cons[],
  summary?, licence[]}]` ordered by score (deterministic tie-break: name, manager);
  `codex pkg candidates <capability> [--manager <mgr>] [--limit N] [--json]` and
  `codex get 'capability.dedupe.files@candidates' --json` both answer. `codex pkg classify
  <text>` (or `--record`) prints categories + evidence. A "dupe-finder query" demo line in the
  RESULT: `codex pkg candidates dedupe.files` listing fclones / rmlint / jdupes / fdupes (as
  the catalogues have them) with pros/cons.
- **Tests** (fixtures): popularity parse (brew analytics present/absent), within-ecosystem
  normalisation, weights + redistribution when size/popularity missing, explanation fields,
  tie-break determinism, pros/cons from evidence only, classifier: `dedupe.files` matches the
  four dupe tools from fixture descriptions, specialisation, no match → empty, evidence
  recorded; `capability.dedupe.files@candidates` via the resolver and the CLI on the seed store
  (hermetic); offline guarantee (no process spawn).

## Acceptance
`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace
--no-fail-fast` green (833 prior tests unchanged); seed `--check` still green if regenerated;
no `unsafe`; no literal secret-shaped strings; `## ACK` / `## RESULT` (the weights table and
the missing-input rule, the licence table, the vocabulary size and file, the classification
evidence shape, the dupe-finder output); commit + push `main`.

Executor: the **development** session (sequential, `main`); persona per `AGENTS.md`.
Env: host macOS arm64, cargo 1.101; repo `main` at `b868e7a` — 833 tests, **CI green**
(52799181111: ubuntu, macos, docs); `codex-pkg` exists (record, store, refresh, seed, `pkg.*`
domain, CLI).

## ACK
