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

## RESULT
