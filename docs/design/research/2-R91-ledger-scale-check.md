# 2-R91 — Ledger scale check (Q107 / B9): what the data weighs today

| Field | Value |
|---|---|
| Item | `Q107` (ledger scale), B9 |
| Date | 2026-12-28 · CPU only · no writes to data |
| Method | `os.walk` sizes under `data/`; `sqlite3` read-only counts on `data/claims/claims.db` |

## Measured (2026-12-28)

| store | size | notes |
|---|---|---|
| `data/claims/` | **7.25 GB** / 36 files | `claims.db` 1.79 GB (claims **2,615,620**, subjects **347,069**, releases 31) + JSONL exports 5.4 GB (`cards-development` 1.62 GB, `cards` 1.22 GB, `docs-development` 0.85 GB) |
| `data/graph/` | **8.40 GB** / 626 files | `dev.db` 4.19 GB, `cards-full.db` 3.92 GB, `graph.db` 0.25 GB |
| `data/cards/` | 2.17 GB / 232,079 files | one file per card |
| `data/lingual/` | 134 MB / 103 files | `cases-v2/cards-scan.jsonl` 51 MB, release records 37 MB |

Counts agree with 2-R86 (2,615,620 claims · 347,069 subjects · 31 releases); the 2.6M figure in
Q107's note stands; the JSONL copies are now the bulk (multiple exports), the DB is 1.79 GB.

## Reading

- The ledger DB is **queryable at current size** (count(*) over 2.6M claims: 1.6 s read-only).
  Growth risk is the JSONL exports and the graph DBs (12.6 GB of the 18.1 GB under `data/`).
- Q107 stays open for the **decision** (partition by source/tier, retention of exports, drop the
  duplicated JSONL after the DB holds the tier split) — the numbers above feed it; nothing here
  changes a rule.
- No GPU involved; the next ledger step is the decision, not a measurement.
