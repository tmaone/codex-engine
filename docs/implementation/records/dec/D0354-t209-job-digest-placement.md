---
id: "D354"
type: "dec"
title: "T209 (ORD-205) U3 — the job digest D = H(canonical work) (d1: BLAKE3, job id j-<12 hex>), the action cache keyed (D, capability_class) with reuse exact|class|any (default class), placement over the local node then the roster's peers by needs model:/cap:/arch: (GPU refused E_PLACEMENT, v1 GPU out), the result as jobs.<id>.result, and the codex jobs surface"
status: "agreed"
defined_in: "2-R102 §3.4 distributed execution (REAPI: action digest, result cache, placement); §28 jobs; D0349 note (jobs is engine-side)"
reason: "ORD-205 (T209) delivered; tests/JOB-DIGEST-EXIT.md; results docs/implementation/plans/JOB-DIGEST-RESULTS.md"
refs: ["2-R102", "§28", "D0349"]
---

The implementation of ORD-205 / T209 (U3).

1. **Digest** (`crates/codex-jobs/src/action.rs`): `D = "d1:" + BLAKE3(canonical work)` where the
   canonical form is the sorted-key JSON of `{args, bundle, deterministic, inputs, toolchain}` —
   no node identity, no capability. The bundle id is `b1:` + the first 16 hex of BLAKE3 of the
   script text; the job id is `j-` + the 12 hex of `D` (the action-digest job id: the same work
   is the same job).
2. **Surface**: `codex jobs submit|status|result|cancel|cache list|clear` — an engine verb
   (`codex-daemon/src/verbs/jobs.rs`); the work runs on the local node through the script host.
3. **Action cache**: `<state>/jobs/action-cache.json`, key `(D, capability_class)` → `{needs,
   result, provenance: {node, capability, toolchain, time}}`; reuse `exact` (same class),
   `class` (default; the cached needs cover the requested ones) or `any` (the digest alone);
   only a deterministic result is cached.
4. **Placement**: needs `model:<id> | cap:<x> | arch:<x>` (arch canonicalised); candidates are
   the local node (arch, catalog descriptors, `MODEL_CAPS` models) and the mounted peers (their
   `CAPS`/`MODEL_CAPS` when granted); local first, then peers by alias; the chosen node is the
   provenance's node. GPU needs (`gpu:<x>`, `cap:host.gpu`) are refused — recorded, not scheduled
   (owner: GPU out for v1). A mismatch is the typed `E_PLACEMENT` error.
5. **Result as a cell**: the ledger (`<state>/jobs/ledger.json`) is served by the `jobs` domain
   (`JobResolver::with_actions`): `jobs.<id>` and its fields, `jobs.<id>.result` included.
6. **Touched beyond the order's list (necessary)**: `crates/codex-daemon/**` (verb seam, read
   path), `crates/codex-cli/src/help.rs` + the root-page golden (the new `jobs` domain).
7. **Carried**: remote dispatch (a peer chosen by placement refuses `E_PLACEMENT`; `JOB_START`
   placement next); a peer's `arch` is unknown; `cancel` on a synchronous run is a state no-op.
8. **Reference note**: the order's `2-R103 §2` is the auto-tuner section, not jobs; 2-R102 §3.4
   is the design used.
