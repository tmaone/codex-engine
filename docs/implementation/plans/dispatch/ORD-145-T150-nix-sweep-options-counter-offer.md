# ORD-145 — T150: the Nix meta sweep job (cached JSON, `@last_run`, < 30 s warm on this host), option knowledge as config-knowledge records, and the counter-offer when a declarative path exists

status: queued for the development session · milestone: M8.0 (fourth task) · refs: M8.0-DoR D8,
D9; spec §13.8 (Nix as a declarative resource: the meta sweep 14.5 s warm on this host,
`nix eval` one platform, `structuredAttrs` + `env` + `nix derivation show` schema v4, `nix-index`
separate), §13.5 (the package catalogues: `pkg.nix.catalog.<attr>`), §13.9 (maintenance: the
refresh jobs with lock entries), §13.6 (popularity: Nix has none — the score falls back to fit
and maintenance), R171 (counter-offer when a Homebrew/apt install has a Nix attr; declining
leaves everything working); ORD-144 (`codex-pkg`: `catalogue.rs`, `store.rs`, `domain.rs`,
`pkg.*` cells), ORD-149 (CI green at `b868e7a`, 833 tests; this repo at `8b3e0b5`, 847 tests)

## Goal
A **meta sweep job** that runs `nix eval` on a single platform, writes `<cache>/nix/meta.json`
({schema_version, nixpkgs_rev, platform, generated_at, records[]} where each record has
`attr, pname, version, description, license, mainProgram, platforms, position, outputs,
buildInputs?, configureFlags?, env?, references?, closureSize?` — from `nix derivation show`
v4's `structuredAttrs` + `env`), and updates a `@last_run` cell so the age is visible. On this
host the warm sweep is **< 30 s** (measured 14.5 s warm for 26,467 records; the gate is
generous). The job is a `codex pkg refresh nix` call (the same refresh surface), with a lock
entry (`nix-meta-sweep`) so concurrent refreshes are serialized.

**Option knowledge** — from nixpkgs' option JSON (`nixos-options.json`, `home-manager-options.json`,
`darwin-options.json`): a set of `codex.ground`/`codex-pkg` config-knowledge records
`pkg.nix.option.<path>` (e.g. `programs.git.userName`, `services.nginx.enable`) with
`type, default, example, description?, option_source` (the module file path from nixpkgs)
**and never a claimed file-path mapping unless parsed** (the module body parse is M6.7). The
module JSON is a map of *where settings live* only partly; `environment.etc` appears 451 times,
`systemd.services` in 1,459 files — a parser step is needed for the mapping. This task records
the records as they are; `codex pkg classify` will not use them yet (M6.7).

**Counter-offer** — when a user asks to install a package that has a Nix attribute, the engine
surfaces `pkg.counter_offer` (the Nix attr path) with its evidence; **declining it leaves
everything working** — the query still answers from whichever catalogue is present (brew, apt,
…). No forced Nix; no Nix installation action (M6.7).

## Scope (allowed paths)
`crates/codex-pkg/src/{nix.rs (new: SweepRunner, OptionParser, CounterOffer), refresh.rs,
domain.rs, store.rs, lib.rs}`, `crates/codex-pkg/tests/{nix_sweep.rs, option.rs,
counter_offer.rs}`, `crates/codex-cli/src/{pkg_cmd.rs, cli.rs, main.rs}`,
`crates/codex-cli/tests/pkg_cli.rs`, this order file, one line `plans/NEXT-STEPS.md`. No
`unsafe`; no `unwrap`/`expect` in library code; no network (the sweep uses the local nix
binary; tests use fixtures).

## What to build

- **`SweepRunner`** (in `nix.rs`):
  - runs `nix eval --raw --json --no-warn-dirty 'legacyPackages.aarch64-darwin'` (or the
    current platform's `nixpkgs` path — recorded) with a timeout (e.g. 120 s; the warm run is
    ~14.5 s for 26k attrs, the gate is 30 s);
  - parses the JSON object into per-attr records: `attr` (the key), `pname`, `version`,
    `description`, `license`, `mainProgram`, `platforms`, `position` (file:line), `outputs`,
    plus `buildInputs`, `configureFlags`, `env`, `references`, `closureSize` from `nix
    derivation show` on a sample or the full set (record which path is taken; the full set
    timed out at 300 s in research, so the sweep may read `references`/`closureSize` from a
    prebuilt index or skip them — record honestly);
  - writes `<cache>/nix/meta.json` atomically (temp + rename, 0600); updates `@last_run` cell;
  - returns a report `{ok, count, elapsed_ms, schema_version, platform, nixpkgs_rev}`; on
    failure the store stays, `@last_run` is not updated, the error is surfaced.
- **The refresh hook**: `codex pkg refresh [--manager nix]` runs `SweepRunner` (if nix binary is
  present) and stores the meta cache; `codex pkg refresh` without manager runs all available
  managers' refresh; absent nix → recorded reason (`nix binary not present`), store unchanged.
- **Option parser** (`OptionParser`): reads nixpkgs option JSON files from the local nixpkgs
  checkout (path recorded, e.g. `<nixpkgs>/nixos/options.json`,
  `<nixpkgs>/home-manager/options.json`, `<nixpkgs>/darwin/options.json` — available if the
  user has nixpkgs checked out; if not, a recorded reason). Each option becomes
  `pkg.nix.option.<path>` with `{type, default, example, description?, option_source}`; the
  type may be `bool`, `string`, `path`, `package`, `attrsOf …`, `listOf …` — recorded as-is;
  the mapping to managed files is **not** invented (the module parse is M6.7).
- **Counter-offer** (`CounterOffer`): in the capability/ranking path (or a dedicated query),
  when a package has a Nix attr (`pkg.nix.catalog.<name>` exists), the candidate record gains
  `counter_offer: "pkg.nix.catalog.<attr>"` with an evidence note; a dedicated CLI surface
  `codex pkg counter-offer <name> [--json]` lists the Nix attr(s) if any; **declining changes
  nothing** — the original manager's record is still served.
- **Tests** (fixtures): the sweep on a tiny fixture `nix eval` JSON (a few attrs with
  `structuredAttrs` + `env` + `derivation show` shapes) parses correctly; store round-trip;
  `@last_run` updated; option parser on a snippet of option JSON; counter-offer query returns
  the Nix attr; absent nix binary → recorded reason; concurrent refresh lock works.

## Acceptance
`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace
--no-fail-fast` green (847 prior tests unchanged); no `unsafe`; no literal secret-shaped
strings; `## ACK` / `## RESULT` (the sweep command, timing on this host, what fields are
extracted, the option parser output shape, the counter-offer evidence); commit + push `main`.

Executor: the **development** session (sequential, `main`); persona per `AGENTS.md`.
Env: host macOS arm64, Nix 2.36.1 present (`nix eval`, `nix derivation show` v4); cargo
1.101; repo `main` at `8b3e0b5` — 847 tests green; `codex-pkg` exists (store, refresh, 5
ingests, `pkg.*` domain, CLI); CI ubuntu + macOS + docs (nix absent on ubuntu runner; tests
fixture-driven).

## ACK
