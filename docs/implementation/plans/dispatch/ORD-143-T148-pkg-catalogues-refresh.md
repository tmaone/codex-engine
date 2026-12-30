# ORD-143 — T148: `codex-pkg` — the normalised catalogue record, ingest for brew/nix/debian/arch/alpine, the refresh job and the offline store

status: queued for the development session · milestone: M8.0 (second task) · refs: M8.0-DoR D1,
D2, D5, D9; spec §13.5 (the catalogues: the normalised record
`pkg.<mgr>.catalog.<name> { version, summary, description, homepage, licence[], deps[],
main_program, files?, deprecated, popularity{metric,value,window,source,date}, categories[],
tags[] }`; the per-manager index table with measured sizes), §13.1 (seeds at build, refresh at
runtime — the catalogues a machine actually has; refresh is a job with a lock entry), §13.9
(maintenance), §29.1 (`codex-pkg`: catalogues, managers), R162–R166; ORD-142 (`codex-ground`,
seed pattern: embedded seed + provenance + deterministic `--check`), ORD-148 (the CI baseline is
green: 808 tests)

## Goal
`codex-pkg` ingests each manager's own index — from a committed seed snapshot and from the host
at refresh time — into the **normalised record** and a per-manager **cache store**; queries
answer from the store only, so a warmed Homebrew catalogue answers **without network**. Five
managers: brew, nix, debian, arch, alpine.

## Scope (allowed paths)
`crates/codex-pkg/**` (new crate: `record.rs`, `ingest/{brew,nix,debian,arch,alpine}.rs`,
`store.rs`, `refresh.rs`, `domain.rs`), `crates/codex-cli/src/{pkg_cmd.rs (new), cli.rs,
main.rs}`, `crates/codex-pkg/tests/*` (new), `crates/codex-cli/tests/pkg_cli.rs` (new),
repo-root `seed/pkg/` (small committed snapshots: one compact sample per manager — e.g. 200
Homebrew formulas, 100 Debian records, 100 Arch, 100 Alpine, 100 Nix attrs — with
`seed/pkg/provenance.json`), `harvest/seed/build_pkg_seed.py` (deterministic trim + `--check`),
`.github/workflows/ci.yml` (one step `--check` beside the types check), `README.md`, this
order file, one line in `plans/NEXT-STEPS.md`. No `unsafe`; no `unwrap`/`expect` in library
code; **no network in tests**; manager commands only inside the refresh function.

## What to build

- **The record** (`codex-pkg::record`): `CatalogueRecord { name, version, summary, description?,
  homepage?, licence: Vec<String>, deps: Vec<String>, main_program?, deprecated: bool,
  popularity: Option<Popularity { metric, value, window, source, date }>, categories: Vec<String>,
  tags: Vec<String> }` with a `normalised(name)` key (case-folded). A manager that carries no
  licence (Debian) or no popularity (Nix, Alpine) → empty / `None`, recorded as data, never
  guessed.
- **Ingest per manager** (each a small parser over the manager's own format; fixture-tested):
  - **brew** — the v2 JSON (`formula.json` entries or `brew info --json=v2 --formula` output):
    `name, versions.stable, desc, homepage, license → licence[] (string or absent → []),
    dependencies, keg_only/deprecated, aliases`; casks: `token` → name, `desc`, `homepage`,
    `version` (no licence key → []). Popularity is filled later (the analytics file is not in
    the local index → `None` with a reason here; T149 attaches what exists).
  - **nix** — the meta JSON the sweep produces (`{attr: {description, license, mainProgram,
    platforms, position}}`, T150 produces it; the parser lands here against a fixture);
    `main_program = mainProgram`; popularity `None` (§13.6: Nix has none).
  - **debian** — `Packages` stanzas (or `Packages.gz`): `Package → name`, `Version, Description`
    (first line summary, indented continuation the description), `Homepage, Depends → deps
    (split, strip version constraints, drop alternatives `|`), Section → tags`; licence `[]`
    (the index has none).
  - **arch** — sync db entries (`%NAME% … %VERSION% … %DESC% … %DEPENDS% … %LICENSE%`), `desc`
    format per record; `pkgbase`/`pkgname` → name.
  - **alpine** — `APKINDEX` stanzas (`P:`, `V:`, `T:`, `D:`, `o:`, `L:`): name, version,
    summary = description, deps, licence; popularity `None`.
- **The store** (`codex-pkg::store`): `<cache>/pkg/<manager>.json` — `{schema_version,
  manager, refreshed_at, source, count, sha256, records[]}` (atomic write 0600, cache dir
  resolution as the rest of the engine); a **committed seed** subset under repo-root `seed/pkg/`
  embedded via `include_bytes!` (`--check` deterministic like T147) so a fresh clone has a small
  working catalogue; the store is the live one. `pkg.<mgr>.catalog@count`,
  `pkg.<mgr>@refreshed` (timestamp or null), `pkg.<mgr>.catalog.<name>` → the record.
- **Refresh** (`codex pkg refresh [--manager <mgr>] [--json]`): per manager, read from the host
  where the data exists —
  brew: `brew info --json=v2 --formula` (`HOMEBREW_NO_AUTO_UPDATE=1`, cwd temp, timeout) +
  `brew info --json=v2 --cask`? (record if too slow: the formula index alone satisfies the exit
  criterion; casks optional if the command is unavailable); nix: the meta cache from T150's
  sweep if present (else "run `codex pkg refresh` after the sweep" recorded); debian:
  `/var/lib/apt/lists/*Packages*`; arch: `/var/lib/pacman/sync/*.db`; alpine:
  `/lib/apk/db/installed` or `/etc/apk/world`? (the host index is wherever the manager keeps
  it — path table recorded; absent → reason). On this macOS host only brew (and nix) are
  present: the others record "manager not present" and their stores stay from seed/fixtures.
  Refresh is a job: it writes a lock entry + `@refreshed` (the T150 sweep uses the same helper).
- **Queries read the store only** (no process spawn, no network): `codex pkg catalog <mgr> <name>
  --json`, and a minimal `codex pkg count <mgr>`. **Offline test**: warm the store from the seed
  or a fixture, then query with `PATH` pointing at an empty dir and assert the answer is
  complete (the exit criterion "Homebrew catalogue answers without network after refresh").
- **Tests**: each ingest parser on a committed fixture (fields, empty licence/popularity,
  deps split); normalisation; store round-trip + atomic write + sha; seed `--check` passes and
  fails on mutation; the offline query test; `pkg.<mgr>.catalog.<name>` cells via the resolver;
  `refresh --json` shape with a stubbed manager runner (no live brew call in tests).

## Acceptance
`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace
--no-fail-fast` green (808 prior tests unchanged); no `unsafe`; no literal secret-shaped
strings; `## ACK` / `## RESULT` (per-manager source table and measured counts on this host,
store paths, seed sizes, brew live-refresh result and timing, `--check` sha); commit + push
`main`.

Executor: the **development** session (sequential, `main`); persona per `AGENTS.md`.
Env: host macOS arm64 (Homebrew present; Nix 2.36.1 present; no apt/pacman/apk → fixtures),
cargo 1.101; repo `main` at `8c307aa` — 808 tests green; `codex-ground` + `seed/` exist;
CI ubuntu + macOS + docs with the `--check` step pattern.

## ACK
