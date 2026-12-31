---
id: "D311"
type: "dec"
title: "T143 (ORD-173) the semantic index sidecar — vectors.bin (20-byte header + 48 sign bytes + 384 int8 bytes per unit) and vectors.meta.json under semantic/<contract_hash>, Hamming top-N (min(8k,1024,count)) rescored by int8 dot, the E_INDEX_VERSION gate (contract hash + index schema_version + format_version), blue-green shadow flip via refs/semantic + refs/semantic.prev with rollback, build from cards (C0) and programs corpora"
status: "agreed"
defined_in: "25.4 Index layout and versioning"
reason: "ORD-173 (T143) delivered; tests/M3-T143-EXIT.md"
refs: ["25.4", "25.5", "25.9", "30.2"]
---

ORD-173 delivered; `tests/M3-T143-EXIT.md`; `docs/implementation/plans/M3-T143-RESULTS.md`.

- Sidecar at `<index>/semantic/<contract_hash>/`: `vectors.bin` (magic CDXSEM01, format 1, dims,
  count, then 48 sign bytes + 384 int8 bytes per unit) and `vectors.meta.json` (contract,
  contract_hash, schema_version = lexical SCHEMA_VERSION, format_version, dims, sign/int8 sizes,
  count, unit_kind, epoch, ids, text_digests, source_digest, built_at, build_ms, ms_per_unit,
  eval_self_recall_at_1). Immutable once flipped.
- Scan: Hamming on the 1-bit sidecar (`u64` popcount), N = min(8k, 1024, count) candidates, int8
  dot rescore, ties by record index; `brute_force` is the uncapped reference. With 8k >= count the
  scan equals brute force; with the bounded candidate list a unit's own text retrieves itself at
  rank 1 (both asserted in tests).
- Gate: contract hash mismatch, `schema_version` mismatch, `format_version` mismatch, an
  inconsistent descriptor, or a missing vectors file → `E_INDEX_VERSION` naming both ids and
  `codex graph index semantic-build`. `semantic_query` returns `Degraded { reason }` (no hits, no
  error) when the runtime is degraded.
- Namespaces: `semantic/refs/semantic` (active name) + `semantic/refs/semantic.prev`; builds write
  `.shadow-<hash>`, self-check a slice (`EVAL_SLICE` = 8 units, self-recall@1 must be full), then
  flip (existing `<hash>` moved aside to `<hash>@<epoch>`, N-1 kept, pointers rewritten atomically).
  `rollback` swaps the two pointers. A rebuild never writes into the live namespace.
- Units: `CODEX_SEMANTIC_UNITS_DIR` (default `data/`); cards = `cards/_manifest.json` →
  `<snapshot>/<name>/card.json`, text C0 `name — first sentence of synopsis`; programs =
  `programs/_index.json` → `<snapshot>/programs.jsonl`, text `name — class program, owner …, at
  <real_path>`. Sorted by id, deduped.
- CLI: `codex graph index semantic-build [--units cards|programs|all] [--json] [--tiny] [--limit N]`,
  `semantic-status [--json] [--tiny]`, `semantic-rollback [--json]`; registry entries under the
  `graph index` leaf (SEMANTIC caption). `--tiny` selects `TinyEmbedder`; default is
  `OrtEmbedder::from_env()`.
- Degraded build (`built:false`, reason recorded, exit 0) writes nothing; lexical rebuild/status
  and `graph recall` unaffected (tested).
- Real build recorded: bge-small-en-v1.5, real cards, 40 units 3097 ms / 160 units 4610 ms (debug,
  incl. ~2.5 s cold load; warm ≈ 13 ms/unit). 1000-unit TinyEmbedder build byte-identical twice.
