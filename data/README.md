# `data/` — harvested data (git-ignored)

Not committed. The dataset is reproducible from `harvest/` (aarch64 snapshots, 2026-12-23).

| Path | Content |
|---|---|
| `programs/<family>-<rel>-arm64-<date>/` | one snapshot per family: `programs/<name>/{meta.json,man/,help/,sub/,completions/,docs/}`, `os/{man,info,docs,man-index,package-db,descriptions}`, `programs.jsonl`, `subcommands.jsonl`, `_snapshot.json`, `_image.txt`, `raw/` |
| `programs/_index.json` | the family index (counts, sizes, digests) |
| `programs/_eval/` | pinned eval-set text snapshots |
| `cards/<snapshot>/<name>/` | ProgramCards: `card.json`, `fields/*.json`, `provenance.jsonl` (protocol 23) |
| `adapters/` | trained adapters (Step E), by sha256 |
| `development/`, `operating-system/`, `packages/` | reserved for the later dataset rounds |

Rebuild: `harvest/run_family.sh <family> <image> <owner> data/programs/<snapshot>` then
`python3 harvest/organize.py <snapshot>`; macOS: `python3 harvest/harvest_macos.py`.
