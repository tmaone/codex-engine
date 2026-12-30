# harvest/seed — the type-universe seed build (ORD-142 / T147)

The merged type seed is compiled into `codex-ground` from repo-root `seed/types.json`; nothing
fetches at build, test or run. This folder holds the two developer scripts and their notes.

## Sources (`seed/sources/` + `seed/provenance.json`)

`python3 harvest/seed/fetch.py` is the **manual, network** snapshotter (never run in CI). It
writes one snapshot per source plus `seed/provenance.json` (`{source, version, date, sha256,
licence, url}` per file):

| Snapshot | Source |
|---|---|
| `application/vnd.iana.media-types.csv` | IANA media-types top-level CSV exports (merged, sorted) |
| `mime-db.json` | jshttp/mime-db `1.54.0`, compact sorted JSON |
| `linguist-languages.yml` | GitHub Linguist `languages.yml` |
| `shared-mime-info.xml` | shared-mime-info 2.4 `freedesktop.org.xml.in` |
| `mime.types` | host `/etc/mime.types` (or `/etc/apache2/mime.types`) |
| `macos-uti.json` | compact `{uti, extensions[], conforms_to[]}` from `lsregister -dump` (the 24.5 MB raw dump is not committed) |
| `libmagic-digest.json` | libmagic rule-file names + common magic signatures (`file-5.41` on this host) |

## Build (`seed/types.json`)

`python3 harvest/seed/build_types.py` reads the snapshots deterministically (sorted keys,
stable separators, no timestamps in the data) and writes `seed/types.json`:

- `built` = the provenance snapshot date (never a wall clock);
- `refreshed` = `null` until the first runtime refresh (T147 does not refresh the type seed);
- `types` = merged `TypeRecord` per MIME with per-source provenance, extensions, globs,
  aliases, magic-rule ids, parent, language, view and capabilities;
- `extensions` = extension candidates, ordered linguist (0.95) → mime-db (0.85) → mime.types
  (0.75), with `iana` provenance added to registered MIMEs; `.ts` has exactly two claimants,
  `text/typescript` (TypeScript, linguist) and `video/mp2t` (mime-db/IANA/mime.types);
- `magic_rules` = libmagic digest rules + codex gap rules:
  - `PAR1` (ascii) → `application/vnd.apache.parquet`
  - `377f0682` (hex) → `application/x-sqlite-wal`
  - filename `Dockerfile` → `text/x-dockerfile` (language `Dockerfile`);
- `filename_rules`, `uti_mimes` = filename rules and the compact macOS UTI → MIME map.

`--check` recomputes the bytes in memory and compares them (and their sha256) with the committed
`seed/types.json`; it exits non-zero on drift. CI runs it, and `crates/codex-ground/tests/types.rs`
also checks that mutating a copy makes it fail. `codex get seed@version` returns the SHA-256 of
the committed `seed/types.json` (`sha256sum seed/types.json`).

## Sizes

`seed/types.json` ≈ 1.11 MB (budget ≤ 1.5 MB); `seed/sources/` ≈ 1.1 MB total (budget ≤ 6 MB).
The compact UTI snapshot is the derivative; the raw `lsregister -dump` is never committed.
