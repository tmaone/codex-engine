# M3 — Semantic tier: Definition of Ready

**Milestone:** M3 (Annex D, v0.8) · **Ring:** 2 (with M3.5) · **Estimate:** 3 weeks (Annex D)
**Exit (Annex D verbatim):** "hybrid beats BM25-only by the pre-stated margin on the semantic
subset; hybrid p50 ≤ 90 ms warm; idle RSS ≤ 60 MB" · **Requirements:** R20, R25, R30 · **Spec:**
§25.2 (retrieval stages), §25.3 (query shapes / the router), §25.4 (index layout and
versioning), §25.5 (the vector store), §25.6 (maintenance), §25.8 (evaluation), §25.9 (unit
text), §26.1–§26.7 (signals, fusion RRF, query understanding, one store, what may be embedded),
§26.8 (models sized and timed), §26.11–§26.13 (failures, calibration), §30.5 (runtime: `ort`,
CPU EP default), §30.7 (knobs: contract fields minting index namespaces), §17 (errors) ·
**Research:** `2-R25` (150-doc eval), `2-R34` (F1 graph), `2-R35` (87 % hit@5), `2-R40` (cards
at scale, TF-IDF fallback), `2-R47` (embedding study: bge-small int8 17.9 ms/unit, 442 MiB peak,
index build 1.0 h at 200k units; challengers modeled 3–9× slower to build), `2-R98` (roster,
SR-16) · **Deps:** M0–M2.5, M4, M7.0 in; GPU lease (cards-full) must be free before the first
timing gate runs.

## 1. Why this is bounded

The semantic tier is **one embedder, one sidecar, one fusion, one eval**. The incumbent is
measured: **bge-small-en-v1.5, ONNX int8** (33.4M params, 384 dims, 512 tokens, CLS pooling,
model file 33.8 MB, sha `bf64d054…`), 442 MiB peak RSS (CPU EP), 17.9 ms/unit at 4 threads,
~1.0 h per 200k units to embed. The model file is **not in the repo** (git-ignored under
`data/graph/models/bge-small-en-v1.5/model_int8.onnx`; `probes/graph/embed.py` resolves
`$CODEX_BGE_DIR` → data → scratch). Challenger embedders are M3.5 candidates, not M3 work.

## 2. Decisions

- **D1 — One crate, one trait.** `crates/codex-models` (new, §29.1): `ModelRuntime` trait
  (embed batch → vectors; model identity + contract hash; load/unload) and `OrtEmbedder` behind
  it (`ort` 2.0.0-rc.15 pinned exact, CPU execution provider, `intra_op` threads from the
  contract, custom ops disabled, bounded metadata reader, fixed length padding class
  (`max_len` 256 per the measured probe; 512 hard max), CLS pooling, L2 normalise).
  **Lazy load** on first semantic call; **idle unload** after 5 min (§30.6) with the last-used
  timestamp in state; a missing model file is a recorded degradation (semantic off, lexical
  answers — never an error at startup).
- **D2 — The embedder contract is data.** `{model_id, file_sha256, dims 384, pooling cls,
  normalise true, max_length 256, truncation, batch, query_prefix "", doc_prefix "", quant
  int8}` → a stable `contract_hash` (canonical JSON); any change mints a **new namespace**;
  index metadata records it and `E_INDEX_VERSION` is returned when a query's contract hash or
  index schema version does not match the index on disk (the gate is explicit, with the
  rebuild hint).
- **D3 — The vector store is a sidecar, not a database.** Under the index dir, namespaced by
  `contract_hash`: `vectors.bin` (384 int8 per unit, 1-byte codes: **1-bit sign sidecar**,
  48 bytes per unit, plus the int8 vector for rescore) + `vectors.meta.json` (ids, contract,
  epoch, counts). Candidate selection by Hamming distance on the 1-bit sidecar (popcount,
  `u64` words), top-N (N = 8·k, bounded) **rescored by int8 dot product onto the candidate
  list**; k = requested. Build is streaming (batched encode, chunked append), deterministic
  for a fixed unit order (hash-stable ids).
- **D4 — Fusion is RRF, the lexical path is unchanged.** `fs.search`/`recall` gain a hybrid
  path: lexical (BM25, existing `codex-index`) and dense lists fused by **Reciprocal Rank
  Fusion** (§26.4, k = 60), the dense list capped to the candidates. No learned weights, no
  reranker (M6's flag). The router (§25.3): hybrid for semantic/description queries, lexical
  for path/glob/name queries (record the class table); `--mode lexical|hybrid|semantic`
  override on `recall`. When the embedder is absent/unloaded-over-budget the hybrid request
  answers lexical with a recorded `degraded: semantic` field — never an error.
- **D5 — Blue-green rebuild.** A changed contract builds a shadow namespace (`.shadow-<hash>`),
  evaluates on the semantic subset, then flips `refs/semantic` atomically; the old namespace is
  kept N-1 for rollback (`rollback` verb or a recorded manual step); a rebuild never mutates
  the active namespace. `codex index semantic-build [--units cards|programs|all] [--json]`
  reports units, ms/unit, total, namespace, contract hash.
- **D6 — Evaluation first, pre-stated.** `eval/semantic/` holds the semantic subset (queries
  with judged answers from the 150-doc set + corpus queries; the exact subset and its size are
  frozen and committed before any measurement) and scores: BM25-only vs hybrid — recall@1/5/10,
  nDCG@10, MRR; the **pre-stated margin** is declared in `eval/semantic/GATE.md` (a target
  delta, e.g. +10 pp recall@5, written before the run) and the exit compares against it.
  Latency: hybrid p50 ≤ 90 ms warm on the reference host (16 GB M1 Mac mini; measured with the
  GPU lease free); **idle RSS ≤ 60 MB** with the embedder unloaded (the semantic tier's
  remainder: sidecar mmap excluded/counted — record what is counted).
- **D7 — Tests hermetically.** CI has no `data/` and no model file: a `TinyEmbedder` (fixed
  deterministic vectors from a hash) drives the sidecar/RRF/router/gate tests; the real
  `OrtEmbedder` tests run when the model file resolves (marked, skipped with a recorded reason
  otherwise); the eval harness and the latency/ RSS gates are **measured runs** recorded in
  `benches/M3.md`, not CI tests.

## 3. Tasks

| task | scope | exit signal |
|---|---|---|
| **T142** — `codex-models` + `OrtEmbedder` (D1, D2) | new crate; `ModelRuntime`; contract data + hash; `ort` 2.0.0-rc.15 pinned; lazy load + idle unload; model-dir resolution; `codex models-contract`? no — a `codex embed @count`-style probe optional (record); tests with `TinyEmbedder` + the optional real-model test | contract hash stable across runs; a tiny embedder batch returns L2-normalised 384-d vectors; the real-model test embeds 3 texts (when the file is present) in ≤ 50 ms warm; missing file → semantic off, no error |
| **T143** — the semantic index sidecar (D2, D3, D5) | vectors.bin 1-bit + int8, meta, namespaced by contract; build from cards units (and a programs subset if available); `E_INDEX_VERSION` gate; blue-green namespace + `refs/semantic` flip + rollback | a 1,000-unit build with `TinyEmbedder` deterministic (same bytes twice); Hamming → int8 rescore returns ordered ids; a contract change refuses with `E_INDEX_VERSION` naming the rebuild; shadow flip leaves the old namespace readable |
| **T144** — hybrid recall + router (D4) | `codex-index` hybrid search; RRF k=60; router classes; `recall --mode`; degradation field; CLI `codex recall <q> --mode hybrid --json` | hybrid returns fused ids with per-list provenance; lexical-only queries unchanged (existing tests pass); embedder absent → `degraded: semantic`; mode override honoured |
| **T145** — evaluation and the gates (D6, D7) | `eval/semantic/` subset + GATE.md; harness scoring BM25 vs hybrid; latency harness (p50 warm, cold load); idle RSS; `benches/M3.md` | GATE.md pre-stated; the run on the reference host with the GPU free: hybrid ≥ the margin; p50 ≤ 90 ms warm; idle RSS ≤ 60 MB; numbers recorded with date/host/commit |
| **T146** — exit doc and sign-off materials | `tests/M3-EXIT.md` (Table A: the three Annex D criteria + fmt/clippy/tests; Table B: R20, R25, R30; smoke block; known limits), `benches/M3.md` final, README/INDEX one-liners | every evidence name resolves; M3 sign-off |

## 4. Exit criteria (Annex D M3)

1. **hybrid beats BM25-only by the pre-stated margin on the semantic subset** — `eval/semantic/`
   run, margin frozen in GATE.md before the run, numbers in `benches/M3.md`;
2. **hybrid p50 ≤ 90 ms warm** on the reference host (16 GB M1), embedder loaded, 200k-unit
   sidecar; recorded with the host/commit;
3. **idle RSS ≤ 60 MB** with the embedder unloaded (5-min idle unload observed; measured
   remainder recorded with what is counted);
4. fmt/clippy/test green; `E_INDEX_VERSION` gate tested; `tests/M3-EXIT.md` present;
   `docs/` baseline (`Q01` only).

## 5. Risks and notes

- **GPU lease** — gates 2–3 and the eval run need the GPU free (cards-full); T142–T144 are
  CPU-only and can proceed while the lease runs (builds/tests already do). The DoR is written
  now; **the first order (T142) is dispatched when cards-full ends** per the owner's rule, or
  earlier with the owner's word (CPU-only T142 could run, the timing gates deferred).
- **Model file** — git-ignored; CI and a fresh clone have no embedder. Everything degrades to
  lexical; `eval/semantic` needs the file and runs on the reference host.
- **Index scale** — 200k units is the sizing target (122,474 cards units measured in 2-R40;
  with options ~200k); build ≈ 1.0 h on M1 for bge-small; sidecar 48 B/unit → ~9.6 MB at 200k
  (+ int8 384 B/unit = 73.6 MB) — record actual.
- **Not in M3:** reranker (M6 flag), classifier/kNN labels (§26.9 build-time pipeline — M3.5 /
  later), challenger embedders (M3.5), `pkg` semantic descriptions (§25.7, M5).
