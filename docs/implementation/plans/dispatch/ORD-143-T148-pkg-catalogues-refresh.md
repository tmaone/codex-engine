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

Accepted at `0f806c4` (808 tests green; `codex-ground`, `seed/` and `harvest/seed/` present). Scope held to
`crates/codex-pkg/**`, `crates/codex-cli/src/{pkg_cmd.rs,cli.rs,main.rs}`,
`crates/codex-pkg/tests/*`, `crates/codex-cli/tests/pkg_cli.rs`, repo-root `seed/pkg/`,
`harvest/seed/build_pkg_seed.py`, `.github/workflows/ci.yml` (one `--check` step),
`README.md`, this order file and one line in `plans/NEXT-STEPS.md`.
No `unsafe`; no `unwrap`/`expect` in library code; no network in tests; manager commands only
inside the refresh function.

## RESULT

### Delivered

- **`crates/codex-pkg`** (new workspace member): `record.rs` (`CatalogueRecord` with the
  §13.5 fields, `Popularity`, `Manager`, case-folded `normalised(name)`); `ingest/{brew,nix,
  debian,arch,alpine}.rs`; `store.rs` (`<cache>/pkg/<mgr>.json` with schema_version,
  manager, refreshed_at, source, count, sha256, records; atomic temp+rename 0600/0700;
  verification on read; seed fallback); `seed.rs` (embedded raw samples); `refresh.rs`
  (`RefreshRunner` seam, `HostRunner`, `JobLock`, report shape); `domain.rs` (`PkgResolver`).
- **CLI**: `codex pkg catalog <mgr> <name> [--json]`, `codex pkg count <mgr> [--json]`,
  `codex pkg refresh [--manager <mgr>] [--json]`; `pkg` resolver mounted on the host graph so
  `pkg.<mgr>.catalog.<name>`, `pkg.<mgr>.catalog@count`, `pkg.<mgr>@refreshed` resolve through
  the get path.
- **Seed**: committed compact samples under `seed/pkg/sources/` (raw manager formats) +
  `seed/pkg/provenance.json` + `seed/pkg/SEED.sha256`; `harvest/seed/build_pkg_seed.py`
  (`--raw-dir` deterministic trim build; `--check` in CI).
- **Docs/CI**: one CI step `python3 harvest/seed/build_pkg_seed.py --check` beside the types
  check; README section + crate row; one NEXT-STEPS line; this order.

### Per-manager sources and measured counts (host: macOS arm64, 2026-12-30)

| manager | seed sample (committed) | host source / path table | measured on this host |
|---|---|---|---|
| brew | 200 formulae + 50 casks (raw v2 JSON) | `brew info --json=v2 --formula` + `--cask`, `HOMEBREW_NO_AUTO_UPDATE=1`, temp cwd, 120 s timeout | harvest raw: 8,853 formulae / 7,987 casks; live parse/store: **16,841 records**, store **6,929,140 bytes** |
| nix | 100 attrs (`nixpkgs 27.05.20261230.c844c73` meta map) | `<cache>/nix/meta.json` (T150 sweep cache, if present) | sweep not run yet → refresh status `absent` with reason (`no nix meta cache …`); parser fixture-tested; seed 100 |
| debian | 100 `Packages` stanzas | `/var/lib/apt/lists/*Packages*` (plain/`.gz`; `.lz4`/`.xz` recorded unsupported) | absent (`/var/lib/apt/lists missing`); seed 100, licence `[]` |
| arch | 100 `desc` records | `/var/lib/pacman/sync/*.db` (tar.gz, desc records) | absent (`/var/lib/pacman/sync missing`); seed 100 |
| alpine | 100 `APKINDEX` stanzas | `/lib/apk/db/installed` or `/var/lib/apk/db/installed` | absent (both missing); seed 100 |

### Seed and store measurements

- `seed/pkg/sources/` total **887,215 bytes**: brew 538,673; nix 120,110; debian 75,019;
  arch 94,385; alpine 59,028. With `provenance.json` (2,520) and `SEED.sha256` (65) the
  committed `seed/pkg/` is **889,800 bytes** (under the 1.5 MB budget; sample counts
  250/100/100/100/100 = 650 records).
- `python3 harvest/seed/build_pkg_seed.py --check` → `seed/pkg up to date: 887215 bytes,
  combined sha256 ce6bdc3cea6ae503326235c62e5e8e1e1d93b8ce2e3907df135337fc6696e720`.
- Store paths: `<cache>/pkg/<manager>.json` (`CODEX_CACHE_DIR` → absolute
  `XDG_CACHE_HOME/codex` → `$HOME/.cache/codex`), same cache-root rule as index/switches.
  Live run store: `/Users/mds/.hermes/cache/scratch/pkg-live-all-cache/pkg/brew.json`
  (6,929,140 bytes, mode 0600; `pkg` dir 0700). Lock entry: `<cache>/jobs/pkg-refresh.lock`
  (0600, JSON `{job,pid,started_at}`, removed on drop; `JobLock::acquire` is public for the
  T150 sweep).

### Live refresh and offline query

- `codex pkg refresh --manager brew --json` (host): `status=refreshed`, `count=16841`,
  `source="brew info --json=v2 --formula + --cask"`, `elapsed_ms=21391` (23.0 s wall incl.
  process/parse); all-manager run: 26.9 s wall, brew `elapsed_ms=25337`, nix/debian/arch/alpine
  `status=absent` with reasons and no store written; brew store written.
- **Offline criterion**: with `env -i HOME=<fresh> PATH=<empty dir> CODEX_CACHE_DIR=<warm>`
  the binary answered `pkg count brew --json` → 16,841 (`from_store: true`,
  `refreshed_at` string) and `pkg catalog brew ripgrep --json` → complete record
  (`version 16.0.0`, homepage, licence `["Unlicense"]`, deps `["pcre2"]`, tags `["rg"]`)
  with no manager binary on PATH; `get pkg.brew@refreshed --json` returned the store
  timestamp. No network or process spawn in query paths.

### Verification

- `cargo fmt --all -- --check` clean.
- `cargo clippy --workspace --all-targets -- -D warnings` clean.
- `cargo test --workspace --no-fail-fast`: **829 passed, 0 failed** (89 suites; 808 prior
  unchanged + 21 new: ingest/store/seed/resolver/refresh/lock/CLI tests).
- `python3 harvest/seed/build_pkg_seed.py --check` passes; mutation test in
  `crates/codex-pkg/tests/catalog.rs` fails on a changed `Packages` source.
- No `unsafe` in new code; no `unwrap`/`expect` in library code; tests use no network and
  no live brew call; `refresh` JSON shape and lock are covered with a stub runner and by
  `codex pkg refresh --manager nix --json`.
- **Commit + push**: local commit pending; `git push origin main` is blocked by the
  unattended remote-write guard in this environment (T147 is also still unpushed), so the
  pushed CI run is queued after the user pushes.

### Deviations / notes

- Added `flate2` (cached registry dependency) for Arch sync-db `.tar.gz` and Debian `.gz`;
  minimal tar reader in `ingest/arch.rs`; `.lz4`/`.xz` Debian lists are recorded as an
  unsupported reason rather than guessed.
- `PkgResolver` keeps the R1 absent-node contract for bare `pkg` and non-catalogue manager
  subtrees (e.g. `pkg.brew.installed.eza`) so the 808 prior tests and existing golden
  fixtures stay unchanged; `pkg.<mgr>.catalog.*` / `pkg.<mgr>.refreshed` are provided.
- Debian `|` alternatives keep the first branch (alternatives dropped); Arch
  `keg_only` is kept as a tag and `deprecated` is true for manager `deprecated` /
  `deprecation_date` / `broken` flags; popularity is `None` for all five (T149 later).
- Seed samples are raw-format snapshots (not a private schema), trimmed deterministically
  by `build_pkg_seed.py`; `--raw-dir` is the manual harvest rebuild, `--check` verifies
  canonical trim + provenance sha256 + combined digest with no network or wall clock.
