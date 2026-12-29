# Protocol 39 — Storage and index architecture (draft v0.1)

Status: draft — from 2-R92; decisions D216–D218 proposed, not yet folded into the spec.

## 1. Stores and roles

| store | engine | content | rebuildable |
|---|---|---|---|
| `state.db` | SQLite (bundled rusqlite), WAL | jobs, txns, subscriptions, leases, confirm tokens, session index | no — backup only |
| `ledger.db` | SQLite, WAL | claims index (id, subject, predicate, vtype, tier, source, release, value_key, byte anchor), subjects, graph nodes/edges, materialised views | **yes** — from JSONL |
| record layer | append-only JSONL per source+release, zstd | the truth of what was extracted, byte offsets into it | append-only; snapshots content-addressed |
| `index/` | tantivy dirs + vector segments | text and vector recall | **yes** |
| `analytics/` | DuckDB (separate process) over Parquet exports | conflict scans, diffs, rebuild checks, reports | **yes** |
| seeds | `tar.zst` + manifest + minisign (2-R89) | JSONL/Parquet + rebuilt caches where useful | — |

## 2. Rules

1. **SQLite owns the hot path** (point, prefix, adjacency, state). A query that needs a scan over
   millions of rows is a build-time question: export Parquet, run DuckDB, never on the daemon.
2. **No graph database in v1.** Graph queries are SQL over `nodes`/`edges` (+ recursive CTE).
   DuckPGQ / LadybugDB / Relate are experiments only. A graph engine returns to consideration only
   with a ≥ 1.0 release and an independent benchmark of our query shapes.
3. **Derived is droppable.** Every derived store has one `rebuild` command and a determinism test
   (rebuild from the same inputs equals the previous build, or a recorded diff).
4. **Engine admission rule.** An engine enters the binary only (a) as a cache, (b) behind the
   `store` crate trait, (c) with a rebuild path and a contract test. Licence filter: MIT / Apache-2.0
   / BSD only (excludes SurrealDB BUSL-1.1, RocksDB GPL-2.0).
5. **Migrations.** One owner per crate; embedded SQL migrations with a checksum table
   (`sqlx::migrate!` or refinery); tests run fresh-from-migrations and an upgrade path from the
   previous schema; `PRAGMA user_version` / `_migrations` recorded in the index output.
6. **Seed content.** The seed never carries SQLite as the only copy; a prebuilt `ledger.db` may
   ship as a cache if its build is deterministic, otherwise it is rebuilt at install.

## 3. Engine choices (2-R92)

- SQLite (rusqlite bundled) — state + ledger.
- tantivy — text (§29.2).
- DuckDB (2.0 LTS) — build-time analytics over Parquet; not on the hot path.
- Vectors — exact for small per-program sets; usearch HNSW for a global index when measured
  needed (challenger: LanceDB).
- Migrations — sqlx migrate (checksums) or refinery; pick one per crate.

## 4. Open

- Q107: partition ledger by class/tier; SQLite for point/prefix, DuckDB for group-by/diff.
- Measurements: DuckDB over Parquet of claims vs SQLite; cold rebuild of `ledger.db` from JSONL.
