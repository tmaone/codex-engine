# ORD-173 — T177: M3 T143 — the semantic index sidecar

status: queued · milestone: M3 (DoR `M3-DoR.md` D2, D3, D5; tasks T143) · refs: `M3-DoR.md` D2/D3/D5; §26.4 (RRF is T144), §25.4 (index layout + version); T142 (`codex-models`: `ModelRuntime`, `EmbedderContract`, `contract_hash`, `TinyEmbedder`, `OrtEmbedder`); deliverable `tests/M3-T143-EXIT.md`

CLI paths: from ORD-171 the CLI is domains + surfaces — use the new paths in all new code,
help text and tests (`codex graph …`, `codex act …`, `codex machine <packages|tools|devenv|containers|providers> …`,
`codex config …`, `codex net …`, `codex daemon …`, `codex trust …`; surfaces `i/e/s/j/m`). Old
spellings survive only as hidden compatibility aliases and must not appear in new text.

## Goal
The dense half of the semantic tier, CPU-only (the cards on disk are a partial set — build runs
against whatever is there; the final build is repeated in T145 after extraction):

1. **The vector store sidecar** under the index dir, namespaced by `contract_hash`
   (`<index>/semantic/<contract_hash>/vectors.bin` + `vectors.meta.json`):
   - per unit: the **1-bit sign sidecar** (48 bytes = 384 sign bits) for a Hamming scan via
     `u64` popcount, plus the **int8 vector** (384 bytes) for rescoring;
   - `vectors.meta.json`: contract (model id, sha256, dims, pooling, max_length, quant, …),
     `contract_hash`, schema version, epoch, counts, unit kind (`cards` / `programs`), build
     timestamp, source digest (hash of the unit ids + their text digests, so a rebuild is
     detectable as stale);
   - candidate selection: Hamming top-N on the sign sidecar (N = 8·k, bounded), **rescored by
     int8 dot product** onto the candidate list, k = requested;
   - streaming build: batched encode (contract batch size), chunked append; deterministic for a
     fixed unit order (hash-stable ids; the same units encode to the same bytes twice).
2. **The version gate**: a query or build whose contract hash (or index schema version) does not
   match the sidecar on disk refuses with **`E_INDEX_VERSION`** naming both ids and the rebuild
   command. The embedder absent / degraded (T142's recorded degradation) leaves the lexical path
   intact — never an error at startup.
3. **Blue-green rebuild**: a changed contract builds a shadow namespace (`.shadow-<hash>`),
   evaluates it on a small slice, then flips `refs/semantic` atomically; the old namespace stays
   readable (N−1 kept) and `codex graph index semantic-rollback` restores it; a rebuild never
   mutates the live namespace.
4. **CLI**: `codex graph index semantic-build [--units cards|programs|all] [--json]` (reports
   units, ms/unit, total ms, namespace, contract hash; `--json` one object);
   `codex graph index semantic-status [--json]`; `codex graph index semantic-rollback`
   (namespace names/exits per the CLI convention). The hidden probe `codex graph embed` stays the
   only place the model runtime is reached from the CLI (no new probe verbs).

## Scope (allowed paths)
`crates/codex-index/**` (new `semantic` module: format, build, hamming/int8 scan, namespace,
flip/rollback, gate), `crates/codex-models/**` only if a small API addition is needed,
`crates/codex-cli/src/` (`index_cmd.rs`, `cli.rs`), `crates/codex-cli/tests/*` (new
`m3_t143.rs`), `docs/implementation/plans/M3-T143-RESULTS.md` (short), new record D0311,
`tests/M3-T143-EXIT.md`, this order, `plans/NEXT-STEPS.md`. No `unsafe`; no `unwrap`/`expect` in
library code; fixtures temp-only; no network at test time.

## Acceptance
1. A 1,000-unit build with `TinyEmbedder` is byte-identical twice (same `vectors.bin` and
   meta minus timestamps); a build with a different contract writes a different namespace.
2. Hamming → int8 rescore returns ordered ids matching a brute-force reference on the fixture
   vectors; `--limit k` is honoured with N = 8·k candidates.
3. A sidecar built with contract A refuses a query under contract B with `E_INDEX_VERSION`
   naming both hashes and the rebuild command; a schema-version mismatch does likewise.
4. Shadow flip: build a shadow namespace, flip `refs/semantic`, old namespace still readable;
   `semantic-rollback` points refs back.
5. The embedder being absent/degraded: lexical index build/status and `codex graph recall`
   still work (existing M2 tests unchanged).
6. `codex graph index semantic-build --json` prints one object with units, ms/unit, total,
   namespace, contract hash; `semantic-status --json` the same counts.
7. If the model file is present (`~/.cache/codex/models/bge-small-en-v1.5/`), a small real
   `OrtEmbedder` build runs and is recorded (else the reason is recorded); CI stays hermetic.
8. `cargo fmt --check`, `clippy --workspace --all-targets -- -D warnings`, `cargo test
   --workspace --no-fail-fast` green (prior suite unchanged); exit doc; record D0311;
   `## ACK` / `## RESULT`; commit + push `main`.

Executor: **development** session (sequential, `main`); persona per `AGENTS.md`.

## ACK

ACK — ORD-173 (T143) taken: `codex_index::semantic` (format, scan, namespace, gate, build, units)
under `crates/codex-index/**`, `codex-cli` `index_cmd.rs`/`cli.rs`/`main.rs` + registry entries,
new `crates/codex-cli/tests/m3_t143.rs`, `crates/codex-index/tests/semantic.rs`,
`plans/M3-T143-RESULTS.md`, record D311, `tests/M3-T143-EXIT.md`, NEXT-STEPS.

## RESULT

Delivered on `main`; `tests/M3-T143-EXIT.md`; `docs/implementation/plans/M3-T143-RESULTS.md`;
record D311; NEXT-STEPS entry added.

- `crates/codex-index/src/semantic/{mod.rs,format.rs,scan.rs,namespace.rs,gate.rs,build.rs,units.rs}`:
  `vectors.bin` (20-byte header `CDXSEM01`, format 1, dims, count; per unit 48 sign bytes + 384
  int8 bytes = 432) + `vectors.meta.json` under `<index>/semantic/<contract_hash>/`; Hamming top-N
  (`N = min(8·k, 1024, count)`) on the sign sidecar rescored by int8 dot product, `brute_force`
  reference; `E_INDEX_VERSION` gate (contract hash, index `schema_version`, `format_version`,
  consistency, missing vectors) naming both ids and `codex graph index semantic-build`;
  `semantic_query` answering `Degraded{reason}` for an absent embedder; blue-green
  `.shadow-<hash>` → self-check on an 8-unit slice → `refs/semantic` flip (old `<hash>` moved to
  `<hash>@<epoch>`, N-1 kept) + `refs/semantic.prev` rollback; streaming build in contract batches.
- Units: `CODEX_SEMANTIC_UNITS_DIR` (default `data/`); cards C0 (`name — first sentence of
  synopsis`), programs (`programs.jsonl` fields), `all` both; sorted/deduped/`--limit`.
- CLI: `codex graph index semantic-build [--units cards|programs|all] [--json] [--tiny] [--limit N]`,
  `semantic-status [--json] [--tiny]`, `semantic-rollback [--json]`; registry entries added under
  `graph index` (SEMANTIC caption); `codex graph embed` untouched.
- Tests: `crates/codex-index/tests/semantic.rs` (8) — 1000-unit build byte-identical twice,
  contract namespace change, scan vs brute force with N bound, gate refusals, shadow flip +
  rollback, degraded runtime, units loader, header round trip; `crates/codex-cli/tests/m3_t143.rs`
  (5) — JSON objects, unit selection/limit, CLI rollback, degraded build with lexical intact,
  real `OrtEmbedder` build (ran: 5 cards, bge-small-en-v1.5, 3731 ms incl. cold load).
- Measured (this host, debug binary, real cards + bge-small-en-v1.5): 40 units 3097 ms; 160 units
  4610 ms → warm ≈ 13 ms/unit — `M3-T143-RESULTS.md`.
- `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D warnings`
  clean; `cargo test --workspace --no-fail-fast` **1199 passed, 0 failed**.
- Gaps recorded: programs units lack a synopsis (record fields used); vectors.bin read whole (mmap
  + RSS budget is T145); §25.4's `vec/…` sketch not amended (D311 records the as-built layout).
- Commit on `main`; push blocked by the approval guard.

