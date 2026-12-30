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
