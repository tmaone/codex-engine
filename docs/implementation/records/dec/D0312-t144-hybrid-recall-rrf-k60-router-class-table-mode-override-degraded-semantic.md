---
id: "D312"
type: "dec"
title: "T144 (ORD-174) hybrid recall — Reciprocal Rank Fusion k=60 over the lexical and dense lists with per-list provenance, the §25.3 router class table (natural_language/package_intent -> hybrid, path/name/flag classes -> lexical), --mode auto|lexical|hybrid|semantic override, degraded: semantic recorded on any dense failure, one JSON object with class/mode/degraded/results[]"
status: "agreed"
defined_in: "26.4 Fusion: reciprocal ranks, then a rerank"
reason: "ORD-174 (T144) delivered; tests/M3-T144-EXIT.md"
refs: ["26.4", "25.3", "25.1"]
---

ORD-174 delivered; `tests/M3-T144-EXIT.md`; `docs/implementation/plans/M3-T144-RESULTS.md`.

- `codex_index::hybrid`: `RRF_K = 60`, weights lexical 1.0 / dense 0.8 (fuzzy 0.4 recorded, not
  fused in T144), `rrf_fuse(lists, k)` → `FusedId { id, rrf, provenance[] }` (rank 1-based,
  `score = Σ w/(k+rank)`; ties by list count, best contribution, best rank, first appearance);
  `decide(QueryShape) -> ChosenMode`; `shape_name`; `hybrid_recall(layout, query, RecallMode,
  limit, runtime: Option<&dyn ModelRuntime>) -> HybridResult`.
- `HybridResult { query, class, mode, requested, degraded: Option<String>, degraded_reason,
  route_used, total, dense_unresolved, results: Vec<HybridCard> }`; `HybridCard { #[serde(flatten)]
  card: Card, provenance: Vec<Provenance>, rrf: Option<f64> }`; provenance list names: `lexical`,
  `dense` (and `recall` for the legacy Auto route when the router chooses lexical).
- Modes: `--mode lexical` = BM25 (`RecallRoute::Lexical`) exact order; `--mode hybrid` = RRF over
  lexical + dense; `--mode semantic` = dense only; `--mode auto` / no `--mode` = router. `--route`
  (T123) is unchanged (`--route semantic` stays `E_VALIDATION`).
- JSON: `--mode` given → one object (`requested` records the flag); no `--mode` → the legacy §25.1
  cards array even when the router chose hybrid (keeps every M2 recall test unchanged). Text: the
  same table; a degraded dense half with `--mode` adds one `degraded: semantic (<reason>)` stderr
  line.
- Degradation: dense failure of any kind (no runtime, no sidecar, `E_INDEX_VERSION`, unavailable)
  → `degraded: "semantic"`, `route_used: ["lexical"]`, lexical answer, exit 0. `hybrid::route` and
  `path_dictionary` exposed for classification.
- Fetch depth: `clamp(4 * limit, 20, 200)` per list.
- `recall.rs::load_dictionary` became `pub(crate)`; no other change to the M2 recall path.
- Hermetic switch: `CODEX_EMBED_TINY=1` in `recall_cmd` selects `TinyEmbedder` for the dense half.
- Read-only: no writes on any mode (asserted by a cache/HOME walk).
- Open gap: dense ids are sidecar unit ids; a node-unit sidecar (units = indexed nodes, cell paths)
  is the T145 rebuild — card ids are not cell paths today, so fusion overlap is fixture-driven.
