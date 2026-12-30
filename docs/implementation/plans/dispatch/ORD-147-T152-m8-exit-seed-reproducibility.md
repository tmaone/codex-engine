# ORD-147 — T152: the M8.0 closing task — `tests/M8.0-EXIT.md`, seed reproducibility (`build_types.py --check`, `build_pkg_seed.py --check`), `benches/M8.0.md`, and the Annex D five exit criteria mapped to evidence

status: queued for the development session · milestone: M8.0 (closing task) · refs: M8.0-DoR §3
T152, §4; spec §13.0–§13.9, §13.2 (the 2,126-pair union, 236 collisions), §13.5 (catalogues:
normalised record, five managers), §13.6 (popularity within ecosystem, default weights),
§13.7 (classification, capability vocabulary), §13.8 (Nix sweep < 30 s, option knowledge,
counter-offer), §13.9 (maintenance: refresh jobs); Annex D M8.0 row; requirements R161–R173;
ORD-143…146; `tests/M8.0-EXIT.md` is the deliverable (sibling of `tests/M2-EXIT.md`, `tests/
M2.5-EXIT.md`, `tests/M4-EXIT.md`, `tests/M7-EXIT.md`)

## Goal
M8.0 closes on the five Annex D exit criteria and a reproducible seed build. The three
deliverables: (A) `tests/M8.0-EXIT.md` mapping every criterion and R161–R173 to evidence with
honest partials; (B) both seed build scripts pass `--check` on CI and locally (the `seed/`
reproducibility gate); (C) `benches/M8.0.md` recording the measured numbers (brew live refresh
count/timing, nix sweep timing, search latency on the seed store, classification counts).

## Scope (allowed paths)
`crates/codex-pkg/tests/*` (minor fixes only if a live check finding needs one; record),
`crates/codex-ground/tests/*` (same), `tests/M8.0-EXIT.md` (new), `benches/M8.0.md` (new),
`harvest/seed/build_types.py` / `harvest/seed/build_pkg_seed.py` (no logic changes — the
`--check` must pass), `README.md` (one line if CLI surface changed), this order file, one line
in `plans/NEXT-STEPS.md`. No `unsafe`; no `unwrap`/`expect` in library code; no network.

## What to build

- **`tests/M8.0-EXIT.md`** (90–130 lines, like its predecessors):
  - Header: milestone, orders ORD-143…147, tests count, host + VM, the Annex D M8.0 row quoted;
  - **Table A — exit criteria** (the five Annex D criteria + fmt/clippy/tests + this file):
    1. `type."x.ts"` reports two candidates → `codex-ground` tests + `codex get 'type."x.ts"'`;
    2. dupe-finder query returns ranked candidates with pros/cons → `capability.dedupe.files@candidates` + `codex pkg candidates dedupe.files` test + fixture output;
    3. Homebrew catalogue answers without network after refresh → `codex-pkg` store offline query test + live brew refresh count/timing;
    4. Nix meta sweep job < 30 s → `codex pkg refresh nix` on this host (recorded elapsed);
    5. Declining Nix leaves everything working → counter-offer query test (declining changes nothing);
    6. fmt/clippy/test green; `seed` reproducibility (`--check` passes); `tests/M8.0-EXIT.md`.
  - **Table B — requirements R161–R173** each with module/test and a one-line note (honest
    partials: R162/163/164/165 — Debian/Arch/Alpine absent on macOS, seed only; R166 — casks optional; R171 — counter-offer evidence; R172 — search CLI; R173 — default manager table).
  - **Smoke block** (temp state only): `codex type x.ts --json`, `codex type ./Dockerfile --json`, `codex pkg catalog brew <name> --json`, `codex pkg search fdupes --json`, `codex pkg refresh nix --json`, `codex pkg counter-offer fdupes --json`, `codex pkg default --json`, `codex get seed@version`.
  - **Known limits / discrepancies** (honest list: Debian/Arch/Alpine/Nix catalogues are seed-only on macOS; casks optional; analytics path has 0 in seed; the within-ecosystem normalisation formula recorded; the specialisation propagation is parent→child only; the stop-word list is the recorded `STOP_WORDS`; analytics absent on CI runner).

- **`benches/M8.0.md`** (recorded measurements on the reference host, macOS arm64):
  - brew live refresh: records harvested, live parse/store elapsed, store bytes;
  - nix meta sweep: elapsed ms, count, platform, nixpkgs_rev;
  - search latency on the seed store (cold/warm, `codex pkg search "fdupes" --json`);
  - classification counts: vocabulary size (51), capabilities with specialisation, classifier coverage over the seed catalogues;
  - seed reproducibility: `build_types.py --check` and `build_pkg_seed.py --check` elapsed and sha.

- **Seed reproducibility** — no code change: both `python3 harvest/seed/build_types.py --check`
  and `python3 harvest/seed/build_pkg_seed.py --check` must pass (CI already runs them; local
  run before commit); record the actual shas and sizes in the exit doc.

## Acceptance
`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace
--no-fail-fast` green (862 prior tests unchanged); `python3 harvest/seed/build_types.py --check`
and `python3 harvest/seed/build_pkg_seed.py --check` pass; no `unsafe`; no literal secret-shaped
strings; every evidence name in `tests/M8.0-EXIT.md` resolves (grep before commit); `## ACK` /
`## RESULT` (the live numbers, the seed shas, any partials); commit + push `main`.

Executor: the **development** session (sequential, `main`); persona per `AGENTS.md`.
Env: host macOS arm64, cargo 1.101; repo `main` at `e8d59c7` + docs `9994fb6` — 862 tests
green; `codex-ground` + `codex-pkg` exist; CI ubuntu + macOS + docs with `--check` steps.

## ACK
