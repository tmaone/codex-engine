# 2-R84 — Seed pack v0 prototype: manifest, packer, reader, validator, measured on the capability-lingual pack

| Field | Value |
|---|---|
| **Item** | Task 2-R84 (Sprint A, A11 first slice; light — samples, not the full stores) |
| **Status** | **complete** — `seeds/` (schema, builder, reader stub, validator, measurement harness), one real pack built/verified/read back; protocol 35 §3 realised, §7 reproducibility demonstrated on a pinned snapshot |
| **Basis** | protocol 35 v0.1 (2-R82) as amended by 2-R83 §9.1 (T7 texts are build-time assets, not in the pack); `PLAN-two-sprints.md` A11–A12, B8; `CROSS.md` CR-007 / R2B-001 |
| **Artifacts** | **new:** `seeds/seed-manifest.schema.json`, `seeds/build_seed.py`, `seeds/seed.py`, `seeds/check_seed.py`, `seeds/measure_compression.py`, `seeds/selections/capability-lingual.json`, `seeds/README.md`, `seeds/measurements/compression-samples.json`, `docs/2-research/data/SEED-2R84.json`, this report. **modified:** `.gitignore` (`seeds/dist/`, `seeds/snapshots/`) |
| **Ledger** | unchanged — no claims, no store written; the builder is read-only over the stores |
| **Date** | 2026-12-27 |

---

## 1. Verdict

**1. The pack format is real and works end to end.** `seeds/` holds a `seed-manifest/0.1`
schema, a deterministic packer (`build_seed.py`), a reader/hook stub (`seed.py`) and a validator
(`check_seed.py`). A real pack — **capability-lingual** (capability claims + records, lexicon,
lingual release 2026-12-26.3, the 9-family system surface) — was built, verified and read back:

| | |
|---|---|
| archive | `seeds/dist/seed-capability-lingual-2026-12-27.0.tar.zst` |
| **sha256** | `d49422fe64b49c4e913f2d68af9898df0fe34313804a4cf756ccd18ff039daa6` |
| **size** | **27,728,525 bytes (27.73 MB)** for 27,972 files / 259,279,454 B payload / 288,460,800 B tar → **10.40×** |
| manifest | 10,163,218 B (inventory of 27,972 files), 4 surfaces, 40 logical chunks, `LICENCES.json` + `BUILD-RECEIPT.json` in the archive |
| validation | `check_seed.py --manifest … --rebuild` → **193 pass, 0 fail, 4 warn** (unsigned placeholder; 3 internal T5 lanes without ledger rows) |
| read back | open+verify 0.07 s; full extract 27,974 members in 3.8–5.6 s with per-file sha256; claims (13,473 records), lingual (652 records), lexicon (566,118 B) read through `seed.py` |
| reproducible | two builds from the pinned snapshot `seeds/snapshots/capability-lingual-2026-12-27.0` gave the same archive sha256 and an identical manifest |

**2. Compression is much better than expected on the text lanes and poor on the vector and SQLite
lanes.** Measured at zstd `-9 --long=27` (samples, not the full stores): claims JSONL **20.1×**,
cards sharded JSONL **40.0×**, system surface **10.4×**, docs **11.4×**, graph SQLite DBs **7.1–7.6×**,
claims.db **4.18×**, embedding `.npz` **1.00×**. `--long=27` is the decisive flag for the
many-small-files stores (system 10.37× vs 5.72× at `-9` without it). The full superpack core
(23.41 GiB raw today) is estimated at **≈ 2.4–2.6 GiB**, and **≈ 2.9 GiB** if the 8.08 GiB
development captures join it.

**3. JSONL wins per surface; SQLite ships only if extract speed pays for 0.15 GiB.** Claims as
JSONL compress 20.1× (5.07 GiB → 0.25 GiB) against claims.db 4.18× (1.67 GiB → 0.40 GiB); the
index is rebuilt at extract or shipped as a component pack. Cards as JSONL equal the JSON-dir
layout in size (40.0× vs 42.0×) with 1 archive entry instead of 54,061.

**4. One live-store hazard found.** The ultra produce marathon was appending to
`data/lingual/releases/2026-12-26.3/records/card.description.jsonl` during the work (644 → 646 →
652 records), so a rebuild over live stores no longer reproduces. The builder now pins inputs
(`--freeze-to` / `--source-root`, recorded as `build.source_root`); protocol 35 §7 requires that
pin before publishing.

---

## 2. What was built

| File | What it does |
|---|---|
| `seeds/seed-manifest.schema.json` | JSON Schema 2020-12 `seed-manifest/0.1`. Top level: `manifest_schema`, `seed_schema` (semver minor), `seed_id`, `scope` (`family\|host\|all\|delta`), `family`/`host`, `revision`, `created`, `compat {codex_engine range, requires[], optional[], grammar_revision}`, `formats`, `licence {expression, ledger {path, sha256}, summary}`, `build {builder, builder_version, builder_sha256, codex_engine_commit, source_root, selection, python, platform, zstd, compression {codec, level, long, threads, args}, tar {format, mtime, uid, gid, mode, sorted}, deterministic, chunking, reproducibility, skipped}`, `packs[]`, `counts`, `signature {status: placeholder\|signed, alg, key_id, sig}` |
| | per pack: `name`, `scope`, `format`, `archive`, `sha256`, `bytes`, `uncompressed_bytes`, `tar_bytes`, `ratio`, `files`, `counts`, **`surfaces[]`** (`name`, `description`, `prefixes`, `index_paths`, `files`, `bytes`, `sha256`, `counts {files, bytes, jsonl_files, jsonl_records, json_files, sqlite_files, other_files}`, `formats`), **`inventory[]`** (`path`, `sha256`, `bytes`, `surface`), **`chunks[]`** (`id`, `sha256`, `bytes`, `files`, `paths`) |
| `seeds/build_seed.py` | selection JSON → collect (sorted, excludes `__pycache__`/`.DS_Store`/`*.pyc`, skips broken symlinks: 4,296 in `data/system`) → per-file sha256 + JSONL record counts → logical chunks (consecutive files per surface to ≥ 4 MB; `sha256` over `path\0sha256\0bytes` rows) → PAX tar streamed into `zstd` (`-9 --long=27 -T1`) → archive sha256 → sidecar manifest + sig placeholder. Archive = `LICENCES.json`, `BUILD-RECEIPT.json`, `store/...`; deterministic (mtime 0, uid/gid 0, mode 0644, sorted, no uname/gname) |
| `seeds/seed.py` | reader/hook stub: `Seed(manifest, verify=True)` (checks `manifest_schema`, `seed_schema` major, archive sha256 + bytes), `pack_for`, `surfaces()`, `surface(name)` → `.paths()`, `.index_paths()` (claims / cards index lanes), `.counts()`, `read()`, `iter_jsonl()`, `read_claims()`, `extract(dest, surface=…)` (streaming `zstd -dc | tar`, per-file sha256, atomic rename), `compat_check(daemon_version, features)` (§8 rule); CLI `info/list/cat/extract/verify` |
| `seeds/check_seed.py` | validator: JSON Schema, archive sha/size, every member vs inventory (no extras, no gaps, sha, bytes), tar determinism (mtime/uid/gid/mode/uname), sorted entries, surfaces (files/bytes/sha/counts/formats, each file in exactly one surface), chunks (cover once, bytes, sha), licence ledger travels + sha + attribution/licence rows + Q105 verbatim rule, `BUILD-RECEIPT.json` fields, `expect` floors (files_min/records_min), `--rebuild` (rebuild from `build.source_root`, compare archive sha256 and full manifest) |
| `seeds/measure_compression.py` | builds the same tar stream and compresses samples at `-3`, `-9`, `-9L`, `-19L`; resumable JSON; `--estimate-only` prints the full-size table from cached ratios and `du` sizes |

**Layout decision (v0).** The archive digest lives in the sidecar manifest, not inside the archive
(a manifest cannot hash the archive that contains it); the in-archive `BUILD-RECEIPT.json` records
inputs merkle, ledger sha, tools and rules. `LICENCES.json` = `data/sources/LICENCES.json`
(38,833 B, sha in manifest). `formats` are per surface (`json`, `jsonl`, `sqlite`, `other`).

---

## 3. The real pack — capability-lingual

Selection `seeds/selections/capability-lingual.json` (scope `all`; compat `>=3.7.1 <4.0.0`;
`requires`: claims-v1, capability-layer-v2, lingual-kinds-17, outcome-v1, routine-v1):

| surface | content | files | payload | records | index_paths |
|---|---|---|---:|---:|---|
| `cap` | `probes/capabilities` (14 files) + capability / capability-census / capability-ops claim lanes | 18 | 13,064,841 | 13,473 | capabilities lane, `curated_bridges.json` |
| `lex` | `capability_lexicon.json` (2,121 phrasings) | 1 | 566,118 | — | the file |
| `lingual` | release 2026-12-26.3 (records, release/gate/manifest/floors), `index.sqlite`, `subjects.json` | 7 | 13,779,897 | 652 | `index.sqlite`, release `manifest.json` |
| `system` | 9 family snapshots (`data/system`, `_vm_store.json` excluded) | 27,946 | 231,868,598 | 3,210 | per-family `manifest.json` |
| **pack** | | **27,972** | **259,279,454** | 17,335 | 40 chunks → 10.40× |

Level sweep on this selection: `-3 --long=27` → 30.21 MB (9.54×, 5.8 s compress);
`-9 --long=27` → 27.73 MB (10.40×, 6.0 s compress; 23.9 s wall including input freeze, hashing,
record counting and manifest write). The pack's compressed size equals the sum of the four
surfaces measured separately (25.16 + 1.50 + 0.94 + 0.10 MB) — with a 128 MB long window there is
no cross-surface gain in a 288 MB tar.

---

## 4. Compression on samples (`-9 --long=27` unless noted; full table in `SEED-2R84.json`)

| sample | files | payload | `-3` | `-9` | `-9L` | `-19L` |
|---|---:|---:|---:|---:|---:|---:|
| lingual release 2026-12-26.3 (+ index, subjects) | 7 | 13.7 MB | 6.70× | 8.93× | **9.15×** (1.50 MB) | 10.79× (5.3 s) |
| capability claims (+ probes) | 18 | 13.1 MB | 13.80× | 14.91× | **13.96×** (0.94 MB) | 17.19× (5.7 s) |
| lexicon | 1 | 0.57 MB | 5.33× | 6.11× | **6.01×** (0.10 MB) | 6.81× |
| system surface | 27,945 | 231.9 MB | 4.78× | 5.72× | **10.37×** (25.16 MB) | — |
| claims slice — cards lane, 200k lines | 1 | 634.6 MB | 17.22× | 19.94× | **20.14×** (31.51 MB) | — |
| claims.db (whole, 1.79 GB) | 1 | 1,794 MB | 4.03× | — | **4.18×** (429.4 MB) | — |
| graph/cards-full.db (256 MiB slice) | 1 | 268 MB | 6.22× | — | **7.10×** | — |
| graph/dev.db (256 MiB slice) | 1 | 268 MB | 6.83× | — | **7.64×** | — |
| graph/graph.db (whole) | 1 | 250.5 MB | 15.11× | — | **18.44×** (13.58 MB) | — |
| cards, 3,000 dirs as JSON files (54,061 files) | 54,061 | 478.1 MB | 32.38× | — | **42.01×** (12.38 MB, 13.8 s) | — |
| cards, same 3,000 as one sharded JSONL | 1 | 448.1 MB | 30.59× | 38.77× | **40.01×** (11.20 MB, 2.0 s) | — |
| docs corpus slice (ubuntu, 6,835 files) | 6,835 | 41.9 MB | — | — | **11.37×** | — |
| embedding `.npz` (bge-small `main`) | 1 | 62.3 MB | 1.00× | 1.00× | — | — |

Readings: (1) **`--long=27` is what makes the many-small-files stores compress** — the system
surface more than doubles its ratio (5.72× → 10.37×) for the same time; (2) prose claims and
cards are extremely repetitive: 20× and 40×; (3) SQLite is the weak point (4.18× for claims.db,
7.1–7.6× for the big graph DBs); (4) vectors are already compressed — 1.00×; (5) `-19L` buys
13–30 % on tiny surfaces at 25× the time — a component-pack option, not the default.

### 4.1 JSONL vs SQLite per surface

| surface | ship as | why |
|---|---|---|
| claims ledger | JSONL lanes (`store/claims/<source>/<release>.jsonl`) | 20.1× → 5.07 GiB ≈ 0.25 GiB; claims.db would add 0.40 GiB (4.18×) for 0.15 GiB more · rebuild the index at extract (`index/claims.db`) or offer it as a component pack for extract speed |
| cards | sharded JSONL (`store/cards/<family>.jsonl`) | same compressed size (40.0× vs 42.0×), one archive entry per shard vs 232k dirs (≈ 54k files per 3k cards), streamable records, manifest stays small |
| graph | JSON lanes where possible; the three big SQLite DBs (cards-full 3.65 GiB, dev 3.92 GiB, graph.db 0.23 GiB) are the cost | 7.1–7.6× / 18.4×; rebuilding them at extract or byte-range CDC is Q111 |
| cap / lex / lingual / system / docs / packages / knobs | as-is (JSON/JSONL/text) | 9–14× |
| embeddings | `.npz` as-is | 1.00× — do not spend time compressing |

### 4.2 Full-seed estimate (`est = raw ÷ ratio`; samples, not the full stores)

| store | raw GiB | ratio | est GiB |
|---|---:|---:|---:|
| cards (baseline 2.57 + dev 3.23) | 5.80 | 40.0× | 0.14 |
| claims ledger JSONL lanes | 5.07 | 20.1× | 0.25 |
| claims.db (SQLite index) | 1.67 | 4.18× | 0.40 |
| graph — cards-full.db / dev.db / graph.db / json | 7.84 | 7.1× / 7.6× / 18.4× / 20× | 1.04 |
| docs corpus (0.52 + dev 0.75) | 1.27 | 11.4× | 0.11 |
| embeddings idx `.npz` | 0.41 | 1.00× | 0.41 |
| adapt-rt 0.61 + adapters 0.16 + lingual 0.09 + knobs 0.10 + packages 0.07 + cap/lex | 1.03 | 9–14× | 0.06 |
| system surface | 0.30 | 10.4× | 0.03 |
| **core (protocol 35 §2, today's stores)** | **23.41** | | **≈ 2.47 GiB** |
| development captures (optional) | 8.08 | 20.1× | +0.40 |
| excluded (§10): models 36.48, programs 6.33, vm 5.69, sources 0.69 | | | — |

**Superpack ≈ 2.4–2.6 GiB** (rounding/uncertainty from the 256 MiB DB slices); 2.06 GiB without
vectors, 1.66 GiB if claims.db is rebuilt at extract. Host pack = family subset of the same rows
(one family ≈ 1/9 of cards/system/packages + the shared layers). Manifest size is the open
surprise: 10.16 MB for 27,972 files is 37 % of this pack; at ~300k files it would be ~100 MB JSON
unless compressed or kept inside the archive.

### 4.3 Build and extract time

| | measured | extrapolated to the core (~25 GB payload) |
|---|---|---|
| build | 23.9 s wall for 259 MB / 27,972 files (6.0 s tar+zstd, rest hashing + record counting + manifest); zstd `-9L` ≈ 40 MB/s on small files, 2–11 MB/s at `-19L` | **10–20 min single-thread** (`-T1` keeps the output deterministic); `-T0` on 8 cores ≈ 4–6 min |
| extract (reader, verifying) | 27,974 files / 259 MB in 3.8–5.6 s → 50–68 MB/s, ~5–7k files/s | **6–8 min** for 25 GB; per-file cost matters: cards as JSONL keeps the file count ~4k instead of 232k (which would add ~30–45 s); claims.db rebuild would add index time |

---

## 5. Reproducibility and the live-lane finding

- Deterministic build: sorted entries, PAX, mtime 0, uid/gid 0, mode 0644, `zstd -T1` with fixed
  args; `builder_sha256` (the builder byte digest) and the selection sha are pinned in the manifest
  and receipt, so any change to builder or inputs changes the archive digest by design.
- At 20:48 two consecutive builds over the same inputs produced the same sha256
  (`6048d40a…`) and an identical manifest (`check_seed --rebuild` PASS).
- At 21:00 the rebuild failed: `data/lingual/releases/2026-12-26.3/records/card.description.jsonl`
  had grown (644 → 646 lines) because the ultra produce marathon appends to the live release.
  Finding: **live lanes are not packable inputs; a release must be frozen before a build**
  (protocol 35 §7 "pinned inputs" + §8 immutability).
- Fix in v0: `--freeze-to DIR` copies the selection's inputs to a snapshot (records the snapshot as
  `build.source_root`), `--source-root DIR` builds from it; `check_seed --rebuild` rebuilds from
  the recorded snapshot. The delivered pack was built from
  `seeds/snapshots/capability-lingual-2026-12-27.0` (652 lingual records) and rebuilds
  byte-identically (`d49422fe…`).
- Engine commit recorded: `88a5e214…` with `codex_engine_dirty: true` (other workstreams were
  editing docs in the same worktree).

---

## 6. What B8 must decide (Q111–Q118) — measured inputs

| Q | What v0 fixed / measured | What B8 decides |
|---|---|---|
| **Q111** | zstd `-9 --long=27` PAX tar default (10.4× on the real pack; `--long` is worth 2× on small files); `-3` fallback 9.5×; `-19L` +13–30 % on small surfaces at 25× time; chunks are logical file groups (40 in the pack, 4 MB target); superpack ≈ 2.4–2.6 GiB core, 2.9 GiB with dev captures; manifest 37 % of a small pack | level/long default for the superpack; whether SQLite stores are shipped, rebuilt or CDC-chunked; how the inventory is carried (compressed manifest vs inside archive); the size budget per scope |
| **Q112** | signature placeholder file + `signature {status, alg, key_id, sig}` slot; ed25519 over the manifest sidecar bytes is the natural shape | key custody, rotation, whether manifest (sidecar) is the signed object; release-asset trust model |
| **Q113** | `packs[]` accepts several archives per seed; reader v0 assumes one | one superpack or per-family/per-landscape packs behind `seed/index.json`; dedupe across family packs (chunk ids support it) |
| **Q114** | untouched (M2 remote transport) | sh-only path, harvesters over ssh, host overlay capture |
| **Q115** | untouched | revision window kept per scope |
| **Q116** | 27.7 MB pack fits git release assets; a 2.5 GiB superpack needs release assets or OCI | channel + offline install |
| **Q117** | untouched (v0 repacks accepted releases; no produce) | who supplies model + token for a native build |
| **Q118** | `layers[]` placeholder in the manifest; `compat`/`requires` written | host pack embeds its family pack or references it by digest |

---

## 7. What A11 builds next

1. **Full builder over protocol 35 §2**: cards (shard the 232k JSON dirs into per-family JSONL),
   claims (per-source JSONL lanes + index rebuild), docs, graph lanes, routines/chains/macros,
   packages, params/envs, mechanics; surface layout `store/<name>/…` + `index/`.
2. **Manifest economy**: gzip/externalise the inventory; counts vs the census closure (protocol
   34 §5: cards 26,463; 195 capability records; 46,429 knobs) as a `seed verify` gate.
3. **Multi-pack + layers**: resolve `all → family → host → delta`; delta packs over logical chunk
   ids; `seed/index.json` and publish (`A12`).
4. **Signing hook** (ed25519 over the manifest) + `seed fetch/mount/verify` CLI with the
   revision check and atomic cache swap (A12).
5. **Store hygiene**: freeze a lingual release (records sha in `release.json`) before it is a
   pack input; builder refuses a lane whose sha differs from its release manifest; the ultra
   produce must write to a new release id, not append to a published one.

---

## 8. Notes

- **Q105 / 2-R83 §9.1.** The pack carries no T7 verbatim text (the lingual release is T6/T5
  authored; capability claims are internal T5). `LICENCES.json` travels and is hashed in the
  manifest; `licence.summary.sources_included` lists the claim lanes with licence/attribution
  (3 internal lanes, no ledger row — warned, allowed). `check_seed` fails any `store/text/<sid>`
  verbatim file whose ledger row is pointer-only or has no attribution.
- **Symlinks.** `data/system` holds 4,296 broken symlinks (VM capture artefacts); the collector
  skips symlinks and non-regular files and records `build.skipped` (count + examples). When the
  system surface is built from a pinned snapshot the count is 0 (the snapshot has only files).
- **Schema compatibility.** Reader checks `manifest_schema == seed-manifest/0.1` and
  `seed_schema` major; `compat_check` implements the §8 rule (missing `requires` named). Unknown
  fields are ignored (`additionalProperties: true`), matching §8.1.
- **Warnings left open (by design):** unsigned signature (Q112); three internal claim lanes
  without ledger rows.
- **Local, gitignored:** `seeds/dist/` (pack 27.7 MB + manifest 10.2 MB + sig) and
  `seeds/snapshots/capability-lingual-2026-12-27.0/` (329 MB pinned inputs). Rebuild with the
  commands in `seeds/README.md`.

## 9. Files

- **new**: `seeds/seed-manifest.schema.json`; `seeds/build_seed.py`; `seeds/seed.py`;
  `seeds/check_seed.py`; `seeds/measure_compression.py`; `seeds/selections/capability-lingual.json`;
  `seeds/README.md`; `seeds/measurements/compression-samples.json`;
  `docs/2-research/data/SEED-2R84.json`; `docs/2-research/2-R84-seed-pack-v0.md`.
- **modified**: `.gitignore` (`seeds/dist/`, `seeds/snapshots/`).
