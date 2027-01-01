# ORD-206 — T210: U3b — the answer store (same question → same answer, pinned)

status: queued · milestone: M10.4 (owner direction 2027-01-01) · refs: 2-R102, ORD-205 (digest), 2-R101 §10

**Goal**
1. **Key** = `(kind, digest(normalised request), revision pins)`; kinds: `model.infer`,
   `model.embed`, `model.rerank`, `judgment.capability`, `eval.result`, `job.result`.
2. **Entry** = `{ answer, provenance{node, capability_class, runtime, model_hash, clock},
   determinism, confidence, state: computed|pinned|stale }`.
3. **Tiers**: in-process LRU → `~/.codex/answers/` (prunable cache) → **pinned ledger**
   (`answers/pinned/`, LFU promotion of frequent keys, never evicted until unpinned, snapshot file);
   optional **share** of the pinned set (`answers` share) so peers query instead of recomputing.
4. **Consult-before-compute** in the engine: model calls and capability judgments consult the store;
   reuse policy `exact|class|any` (default `class`); a stochastic call (temperature > 0, no seed)
   reuses an answer only when pinned; a seeded call is keyed normally.
5. **CLI**: `codex answers get|pin|unpin|list|prune|share`; control FS `answers/<key>` read-only view.
6. Docs: `docs/implementation/plans/ANSWER-STORE-RESULTS.md`, record `D0355`,
   `tests/ANSWER-STORE-EXIT.md`.

**Scope**: `crates/codex-models/**`, `crates/codex-netnode/**`, `crates/codex-cli/src/**`,
`crates/codex-client/**`, `crates/codex-vfs/**` (control FS), `crates/codex-cli/tests/**`, docs above.

**Acceptance**: a repeated identical request does not recompute; pin/unpin; the LFU promotion and
the pinned ledger survive a restart; a capability judgment ("does binary B satisfy config C") is
stored with provenance; reuse policy respected (exact/class/any); share round-trip; fmt/clippy/tests
green; exit doc; record D0355; ACK/RESULT; commit + push `main`.

## ACK

Executor: development session (sequential, `main`), 2027-01-01. Goal: U3b — the answer store with
the key `(kind, digest(normalised request), revision pins)` over the six kinds and the entry
`{answer, provenance, determinism, confidence, state}`; the tiers LRU → `~/.codex/answers/` cache
→ the pinned ledger (`answers/pinned/`, LFU promotion, snapshot file) and the `answers` share;
consult-before-compute in the engine (model calls and capability judgments; reuse `exact|class|any`,
default `class`; stochastic reuses only pinned; seeded keyed normally); the CLI
`codex answers get|pin|unpin|list|prune|share` (+ `judge`); the control-FS `answers/<key>`
read-only view; docs `ANSWER-STORE-RESULTS.md`, D0355, `tests/ANSWER-STORE-EXIT.md`.
Out of scope: `data/`, secrets, the GPU job, other orders' files.

## RESULT

Delivered; D355; results `docs/implementation/plans/ANSWER-STORE-RESULTS.md`; exit
`tests/ANSWER-STORE-EXIT.md`.

1. **Store** (`crates/codex-models/src/answers.rs`): key `(kind, digest, pins)` with kinds
   `model.infer|model.embed|model.rerank|judgment.capability|eval.result|job.result`; the request
   is normalised (sorted JSON keys, collapsed whitespace) and hashed (BLAKE3); key text
   `<kind>:<16 hex>[@<8 hex pins>]`; entry `{answer, provenance{node, capability_class, runtime,
   model_hash, clock}, determinism, confidence, state}` + hits/created/updated; states
   `computed|pinned|stale`.
2. **Tiers**: in-process LRU (64) → `<answers>/cache/` (prunable) → `<answers>/pinned/` with
   `ledger.json`; LFU promotion at 3 uses (`PROMOTE_HITS`); a pinned entry is never evicted until
   unpinned; `<answers>/share/answers.json` is the share snapshot.
3. **Consult-before-compute** (`crates/codex-netnode/src/answers.rs`): `infer`, `embed`, `rerank`,
   `judge` consult the store; wired into the netnode `MODEL_INFER/EMBED/RERANK` replies
   (`answer_reused`, `answer_key`) and the daemon local path (`answer: {key, reused, state,
   hits}`). Reuse `exact|class|any` (default `class`); stochastic (temperature > 0, no seed)
   reuses only a pinned answer; seeded keyed with the seed in the request.
4. **Capability judgment**: `codex answers judge <binary> --config <file>` — version vs
   `min_version`, catalog descriptors vs `requires`/`forbids`; stored as `judgment.capability`
   with provenance (`runtime` = the binary's version line).
5. **Surface**: `codex answers get|pin|unpin|list|prune|share|judge` (engine verb); `get` is a
   use (bumps hits, promotes); `share` publishes / `--import <file>` / `--from <alias>` (netnode
   op `ANSWER_SHARE`, capability `answers.read`).
6. **Control FS**: read-only `answers/` view in `crates/codex-vfs/src/graph.rs`
   (`answers/<file>` = entry JSON; write/create/truncate → `ReadOnly`).
7. **Carried**: streaming `MODEL_INFER` is not keyed; `share --from <alias>` is wired but not
   CLI-tested (needs two live nodes); `eval.result`/`job.result` have no producer; the model pin
   carries no weight hash.
8. **Gates**: fmt clean (exit 0); clippy clean (exit 0); `cargo test --workspace --no-fail-fast` 248 rows, 1484 passed, 0 failed, 3 ignored;
   `python3 tools/docs/build.py` 931 records, 1 unknown id (pre-existing Q01). The T210 commit is on `main`; push pending if the
   session's remote-write guard blocks it.
