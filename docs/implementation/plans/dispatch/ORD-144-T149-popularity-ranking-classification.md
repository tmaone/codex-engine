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

Accepted at `b868e7a` (ORD-149 green). Scope: `crates/codex-pkg/src/{popularity,rank,classify,
capability}.rs`, `record.rs`/`domain.rs`/`lib.rs`, `ingest/brew.rs` (only to read analytics as
the order's ingest clause requires), package tests, CLI `pkg_cmd.rs`/`cli.rs`/`main.rs` and
`pkg_cli.rs`, `crates/codex-pkg/vocabulary/capabilities.json`, `seed/pkg/*` (curated brew sample
to carry the §11.3 dupe providers and provenance/digest refreshed; `--check` stays green), README,
this order file, `plans/NEXT-STEPS.md`. No `unsafe`; no `unwrap`/`expect` in library code; no
network; 833 prior tests stay green.

## RESULT

### Delivered

- **`popularity.rs`** — `Popularity { metric, value, window, source, date }` is filled by the
  Homebrew ingest only when the formula entry carries `analytics.install.90d` (numeric or
  keyed by formula name): `{metric: "install", window: "90d", source: "brew-analytics",
  date: <provenance date 2026-12-30>}`. Nix/Debian/Arch/Alpine remain `None`. The
  within-ecosystem normalisation is `ln(1 + value) / ln(1 + ecosystem_max)`, clamped to
  `0..=1`, computed per manager over the same metric/window/source (never cross-ecosystem).
  Harvested raw check: `brew-formula.json` has **0** entries carrying `analytics` (`jq
  '[.formulae[]|select(.analytics!=null)]|length'` → 0; seed brew likewise 0), so all five
  shipped samples currently have `popularity: None`; the fixture tests cover present/absent
  analytics. Local popularity checks: `/var/log/popularity-contest`,
  `/var/lib/pacman/sync`, `/var/lib/apt/lists`, `/lib/apk/db/installed`,
  `/var/lib/apk/db/installed` all absent on this host; no network lookups.
- **`rank.rs`** — exact default weights and redistribution; licence table; maintenance
  coarsening; evidence-only pros/cons; deterministic `(score desc, name, manager)` ordering;
  per-candidate `weights_used`, `missing`, `components` (input/raw/effective weight/
  contribution/note), and a readable `explanation` (never hidden). Candidate fields:
  `name, manager, version, score, weights_used, missing, pros, cons, summary, licence,
  categories, components, explanation`.
- **`classify.rs` + `vocabulary/capabilities.json`** — recorded vocabulary of **51**
  capabilities (`9368` bytes) seeded from §11.3/§13.7: keyword + optional regex patterns,
  case-insensitive word-boundary matching over name + summary + description, parent
  specialisation propagation, all matches kept (no single winner), no match → empty
  categories/evidence. Evidence shape: `{"categories": ["dedupe.files", ...],
  "evidence": {"dedupe.files": ["duplicate", ...]}}`. `apply_categories` fills
  `CatalogueRecord.categories` on catalogue reads and `codex pkg catalog`/`get` output.
- **`capability.rs` + CLI** — `codex pkg candidates <capability> [--manager <mgr>]
  [--limit N] [--json]`, `codex pkg classify <text>` / `--record <mgr>:<name> [--json]`, and
  the mounted `capability` resolver for `codex get 'capability.<cat>@candidates' --json`.
  Queries use `<cache>` store when present and embedded seed when absent; no process spawn or
  network.
- **Seed** — `seed/pkg` regenerated to curate the brew sample (200 formulae + 50 casks) with
  the §11.3 dupe providers fclones/fdupes/jdupes/rmlint (four late alphabetically entries
  dropped); brew bytes `540234`, sha `660dedb1b3fad9fcc3498ee0ecdbf6cff0104ee2a94d66b1e087970bf789e190`,
  combined digest `4ede86ec8997525be730ab9cda363f83ca63f7044a8a1158f499972f8d872975`;
  `python3 harvest/seed/build_pkg_seed.py --check` green (`888776 bytes`).
- README package paragraph, one NEXT-STEPS line, this order `## ACK`/`## RESULT`.

### Weights table and missing-input rule

| input | default weight | raw value | when missing |
|---|---:|---|---|
| fit | 0.45 | capability category match (1.0/0.0) | never |
| popularity | 0.20 | within-ecosystem `ln(1+value)/ln(1+max)` | missing when no source value |
| maintenance | 0.15 | deprecated → 0; version present → 1.0; no version → 0 | never (note recorded) |
| licence | 0.10 | permissive → 1.0; copyleft → 0.5; unknown → 0.5 | never (unknown is 0.5) |
| size | 0.10 | install size — not carried by the index | always missing |

Missing inputs keep weight 0 in `weights_used`; the present inputs' default weights are
divided by their sum (e.g. with popularity and size missing: fit 0.642857, maintenance
0.214286, licence 0.142857, sum 1) and `explanation` names the missing set and formula.
Licence table: permissive MIT/Apache/BSD/ISC (and Unlicense/0BSD/Zlib/CC0) → 1.0; weak/strong
copyleft GPL/AGPL/LGPL/MPL/EPL/CDDL → 0.5; unknown/empty → 0.5, all with a recorded component
note.

### Dupe-finder demo (`codex pkg candidates dedupe.files`, seed store, empty network/no spawn)

```text
capability dedupe.files (all)
1. fclones (brew) 0.35.0 score=1.000000
   pros: permissive licence (MIT); not deprecated; light deps (0)
   cons: single-manager; no popularity data (brew); no install size known
   score 1.000000 = fit=1.0000*0.6429 + maintenance=1.0000*0.2143 + licence=1.0000*0.1429; missing=popularity,size; weights redistributed proportionally over present inputs
2. fdupes (brew) 2.5.2 score=1.000000
   pros: permissive licence (MIT); not deprecated; light deps (1)
   cons: single-manager; no popularity data (brew); no install size known
3. jdupes (brew) 1.31.3 score=1.000000
   pros: permissive licence (MIT); not deprecated; light deps (1)
   cons: single-manager; no popularity data (brew); no install size known
4. rmlint (brew) 2.11.0 score=0.928571
   pros: not deprecated; light deps (3)
   cons: single-manager; no popularity data (brew); copyleft licence (GPL-3.0-or-later); no install size known
```

`get 'capability.dedupe.files@candidates' --json` returns the same array in the cell value;
`codex pkg classify "delete duplicate files" --json` → `{"categories":["dedupe.files"],
"evidence":{"dedupe.files":["duplicate"]}}`; `--record brew fclones --json` → categories
`dedupe.files`, `search.files` with evidence terms.

### Verification

- `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D warnings`
  clean; `cargo test --workspace --no-fail-fast`: **847 passed, 0 failed** (91 suites; 833
  prior unchanged + 14 new: `codex-pkg/tests/{rank,classify}.rs` 13 and `pkg_cli` 1).
- Seed `--check` green after curation; no `unsafe`; no `unwrap`/`expect` in library code; no
  network; capability queries work with an empty `PATH`.
- **Push/CI**: local commit on `main`; `git push origin main` is blocked by the unattended
  remote-write guard in this environment (ORD-143/149 remain unpushed), so the pushed CI run
  id is pending the user's push. After push, verify ubuntu-24.04, macos-latest and docs are
  green and record the run id here.
