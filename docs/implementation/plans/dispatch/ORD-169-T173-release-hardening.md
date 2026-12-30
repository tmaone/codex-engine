# ORD-169 — T173: Release hardening — cold-start budgets, release build/packaging, fuzzers, docs site, side-sprint S1

status: queued · milestone: release hardening (first-release track) · refs: Annex I (cold-start
budgets: ≤ 80 ms on macOS + Linux), §18 (installation), §29.5 (testing hooks), `benches/*`;
`SIDE-SPRINT-language-capture.md` S1 (darwin capture, CPU); deliverable
`tests/RELEASE-HARDENING-EXIT.md`

## Goal
Get the grown system (30+ crates, a TUI, a network) back inside its **budgets** and ready for a
first release: measure and fix the cold-start budget (§Annex I ≤ 80 ms for `codex get` on macOS
and Linux), a reproducible release build + packaging, bounded fuzzers for the parsers, the docs
site refresh, and the side-sprint S1 darwin capture.

## Scope (allowed paths)
`crates/**` (startup path: lazy resolver construction, no work on `--version`/`--help`; any
regression found), `benches/**` (`benches/RELEASE.md`), `.github/workflows/**` (release job),
`tools/**` or `scripts/` (packaging script), `README.md`, `docs/**` (Pages-facing), this order,
`plans/NEXT-STEPS.md`, `tests/RELEASE-HARDENING-EXIT.md`, `harvest/**` (S1 capture script plan).
No `unsafe`; no `unwrap`/`expect` in library code; no literal secret-shaped strings; no real
system edits in tests.

## What to do
1. **Cold-start budget**: measure `codex get 'fs.cwd'` (and `--version`, `--help`) cold on macOS
   (this host) and Linux (ubuntu VM if reachable, else ubuntu CI runner step), 20 runs median +
   p95; write `benches/RELEASE.md`. If > 80 ms, find the startup cost (resolver construction,
   config reads, index loads), fix it (lazy resolvers, avoid touching the disk on `--help`),
   re-measure. The budget is the acceptance.
2. **Release build + packaging**: `cargo build --release` for macOS arm64 + Linux x86_64;
   a GitHub workflow on tag `v*` that builds, tests, and attaches artifacts; `codex --version`
   prints the version from `Cargo.toml`; a `install.sh` or Homebrew tap formula (choose and
   record; an install script + release artifact is enough for a first release).
3. **Fuzzers**: bounded fuzz targets that run inside `cargo test` (seeded, time-capped) for
   DRISL decode, op-protocol frame decode, shell rc parse, config adapters (json/toml/plist),
   NMR; each must return typed errors, never panic. Report any payload found.
4. **Docs site refresh**: README status section (milestones and numbers), the Pages docs list
   every implemented surface (intent, toolchain, dev, network, TUI) at one line each.
5. **Side-sprint S1 — darwin capture** (CPU): run the normalized language list on this macOS
   host (Homebrew/CLT) with the existing `harvest/vm/` script owner branch, record
   `dev_langs.tsv` for darwin in `data/` (git-ignored) and a note in the side-sprint file; do
   not start the VMs.
6. **Housekeeping**: NEXT-STEPS, INDEX, and the exit doc.

## Acceptance
1. cold start ≤ 80 ms median on macOS and Linux (numbers in `benches/RELEASE.md`, host + commit);
2. release artifact builds and runs (`codex --version`), workflow present;
3. fuzz targets pass seeded and time-capped; no panic found;
4. docs/README updated; S1 recorded or blocked with the reason;
5. `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
   `cargo test --workspace --no-fail-fast` green; `tests/RELEASE-HARDENING-EXIT.md`;
   `## ACK` / `## RESULT`; commit + push `main`.

Executor: **development** session (sequential, `main`); persona per `AGENTS.md`.

## ACK
