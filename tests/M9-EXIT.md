# M9-EXIT — the codex network (M9.0 + M9.1), the Annex D acceptance battery

Date: 2026-12-31 · Orders: ORD-156 (M9.0-A), ORD-157 (B), ORD-159/159b (C), ORD-160 (D),
ORD-183 (M9.1 part A), **ORD-184 (M9.1 part B, T188)** · Records: D298, D298…D330, **D331** ·
Bench: `benches/M9.md` · Suite: `cargo test --workspace --no-fail-fast` green,
`cargo fmt --all -- --check` clean, `cargo clippy --workspace --all-targets -- -D warnings` clean.

## 1. The Annex D criteria (nine rows, binary)

| # | Criterion | Verdict | Evidence |
|---|---|---|---|
| 1 | A macOS + Linux pair forms a network by short code with no coordinator, and the network keeps working with the coordinator offline | **PASS** (Linux row **CI-only**, below) | `crates/codex-cli/tests/m90a.rs::two_daemons_form_a_network_and_keep_working_with_the_founder_offline` (init → invite → join by short code over loopback, founder stopped, the peer keeps serving and joining); `m90c_iroh.rs` (same pairing over `IrohTransport`, two processes); `m91b.rs` (`form_network`: invite + join for three nodes and two more pairings, median 49.3 ms per pair, `benches/M9.md`). **Linux row:** see §2. |
| 2 | `node.<alias>.config` read and write through the remote gate — comments intact, epoch in the remote state dir, audit both sides, `E_GRANT_DENIED`, unknown node `E_UNAVAILABLE` | **PASS** | `m90a.rs` (granted `net get`/`net set`, in/out audit records, un-granted read `E_GRANT_DENIED`); `m90b.rs` (dispatch `append fish.path` lands in the remote store, audit both sides); `m91a.rs` (remote `node.<alias>.graph.get/tree` under `graph.read`, unknown cell mapped to the local `E_NOT_FOUND`). |
| 3 | A dispatch edits the remote fish PATH, and a bundle reaches a remote and runs there | **PASS** | `m90b.rs` (DISPATCH/EVAL/RUN_EXTERNAL with the overlay language: `append fish.path /opt/new/bin` then `get fish.path` on alice's store; `net bundle put --run` runs `wc -l` remotely → `3`); `benches/M9.md` (dispatch 9.8 ms median, bundle put+run 76 ms end-to-end). |
| 4 | A share syncs two nodes: block-level delta (only missing blocks), a conflict copy, a planted secret masked and absent from the remote index | **PASS** | `m90b.rs` (conflict copy `notes.txt.conflict-<short>-<epoch>`, secret masked `••••` in the manifest, blob-only node stores ciphertext only); `m91b.rs::a_mirror_holds_ciphertext_serves_read_only_and_syncs_only_changed_blocks` (a one-block edit of a 3-block file pushes **1 block**, `wanted == 1`); `benches/M9.md` (8 MiB / 64 blocks, one changed 128 KiB block → **1 of 64 blocks, ratio 0.0156**; a member's pull reuses the 63 blocks it holds — `reused_blocks 63`, 1 fetched). |
| 5 | The network-resident home: a workspace set lives on a mirror (`require_replicas` satisfied); a fresh host joins and `codex home attach` restores the same paths verified (BLAKE3); the mirror holds no write capability | **PASS** (mount view is the typed capability gap on a driver-less host) | `m91b.rs::home_attach_status_detach_over_a_workspace_set_with_the_mount_gap_typed`: workspace set `work` (`paths .config/fish, notes`, `require_replicas 1`, mirror carol), mirror attaches ciphertext-only (`key_received: false`), bob attaches (`files 2`, `verified 2`, `restored 2`, `outside.txt` not restored), `home status` reports `replicas 1/1`, `policy ok`, mount state and a live driver probe, zero replicas later reported as `policy: violation`, `home detach` unmounts/drops the attachment and keeps the files, a re-attach **from the mirror** verifies 2 files with the locally held key and carol's audit shows `BLOB_GET` from bob. The mirror originates no write: local `share push` refused with the mirror message, and the server refuses `SHARE_PUT` from a mirror principal (`server.rs`), `share.mirror` grant covers `share.read`/`blob.read` only (`grants.rs`). Mirrored in `m90c.rs` (`keychain_keys_roster_verbs_workspace_home_and_mounts`). |
| 6 | A bound remote model (`models.coding.default = node.<alias>.models.coding`) answers `MODEL_INFER` with audit both sides; the local default takes over when the node is offline (`coverage = degraded`) | **PASS** | `m91b.rs::models_serve_grant_schema_stream_quota_and_the_effective_binding`: `net init` + `codex models serve qwen3.5-4b@Q4_K_M --class coding` runs the serving daemon; `MODEL_CAPS` denied `E_GRANT_DENIED` before the `models.serve` grant and reports `serving.class` after it; `codex models bind coding.default node.a.models.coding --yes` resolves through `models.effective` (`kind node`, `coverage degraded`); `net model infer` answers (`via node`, `resolution.cell coding.default`), `--stream` returns `streamed: true` with `pieces > 3`, the schema gate passes a conforming value and refuses an unsatisfiable schema `E_GRAMMAR`, the 5th class-coding request is `E_QUOTA` (`max_requests 4`), `MODEL_EMBED`/`MODEL_RERANK` answer; alice's audit has `in / model.infer / models.infer / allow` and a `deny`, bob's `out / model.infer`; after the serving daemon stops, `net model infer` returns `fallback: true`, `via local`, `coverage degraded`. |
| 7 | Two federated networks exchange one capability over the **libp2p** backend (peering record signed both sides; cross-network grant); the peer sets are enumerable | **PASS** | `crates/codex-cli/tests/m90d_libp2p.rs` (2 + 2 nodes, two networks, signed peering records via `net peer add`, `net get` over libp2p 0.57.1 TCP+Noise+yamux `/codex/1`, unpeered/not-exposed refused, audit both sides with the peering record id + epoch, `net peer revoke` closes); loopback variant `m90d_federation.rs`; `net peer list` enumerates the peering records. |
| 8 | P8 across the wire: no secret value in any card/text/blob preview crossing the network | **PASS** | `m90b.rs` (confidential share blocks are ciphertext on the blob-only node; the manifest masks the secret; the mirror holds ciphertext only — `m91b.rs` scans every mirror blob for `TOKEN=`/`AAAA…`); `crates/codex-netnode/tests/adversarial.rs` (tampered ciphertext / wrong key → `Err`); XChaCha20-Poly1305 sealing in `share.rs` (D331). |
| 9 | fmt / clippy / test green; exit doc; no kext; no `unsafe` without justification; no SHA-256 content hash, no DASL/IPFS CID export, no swarm/DHT/indexer in the tree | **PASS** | `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace --no-fail-fast` — see §3; no kext (macOS FSKit helper or FUSE-T, no kext — `mount_cmd.rs`); no `unsafe` block in `crates/codex-netnode/src` or `crates/codex-cli/src` (`grep -rn unsafe` → a doc comment only); content addressing is `b3:<blake3>` (`share.rs::block_id`) and the codex CID is BLAKE3 over DRISL — `sha2` appears only in `codex-models/src/dir.rs` for the ONNX file's pinned sha256 (a model asset check, not a content hash); no `ipfs`/`dasl` reference in any crate; no `kad`/DHT feature or module (libp2p features: tcp, noise, yamux, identify, autonat, relay, dcutr, rendezvous, ping). |

## 2. The Linux row (criterion 1) — CI-only, the leg named

No Linux VM was reachable in this session window; the row is **recorded CI-only**:

- **Leg:** `.github/workflows/ci.yml`, job `rust · ${{ matrix.os }}`, matrix entry **`ubuntu-24.04`**
  (with `macos-latest`), steps `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo test --workspace --no-fail-fast`, `cargo build --workspace` — the whole network battery
  (`m90a`, `m90b`, `m90c`, `m90c_iroh`, `m90d_federation`, `m90d_libp2p`, `m91a`, `m91b`) runs there
  on every push to `main`.
- **What the leg cannot cover:** a live mount (no FUSE driver is installed on the runner either),
  which every mount test states as the typed `driver-absent` gap rather than a skip; and the
  libp2p/iroh transports run on loopback addresses only.
- **What was verified on macOS arm64 (this session):** every row above, with the numbers in
  `benches/M9.md` (host, commit, date, profile stated there).

## 3. Suite state at the exit

- `cargo test --workspace --no-fail-fast`: **1263 passed, 0 failed, 1 ignored** (100 % of the
  suite; exit 0). 1257 at M9.1 A, +3 acceptance tests in `crates/codex-cli/tests/m91b.rs`, +3 unit
  tests in `crates/codex-netnode/src/model.rs` (the quota book, the schema gate and streaming);
  the one ignored test is the M9 bench (`m9_bench.rs`, run explicitly with `--ignored`).
- `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D warnings`
  clean.
- `python3 tools/docs/build.py` regenerates without a diff beyond this order's docs.

## 4. Carried out of M9

- DRISL has no float type (D10): a JSON float crosses as its text — an embedding vector of `f64`
  arrives as strings; the schema synth picks integer values for `number` to stay lossless.
- Model inference is the deterministic stub; the embed path is the only real inference in-tree
  (`OrtEmbedder` when the model directory is installed) until a text runtime lands (M3.5 part 2).
- A live FUSE-T / FSKit / fuse3 mount needs a host with the driver installed; the gap is typed
  (`E_MOUNT_NO_DRIVER`) and recorded in the attachment, and the restored paths are the address
  layer.
- Remote read/write RTT is dominated by the per-op audit fsync (two audit records per op, each
  appended to a hash-chained log).
- Public swarm / DHT / delegated indexers / DASL-IPFS CID export remain out of scope (M9-DoR §5).
