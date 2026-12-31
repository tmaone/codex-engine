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

## RESULT
