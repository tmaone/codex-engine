# ORD-184 — T188: M9.1 part B — shares, mounts, model serving, the M9 exit

status: queued · milestone: M9.1 (the codex network, remainder of M9.0 A–D) · refs: `M9-DoR.md` N7/N8/N10/N11/N12; `M9.0-B/C/D-RESULTS.md` carried; §37.4–§37.9, §30.17 (model serving)

CLI paths: from ORD-171 the CLI is domains + surfaces — use the new paths in all new code,
help text and tests (`codex graph …`, `codex act …`, `codex machine …`, `codex config …`,
`codex net …`, `codex daemon …`, `codex trust …`; surfaces `i/e/s/j/m`). Old spellings survive
only as hidden compatibility aliases and must not appear in new text.

## Goal

Finish the network's payloads and close M9:

1. **Shares — workspace kind, mirrors, encryption, blocks** (carried from M9.0-B: "shares are
   `kind = files`; workspace kind in C; encryption is keyed-BLAKE3 keystream + tag"): the
   `kind = "workspace"` share (`paths`, `require_replicas`), the `share.mirror` role (hold +
   serve, no write; `codex net mirror attach|list`), block lists of 128 KiB with block-delta sync
   (a changed file syncs only its changed blocks), and the keyed-BLAKE3 encryption revisited (a
   per-share key; a mirror/relay sees no plaintext) — recorded if the revisit changes the scheme.
2. **Live mounts with a driver** (carried from M9.0-C: "live mounts on a host with a driver
   (FSKit helper / FUSE-T / fuse3)"): the mount view over a workspace set, `codex home attach|
   status|detach` (attach from a mirror; recovery on a fresh host by join + attach; a status that
   reports the mount state and the replicas). Where the host has no driver (CI), the mount is a
   recorded capability gap with a typed message — never a silent no-op. macOS FSKit primary with
   FUSE-T fallback (no kext); Linux fuse3.
3. **Model serving** (N12, §30.17; carried from M9.0-B: "model serving is the deterministic
   stub"; over-quota has no enforcement): `models.serve` grant, `MODEL_CAPS`/`MODEL_INFER`/
   `MODEL_EMBED`/`MODEL_RERANK` ops over the op protocol with streaming and the schema/grammar
   gate, `codex models serve`, remote bindings `node.<alias>.models.<class>` resolving through
   `models.effective` (the binding cells of ORD-182), **over-quota refused typed** (the grant's
   quota fields enforced), and a served model's response flowing through a real inference when a
   model is available (the deterministic stub is the CI stand-in).
4. **The Linux VM row of the battery** (carried from M9.0-D): the network battery's Linux row
   exercised where a Linux VM/CI leg is available, or recorded as CI-only with the leg named.
5. **The M9 exit** (N11): `tests/M9-EXIT.md` (the Annex D M9.0 criteria rows: the two-network
   peering, bundle reaches a remote and runs, home recovery, no SHA-256 hash / no DASL export /
   no swarm-DHT-indexer in the tree) and `benches/M9.md` (pair+join time, remote read/write RTT,
   DRISL encode/decode, dispatch + bundle latency, share sync throughput + block-delta ratio,
   replica hold/serve, home attach recovery — host/commit/date).

## Scope (allowed paths)

`crates/codex-netnode/**`, `crates/codex-share/**` (or the share modules in `codex-netnode`),
`crates/codex-models/**` (serving), `crates/codex-cli/src/{net_cmd.rs, models_cmd.rs, …}`,
`crates/codex-cli/tests/**`, `benches/M9.md`, `docs/implementation/plans/M9.1-B-RESULTS.md`,
record `D0331`, `tests/M9-EXIT.md`, `docs/implementation/plans/NEXT-STEPS.md`.

## Acceptance

1. A `workspace` share with a mirror: the mirror holds the manifest and the blobs and serves
   them read-only; a changed file syncs only its changed blocks (block-delta ratio recorded); a
   mirror sees no plaintext (encryption check).
2. `codex home attach|status|detach` over a workspace set: attach from a mirror, status reports
   the mount state and replicas; on a host without a driver the gap is typed and recorded.
3. `codex models serve` with a `models.serve` grant serves `MODEL_CAPS`/`MODEL_INFER` (and embed/
   rerank where the model supports them); a remote binding `node.<alias>.models.<class>` resolves
   through `models.effective`; an over-quota request is refused typed.
4. The Linux row of the battery is exercised or recorded CI-only with the leg named.
5. `tests/M9-EXIT.md` rows resolve to evidence; `benches/M9.md` carries the numbers with
   host/commit/date.
6. `cargo fmt --check`, `clippy --workspace --all-targets -- -D warnings`, `cargo test
   --workspace --no-fail-fast` green; exit doc; record D0331; `## ACK` / `## RESULT`; commit +
   push `main`.

Executor: **development** session (sequential, `main`); persona per `AGENTS.md`.

## ACK

ACK — ORD-184 (T188, M9.1 part B) taken, not yet started: this pass confirmed the ORD-183
continuation closed on `main` (fee0c40, 1257 tests, clippy clean) and reached its context budget
before any ORD-184 code was written. Planned scope: `crates/codex-netnode/**` (shares: workspace
kind, mirror role, 128 KiB block lists + block-delta sync, per-share keyed-BLAKE3 encryption
revisit), `crates/codex-models/**` (serving: `models.serve` grant, MODEL_* ops with streaming and
the grammar gate, remote bindings), `crates/codex-cli/src/{net_cmd.rs, models_cmd.rs, help.rs}`,
`crates/codex-cli/tests/**`, `benches/M9.md`, `plans/M9.1-B-RESULTS.md`, record D0331,
`tests/M9-EXIT.md`, `plans/NEXT-STEPS.md`.

## RESULT

RESULT — ORD-184 (T188, M9.1 part B) closed; M9 complete; record D331; exit `tests/M9-EXIT.md`
(nine Annex D rows PASS, Linux row CI-only in `ci.yml` job `rust · ubuntu-24.04`); bench
`benches/M9.md`; results `docs/implementation/plans/M9.1-B-RESULTS.md`.

- **Shares.** Block sealing is now **XChaCha20-Poly1305** (`chacha20poly1305` 0.10,
  `nonce(24) ‖ ciphertext ‖ tag(16)`) under the per-share key — the revisit D295 asked for; a
  share re-seals from the owning tree (blocks are content-addressed from plaintext). The mirror
  role is **ciphertext-only**: `SHARE_GET` withholds the key from a node in `share.mirrors`,
  `net mirror attach` stores sealed blocks and never assembles, a mirror originates no write
  (local `can_publish` false, server `SHARE_PUT` refused `E_GRANT_DENIED`), `share.mirror` covers
  `share.read`/`blob.read`. `codex net mirror attach|list` added; `share.mirror` was added to the
  grant capability matcher. Block delta on both directions: push sends each wanted block **once**
  (a repeated-block file no longer resends), `join` seeds the local blob store, `pull` reuses held
  blocks (`reused_blocks`). Workspace kind (`paths`, `require_replicas`) verified end to end.
- **Home.** New root domain `codex home attach|status|detach` (`home_cmd.rs`); `net home attach`
  is a hidden alias. Attach restores (BLAKE3-verified) then mounts through FSKit → FUSE-T → fuse3
  or records `E_MOUNT_NO_DRIVER` with the candidates and the address layer that still works;
  status reports mount state, live driver probe, replicas/`require_replicas`, `policy
  ok|violation`, conflicts, epoch; detach unmounts and drops the attachment (files stay).
- **Model serving.** `codex models serve <id>@<variant> [--class] [--addr] [--port-file]
  [--transport] [--dry-run]`; model ops authorize under the daemon lock (gate → grant bounds →
  quota), run unlocked, and release — so `max_concurrent` is real and streaming writes `STREAM`
  frames then one `VALUE`; schema/grammar gate `E_GRAMMAR`; quota `E_QUOTA` with new grant fields
  `max_requests`/`window_secs`; `MODEL_CAPS` gated on `models.serve` and reports the serving
  declaration + queue depth; `MODEL_EMBED` uses `OrtEmbedder` when installed, the stub otherwise;
  audit op names conform to §30.17 (`model.infer|embed|rerank|caps`). `net model infer|embed|rerank`
  resolve the slot through `models.effective` and fall back locally (`coverage degraded`) when the
  node is unreachable.
- **Tests:** `crates/codex-cli/tests/m91b.rs` (3 acceptance tests), `m9_bench.rs` (`#[ignore]`),
  5 `codex-netnode` unit tests; `m90b.rs` updated for the new audit op name, the gated caps, the
  models-domain binding and the ciphertext-only mirror. `cargo fmt --all -- --check`, `cargo
  clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace --no-fail-fast` green
  (see `tests/M9-EXIT.md` §3); `python3 tools/docs/build.py` clean.
- **Carried:** DRISL has no float type — an embedding vector of `f64` crosses as text and the
  schema synth emits integers for `number`; model inference is the stub (embed is the real path);
  a live mount needs a driver host; remote RTT is dominated by the per-op audit fsync; the Linux
  VM row stays CI-only.
- Committed on `main` (push left to the researcher).
