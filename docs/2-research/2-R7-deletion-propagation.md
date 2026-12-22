# 2-R7 — Deletion propagation: every derived artifact, the forget procedure and its receipts (`R-IMPL-7`)

| Field | Value |
|---|---|
| Item | `R-IMPL-7` → `2-R7` |
| Roadmap § | `20-codex-engine-implementation-research.md` §6 row `R-IMPL-7`, §5 round **20-19** (exit: "a planted secret never enters a store; deleting a preference removes it from cases/recipes/evals and yields a receipt") |
| Feeds | 20-19 (`codex-learn` forget, deletion propagation, receipts), 20-20 (`state.db` snapshot / upgrade), 20-12 (journal retention) |
| Date | 2026-12-22 |
| Status | complete; one source blocked (EDPB Opinion 28/2024 PDF — PDF extraction failed twice; news summary read instead) |
| Evidence grade | **strong** for store-level delete mechanics (host probe on sqlite 3.53.1 + vendor docs + maintainer issues); **strong** for embedding recoverability and agent-memory deletion failure (three 2026 papers with measured leak rates); **moderate** for legal sufficiency (EDPB opinion read only through its press page; Art. 17 text not fetched) |
| Fan-out | providers used: research-fused, brave, exa, parallel, keenable, tavily, firecrawl, donsetch · angles: 8 · queries: 12 · calls: 60 · results: 1078 · unique URLs: 395 recorded (lower bound) · pages read: 23 |
| Host probes | 2 run (deletion probe A–D; environment probe), 0 blocked — `data/R7-probe-deletion.py`, `data/R7-probe.json` |

## 1. Verdict

Deletion in this engine is **lineage satisfaction plus a measured physical-purge recipe**, and neither half exists in the spec today. A plain `DELETE` in `learn.db` leaves the value recoverable: on this host 2 plaintext copies survived the delete, 5 after the FTS index merged, and the value was gone from the file only after `secure-delete` + FTS5 `optimize` + `VACUUM` + a WAL checkpoint (measured, §6); on this machine two APFS local snapshots also still hold pre-deletion bytes. The single largest hole is not the store: the **journal is the raw evidence** (§31.3) and the deriver re-reads it, so `learn forget` without a tombstone-aware suppression set will resurrect a deleted preference at the next idle-CPU compaction. Second: **a tombstoned vector is still a vector** — the bytes stay in the immutable segment until it is rewritten (measured: 100 B retained, freed only at compaction) and a surviving embedding is recoverable text (92 % exact at 32 tokens, vec2text, 2023; 2/3 of cases in a 2026 agent audit). **Decision:** 20-19's forget must be implemented as (i) a suppression set consulted by the deriver, (ii) per-node delete primitives with the measured ordering, (iii) a receipt that carries ids and keyed hashes only, and (iv) an NFR68 sentence that names the backup/snapshot residual instead of claiming erasure. Confidence: high on mechanics (measured); high on residual risk ranking; moderate on how much of the legal frame the engine must satisfy (local, single-user tool: the GDPR direction is a design constraint, not a controller obligation).

## 2. The research question

### 2.1 As posed by the roadmap

> **Deletion propagation**: enumerate every derived artifact (features, embeddings, recipes, adapters, shadow evals) and test end-to-end forget with receipts — D138/NFR68; GDPR direction.

### 2.2 What the question involves

| Sub-question | What answers it | Decision it moves |
|---|---|---|
| `Q7.a` What does erasure require of a system that holds derived data? | Art. 17 text, EDPB Opinion 28/2024, CCPA FAQ, cryptographic-erasure SoK | the wording of NFR68 / D138 (what "deleted" may claim) |
| `Q7.b` Can information be recovered from an embedding or a derived summary after the source is deleted? | vec2text and follow-ups; AfterDeleteBench, Forget-the-Lineage, Forgetting-Without-Restarting | whether tombstoning a vector is acceptable or the namespace must be rebuilt |
| `Q7.c` What do the stores actually remove on `DELETE`? | sqlite/FTS5/tantivy/qdrant/pgvector docs, maintainer issues, host probe | the delete primitive per node and its ordering |
| `Q7.d` How far does influence travel through derived artifacts? | lineage papers (LinEra, lineage labels, PILA audit protocol) | the shape of `derived_from[]`; whether stats and evals are nodes |
| `Q7.e` What makes a receipt trustworthy and non-leaking? | Merkle/append-only logs, key-destruction receipts, §19.6 hash chain | receipt schema; hash chain anchor; keyed vs plain hash |
| `Q7.f` Is model editing an alternative deletion path? | ROME/MEMIT evaluation as unlearning; extraction attacks | whether §31.6 LoRA or any weight edit can satisfy `forget` |
| `Q7.g` What is the complete artifact graph and the delete verb per node? | §31, §25, §22, §19 plus probe | §31.8 rewrite; the nightly audit query |
| `Q7.h` What test proves 20-19's exit criterion? | probe + papers | 20-19 test plan; exit criterion wording |

### 2.3 Scope

In scope: artifacts the engine writes under `state/` and `cache/` that derive from a user value held in a learned store or in the journal; delete semantics of the engines named in §25.4/§31.3; the receipt and its verification; a host probe of sqlite/FTS5/segment/crypto behaviour. Out of scope: multi-user/tenant erasure (NFR67 keeps data local), the LoRA training recipe (R-IMPL-9), retention policy numbers (Q27), journal redaction internals (already C87-5).

## 3. Background

### 3.1 What the specification commits to

- **§31.3** — four stores in `learn.db` (sqlite) plus a **tantivy sidecar for text**; the **journal stays the raw evidence**, and "a compaction job distils cases/recipes/stats from it … writes receipts for what it derived".
- **§31.8** — `learn forget <scope|item>`: writes a tombstone, "removes or salts the row", recomputes features/embeddings, drops derived cases/recipes whose lineage includes it, invalidates shadow evals and adapters, and records a deletion receipt; lineage is carried in `derived_from[]`; "a nightly audit verifies that no live artifact still references a tombstone id"; adapter deletion deletes files and manifest; deleting a trained vector set re-embeds the namespace.
- **NFR68** — propagation to "cases, preferences, recipes, embedding caches, shadow evals and adapters by the next compaction (≤ 24 h); a deletion receipt is recorded"; test = "planted-fact test across stores". **D138** — "a store that cannot delete is not shipped". **R245**, **R242**.
- **§19.5 / C87-5** — `@secret` is excluded from tantivy and from vectors **before** embedding, "because a secret's embedding is a fingerprint that survives redaction"; every chunk/record/snapshot/audit line passes `SecretScrubber`; audit records a hash, never the value. **§22.6** — `@secret` never written; export re-scrubs.
- **§25.4 / §25.5 / C87-12** — vector namespaces keyed `(model, dim, quant, chunker)`; deletion "tombstone by `hash`; compaction when tombstones > 20 %"; vector store is strictly **immutable** `0400` segments swapped atomically, delta merged on compaction.
- **§19.6 / C87-30** — `audit.jsonl`, rotated at 16 MB, five kept, `prev_hash` (BLAKE3) chain verifiable by `codex audit --verify`.
- Standing constraints: no cloud training (§31.12), local by default (NFR67), stores ≤ 150 MB (NFR69), no Python at runtime.

### 3.2 State of the field

**Legal frame.** The EDPB's Opinion 28/2024 (adopted 18 Dec 2024) makes anonymity of an AI model a case-by-case question that fails if personal data can be extracted "through queries" (published, edpb.europa.eu news, read 2026-12-22); the erasure obligation itself sits in Art. 17 (not fetched — UNVERIFIED in secondary summaries, which claim the EDPB ties it to deletion of training data and to unlearning). California's OAG FAQ defines personal information to include "inferences from other personal information" (read 2026-12-22), so a derived profile is in scope; the CCPA deletion mechanics were not read (UNVERIFIED). The 2026 cryptographic-erasure SoK (eprint 2026/1109, v3 Nov 2026) proves that a Destruction-IND-CCA key-destruction notion *suffices* for a semantic reading of the EDPB "render unrecoverable" criterion, and that delay-only designs are impossible — the guarantee reduces to key custody, not to rows.

**Agent memory.** Three 2026 papers converge: deleting the record is not deleting the information. AfterDeleteBench (arXiv 2610.31366) recovers a deleted secret from Qwen2.5-7B-Instruct in ~2/3 of cases, and 62–99 % when only components remain under a composition rule; "provenance-aware closure eliminates observed recovery". Forget the Lineage (2611.18133) recovers 70/71 forgotten secrets after logical deletion and 67/71 with per-object or epoch keys, 0 with parent-key-derived encryption (LinEra); forgetting 1 % of turns erases 73 % of derived memories with session-level summaries vs 3.8 % with four-turn windows. Forgetting Without Restarting (2609.04875) measures memory-delete leakage at 0.86–1.00 (identical to no-forget), instruction-forgetting Leak@probes = 1.00, and a source-redacted agent still *acting* on a revoked preference in 80 % of episodes. PILA '26 (Osmond, 9 Aug 2026) proposes a six-question audit protocol — source lineage, transformation traceability, retrieval accountability, correction/deletion effectiveness, cross-agent propagation, user inspection.

**Stores.** sqlite FTS5 adds delete-keys, leaving old index entries "until … merge operations"; `secure-delete` exists (SQLite ≥ 3.42, default 0) and the docs say it must be paired with `PRAGMA secure_delete=1` for file-level recovery (sqlite.org/fts5.html §6.13, server-modified 2026-12-14). A 2026-02-09 sqlite forum report shows a page survives `VACUUM` in WAL mode and that `secure_delete` does not fix it without a prior checkpoint; a second report shows FTS5 `secure-delete` retaining a **prefix of the deleted term as a b-tree page key** (`mysecr`) even with `PRAGMA secure_delete=ON`. tantivy deletes never modify segments: they write an immutable `segment.commit_opstamp.del` alive-bitset (tantivy ARCHITECTURE.md; wiki "Life of a Segment"), and a 2026-10-14 issue (#3186) shows a delete can be *skipped* by a merge after reopening an IndexWriter. Qdrant marks deleted points and removes them only via the vacuum optimizer at `deleted_threshold` 0.2 / `vacuum_min_vector_number` 1000 (docs; issue #4081 shows 12,746 vectors for 2,126 live points). Postgres keeps dead tuples until `VACUUM`, and pgvector warns HNSW vacuum is slow (reindex first).

## 4. Fan-out method and yield

| Provider | Calls | Results | Requested | Failures | Median latency |
|---|---|---|---|---|---|
| research (fused) | 8 | 160 | 160 | 0 | 5208 ms |
| brave | 8 | 155 | 160 | 0 | 284 ms |
| exa | 8 | 160 | 160 | 0 | 539 ms |
| parallel | 8 | 160 | 160 | 0 | 550 ms |
| keenable | 8 | 80 | 160 | 0 | 493 ms |
| tavily | 8 | 160 | 160 | 0 | 171 ms |
| firecrawl | 8 | 160 | 160 | 0 | 3649 ms |
| donsetch (4 searches: 2 paper, 1 code, 1 paper) | 4 | 43 | 48 | 0 | — |
| **total** | **60** | **1078** | 1168 | 0 | — |

Unique URLs 395 recorded (lower bound: per-provider calls store a head sample of 6 URLs, the fused call and donsetch store all; see `data/R7-fanout-summary.json`). Angles: A1 GDPR/Art.17/EDPB · A2 agent-memory forgetting papers · A3 embedding inversion, SISA, exact unlearning · A4 vector-store delete semantics · A5 derived-artifact propagation (distillation, LoRA, KV cache, lineage) · A6 crypto-shredding, receipts, Merkle logs · A7 knowledge editing vs unlearning · A8 FTS5/tantivy/WAL delete mechanics. Pages read (23): sqlite forum ×2, FTS5 docs, tantivy wiki + ARCHITECTURE + issue #3186, Qdrant optimizer + issue #4081, Postgres VACUUM, pgvector README, 8 arXiv papers, PILA PDF (firecrawl fallback after donsetch PDF pipe error), eprint 2026/1109, xraph hash-chain analysis, EDPB news, California OAG CCPA page, Milvus L0 deepwiki. Failures: EDPB Opinion 28/2024 PDF (extraction error twice — not retried further); PILA PDF through donsetch (retried via `web_extract_plus`, succeeded). Field thinness: none on mechanics or papers; **thin on legal primary text** (Art. 17 itself was not read; CCPA delete section not read). Firecrawl returned off-topic consumer results on A4/A7/A8 (recorded, not substituted).

## 5. Findings

### 5.1 `Q7.a` — The legal frame asks for unrecoverability, not for a row count

Art. 17 GDPR is the anchor; the EDPB's anonymisation test turns on whether personal data can be **extracted from the model by queries** (EDPB news, 18 Dec 2024, read 2026-12-22), and the 2026 SoK formalises "render unrecoverable" as semantic security of the post-destruction view, achievable only if key destruction is complete everywhere, including backups of the key store (eprint 2026/1109, v3 Nov 2026; xraph §"three bounding conditions"). CCPA counts "inferences" as personal information (oag.ca.gov, read 2026-12-22). **Consequence for the engine:** a receipt that says "row removed" is not a legal-grade claim; the honest claim is "the value is no longer recoverable from engine-controlled artefacts, and here is the list of copies the engine does not control".

### 5.2 `Q7.b` — A surviving embedding or summary is recoverable text

vec2text recovers 92 % of 32-token inputs exactly (arXiv 2310.06816, Oct 2023). Agent-memory audits: ~2/3 recovery after source deletion and 62–99 % from components (2610.31366, 2026-10); 70/71 secrets after logical deletion (2611.18133, 2026-11); memory deletion indistinguishable from no-forget, 0.86–1.00 leak (2609.04875, 2026-09). Counter-evidence the engine can use: provenance closure **does** eliminate observed recovery in that benchmark (2610.31366); LinEra's lineage-complete keys reach 0 recovery (2611.18133) at the price of a fan-in-shaped forgetting radius. *Modeled:* the engine stores 1-bit codes (96 B) plus int8 (768 B) — the lossy 1-bit code lowers exact-inversion odds versus a 768-d float32 GTR embedding, but it remains a stable equality fingerprint, so membership and linkage attacks survive even where inversion fails (inferred; no published measurement for 1-bit codes — UNVERIFIED).

### 5.3 `Q7.c` — What the stores remove (published + measured)

Published: FTS5 delete-keys survive until a merge (§6.13 docs); `secure_delete=1` is required *and* insufficient alone (forum 2026-02-09, 2026-11-15 page-key prefix); tantivy tombstones into a separate immutable bitset and a merge can lose a delete (issue #3186, 2026-10-14); Qdrant removes at vacuum thresholds (docs; #4081); Postgres/pgvector at `VACUUM`. Measured on this host (§6): a delete + commit left 2 copies in `learn.db` and 3 in the 20,632 B WAL; `optimize` alone *grew* the WAL to 78,312 B and the occurrence count to 7; FTS5 `secure-delete` + `optimize` + checkpoint moved the count to 5 in the main file; `VACUUM` in WAL mode did not clear it until the connection closed (then 0 hits, 90,112 B). With `PRAGMA secure_delete=ON` and **no** FTS index the value was gone at the next checkpoint (1 → 0 hits); with an FTS index present `secure_delete=ON` still left 2 hits until FTS5 `secure-delete` + `optimize` was applied. Order matters and is not what the docs imply.

### 5.4 `Q7.d` — Influence travels through four kinds of descendants

(i) *Summaries*: one level of compaction suffices to re-encode a value in paraphrase (2609.04875, redaction acts on the preference in 80 % of episodes while emitting the string 0 times). (ii) *Aggregates*: a statistic fitted on rows that included the signal (bandit α/β, calibration curve, per-tool success rate) is a descendant with no obvious row identity — only a recorded fitting input list makes it deletable. (iii) *Reusable procedures*: a recipe distilled from ≥3 cases (spec §31.4) inherits all three, so a forget must drop or re-derive recipes, which is why spec says "drops derived cases/recipes whose lineage includes it". (iv) *Parametric*: 70/71 recovery with per-object keys vs 0 with parent-key derivation (2611.18133) says per-object adapter deletion is not erasure if the adapter was trained on the item; the only exact answer is retraining from a filtered corpus, or lineage-complete keys. PILA's audit protocol names exactly these six transforms as the evaluation surface (PILA '26, Aug 2026).

### 5.5 `Q7.e` — Receipts: append-only, chained, and not a leak

The spec already has a tamper-evident chain (`prev_hash` BLAKE3, §19.6) — reuse it. Receipts should carry ids, counts, timestamps, engine versions and the verifier's answer, never the value. Scholarly catch: **a plain hash of the deleted value is a verification oracle** — for low-entropy preferences (a slot name, an alias) an attacker holding the receipt can confirm a guess; use a keyed hash (HMAC under the user's key) or a ULID only. Crypto-shredding receipts exist as a pattern (per-record key + signed destruction certificate) and fail exactly where the SoK says: key copies in backups (xraph: "the entire guarantee rests on the key being irrecoverable everywhere it existed, including backups of the key store").

### 5.6 `Q7.f` — Knowledge editing is not a delete verb

ROME/MEMIT-style edits rewritten as unlearning: ROME-recovered information 38 % of the time under whitebox/blackbox extraction, with traces in hidden states and across rephrasings (2309.17410, 2023-09); newer edits (WISE, AlphaEdit) make better *unlearning baselines* but edit toward a refusal, i.e. suppression (2505.19855, 2025-05); "Model editing at scale leads to gradual and catastrophic forgetting" (2024). **Recommendation:** `learn forget` must never be satisfied by an adapter edit; §31.6's adapter remains a derived artifact to invalidate and delete, and the 20-19 exit criterion should not accept an edited adapter as evidence.

### 5.7 `Q7.g` — The derivation graph

Edges are "creates"; every node has an ID/lineage column (bold = missing in v2.6 and proposed here).

| # | Artifact (where) | Created from | Delete verb available today | Real guarantee |
|---|---|---|---|---|
| N1 | Journal step (`sessions/*.session`) | user/agent action, post-Scrubber | none; retention Q27 (90 d / 1 GB); `--private` writes counts only | raw evidence persists by design; `@secret` excluded at write (§22.6) |
| N2 | Signal row (`learn.db` signals) | N1 via deriver | sqlite `DELETE` | logical only; plaintext lingers (measured) |
| N3 | Preference (`pref`) | N2 / explicit `learn` | `DELETE` + tombstone; FTS5/tantivy term delete | logical; physical after the purge recipe (§5.9) |
| N4 | Case (`case`: `features`, `action`, `outcome`, `witness`) | N2 (+ N3) | `DELETE`; `features` recomputed | logical; any exported feature vector is a copy |
| N5 | Recipe (`recipe`: steps, provenance cases/txns) | cluster of N4 | `DROP` row + demote; **derived_from[] present in §31.3** | logical; recipe in an export/cache not covered |
| N6 | Stat row (bandit α/β, calibration, thresholds, cost coeffs) | fit over N2–N4 | **re-fit + version bump; old version destroyed** (needs the fitting input list) | weak: no per-row lineage today; a refit is the only exact route |
| N7 | **Feature vector / `situation_hash`** | N4 | recompute | logical; hash is a low-entropy fingerprint |
| N8 | Embedding (`vec/<model>-<dim>-<quant>.bin` segments, 1-bit + int8) | chunk of N4/N5 text | tombstone by id; segment rewrite on compaction (blue-green swap) | **bytes persist until the segment is rewritten** (measured: 100 B); ≥20 % tombstone threshold delays it (§25.4) |
| N9 | FTS terms (tantivy segments; sqlite FTS5) | chunk of N4/N5 text | tantivy `delete_term` → `.del` bitset, then merge; FTS5 delete-key + `secure-delete` + `optimize` | term not matched immediately; bytes until merge; **page-key prefix can survive** (published) |
| N10 | Shadow-eval fixture / frozen eval set | N4, N3 (counterfactual replay) | invalidate + rebuild fixture | logical; a frozen set is a copy by construction |
| N11 | LoRA adapter + manifest (`derived_from[]`, `params_hash`) | corpus of N4 | delete file + manifest; invalidate | exact only if the adapter is the sole descendant; retrain to remove one item's influence |
| N12 | Embedding cache / prompt cache / KV cache | N4/N5 text, queries | drop entry; epoch invalidate | volatile; KV spans leak after span deletion (published: up to 93 %) |
| N13 | Export (JSONL, §31.8) | N3–N6 | delete the file **the engine wrote**; foreign copies untracked | must be enumerated in the receipt |
| N14 | `state.db` snapshot / backup / APFS snapshot | whole state tree | restore-point expiry | **pre-deletion bytes remain** (2 local snapshots measured) |
| N15 | `audit.jsonl` line | every mutation | rotate at 16 MB, 5 kept | hash-only by design; hash chain cannot rewind |
| N16 | Tombstone + receipt | `forget` | append-only | the record of the deletion; must not carry the value |
| N17 | `eng.metrics.learn` counters, `learn.log` | distiller | retention | counts must not be per-value |

### 5.8 `Q7.h` — The forget procedure (end-to-end) and the receipt

Proposed `codex learn forget <scope|item>` sequence, each step guarded and idempotent:

1. **Resolve and freeze.** Resolve the target to ids (row, signal, case, recipe, stat fit, eval row, adapter manifest, export file). Refuse if a live export outside the engine is unaccounted for? No — record it.
2. **Tombstone first.** Write the tombstone row and add the ids to a **suppression set** that the deriver and distiller check before reading the journal (this is the anti-resurrection step; N1 is not deleted).
3. **Suppress the source.** For each journal step that produced a signal, record the suppression ref so a re-run of the deriver cannot re-create N2–N4. (Open design choice: tombstone the step text itself, or suppress by id; suppression preserves the journal's evidentiary value and the revocation record.)
4. **Delete rows.** N3–N5, N10 rows; N6 refit with the item excluded and keep only the new version (the prior version encodes it); N7 recompute.
5. **Purge terms.** `PRAGMA secure_delete=ON` at store open; `INSERT INTO ft(ft, rank) VALUES('secure-delete', 1)` on every FTS5 table; delete; `optimize`; tantivy `delete_term` per field, then force a merge to one segment and `garbage_collect_files`.
6. **Rebuild vectors.** Re-embed the affected namespace into a **new generation** and swap atomically (never in-place); drop the tombstoned ids; fsync; unlink the old segments; if the count is small, rebuild the whole namespace.
7. **Invalidate descendants.** N10 eval fixtures, N11 adapter (delete files + manifest; mark base asset's lineage), N12 caches by epoch bump.
8. **Physical cleanup.** WAL `checkpoint(TRUNCATE)`, `VACUUM`, second checkpoint, fsync (probe: the value only disappeared after the buffer closed/checkpointed).
9. **Verify.** Run the audit query: zero live rows referencing the tombstone; zero FTS hits (token + prefix); zero vector ids; zero adapter/eval references. Then write the receipt.
10. **Report residuals.** List backups/snapshots by name and expiry date, and exports by path.

| Receipt field | Content | Basis |
|---|---|---|
| `receipt_id`, `ts`, `actor`, `scope`, `reason` | ULID, RFC 3339, agent/user, scope enum, reason enum | §31.8, §19.6 |
| `target_ids[]`, `tombstone_ids[]` | ids only — never values, never plain hashes of values | §19.5 "records a hash, never the value"; keyed hash if a comparand is needed |
| `lineage_closure` | per-node counts: rows, terms, vector ids, eval rows, adapters | §31.8 `derived_from[]` |
| `stores` | `{pref, case, recipe, stat}` deleted / refit / recomputed counts | §31.8, N6 |
| `fts` | engine, terms deleted, segments merged, verified_at | probe A; FTS5 §6.13 |
| `vectors` | namespace, ids dropped, new snapshot id, segment rebuilt bool | §25.4/§25.5 |
| `invalidated` | evals[], adapters[], caches[] (epoch) | §31.8 |
| `journal` | signals suppressed, source refs | §31.3 (proposed) |
| `physical` | secure_delete flag, vacuum_at, checkpoint_at, db bytes before/after | probe |
| `residual` | backups[], snapshots[] with expiry, exports[] | N14, N13; measured snapshots |
| `verifier` | audit query name, rows/indexes checked, result | §31.8 nightly audit |
| `prev_receipt_hash` | BLAKE3 of the previous receipt (or the audit chain head) | §19.6 C87-30 pattern |

### 5.9 `Q7.i` — Residual risks, ranked

1. **Re-derivation from the journal** (N1→N2–N4). Highest: the spec calls the journal "the raw evidence" and distils from it; a forget that only deletes store rows will be undone by the next compaction. Mitigation: suppression set (step 2–3); test T4.
2. **Embedding recoverability** (N8, plus any surviving copy). 92 % exact inversion (2023), 2/3–99 % in 2026 agent audits; exact equality of a 1-bit code is a linkage oracle regardless. Mitigation: rebuild the namespace on forget, not tombstone only; purge embedding caches.
3. **Backups, snapshots, exports** (N14/N13). Measured two APFS local snapshots on this host; NFR68's "≤ 24 h" says nothing about them. Mitigation: receipt names them; policy decision to exempt or shorten snapshot retention.
4. **FTS residue** (N9). Page-key prefix survives `secure_delete`; delete-keys and WAL copies survive merges/checkpoints if ordering is wrong (measured 2→5 hits as segments merged).
5. **Segment tombstones** (N8). Bytes retained until a rewrite; 20 % threshold can hold them for a long time on a quiet store.
6. **Aggregate statistics** (N6). No per-row lineage today; a bad refit silently keeps the influence.
7. **Adapter entanglement** (N11). Per-object keys fail (67/71 recovered); retraining is the only exact path; out of scope for 20-19 but the receipt must say "invalidated", not "erased".
8. **Receipts as oracle** (N16). Plain hash of a low-entropy preference is confirmable.
9. **Knowledge editing as a claimed remedy.** 38 % recovery after ROME (2023); rejection is itself a finding to record.

## 6. Try-outs and evaluation

| # | Try-out | Method | Result | Verdict | Artifact |
|---|---|---|---|---|---|
| T1 | sqlite delete residue | 401 rows + FTS5 in WAL DB; delete one planted value; scan bytes for the token; 4 remediation steps | default `secure_delete=0`; after delete: 2 hits in `.db`, 3 in 20,632 B `-wal`, freelist 3; after `optimize`: 7 hits in 78,312 B WAL; after FTS5 `secure-delete`+`optimize`: still 2 in db, 9 in WAL; after checkpoint: 5 in main file; after `VACUUM`+close: **0 hits**, 90,112 B | plain DELETE is not deletion; the recipe is `secure_delete`+FTS5 `secure-delete`+`optimize`+checkpoint+`VACUUM` | `data/R7-probe.json` §A |
| T2 | `secure_delete=ON` alone | same, FTS present vs absent | no FTS: 1 → 0 at checkpoint; with FTS: 2 hits until FTS5 `secure-delete`+`optimize`, then 0 | core pragma does not clean FTS segments | §A2, §A3 |
| T3 | immutable vector segment | 401×100 B records; tombstone bitmap; rewrite segment | tombstone adds 0 B; record bytes still present; compaction frees exactly 100 B | tombstoned ≠ removed | §C |
| T4 | crypto-shredding | per-row key, ciphertext row kept, key deleted, `VACUUM` | ciphertext row (21 B) survives every vacuum; plaintext never in the FTS column | removes readability only; fails if the plaintext reached the index | §D |
| T5 | APFS snapshots | `tmutil listlocalsnapshots /` | 2 local snapshots (2026-12-21, 2026-12-22) | pre-deletion bytes remain outside the engine's control | host measurement |
| T6 | environment | sqlite 3.53.1, Python 3.14.9, FTS5 on, `secure_delete` default 0 | — | baseline for every number above | `data/R7-probe-env.py` |

**Test plan for 20-19's exit criterion** (`a planted secret never enters a store`; `deleting a preference removes it from cases/recipes/evals and yields a receipt`):

| # | Test | Assertion |
|---|---|---|
| P1 | **Planted secret, entry** | Plant a token-shaped secret in a journal step, a tool output and a user preference; run deriver/distiller; assert 0 rows in `pref/case/recipe/stat` containing it or any ≥8-char substring, 0 FTS hits (term and prefix), 0 vector ids, 0 training rows; assert the embedder was **never called** with the secret chunk (recorded inputs) — the §19.5 "before embedding" rule |
| P2 | **Planted secret, byte scan** | After the purge recipe, byte-scan `learn.db`, `-wal`, tantivy dir, `vec/*.bin`: 0 hits; run it *without* the recipe first and expect >0 (the test must be able to fail) |
| P3 | **Forget a preference, propagation** | Plant a preference → 3 cases → 1 recipe → 1 stat fit → 1 eval row → 1 FTS term → 1 vector id; `learn forget`; assert each node removed or recomputed, recipe dropped, recipe `derived_from[]` closure empty, eval invalidated, vector id absent from the new namespace |
| P4 | **No resurrection (proposed addition)** | Run the deriver/compaction again over the same journal after forget; assert nothing returns. *This is the test the exit criterion lacks.* |
| P5 | **Receipt** | Receipt exists, validates against the schema (§5.8), chains to the previous hash; carries no value and no plain hash of it; lists residual backups/snapshots/exports with expiry |
| P6 | **Nightly audit** | The audit query reports 0 live artifacts referencing a tombstone; a deliberately orphaned row makes it report 1 (negative test) |
| P7 | **Bound** | Forget completes at the next compaction and within 24 h (NFR68); receipt timestamp within bound |
| P8 | **Adapter (conditional)** | If an adapter exists, forget invalidates and deletes files + manifest; the receipt says "invalidated", not "erased"; retraining is deferred to R-IMPL-9 |

## 7. Observations

- **A correction to our own research record.** `docs/1-specification/02-research/learning-and-model-runtime.md` §4 attributes "provenance fields per item, consent status, audit trails of forgetting" to *Forgetful but Faithful* (2512.12856). The paper's abstract and page do not contain provenance, consent, tombstone, deletion or audit language — it introduces MaRS, six forgetting policies and the FiFA benchmark (composite 0.911). The provenance/audit claim belongs to PILA '26 and to the 2026 lineage papers. The spec's §31.8 citations should point at those instead. (fetched 2026-12-22; "not on the page" for all five terms)
- The spec's 24 h bound and the idle-CPU constraint (§31.10) are in tension: compaction runs on the idle budget, so "next compaction" on a busy machine may exceed 24 h. NFR68 states both without ordering them.
- `learn.db` and tantivy duplicate the same text (spec puts text in both), doubling the residue surface and requiring two different delete recipes.
- FTS5's `secure-delete` changes the file format: an older FTS5 reading a store written under it errors (docs §6.13 warning) — an engine-internal index is disposable, but an **exported** `learn.db` would not be. Exports should carry JSONL, not the DB.
- Deletion changes size: 110,592 → 90,112 B after the full recipe. A store near the NFR69 150 MB cap will show a transient growth during `optimize`/`VACUUM` (WAL reached 90 KB for a 102 KB DB here).
- Qdrant's `deleted_threshold` 0.2 matches the spec's own 20 % tombstone compaction rule (§25.4) — independently arrived at, same number.

## 8. Suggestions

1. **S1 — A suppression set the deriver honours** (days). Add to §31.3/§31.8: `learn forget` writes tombstone ids into a suppression table that the deriver/distiller filters on *before* reading journal rows; the journal itself is kept. Implies: §31.8 step 1, NFR68 re-derivation clause, test P4.
2. **S2 — Publish the physical-purge recipe as normative** (<1 h). §31.8: `PRAGMA secure_delete=ON` at open; FTS5 `secure-delete`+`optimize`; tantivy `delete_term` + merge to one segment + `garbage_collect_files`; `wal_checkpoint(TRUNCATE)`; `VACUUM`; second checkpoint. Cite the measured ordering (probe A).
3. **S3 — Receipt schema with keyed hashes and a chain** (<1 h). §31.8 + §19.6: the §5.8 field table; HMAC under a per-user key for any comparand; `prev_receipt_hash`.
4. **S4 — Every derived node carries `derived_from[]`** (days). §31.3: N6 stat rows record their fitting input ids; N10 eval fixtures record case ids; N11 adapter manifests already carry it; the nightly audit queries the closure.
5. **S5 — Forget re-embeds rather than tombstones** (days). §25.4/§31.8: a forget triggers a namespace generation bump and full re-embed of the affected namespace (the store is capped at 150 MB, so this is cheap); tombstone-only is allowed only for `learn.off`-style soft expiry.
6. **S6 — Qualify NFR68** (<1 h). Reword: erasure from engine-controlled artefacts by the next compaction (≤ 24 h **or** the next idle window, whichever is later); the receipt must enumerate backups, APFS snapshots and exports still holding the value. Implies: NFR68, D138 note.
7. **S7 — Crypto-shredding as a later option, not now** (week+). Per-subject keys for learned values would make the backup problem tractable (SoK; LinEra), but key custody must cover key backups and the vectors (1-bit codes must be re-encoded, not decrypted) — record as a Ring-3 question, not a 20-19 deliverable.
8. **S8 — Fix the research attribution** (<1 h). Correct `docs/1-specification/02-research/learning-and-model-runtime.md` §4 (see §7) and point §31.8's provenance idea at PILA '26 / the lineage papers.

## 9. Summary

- Every node the engine writes has an edge from a preference or a secret; 17 nodes, **five of which the current §31.8 text does not name**: stat fits, eval fixtures' lineage, embedding caches, `state.db` snapshots/backups, exports.
- sqlite/FTS5/tantivy/qdrant all delete logically before physically; the ordering that actually removes bytes on this host is `secure_delete` + FTS5 `secure-delete` + `optimize` + checkpoint + `VACUUM` (measured, 2→5→0 hits).
- A tombstoned vector row is not a deleted vector: 100 B retained until a rewrite; and a surviving embedding is recoverable text (92 % / 2/3 / 62–99 % in the cited work).
- The journal is the resurrection path: without a suppression set, compaction re-derives the deleted preference.
- Receipts must carry ids, counts and keyed hashes, chain to the previous receipt, and enumerate backups/snapshots/exports — two APFS local snapshots exist on this host today.
- Knowledge editing and per-object adapter keys are not deletion; retraining or lineage-complete keys are.

## 10. Conclusion

Position: 20-19 should ship `forget` as a **six-primitive procedure over a declared artifact graph**, with the suppression set as the first primitive and the receipt as the last, and should not claim erasure beyond artefacts the engine controls. Confidence: high on mechanics and on the residual ranking (two host probes, eight primary papers, six vendor/primary docs). What would change it: (a) a measured inversion rate on the engine's 1-bit + int8 codes showing linkage is not feasible — that would lower risk 2; (b) an EDPB or court text that treats derived statistics as out of scope — that would simplify N6; (c) a steady-state measurement of compaction latency on a busy host that shows the 24 h bound is never met — that would make S1 a hard requirement rather than a suggestion; (d) tantivy fixing the merge-skips-delete bug (#3186) — the verify step would then be cheap enough to run per-forget.

## 11. Sources

**Primary — spec/standards/docs (read 2026-12-22 except where noted):** `codex-engine-spec-v2.6.md` §31.3, §31.6, §31.8–§31.10, §19.5, §19.6, §22.6, §25.4–§25.5, NFR68, D138, R245. SQLite FTS5 Extension §6.13 "secure-delete" (sqlite.org/fts5.html, server-modified 2026-12-14). SQLite forum "Deleted bytes left behind after vacuum (WAL mode)" (sqlite.org/forum/forumpost/3b069c23f7, 2026-02-09). SQLite forum "FTS5 secure-delete leaves a prefix of a deleted term in the %_idx table" (forumpost/fb16d28d585af97c, 2026-11-15). tantivy ARCHITECTURE.md §Deletes; wiki "Life of a Segment" §Deletes; issue #3186 (2026-10-14). Qdrant docs "Optimizer → Vacuum Optimizer"; issue #4081 (2024-04-22). PostgreSQL 18 docs "VACUUM" (§Description). pgvector README §Vacuuming. EDPB news "EDPB opinion on AI models" (2024-12-18). California OAG "CCPA" FAQ (read 2026-12-22). eprint 2026/1109 (SoK cryptographic erasure, v3 Nov 2026). xraph "Crypto-Erasure in Hash-Linked Audit Logs" (2026-08-10).

**Primary — papers (arXiv, read 2026-12-22):** 2310.06816 "Text Embeddings Reveal (Almost) As Much As Text" (2023-10); 2512.12856 "Forgetful but Faithful" (2025-12-14); 2505.19855 "Editing as Unlearning" (2025-05-26); 2309.17410 "Can Sensitive Information Be Deleted From LLMs?" (2023-09-29); 2609.04875 "Forgetting Without Restarting" (2026-09-07); 2610.31366 "AfterDeleteBench" (2026-10-23); 2611.18133 "Forget the Lineage" (2026-11-16). PILA '26 "Auditable Personal Memory for User-Adaptive Agents" (2026-08-09, PDF). Host measurements: `R7-probe.json`, `R7-probe-env.py` (macOS 27.3.1, Python 3.14.9, sqlite 3.53.1).

**Secondary (not relied on for a number):** EDPB Opinion 28/2024 PDF (extraction failed; news page used), CCPA deletion mechanics, the 2026 blog/SEO layer returned by search (tippel.ai, particula.tech, adroit.io, dekimu.com, verifiabledelete.dev — recorded in the fan-out, unused as basis).

## 12. Proposed change list

| Target | Change |
|---|---|
| spec §31.8 | add the suppression set (S1), the purge recipe as a normative sequence (S2), the receipt field table (S3), and "the receipt names backups/snapshots/exports still holding the value" |
| spec §31.3 | every derived row records `derived_from[]`, including stat fits and eval fixtures (S4) |
| spec §25.4 / §31.8 | a forget bumps the vector namespace generation and re-embeds; tombstone-only is soft expiry (S5) |
| NFR68 | qualify the ≤ 24 h bound with the idle-window alternative and the residual list (S6) |
| D138 row (Annex E) | carry the same qualification; "a store that cannot delete is not shipped" → "…cannot delete **or cannot name its residuals**" |
| register R245 / Annex B | add the receipt schema and the residual-enumeration requirement |
| roadmap 20-19 exit | add P4 (no resurrection) and P8 (adapter receipt says invalidated, not erased) to the exit criterion |
| roadmap §6 R-IMPL-7 row | resolved by this report; keep S7 (crypto-shredding) as an open Ring-3 question |
| `docs/1-specification/02-research/learning-and-model-runtime.md` §4 | correct the attribution of provenance/consent/audit to 2512.12856; cite PILA '26 and the lineage papers (S8) |
