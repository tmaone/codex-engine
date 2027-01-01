# ORD-205 — T209: U3 — job digest, action cache, placement

status: queued · milestone: M10.3 (2-R102 §3.4) · refs: 2-R102 §3.4, 2-R103 §2, `protocol.rs` (JOB_START/STATUS/CANCEL, MODEL_CAPS), D0349 note

**Goal**
1. **Digest** — `D = H(canonical work)` = code bundle id + input blobs/args + toolchain pins +
   `deterministic` flag (no node identity, no capability). A new `codex jobs` surface: `submit`,
   `status`, `result`, `cancel`.
2. **Action cache** — key `(D, capability_class)` → `{ result, provenance: node, capability,
   toolchain, time }`; a re-dispatch of `D` returns the cached result when the caller's reuse policy
   allows (`--reuse exact|class|any`, default `class`); `codex jobs cache list|clear`.
3. **Placement** — the request declares needs (`model:<id>`, `cap:<x>`, `arch:<x>`); the scheduler
   picks a node from the roster whose `MODEL_CAPS`/capabilities satisfy it; the chosen node is
   recorded as provenance; GPU capabilities are recorded but not scheduled (owner: GPU out for v1).
4. **Result as a cell** — the result lands as a graph cell the caller reads (`jobs/<id>/result`).
5. Docs: `docs/implementation/plans/JOB-DIGEST-RESULTS.md`, record `D0354`, `tests/JOB-DIGEST-EXIT.md`.

**Scope**: `crates/codex-netnode/src/**`, `crates/codex-jobs/**`, `crates/codex-client/**`,
`crates/codex-cli/src/**`, `crates/codex-cli/tests/**`, docs above.

**Acceptance**: same work → same digest on two nodes; cache hit on re-dispatch; a capability-mismatch
placement refuses with a typed error; provenance recorded and shown by `codex jobs status --json`;
fmt/clippy/tests green; exit doc; record D0354; ACK/RESULT; commit + push `main`.

## ACK

## RESULT
