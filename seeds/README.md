# seeds/ — seed pack v0 prototype (protocol 35, task 2-R84)

Implementation of protocol 35 §3 (pack format, manifest, signature placeholder, cache) and §7
(build) as a runnable prototype: one packer, one reader stub, one validator, one measurement
harness, and one real pack (`capability-lingual`) that exercises the format end to end.

| File | Role |
|---|---|
| `seed-manifest.schema.json` | JSON Schema `seed-manifest/0.1`: seed id, revision, compat range, `packs[]`, per-pack `surfaces[]` (files/bytes/sha256/counts/formats/index_paths), `inventory[]`, `chunks[]`, `licence` (ledger ref + summary), `build` (tools, tar rules, zstd args, chunking, source_root, skipped), `signature` placeholder |
| `build_seed.py` | Packer: selection JSON → deterministic PAX tar streamed into `zstd`, sha256, sidecar manifest, sig placeholder; `LICENCES.json` + `BUILD-RECEIPT.json` inside the archive. `--freeze-to DIR` pins the inputs; `--source-root DIR` builds from a pinned snapshot |
| `seed.py` | Reader/hook stub: open + verify archive sha256, `surfaces()`, `surface(name).paths()/index_paths()`, `read()`, `iter_jsonl()`, `read_claims()`, `extract()`, `compat_check()`; CLI `info/list/cat/extract/verify` |
| `check_seed.py` | Validator: schema, archive sha, every member vs inventory, tar determinism, surfaces, counts (jsonl records recounted), chunks, licence ledger, receipt, expected floors, `--rebuild` (same archive sha256) |
| `measure_compression.py` | Sample compression harness (zstd -3 / -9 / -9L / -19L) + full-size estimate → `measurements/compression-samples.json` |
| `selections/*.json` | Content selections: surfaces → sources (`include[] {src, dst}`, `index[]`, `expect`) |
| `dist/` (gitignored) | Built packs: `seed-<name>-<rev>.tar.zst`, `.manifest.json`, `.manifest.sig` |
| `snapshots/` (gitignored) | Pinned input snapshots used for reproducible builds |

## Pack layout

```
seed-<name>-<revision>.tar.zst        archive (sorted PAX tar, mtime 0, uid/gid 0, mode 0644)
  LICENCES.json                       licence ledger (data/sources/LICENCES.json)
  BUILD-RECEIPT.json                  inputs merkle, ledger sha, tools, tar/zstd rules
  store/<surface>/...                 payload (surfaces: cap, lex, lingual, system, ...)
seed-<name>-<revision>.manifest.json  seed-manifest/0.1 — the archive sha256 lives here (sidecar)
seed-<name>-<revision>.manifest.sig   unsigned placeholder (signing = Q112)
```

The archive digest is in the sidecar manifest because a manifest cannot hash the archive that
contains it; the in-archive receipt records inputs, tools and rules, and the manifest records
the archive. Manifest `build.source_root` names the pinned input snapshot (`.` = live stores).

## Commands

```sh
# build the capability-lingual pack, pinning the inputs to a snapshot
python3 seeds/build_seed.py --selection seeds/selections/capability-lingual.json \
  --freeze-to seeds/snapshots/capability-lingual-2026-12-27.0 \
  --revision 2026-12-27.0 --created 2026-12-27T00:00:00Z

# validate (re-runs the build from the pinned snapshot and compares the archive sha256)
python3 seeds/check_seed.py --manifest seeds/dist/seed-capability-lingual-2026-12-27.0.manifest.json --rebuild

# read it back
python3 seeds/seed.py info    seeds/dist/seed-capability-lingual-2026-12-27.0.manifest.json
python3 seeds/seed.py list    seeds/dist/seed-capability-lingual-2026-12-27.0.manifest.json --surface cap
python3 seeds/seed.py extract seeds/dist/seed-capability-lingual-2026-12-27.0.manifest.json /tmp/seed-cache
python3 seeds/seed.py cat     M.json lingual records/card.description.jsonl

# measurements (resumable; --estimate-only uses cached results)
python3 seeds/measure_compression.py --estimate-only
```

```python
from seeds.seed import Seed
s = Seed("seeds/dist/seed-capability-lingual-2026-12-27.0.manifest.json")   # verifies sha256
s.surfaces()                       # ['cap', 'lex', 'lingual', 'system']
s.surface("cap").index_paths()     # claims / index lanes for the surface
for claim in s.read_claims("cap", "store/cap/claims/capabilities/2026-12-26.jsonl"): ...
```

## What v0 does not do

- no signing (placeholder file; Q112), no `seed fetch/mount/verify` CLI, no `seed/index.json` (A12)
- no byte-range content-defined chunking: chunks are logical (consecutive files per surface, target
  4 MB, sha256 over `path\0sha256\0bytes` rows) — enough to dedupe append-only release lanes
- no multiple packs per reader mount (`packs[]` holds one; reader takes `packs[0]`)
- no census-closure check beyond the selection's `expect` floors
- T7 verbatim text is not packed (protocol 35 §9.1, 2-R83: build-time assets); `store/text/` in a
  future pack carries pointers + hashes, and `check_seed` fails a verbatim source whose ledger row
  is pointer-only or lacks attribution
- the reader streams the archive sequentially (`zstd -dc | tar`), no seek table

Measured numbers and the estimate: `docs/2-research/2-R84-seed-pack-v0.md`,
`docs/2-research/data/SEED-2R84.json`, `seeds/measurements/compression-samples.json`.
