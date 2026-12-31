# M3-T144 — hybrid recall and the router (T144 / ORD-174) — results

Short record; the acceptance table is in `tests/M3-T144-EXIT.md`.

**What landed.** `codex_index::hybrid` (`RRF_K = 60`, `WEIGHT_LEXICAL = 1.0`, `WEIGHT_DENSE = 0.8`,
`rrf_fuse`, `decide` (the class table), `shape_name`, `hybrid_recall`, `HybridResult` /
`HybridCard` / `Provenance`), re-exported from the crate root, and `codex graph recall --mode
auto|lexical|hybrid|semantic` with the response object (`query`, `class`, `mode`, `requested`,
`degraded`, `degraded_reason`, `route_used`, `total`, `dense_unresolved`, `results[]` where each
result is a §25.1 card flattened plus `provenance` and `rrf`).

**Router** (§25.3, `hybrid::decide`): `natural_language` and `package_intent` → hybrid; `literal_path`,
`path_prefix`, `name_ish`, `flag_lookup` → lexical (the existing M2 route). An explicit `--mode`
wins over the router.

**RRF.** `score(d) = Σ w_s / (60 + rank_s)`, ranks 1-based; ties break on provenance (more lists,
larger best contribution, better rank) and first appearance — never alphabetically.

**Degradation.** No embedder file, no sidecar, a contract-hash or schema mismatch → `degraded:
"semantic"` with the reason, `route_used: ["lexical"]`, the lexical list as the answer, exit 0.
`--mode semantic` degrades the same way without a sidecar; with one it is dense-only.

**Read-only.** `hybrid_recall` writes nothing; the CLI test walks the cache and HOME before and
after `--mode hybrid|semantic|lexical`.

**Hermetic switch.** `CODEX_EMBED_TINY=1` selects the `TinyEmbedder` for the dense half (the env
counterpart of `--tiny` on the semantic verbs); unset, the ONNX embedder resolves from the model
directory. CI tests set it; a test without it exercises the degraded path.

**Units and ids.** Fusion is by id: the lexical list carries cell paths, the dense list carries
sidecar unit ids. With a sidecar built over cell-path ids (the test fixture: card ids that are cell
paths) both lists overlap and fused `hybrid` rows appear. T143's `data/cards` sidecar ids are card
ids (`<family>/<snapshot>/<name>`), so against today's node index the dense rows do not resolve
except where a card id is a cell path — a node-unit sidecar (units = indexed nodes) is the T145
rebuild, recorded as the open gap.

**Sign-off (2026-12-31).** Verified by the researcher: fmt clean, clippy `-D warnings` clean,
`cargo test --workspace --no-fail-fast` **1212 passed / 0 failed** (1199 + 13 net), exit doc rows
1–8 PASS. Commit `06c0781`. Closed; next is ORD-175 (convergence C).
