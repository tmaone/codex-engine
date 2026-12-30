# ORD-142 — T147: `codex-ground` seed plumbing and the type universe — merged type record, `type.*` cells, recognition, `seed@*`, the reproducible seed build

status: queued for the development session · milestone: M8.0 (first task) · refs: M8.0-DoR D1–D4,
§13.1 (seeds at build, refresh at runtime; `seed@version`, `seed@built`, `seed@refreshed` as
cells), §13.2 (the file-type universe: sources table, the 2,126-pair union, 236 collisions),
§13.3 (recognition: magic → UTI → MIME by extension → unknown; `type."<path>"` →
`{mime, uti, language, confidence, by}`; a disagreement is reported; known-gap rules Parquet
`PAR1`, filename `Dockerfile`, `.db-wal` magic `377f0682`), §13.4 (`type.<mime>` join record;
types with no view still typed), §8.11 (`files("md")` extension-or-type), R161; ORD-141 state
(repo at `1f146e2`, 790 tests)

## Goal
The **type universe** lands as compiled seed data: one merged record per type from the source
snapshots (IANA, mime-db, linguist, shared-mime-info, mime.types, a compact macOS UTI snapshot,
a libmagic digest), with provenance per source; `type."x.ts"` reports **two candidates**;
`type."<path>"` recognises by **content before name** with `by`/`confidence` and reports
disagreements; `seed@version|@built|@refreshed` and `codex type <ext|mime|path>` expose it;
the seed build is a committed, deterministic script (`--check` reproduces the sha, run in CI).

## Scope (allowed paths)
`crates/codex-ground/**` (new crate: `types.rs` merge model + lookup, `recognition.rs`,
`seed.rs` embed + version), `crates/codex-cli/src/{type_cmd.rs (new), cli.rs, main.rs}`,
`crates/codex-ground/tests/{types,recognition}.rs` (new), `crates/codex-cli/tests/type_cli.rs`
(new), **repo-root `seed/`** (`seed/types.json`, `seed/sources/*`, `seed/provenance.json`),
**`harvest/seed/`** (`fetch.py` manual network snapshotter, `build_types.py`, `README.md`),
`.github/workflows/ci.yml` (one step: `python3 harvest/seed/build_types.py --check`),
`README.md` (one line), this order file, one line in `plans/NEXT-STEPS.md`. No `unsafe`;
no `unwrap`/`expect` in library code; **no network at build, test or run**.

## What to build

- **The seed sources and the build script.**
  - `harvest/seed/fetch.py` (manual, network, developer-run; never CI): writes the source
    snapshots into `seed/sources/` with `seed/provenance.json` — `{source, version, date,
    sha256, licence, url}` per file. Snapshot list: IANA media-types CSV rows
    (`application/vnd.iana.media-types.csv`), `mime-db.json`, linguist `languages.yml`,
    shared-mime-info (types/globs/magic/sub-class/aliases from the XML or the `mime.cache`),
    a **compact macOS UTI snapshot** (from `lsregister -dump` or CoreTypes: `{uti, extensions[],
    conforms_to[]}` — the 24.5 MB raw dump is **not** committed; the compact derivative is),
    `/etc/mime.types` (and the nginx/Python variants if present), a **libmagic digest** (rule
    names + magic signatures — the `.db-wal` gap and the `PAR1` Parquet signature are seeded by
    our own gap rules anyway).
  - `harvest/seed/build_types.py`: pure stdlib Python, deterministic (sorted keys, stable
    separators, no timestamps in the data — `built` is a source hash, not a wall clock); reads
    `seed/sources/` → writes `seed/types.json`; `--check` recomputes and compares sha256 against
    the committed file (exit non-zero on drift). CI adds the `--check` step.
  - **Size budgets**: `seed/types.json` ≤ 1.5 MB; `seed/sources/` ≤ 6 MB total (if bigger,
    compact the snapshot — record). Record the actual sizes in `## RESULT`.
- **The merged record model** (`codex-ground::types`):
  `TypeRecord { mime, extensions[Rc<str>], globs[], aliases[], sources[{source,date}],
  magic_rules[], parent?, language?, view?, capabilities[] }` — the fields that exist today
  (view/capabilities may be empty until M7.5; keep the field, absent is fine). The
  **extension index** holds all claimants: `.ts` → `[{mime: "text/typescript", language:
  "TypeScript"} (linguist) , {mime: "video/mp2t"} (mime-db/IANA)]`, each candidate with its
  sources and a confidence (the order: linguist/extension-source claims before IANA-only); a
  source disagreement is recorded, not an error. Known-gap rules in the seed: magic `PAR1` →
  `application/vnd.apache.parquet`? (use the spec's named types: Parquet, `Dockerfile`
  filename-only, `.db-wal` magic `377f0682` → a `application/x-sqlite-wal`-style name of our own
  — record the exact mimes chosen and why).
- **The `type` domain** (cells through the existing get path):
  - `type."<ext>"` (e.g. `type."x.ts"`) → the **candidate list**
    `[{mime, language?, confidence, sources[]}]` — `.ts` reports two; `type."<ext>"` for an
    unambiguous ext reports one;
  - `type.mime.<mime>` → the merged record (JSON);
  - `type."<path>"` → **recognition** `{mime, uti?, language?, confidence, by, magic?,
    disagree?: [{by, mime}]}`; order **magic → UTI/OS → extension → unknown**; the host probes
    (`file --mime-type`, `mdls -name kMDItemContentType`) sit behind a seam (`Probe`) so tests
    inject fixtures; on Linux the OS leg is `xdg-mime`/`gio` (wired, but fixtures in tests);
    unknown → `{mime: "application/octet-stream", by: "unknown", magic: <observed>}`.
  - `seed@version` (a content hash of the seed data), `seed@built` (date of the snapshot set /
    provenance date — must come from provenance, never the wall clock at query time),
    `seed@refreshed` (null until the first refresh; this task does not refresh the type seed
    from the host — record `null` as the honest value now; refresh semantics come with M8.0's
    catalogue work).
- **CLI** (`codex type <ext|mime|path> [--json]`): `codex type x.ts` → candidates;
  `codex type image/png` → record; `codex type ./photo.png` → recognition (with probe seam);
  `codex get 'type."x.ts"' --json`, `codex get seed@version` work too. `codex-index`'s
  `files("md")` selector does not change in this task (the join is §13.4, later).
- **Tests** (no network, fixture-driven): the merge parses small fixture snapshots and yields a
  record with per-source provenance; `.ts` → exactly two candidates with the expected sources;
  `.m4`/`.h` collisions present; recognition: magic beats an extension lie (a `.png` whose magic
  is JPEG reports `disagree`), UTI used when magic is silent, extension when both silent,
  unknown stays octet-stream + magic; `Dockerfile` (filename rule) and `.db-wal` (magic
  `377f0682`) recognised; `seed@version` stable across processes; `build_types.py --check`
  passes on the committed seed and fails on a mutated copy (run from the test as a subprocess
  when `python3` exists — else skipped with a recorded reason).

## Acceptance
`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`
green (790 prior tests unchanged); no `unsafe`; no literal secret-shaped strings; `## ACK` /
`## RESULT` (source list with versions/shas, the chosen gap mimes, sizes of `seed/types.json`
and `seed/sources/`, what `seed@built` holds, the extension index ordering rule); commit +
push `main`.

Executor: the **development** session (sequential, `main`); persona per `AGENTS.md`.
Env: host macOS arm64 (has `file`, `mdls`, `lsregister`), cargo 1.101; repo `main` at `1f146e2`
— 790 tests; crates: codex-cli, codex-formats, codex-graph, codex-index, codex-lang, codex-mcp,
codex-proto, codex-redact, codex-write; `harvest/` exists; CI ubuntu + macOS + docs.

## ACK

Accepted at `1f146e2` (790 prior tests); T147 executes in the development session on `main`.
Scope held to `crates/codex-ground/**`, `crates/codex-cli/src/{type_cmd.rs,cli.rs,main.rs}`,
`crates/codex-ground/tests/{types,recognition}.rs`, `crates/codex-cli/tests/type_cli.rs`,
`seed/**`, `harvest/seed/**`, `.github/workflows/ci.yml` (one seed check step), root
`Cargo.toml`/`Cargo.lock` (new workspace member), `README.md` (one line), this order file and one
line in `plans/NEXT-STEPS.md`. No `unsafe`; no `unwrap`/`expect` in library code; no network at
build, test or run.

## RESULT

### Delivered

- **New crate `codex-ground`** (`crates/codex-ground/`): `types.rs` (merged record model,
  extension index lookup, `type` and `seed` resolvers), `recognition.rs` (`Probe` seam,
  `HostProbe`, `FixtureProbe`, content-before-name recognition), `seed.rs` (embedded
  `seed/types.json`, pure-Rust SHA-256 version, `built`/`refreshed`). Workspace members updated.
- **Seed build** (`seed/sources/*`, `seed/provenance.json`, `seed/types.json`,
  `harvest/seed/{fetch.py,build_types.py,README.md}`): deterministic stdlib Python;
  `--check` recomputes bytes/sha and fails on drift; CI `rust` job runs
  `python3 harvest/seed/build_types.py --check` on ubuntu + macOS. The test in
  `crates/codex-ground/tests/types.rs` runs the committed check and a mutated temporary copy
  (fails as required; skipped with a recorded reason only if `python3` is absent).
- **Seed cells**: `codex get seed@version` (SHA-256
  `3b3f7bfcb81f914cae537846893e8a7534ebe1d3f6fae79a2411dd8c79cfc360`, equal to
  `sha256sum seed/types.json`), `seed@built` = `2026-12-30` (from `seed/provenance.json`,
  never wall clock at query time), `seed@refreshed` = `null` (`--json` type `Null`; no
  type-seed refresh in T147). `codex get seed.version|seed.built|seed.refreshed` also works
  through the mounted `seed` resolver.
- **Type cells and CLI**: `codex type x.ts --json` → exactly two candidates
  (`text/typescript` / TypeScript / sources `["linguist"]`, confidence 0.95; `video/mp2t` /
  sources `["mime-db","iana","mime.types"]`, confidence 0.85); `codex type image/png --json`
  → merged record; `codex type <path> --json` → recognition; `codex get 'type."x.ts"' --json`,
  `get 'type.mime."text/typescript"' --json` (and unquoted `type.mime.image/png` normalised),
  and `get 'type."<path>"'` use the existing get path.
- **Recognition**: order content magic → UTI/OS → filename/extension → unknown. `.png` with
  JPEG magic returns `image/jpeg`, `by:"magic"`, `magic:"ffd8ff"`, `disagree:[{by:"extension",
  mime:"image/png"}]`; UTI used when magic is silent; extension when both silent; unknown
  stays `application/octet-stream`, `by:"unknown"`, with observed hex magic prefix. Gap rules:
  `PAR1` → `application/vnd.apache.parquet`, `377f0682` → `application/x-sqlite-wal`,
  filename `Dockerfile` → `text/x-dockerfile` (language `Dockerfile`; filename rule outranks
  libmagic's generic `text/plain` answer, real content magic still wins). Host probes are
  `file -b --mime-type`, `mdls -name kMDItemContentType -raw`, and `xdg-mime`/`gio` on Linux;
  fixtures inject answers through `FixtureProbe`.
- **Seeded sources** (`seed/provenance.json`, all dated 2026-12-30):

  | file | version | sha256 |
  |---|---|---|
  | `application/vnd.iana.media-types.csv` | registry fetched 2026-12-30 | `7901dbb4b4cafd5d33c6934e4ce6deced0068cb20ccb11eddc6a69a8d3e2d99d` |
  | `mime-db.json` | 1.54.0 | `8ad84f51b7f6108bb3e17a396675a1c55c8089de8e38aeb49ff4224228624b9c` |
  | `linguist-languages.yml` | main@2026-12-30 | `bd94f41e98cbba24ccd0aa4349fa785a908e0a00dafdca878b14ba3d14f2b0ef` |
  | `shared-mime-info.xml` | 2.4 | `d8deef937f79334f99e3131740105fca4bb99db9ffbb43ab5068ff862f9e5431` |
  | `mime.types` | Darwin 27.3.0 (`/etc/apache2/mime.types`) | `57265fdf030202387c23e44283d440cab368a031214566b538b4b27064ed23df` |
  | `macos-uti.json` | macOS 27.3.1 (compact derivative) | `7434c08c9a7307b3212e09fddebca027702450794646055357313d986b8dbe0b` |
  | `libmagic-digest.json` | file-5.41 | `dd1bffdec24f8e41701ba51ffdfdb805f7a7305f34394f0600550245697bcf25` |

  No nginx or separate Python mime table variant was present/captured;
  `/etc/apache2/mime.types` supplies the system table. Raw `lsregister -dump` (24.5 MB) is not
  committed; the compact derivative is.
- **Sizes**: `seed/types.json` = **1,113,458 bytes** (budget ≤ 1.5 MB);
  `seed/sources/` = **1,147,972 bytes** total (budget ≤ 6 MB).
- **Extension index ordering rule**: linguist claims (confidence 0.95) before mime-db claims
  (0.85) before mime.types claims (0.75); IANA adds provenance to registered MIMEs;
  candidates are sorted by confidence descending, then MIME, then language; `.ts` has exactly
  two (Linguist's XML/`.ts` Qt-translation claim is excluded from the index — recorded noise,
  `EXCLUDED_EXTENSION_CLAIMS`). `.m4` has two Linguist claimants (M4, M4Sugar, both
  `application/x-m4`); `.h` has C/C++/Objective-C (`text/x-c`, `text/x-c++`, `text/x-objc`).
- **Chosen gap MIMEs**: Parquet `application/vnd.apache.parquet` (Apache/IANA-style vendor
  name; magic `PAR1`); SQLite WAL `application/x-sqlite-wal` (private `x-` name, magic
  `377f0682`, extension `db-wal`); Dockerfile `text/x-dockerfile` (private `x-` name,
  language `Dockerfile`, filename-only). These are recorded in `seed/types.json` with source
  `gap`.

### Divergences recorded

- `TypeRecord.extensions` uses `Arc<str>` rather than `Rc<str>`: `codex_graph::Resolver`
  requires `Send + Sync`, and `Seed` is held in the static resolvers (`Rc` is neither). The
  model field is otherwise `extensions[]` of strings; JSON shape is unchanged.
- The stored `seed/types.json` omits empty/null optional record fields (`view`,
  `capabilities`, `parent`, `language`, empty `globs`/`aliases`/`magic_rules`) to stay under
  the 1.5 MB budget; the Rust `TypeRecord` model keeps all fields with serde defaults and CLI
  record output emits them (`view:null`, `capabilities:[]`, etc.).
- UTI fallback maps every UTI with an extension to the highest-ranked extension claimant, so
  the merged record set includes 4,091 types (union + fallback) — recorded, not a test failure.

### Verification

- `cargo fmt --all -- --check` clean.
- `cargo clippy --workspace --all-targets -- -D warnings` clean.
- `cargo test --workspace`: **806 passed, 0 failed** (790 prior + 16 new: 5 `types`, 6
  `recognition`, 4 `type_cli`, 1 SHA-256 unit); no `unsafe`; no literal secret-shaped strings.
- `python3 harvest/seed/build_types.py --check` → sha256 `3b3f7bfc…`, 1,113,458 bytes, passes.
- `python3 tools/docs/build.py` unchanged generated views (`records 857 sections 507 edition
  1165329 chars`); `check.py` exits 1 only on the pre-existing `Q01` baseline.