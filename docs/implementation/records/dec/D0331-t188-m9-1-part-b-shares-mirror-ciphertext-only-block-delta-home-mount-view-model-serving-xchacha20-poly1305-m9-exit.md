---
id: "D331"
type: "dec"
title: "T188 (ORD-184) M9.1 part B — shares (workspace kind, ciphertext-only mirror role, block-delta push and pull, XChaCha20-Poly1305 per-share encryption replacing the keyed-BLAKE3 construction), the home mount view (home attach/status/detach, typed E_MOUNT_NO_DRIVER gap), model serving (models serve, streaming, schema/grammar gate, quota max_concurrent + max_requests, models.effective node binding, local fallback), the M9 exit"
status: "agreed"
defined_in: "37.6 shares; 37.9 the network-resident home; 30.17 models over the network"
reason: "ORD-184 (T188); M9-DoR N7/N8/N10/N11/N12; D13 (mirror role), D295 (M9.0-B)", 
refs: ["30.17", "37.4", "37.6", "37.9", "19.2"]
---

M9.1 part B delivered; `tests/M9-EXIT.md` is the milestone exit; `benches/M9.md` carries the
numbers; `docs/implementation/plans/M9.1-B-RESULTS.md` the account.

- **Encryption scheme changed.** Confidential block payloads are sealed with **XChaCha20-Poly1305**
  (`nonce(24) ‖ ciphertext ‖ tag(16)`, `chacha20poly1305` 0.10) under the per-share key, replacing
  the M9.0-B keyed-BLAKE3 keystream + tag. The old construction was an ad-hoc use of a keyed hash
  as both stream and MAC; the revisit D295 asked for lands on the canonical AEAD. The wire form of
  a blob changes, so blocks sealed by an older build do not decrypt: a share's blocks are
  content-addressed from plaintext and re-seeded from the owning tree, so the migration is
  re-seal on the next push, not a data transformation.
- **Mirror role is ciphertext-only (D13).** A node listed in `share.mirrors` receives the manifest
  and every sealed block and **never the per-share key** (`SHARE_GET` withholds it for a mirror;
  `join --mirror` refuses a peer that hands one out). The mirror holds no plaintext tree, does not
  assemble, and originates no write (local `can_publish` false; server `SHARE_PUT` from a mirror
  principal refused `E_GRANT_DENIED`). The `share.mirror` capability covers `share.read` and
  `blob.read` only. Because a mirror has no key, a member holding the key decrypts the mirror's
  ciphertext: `home attach --from <mirror>` uses the key the node already holds from an earlier
  attach (it refuses a confidential set when no key is held anywhere).
- **Block delta on both directions.** `share push` sends each wanted block id once (a file of
  identical blocks names one id many times — the repeat sends were a real waste, fixed here). A
  member's `join` seeds its own blob store; `share pull` reuses blocks it already holds
  (`reused_blocks`) and fetches only the changed ones.
- **Home mount view (§37.9).** `codex home attach|status|detach` (the `net home attach` spelling
  is a hidden alias). `attach` restores the set's paths BLAKE3-verified, then mounts through the
  host driver (FSKit → FUSE-T on macOS, fuse3 on Linux) or records `state = "driver-absent"`,
  `typed = "E_MOUNT_NO_DRIVER"`, the candidates and the message that the restored paths are the
  address layer — never a silent no-op. `status` reports the mount state, a live driver probe,
  replicas against `require_replicas`, conflicts, epoch and a `policy = ok | violation` verdict
  (zero replicas is a violation, §37.9). `detach` unmounts and drops the attachment; the restored
  files stay.
- **Model serving (§30.17).** `codex models serve <id>@<variant> [--class]` records the served
  target (`models/serve.json`) and runs the node daemon; `MODEL_CAPS` reports it with the live
  queue depth and is gated on `models.serve`. Model ops authorize under the daemon lock (gate →
  grant bounds `classes`/`ctx_max`/`allow_remote_context` → quota), release the lock, run, and
  release the reservation, so `max_concurrent` is a real in-flight bound and a streaming answer
  writes `STREAM` frames followed by one `VALUE`. New grant fields `max_requests` + `window_secs`
  make the quota deterministically testable; over-quota is `E_QUOTA` (a refused request still
  counts). The schema/grammar gate (`E_GRAMMAR`) validates the answer against a JSON-schema
  subset; `MODEL_EMBED` runs the real `OrtEmbedder` when the model directory is installed and the
  stub otherwise. `net model infer|embed|rerank` resolve the slot through `models.effective`
  (`node.<alias>.models…` → the alias), and an unreachable node falls back to the local default
  with `coverage = degraded`.
- **Audit op names conform to §30.17**: `model.infer`, `model.embed`, `model.rerank`,
  `model.caps` (the M9.0-B records carried `MODEL_INFER`).
- **Carried:** (1) DRISL has no float type (D10): a JSON float crosses as its text, so an
  embedding vector of `f64` arrives as strings and the schema synth picks integer values for
  `number` to stay lossless; (2) model inference is the deterministic stub — the embed path is the
  only real inference in-tree until a text runtime lands; (3) the Linux VM row of the battery is
  CI-only (`ci.yml` job `rust · ubuntu-24.04`); (4) a live FUSE/FSKit mount still needs a host
  with a driver — the capability gap is typed and recorded; (5) remote read/write RTT is dominated
  by the per-op audit fsync (~2 records per op).
