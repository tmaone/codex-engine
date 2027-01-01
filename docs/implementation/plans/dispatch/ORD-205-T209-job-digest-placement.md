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

Executor: development session (sequential, `main`), 2027-01-01. Goal: U3 — the job digest
`D = H(canonical work)` (code bundle id + input blobs/args + toolchain pins + `deterministic`, no
node identity, no capability) with the `codex jobs submit|status|result|cancel` surface; the
action cache keyed `(D, capability_class)` → `{result, provenance}` with `--reuse exact|class|any`
(default `class`) and `codex jobs cache list|clear`; placement by needs (`model:<id>`, `cap:<x>`,
`arch:<x>`) over the roster (GPU recorded, not scheduled; mismatch a typed error); the result as
the cell `jobs.<id>.result`; docs `JOB-DIGEST-RESULTS.md`, D0354, `tests/JOB-DIGEST-EXIT.md`.
Out of scope: `data/`, secrets, the GPU job, other orders' files.

## RESULT

Delivered; D0354; results `docs/implementation/plans/JOB-DIGEST-RESULTS.md`; exit
`tests/JOB-DIGEST-EXIT.md`.

1. **Digest** (`crates/codex-jobs/src/action.rs`): `D = "d1:" + BLAKE3(canonical JSON)` over
   `{args, bundle, deterministic, inputs, toolchain}` (args/inputs sorted, toolchain pins sorted
   — no node identity, no capability); bundle `b1:<16 hex>` of the script text; job id
   `j-<12 hex>` of `D` (the same work is the same job). Same work on two nodes → same `digest`,
   `id`, `bundle` (`job_digest.rs::the_same_work_has_the_same_digest_on_two_nodes`).
2. **Surface**: `codex jobs submit <script> [--arg --input --toolchain --need --deterministic
   --reuse --no-cache --json]`, `status`, `result`, `cancel`, `cache list|clear` — engine verb
   (`codex-daemon/src/verbs/jobs.rs`); the work runs locally through the script host.
3. **Action cache**: `<state>/jobs/action-cache.json`, key `(D, capability_class)` →
   `{needs, result, provenance {node, capability, toolchain, time}}`; reuse `exact` (same class),
   `class` (default: cached needs cover the requested) or `any` (digest alone); a deterministic
   result only.
4. **Placement**: needs `model:<id>|cap:<x>|arch:<x>` (arch canonicalised `arm64`→`aarch64`);
   candidates = the local node (arch, catalog descriptors, `MODEL_CAPS` models) then the mounted
   peers (`CAPS`/`MODEL_CAPS` when granted, `RemoteBackend::peer_aliases`/`peer_client`); the
   chosen node is the provenance's node. GPU needs (`gpu:<x>`, `cap:host.gpu`) → `E_PLACEMENT`
   "recorded, not scheduled (v1: GPU out)"; a mismatch → `E_PLACEMENT: no node satisfies …`; a
   malformed need → `E_PLACEMENT`.
5. **Result as a cell**: ledger `<state>/jobs/ledger.json`, served by the `jobs` domain
   (`JobResolver::with_actions` on the engine read path): `codex get jobs.<id>.result` (and
   `.state`, `.digest`, `.provenance`, …); `codex jobs status --json` shows the provenance.
6. **Carried**: remote dispatch (a peer-only placement refuses `E_PLACEMENT` — `JOB_START`
   placement next); a peer's `arch`; `cancel` on a synchronous run is a state no-op; `srv/jobs`
   does not list the verbs yet.
7. **Reference note**: the order's `2-R103 §2` is the auto-tuner section, not jobs — 2-R102 §3.4
   (REAPI: action digest → result cache → placement) is the design used.
8. **Gates**: fmt clean (exit 0); clippy clean (exit 0); `cargo test --workspace --no-fail-fast` 246 rows, 1466 passed, 0 failed, 3 ignored;
   `python3 tools/docs/build.py` 930 records, 1 unknown id (pre-existing Q01). The T209 commit is
   on `main`; **push pending** — the session's remote-write guard blocked `git push`
   (single-query mode), awaiting the user.
