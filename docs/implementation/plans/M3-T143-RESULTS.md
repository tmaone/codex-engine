# M3-T143 — the semantic index sidecar (T143 / ORD-173) — results

Short record; the full acceptance table lives in `tests/M3-T143-EXIT.md`.

**What landed.** A new `codex_index::semantic` module (`format`, `scan`, `namespace`, `gate`,
`build`, `units`) and three CLI verbs under the `graph index` domain:
`codex graph index semantic-build [--units cards|programs|all] [--json] [--tiny] [--limit N]`,
`codex graph index semantic-status [--json] [--tiny]`, `codex graph index semantic-rollback [--json]`.

**Sidecar.** `<index>/semantic/<contract_hash>/vectors.bin` + `vectors.meta.json`. `vectors.bin` is
a 20-byte header (`CDXSEM01`, format 1, dims, count) then 1000/160-unit records of 432 bytes:
48 sign bytes (1-bit sidecar, `u64` XOR + `count_ones` Hamming) and 384 int8 codes (`round(v*127)`).
Meta: contract, `contract_hash`, index `schema_version` (2), `format_version` (1), dims, sign/int8
sizes, count, unit kind, epoch, ids, text digests, `source_digest`, built_at, build_ms, ms/unit,
eval string.

**Measurements (this host, M1 16 GB, macOS 27.3, debug binary unless noted).**

| Build | Units | Total | Per unit |
|---|---|---|---|
| `TinyEmbedder` (tests, 1000 units) | 1000 | < 1 s | ~0.3 ms |
| `OrtEmbedder` (real bge-small-en-v1.5, real cards, 40 units) | 40 | 3097 ms | 77.4 ms (incl. ~2.5 s cold session load) |
| `OrtEmbedder` (real cards, 160 units) | 160 | 4610 ms | 28.8 ms → warm ≈ 13 ms/unit |

Deterministic: the 1000-unit `TinyEmbedder` build produced byte-identical `vectors.bin` twice and
metadata identical minus timestamps. Shadow self-check on a slice reports `8/8` in every build.

**Notes.** `--tiny` selects the hermetic `TinyEmbedder`; without it the ONNX embedder resolves
from `$CODEX_MODEL_DIR` / `~/.cache/codex/models` and a missing file is a recorded degradation
(`built: false`, `degraded: …`, nothing written, lexical index untouched). Units come from
`$CODEX_SEMANTIC_UNITS_DIR` (default `data/`): cards — C0 `name — first sentence of synopsis`;
programs — the `programs.jsonl` record fields. RRF/hybrid routing, the eval harness and the
latency/RSS gates are T144/T145.

**Sign-off (2026-12-31).** Verified by the researcher: fmt clean, clippy `-D warnings` clean,
`cargo test --workspace --no-fail-fast` **1199 passed / 0 failed** (1183 + 16 net), exit doc rows
1–8 PASS. Commit `119e957`. Closed; next is ORD-174 (T144 — hybrid recall + router).
