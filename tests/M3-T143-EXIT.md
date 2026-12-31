# M3-T143 — the semantic index sidecar — exit

T143 / ORD-173. The dense half of the semantic tier: the vector store sidecar, the version gate,
the blue-green namespace flip, the three CLI verbs — CPU only, hermetic with `TinyEmbedder`, a
recorded real `OrtEmbedder` build when the model file is present.

## What was built

| # | Piece | Where |
|---|---|---|
| 1 | **Format** — `vectors.bin`: 20-byte header (`CDXSEM01`, format version 1, dims, count) then `count` × 432-byte records for the 384-dim contract: 48 sign bytes (bit set iff component > 0) + 384 int8 codes (`round(v*127)` clamped). `vectors.meta.json`: format/schema version, contract, `contract_hash`, dims, sign/int8 sizes, count, `unit_kind`, epoch, ids, per-unit text digests, `source_digest` over (id, digest), `built_at`, `build_ms`, `ms_per_unit`, `eval_self_recall_at_1`. | `crates/codex-index/src/semantic/format.rs` |
| 2 | **Scan** — Hamming on the sign sidecar over `u64` words (`XOR` + `count_ones`), top `N = min(8·k, 1024, count)` candidates (ties by index), int8 dot-product rescore, order score desc / index asc; `brute_force` = the same rescore over every unit (the reference). `int8_dot`, `hamming`, `candidate_count`, `CANDIDATES_PER_K = 8`, `MAX_CANDIDATES = 1024`. | `semantic/scan.rs` |
| 3 | **Namespaces** — `semantic/<contract_hash>/` active; `semantic/refs/semantic` (active name) + `semantic/refs/semantic.prev`; shadow `.shadow-<hash>`; `flip_shadow` moves an existing `<hash>` aside to `<hash>@<epoch>` (N-1 kept), renames the shadow in, then rewrites `.prev` then `semantic` atomically; `rollback` swaps the two pointers; `discard_shadow`. A rebuild never writes into the live namespace. | `semantic/namespace.rs` |
| 4 | **Gate** — `check_namespace`: contract hash mismatch, contract/meta inconsistency, `schema_version` ≠ SCHEMA_VERSION, `format_version` ≠ 1, inconsistent descriptor, missing vectors → `E_INDEX_VERSION` naming both ids/versions and `codex graph index semantic-build`; `semantic_query(layout, runtime, query, k)` → `SemanticQueryResult { status: Ready | Degraded{reason}, hits, namespace, contract_hash, candidates, count }` (degraded runtime answers `Degraded`, never an error). | `semantic/gate.rs` |
| 5 | **Build** — `build_semantic(layout, units, kind, runtime)`: canonical order (sorted by id, deduped), batched encode (`contract.batch`), chunked append to `vectors.bin` (BufWriter, fsync), meta, shadow self-check on `EVAL_SLICE = 8` units (each unit's int8 record decoded to f32, re-quantised, must come back rank 1 → `8/8`), then the flip; failures discard the shadow and leave the active namespace untouched. A degraded runtime returns `built: false` + reason and writes nothing. | `semantic/build.rs` |
| 6 | **Units** — `CODEX_SEMANTIC_UNITS_DIR` (default `data/`): `cards` from `cards/_manifest.json` → `<snapshot>/<name>/card.json` with §25.9 **C0** text `name — first sentence of synopsis` (first sentence cut at `. ` or 160 chars); `programs` from `programs/_index.json` → `<snapshot>/programs.jsonl` (`name — class program, owner …, at <real_path>`); `all` = both; sorted, deduped, `--limit N`. | `semantic/units.rs` |
| 7 | **CLI** — `codex graph index semantic-build [--units cards\|programs\|all] [--json] [--tiny] [--limit N]`, `semantic-status [--json] [--tiny]`, `semantic-rollback [--json]`; registry entries (SEMANTIC caption, `graph index` leaf, `help all`); `--tiny` = `TinyEmbedder`, default `OrtEmbedder::from_env()`; JSON is one object on one line. The hidden `codex graph embed` probe is untouched (no new probe verbs). | `crates/codex-cli/src/{index_cmd.rs, cli.rs, main.rs, help.rs}` |
| 8 | **Docs** — `plans/M3-T143-RESULTS.md` (short), record D311, this doc, NEXT-STEPS. | `docs/implementation/…` |

## Acceptance

| # | Acceptance | Verdict | Evidence |
|---|---|---|---|
| 1 | A 1,000-unit build with `TinyEmbedder` is byte-identical twice (same `vectors.bin` and meta minus timestamps); a different contract writes a different namespace | **PASS** | `codex-index/tests/semantic.rs::thousand_unit_build_is_byte_identical_twice_and_namespaced_by_contract` — 1000 units → `vectors.bin` 20 + 1000×432 = 432,020 bytes, equal byte-for-byte on rebuild; `meta` equal after clearing built_at/build_ms/ms_per_unit/epoch; the old build sits aside at `<hash>@<epoch>` with the same bytes; a second contract (`doc_prefix` changed) writes its own namespace dir and becomes active, previous = first hash |
| 2 | Hamming → int8 rescore returns ordered ids matching a brute-force reference; `--limit k` honoured with N = 8·k candidates | **PASS** | `semantic.rs::hamming_then_int8_rescore_matches_the_brute_force_reference` — with `8k ≥ count` the scan equals `brute_force` exactly (3 probes, k=20, 150 units, candidates 150); with the bounded list k=1 and k=5 give `candidates == 8k`, `hits.len() == k`, a unit's own text ranks 1 with score equal to the recorded int8 dot (brute force agrees at rank 1) |
| 3 | A sidecar built with contract A refuses a query under contract B with `E_INDEX_VERSION` naming both hashes and the rebuild command; a schema-version mismatch does likewise | **PASS** | `semantic.rs::gate_refuses_a_different_contract_and_a_stale_schema_with_e_index_version` — `ErrorCode::IndexVersion`; message holds both hashes + `codex graph index semantic-build`; `schema_version + 1` → `E_INDEX_VERSION` naming `schema_version` and the command; `format_version = 99` → `E_INDEX_VERSION` naming `semantic format 99`; `check_namespace` direct call also `IndexVersion` |
| 4 | Shadow flip: build a shadow namespace, flip `refs/semantic`, old namespace still readable; `semantic-rollback` points refs back | **PASS** | `semantic.rs::shadow_flip_keeps_the_old_namespace_and_rollback_restores_it`, `rollback_swaps_the_pointer_back_and_forth` (old dir readable with its vectors; no shadow left; rollback swaps refs forth and back; empty layout → `E_NOT_FOUND`); `m3_t143.rs::semantic_rollback_points_the_ref_back_and_status_follows` via the CLI (`from`/`to`, status follows, count back to the cards build) |
| 5 | Embedder absent/degraded: lexical index build/status and `codex graph recall` still work (existing M2 tests unchanged) | **PASS** | `semantic.rs::a_degraded_embedder_builds_nothing_and_queries_answer_degraded` (`built:false`, no write, active vectors unchanged, query `Degraded`); `m3_t143.rs::a_missing_model_degrades_the_semantic_build_and_the_lexical_path_still_works` (`semantic-build` without --tiny → `built:false`, exit 0; `graph index rebuild`, `graph index status`, `graph recall env` all succeed); `codex-cli`'s `index_cli.rs` and `recall_cli.rs` untouched and green |
| 6 | `semantic-build --json` prints one object with units, ms/unit, total, namespace, contract hash; `semantic-status --json` the same counts | **PASS** | `m3_t143.rs::semantic_build_and_status_report_one_json_object` (one line; fields `units`, `ms_per_unit`, `total_ms`, `namespace`, `contract_hash`, `count`, `unit_kind`, `bytes`, `eval_self_recall_at_1`; status `active`/`contract_matches`/`schema_matches`/`previous`/`channel_dims`); `unit_selection_limit_and_rebuild_report_the_right_counts` (cards 5, programs 3, all + limit 4; bad `--units` → `E_VALIDATION`) |
| 7 | If the model file is present (`~/.cache/codex/models/bge-small-en-v1.5/`), a small real `OrtEmbedder` build runs and is recorded (else the reason) | **PASS** | `m3_t143.rs::a_real_ort_build_runs_when_the_model_file_is_present` — model file present at `~/.cache/codex/models/bge-small-en-v1.5/model.onnx`; build ran: 5 cards, contract `d4e556f5…5971`, `bge-small-en-v1.5`, 3731 ms incl. cold session load, eval 5/5; CI without the file prints `SKIP real OrtEmbedder build: model file not present at …` and passes. Manually on real cards: 40 units 3097 ms, 160 units 4610 ms (⇒ warm ≈ 13 ms/unit) — `M3-T143-RESULTS.md` |
| 8 | fmt, clippy, workspace suite green (prior suite unchanged); exit doc; record D311; ACK/RESULT; commit + push | **PASS** | `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo test --workspace --no-fail-fast` **1199 passed, 0 failed** (prior 1183 + 8 `codex-index/tests/semantic.rs` + 3 `semantic` unit tests + 5 `codex-cli/tests/m3_t143.rs`); this doc; D311; `## RESULT`; commit `main`, push blocked by the approval guard |

## Notes and gaps

- **Unit corpora**: `data/` is git-ignored and absent in CI, so every hermetic test builds a
  fixture corpus in a temp dir (`CODEX_SEMANTIC_UNITS_DIR`). With no data root the build is
  `E_NOT_FOUND` naming the env variable.
- **Programs units** carry no synopsis in `programs.jsonl`; the unit text is the record's fields
  (`name — class program, owner …, at <real_path>`), recorded as a gap versus C0's synopsis form
  for programs — T145 can switch to the man/extracted synopsis once the extraction corpus lands.
- **vectors.bin is read whole** (`fs::read`) rather than mmapped in this turn; the spec's
  mmap/RSS budget question (§25.5, ≤ 400 MB at 300k) belongs to the T145 measurement pass — at
  432 B/unit a 300k-unit sidecar is ~130 MB.
- **`--tiny` and `--limit N`** are test/ops additions on `semantic-build` (and `--tiny` on
  semantic-status to preview the gate against the hermetic contract); neither changes the on-disk
  format.
- **Format version** (`1`) is separate from the lexical `SCHEMA_VERSION` (2): both are gated and
  both refuse with `E_INDEX_VERSION`.
- Spec §25.4's `vec/<model_id>-<dim>-<quant>.bin` sketch was **not** edited (out of scope for this
  order); D311 records the as-built layout (`semantic/<contract_hash>/vectors.bin` +
  `vectors.meta.json`). A §25.4 amendment folds into the spec sweep.
