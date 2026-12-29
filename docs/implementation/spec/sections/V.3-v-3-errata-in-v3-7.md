### V.3 Errata in v3.7 corrected here

1. **§34.7 called development and engine `planned`** (16 dev verbs, 9 engine verbs): both have a
   census (`2-R78`) — development **39 classes** and **806 member cells**; engine **10 verbs**. The
   2-R75 plan under-counted the built surface: `claims/cli.py` exposes 4 verbs and
   `probes/graph/query.py` 11 query forms, so the engine reads **5 implemented / 4 partial / 1
   planned**, plus `append-claim`, a verb the plan did not list.
2. **The chapter brief's edge "the 16 development and 9 engine verbs are plans"** is withdrawn:
   39 development toolchain classes and 10 engine verbs, both built; the "9 engine verbs" count of
   the plan is replaced by 10.
3. **Ledger total and capability claims.** v3.7 quoted 2,612,947 claims and 8,514 capability-census
   claims; after `capability-census/2026-12-27b` the ledger is **2,614,915 claims, 0 errors,
   214,365 anchors sha-ok** and `capability-census` **10,484** (programs + system 8,516,
   development 1,848, engine 120); capability claims on capability subjects **11,281 → 13,249**,
   subjects **176 → 219**. The **17 T7 adapters and 797,940 T7 claims stand** unchanged; NFR88's
   2,612,947 is the figure at the v3.7 cut and is kept as the requirement's baseline.
4. **The query index is 194 records / 7,473 members, not 195 / 7,361.** 2-R79's first pass
   reported 195 records, 7,361 members and 25 aliases; 2-R80 deduped `extended-attrs` into
   `file-xattr` (195 → 194), added the `print-file` member family (+53) and the alpine curated
   column (+59), for 7,473 members and 26 aliases.
5. **Engine field completeness** is 79 fields over 10 verbs (`implemented_in` 9/10); the profile
   levels are a design-level reading of §26.8 / Annex I.6 (`confirm: spec-tier-design`), not
   measured runtime facts — the engine runtime is not built.
6. **The five-domain totals are computed, not retyped**: `claims/migrate_capcensus2.py` writes
   them into `CAPCENSUS-report-2R78.json` `summary[]` (166 capabilities or verbs; 6,169 cells;
   13,249 claims on 219 subjects).

7. **The programs row in §34.7 and §34.13 still carried the pre-scrub figures** (10,135 mapped,
   5,094 members, L1 4,020, residue 6,746) although v3.7's own §U.8 recorded the scrub; both now
   read post-scrub — **10,136 mapped (60.0 %), 5,095 member records, L1 4,021 / L2 1,074 / L0 19,
   residue 6,745** — and agree with the §34.16 summary. R331 in Annex B and the Annex U text keep
   the figures as recorded at the v3.7 cut.
