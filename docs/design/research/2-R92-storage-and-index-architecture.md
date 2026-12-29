# 2-R92 — Storage and index architecture for the graph: survey, candidate mini-evaluations, recommendation

| Field | Value |
|---|---|
| Round | `2-R92` · 2026-12-29 · CPU only |
| Item | Q107 (ledger scale), §29.2/§33.13 (storage blueprint), §12.6 (dev tools), B9 |
| Method | 12 research-mode queries (exa/tavily, all providers) over 4 fan-out batches · GitHub API live snapshot 2026-12-29 (stars, last push, archived, licence) for 46 repos · read-only timings on our own `claims.db` (2,615,620 claims) · primary docs for DuckLake, DuckDB concurrency, Turso/Limbo, LMDB/redb benchmarks, Kùzu/ Ladybug, Zoekt/Quickwit, Zoekt design, Zed PR, refinery/sqlx |
| GPU | none |
| Evidence grade | strong for the facts below (pages read in-session); medium for the scoring (judgement over those facts) |

## 1. Verdict

- **Three engines, clear roles, one rule.** **SQLite** (bundled, WAL) is the transactional
  core: `state.db` (jobs, txns, leases, sessions index) and the **derived** knowledge store
  (`ledger.db`: claims index, subjects, adjacency) — all rebuildable from the append-only JSONL
  record layer. **tantivy** stays the text index (§29.2). **DuckDB** (2.0 LTS, Oct 2026) is the
  build-time analytical engine (conflict scans, diffs, rebuilds, reports) reading Parquet
  snapshots — *not* on the daemon hot path. **No graph database in v1**: the graph is adjacency
  tables + recursive CTE; DuckPGQ / LadybugDB / Relate stay experiments (a watch list), because
  the one embedded graph engine we would have picked (Kùzu) was archived in Oct 2025 after an
  Apple acquisition — the exact dependency risk you named.
- **Our own measurements say SQLite holds the hot path today**: point lookups 0.5–1.2 ms,
  prefix range 13 ms, tier count 154 ms; full count 1.30 s, `GROUP BY predicate` 2.11 s,
  conflict grouping 4.01 s on 2.6 M claims / 1.79 GB. The seconds-level work is exactly the
  work that belongs to DuckDB over Parquet, not to the daemon.
- **Licence filter**: SurrealDB (BUSL-1.1) and RocksDB (GPL-2.0) are out of the shipping binary;
  everything chosen is MIT/Apache-2.0: SQLite (public domain), rusqlite (MIT), tantivy (MIT),
  DuckDB (MIT), refinery/sqlx (MIT/Apache), usearch (Apache-2.0).
- **Maintenance insurance is architectural, not aspirational**: every derived store is
  droppable and rebuilt by one command from the record layer; storage sits behind one `store`
  crate; only engines with >10 years or a corporate/CWI backing are on the hot path. That is
  what makes a dropped tool a swap, not a rewrite.

## 2. What we run today (facts)

| role | today | source |
|---|---|---|
| state | `state.db` SQLite WAL, single writer thread | §29.2, §29.4 |
| ledger | JSONL per source/release + SQLite index (metadata + byte offset) | §33.13 |
| measured | claims.db **1.79 GB**, 2,615,620 claims · 347,069 subjects · 31 releases; JSONL copies 5.4 GB; graph dbs 8.4 GB (`dev.db` 4.19, `cards-full.db` 3.92, `graph.db` 0.25); cards 232,079 files 2.17 GB | 2-R91 |
| graph prototype | plain SQLite: `nodes(id, type, name, program, family, class, label, props)`, `edges(src, dst, type, label, method, confidence, record_id, props)` — 40,239 nodes, 120,543 edges | `data/graph/graph.db` schema |
| text | tantivy dirs | §29.2 |
| snapshots | content-addressed + `audit.jsonl` hash-chained | §29.2, §22 |
| constraints | macOS/Linux, Rust, single-writer daemon, cold start ≤ 80 ms (§29.4), local-first, seed packs deterministic `tar.zst` + minisign (2-R89) | spec |

## 3. Requirements by role

1. **State** (not rebuildable): ACID, WAL, crash-safe, single writer, fast point reads.
2. **Derived knowledge** (rebuildable): 10×–100× growth; point lookup, prefix scan, subject×predicate,
   conflict groups, tier filters, adjacency hops; must be droppable and rebuildable deterministically.
3. **Text** and **vector** indexes: rebuildable segments.
4. **Analytics/build**: group-bys, joins, diffs over millions of rows; may run as a separate process.
5. **Distribution**: JSONL/Parquet + `tar.zst` seed packs; the DB is a cache, not the seed.
6. **Dev workflow**: schema migrations with checksums, fresh-from-migrations tests, big fixtures out of git.

## 4. Candidate mini-evaluations (criteria you named)

Scores 1–5: **Rob** robustness/maturity · **Mod** modern & accommodating · **Act** activity/community ·
**Feat** features we can use · **Qual** quality grade · **Mnt** maintenance risk (**5 = low risk**).
GitHub numbers are the live snapshot of 2026-12-29.

| candidate | live facts | Rob | Mod | Act | Feat | Qual | Mnt | verdict |
|---|---|---|---|---|---|---|---|---|
| **SQLite** (+rusqlite bundled) | sqlite/sqlite push 2026-12-29, 11.5k★; rusqlite 4.6k★ MIT | 5 | 4 | 5 | 4 | 5 | **5** | **core** — state + derived ledger; FTS5/JSON1/R*Tree in-tree |
| **DuckDB** / duckdb-rs | push 2026-12-29 · 44.6k★ MIT; 2.0 LTS 2026-10-21 (support to 2027-10) | 4 | 5 | 5 | 5 | 4 | **4** | **build-time analytics** — 10–200× on aggregations (ClickBench 100M-row sum: 405 s vs 0.061 s); single-writer process; reads SQLite via sqlite ext |
| **DuckLake** | 3.5k★, very active; 1.0 spec Apr 2026; 1.1 needs DuckDB ≥ 2.0 | 3 | 5 | 4 | 4 | 3 | 3 | watch — "lakehouse-in-a-file": catalog in SQL (SQLite catalog for multi-process local), data in Parquet; too young to own anything now |
| **Turso Database** (ex-Limbo) | 25.7k★ MIT, push 2026-12-29; 0.7 dropped beta warning, 0.8 concurrent writes; MVCC still experimental; maintainers: "not yet at SQLite-level reliability" | 3 | 4 | 5 | 4 | 3 | 3 | watch — the same file format, Rust, async, MVCC; benchmarks: scans 4–6× slower than SQLite; **not** the core today; libSQL (C fork) is the production path |
| **tantivy** | 16.7k★ MIT, push 2026-12-29 | 4 | 5 | 5 | 4 | 4 | 4 | **text index** (already §29.2) — sub-ms queries (20–57× faster than FTS5 in one benchmark), Lucene-class BM25; index ~2.5× text size; slower indexing than FTS5 |
| SQLite **FTS5** | in-tree | 5 | 4 | 5 | 3 | 5 | 5 | fallback for small corpora; CJK needs trigram/bigram; fixed BM25 constants |
| **sqlite-vec** | 8.3k★ Apache-2.0, push 2026-05-18 | 3 | 3 | 3 | 2 | 3 | 2 | not chosen — 0.1.9 is brute force (54 ms/query at 100k×384d; 1.7 s in a Go bench); ANN is on main, not in releases |
| **usearch** | 4.4k★ Apache-2.0, push 2026-12-20 | 3 | 4 | 4 | 4 | 3 | 3 | vector candidate — HNSW, SIMD, sub-ms at 100k; memory ~1 GB/1M×768d |
| **LanceDB / Lance** | 12.2k / 7.5k★ Apache-2.0, push 2026-12-29 | 3 | 5 | 5 | 4 | 3 | 3 | challenger — embedded retrieval on the Lance columnar format; IVF-PQ defaults need tuning (recall 0.54–0.96 in user benchmarks); lance-graph exists |
| **LMDB** | 3.1k★, push 2026-10-20 (OpenLDAP mirror) | 5 | 3 | 4 | 2 | 5 | 4 | not chosen — fastest concurrent reads (B+tree mmap, readers never block), no SQL, fixed map size; right answer only if we need a custom index |
| **redb** | 5.1k★ Apache-2.0, push 2026-12-29; 4.1 | 4 | 4 | 4 | 2 | 4 | 3 | not chosen — pure-Rust COW B-tree, MVCC; slower bulk/removals, bigger uncompacted; good fallback for a custom KV |
| **RocksDB** | 32.5k★ **GPL-2.0**, push 2026-12-29 | 5 | 4 | 5 | 2 | 4 | 3 | not chosen — LSM (compaction), **GPL-2.0 in a shipped binary is the blocker** |
| sled / fjall | sled 9.2k★ push 2026-04 (beta); fjall 2.5k★ push 2026-12-28 | 2 / 3 | 2 / 4 | 2 / 4 | 2 | 2 / 3 | 1 / 3 | sled **avoid** (stalled, slow); fjall a KV option only |
| **Kùzu** | 4.0k★ MIT, **archived 2025-10-10** (acquired by Apple; forks LadybugDB, Bighorn archived 2026-10) | – | – | – | – | – | 0 | **avoid** — the cautionary tale; do not build on an abandoned engine |
| **LadybugDB** (Kùzu fork) | active 2026; MIT; Cypher, FTS+vector | 3 | 4 | 4 | 4 | 3 | 2 | watch — community fork; mixed benchmarks vs DuckPGQ (wins some, 0.7–1× behind DuckDB on baseball) |
| **Oxigraph** | 2.1k★ Apache-2.0, push 2026-12-29; on RocksDB | 4 | 3 | 4 | 3 | 4 | 3 | watch — RDF/SPARQL, compliant; "query evaluation not optimized yet"; only if we go triples |
| **SurrealDB** | 33.5k★, push 2026-12-06, **BUSL-1.1** | 4 | 4 | 5 | 5 | 3 | 2 | out of the binary — licence, plus a young engine as single store |
| **Neo4j Relate** | embedded Rust graph DB, Apache-2.0, single file, WAL+Parquet checkpoints, Neo4j Labs | 2 | 4 | 4 | 4 | 2 | 1 | watch — brand-new; embedded Cypher; Neo4j Labs experiment |
| **DuckPGQ** | DuckDB community ext, SQL/PGQ (SQL:2023) | 2 | 4 | 4 | 3 | 2 | 2 | experiments only — read-only graph queries; benchmarks mixed (slow on some algorithm tests) |
| **Zoekt** (reference) | 2.2k★ Apache-2.0, push 2026-12-28 | 5 | 4 | 4 | 3 | 5 | 4 | reference — trigram code-search index (Sourcegraph); not needed: tantivy covers text |
| **Xet** (hf-xet-core) | 661★ Apache-2.0, push 2026-12-29; default on HF Hub | 4 | 5 | 5 | 3 | 4 | 4 | reference — CDC (64 KB chunks), Merkle, dedupe; we don't need CDC (2-R89: 10.4× already) |
| lakeFS / DVC | 5.6k / 16.1k★; lakeFS acquired DVC (2026) | 4 | 4 | 4 | 3 | 4 | 3 | reference — server (lakeFS) or git-pointer (DVC) data versioning; heavier than needed |
| casync | push 2025-09-22, **dormant** | 2 | 2 | 1 | 2 | 3 | 1 | avoid (dormant; desync is the maintained fork) |
| **refinery** / **sqlx migrate** / rusqlite_migration | refinery 0.10 push active; sqlx 0.9 | 4 | 4 | 4 | 3 | 4 | 4 | migrations — refinery embeds SQL/Rust and works with rusqlite; sqlx tracks checksums (SHA-384) |

## 5. What notable software actually runs (evidence)

- **Sourcegraph**: code search engine **Zoekt** (positional trigrams, sub-50 ms on ~2 GB corpora) +
  SQLite metastore on single-node installs; Postgres on clusters (Sourcegraph docs; Zoekt design).
- **Quickwit**: **tantivy** index *splits* on object storage + Postgres metastore (Quickwit docs).
- **Podman**: container state moved **BoltDB → SQLite** (default since 4.8; BoltDB removed in
  Podman 6). **containerd/Docker** still use BoltDB for metadata.
- **Zed**: agent thread storage migrated **LMDB → SQLite + zstd** (PR #31741: 200 MB → 4.0 MB,
  LMDB capped at 1 GB) — the same LMDB-bloat lesson.
- **Nix**: content-addressed store + a **SQLite** database for the store paths and references
  (long-standing design; the store database is SQLite).
- **Fly.io/Litestream**: SQLite replication — single-file DB as the deployment model.
- **Hugging Face**: Xet is the default storage backend for new repos (CDC dedupe, ~64 KB chunks).
- **DuckLake** (DuckDB team): lakehouse with an SQL catalog; docs recommend SQLite catalog for
  several local clients, Postgres for multi-user — the pattern "metadata in SQL, data in Parquet".
- **Zed example is the general lesson**: big tools converge on SQLite for state; columnar files for
  data; a dedicated search library when text matters; the graph is SQL tables until proven otherwise.

## 6. Measured on our data (read-only, 2026-12-29, M1 CPU, python sqlite3)

| query | time |
|---|---|
| point lookup by subject (indexed) | **0.5–1.2 ms** |
| subject + predicate (indexed) | **0.4–0.5 ms** |
| prefix range scan (13,249 rows) | 13.0 ms |
| tier `GROUP BY` (2.6 M rows) | 154 ms |
| `GROUP BY predicate` (top predicates) | 2.11 s |
| conflict groups `GROUP BY subject,predicate HAVING count>1` (579,928 groups) | 4.01 s |
| full `count(*)` | 1.30 s |
| subjects `GROUP BY cls` | 196 ms |

Reading: the hot path (point/prefix/adjacency) is in the sub-millisecond class in SQLite; the
aggregations that take seconds are **build-time** questions and belong to DuckDB over Parquet.

## 7. Recommendation — roles and the dependency budget

| role | engine | why |
|---|---|---|
| state (`state.db`) | **SQLite WAL**, rusqlite bundled | §29.2 already; 25 years, no server, best-in-class integrity |
| derived ledger + graph adjacency | **SQLite** (`ledger.db`), partitioned tables by class/tier, JSONL stays the record | point/prefix measured ms-class; rebuildable |
| text | **tantivy** (already §29.2) | sub-ms BM25, pure Rust, active |
| analytics / rebuilds / conflicts / diffs | **DuckDB** (separate CLI process) on Parquet exports | 10–200× on scans; DuckDB 2.0 LTS (Oct 2026 → Oct 2027) |
| vectors | exact scan for small per-program sets; **usearch HNSW** for the global index when measured needed (challenger: LanceDB) | sqlite-vec is brute force-only in releases |
| graph queries | SQL over `nodes`/`edges` + recursive CTE; **no graph DB**; DuckPGQ / LadybugDB / Relate = experiments | the graph is a ledger; Kùzu's death is the warning |
| blobs / seeds | JSONL + zstd, content-addressed snapshots, `tar.zst` + minisign (2-R89) | already decided; CDC unnecessary |
| migrations | `sqlx::migrate!` (checksum table) or **refinery** (embeds SQL, rusqlite driver) | both active; pick one per crate, test fresh + upgrade path |
| dev | `sqlite3`/`duckdb` CLIs in the dev domain (§12.6) | they are in the domain already |

**Maintenance budget**: 4 first-class deps on the hot path (rusqlite/SQLite, tantivy, and
build-only DuckDB), all MIT/public-domain, all >8 years or CWI-backed; every one replaceable
behind our `store` trait and rebuildable from JSONL in one command. The **rule**: a new engine
enters the binary only as (a) a cache, (b) behind the store trait, (c) with a rebuild command and
a contract test — so a death like Kùzu's costs a trait impl, not a rewrite.

## 8. Proposed decisions (to fold after the owner reads this)

- **D216 — Storage roles are fixed**: SQLite = state + derived knowledge; tantivy = text; DuckDB
  = build-time analytics; JSONL/zstd + content-addressed snapshots = record layer and seed; **no
  graph database in v1**.
- **D217 — Derived is droppable**: every derived store (ledger.db, graph tables, FTS/vector
  segments) has a `rebuild` command and a determinism test; the seed ships JSONL/Parquet + a
  rebuilt cache where useful, never as the only copy.
- **D218 — Engine admission rule**: an engine may enter only as cache, behind the `store` trait,
  with a rebuild path and a contract test; licences must be MIT/Apache/BSD (excludes SurrealDB
  BUSL-1.1, RocksDB GPL-2.0); a graph engine is re-evaluated only on a ≥1.0 release and an
  independent benchmark.
- **Q107 answer (proposed)**: partition the ledger by class/tier (tables + per-source JSONL);
  SQLite for point/prefix, DuckDB for the group-by/diff class; measured times above.
- **Protocol 39 — Storage and index architecture** (draft written beside this report).

## 9. Open measurements (CPU, next)

- Benchmark DuckDB 2.0 over a Parquet export of claims (conflict scan, rebuild time) vs SQLite —
  gives the split point in numbers.
- Time a fresh rebuild of `ledger.db` from JSONL (cold) to know the "droppable" claim cost.
- Check whether a deterministic dump (VACUUM INTO / ORDER BY) makes the cache shippable in seeds
  (optional; the rule says no).

## 10. Sources of record

GitHub API snapshot 2026-12-29 (46 repos; fields stars/pushed_at/archived/licence);
ducklake.select docs (catalog choice, 1.0 Apr 2026, 1.1 needs DuckDB 2.0); duckdb.org
concurrency docs (single writer process, read-only multi-process); ClickBench numbers via
meghraj.dev (405 s vs 0.061 s on 100 M rows) and systeminternals.dev (~60 s vs ~2 s); SQLite
vs DuckDB per-query tables (duckdblab.org); Kùzu archive (kuzudb/kuzu archived 2025-10-10;
gdb-engines Kuzu page: acquired by Apple Oct 2025; forks LadybugDB, Bighorn archived Oct 2026);
LadybugDB vs DuckPGQ (ladybugdb.com/duckdb-for-graphs; consensus.dev baseball benchmark;
ysenarath graph-db-benchmark); Relate (neo4j.com/labs); Oxigraph README; SurrealDB repo licence
BUSL-1.1; Turso blog (Limbo intro; v0.7.0; 0.8.0; "a year into rewriting SQLite"; COMPAT.md;
Geeky Gadgets/Turso benchmarks); libSQL vs Turso (layerbase); sqlite-vec state (wirecat.dev,
2026-12-15: 0.1.9 scan only); LMDB/redb/RocksDB/sled/fjall (redb README benchmark; revisit.tech
2026 KV review; canopydb BENCHMARKS); tantivy vs FTS5 (medium data-science-collective; x.com
0.037 ms; tsugumisys 2026-06-01; xerj.org JSONL 2026); Xet CDC (huggingface docs); lakeFS
internals; DVC/lakeFS acquisition (bestaiweb 2026); desync/casync (Sparkles survey: casync
dormant); Sourcegraph architecture + Zoekt design; Quickwit architecture; Podman 6 BoltDB→SQLite;
Zed PR #31741; refinery docs/README; sqlx migrate/test docs; rusqlite_migration docs.
