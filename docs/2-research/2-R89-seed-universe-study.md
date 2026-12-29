# 2-R89 — Seed universe: format, signing, partition, transport, retention (Q111–Q118)

| Field | Value |
|---|---|
| Item | `CR-007` / B8 / protocol 35 §11 (Q111–Q118) |
| Sprint | B · round `2-R89` |
| Reads | protocol 35 (seed universe), §19 (licences), §30.5, 2-R84 (seed pack v0) |
| Writes | this report; proposals for protocol 35 §11 |
| Date | 2026-12-28 |
| Status | complete (desk research, three research-mode angles + live crates/docs) |
| Evidence grade | strong for the mechanisms (zstd framing, TUF threats, minisign practice); moderate for the numbers |
| GPU | none |

## 1. Verdict

- **Format**: deterministic `tar.zst` (sorted entries, zeroed mtime/uid/gid, fixed modes, a pinned
  zstd version and level) — byte-reproducible; one pack per scope; a small manifest pack carries the
  digests. Content-defined chunking (casync / FastCDC) is **not** needed for a one-shot seed: the
  10.4× already achieved on seed v0 beats the 1.5–2× a chunked store could add; revisit only if
  incremental revisions become a requirement.
- **Signing**: detached Ed25519 (minisign) over the manifest + SHA-256 per pack + a **rollback
  floor** (highest verified revision per scope, kept in state) + an optional `expires` date.
  A single signature is not TUF; the two attacks that matter for a seed are *rollback* (stale
  pack with a known bad claim) and *freeze* (never updating) — the floor + expiry cover them at a
  fraction of TUF's machinery (TUF's four roles + key rotation via TAP-8 are the full form; we take
  the floor + a signed key list for rotation).
- **Partition**: one **superpack** manifest + one pack per scope (capability, lingual, docs, graph)
  with an optional per-family split; a host fetches only what it needs; each pack's digest is in
  the manifest.
- **Transport** (no engine on the host): `ssh` + POSIX `sh` + `tar` only — stage a bootstrap script
  and stream the pack; the engine binary travels first, then the *engine* verifies signature/digest
  before extracting. Nothing else runs over the transport.
- **Retention**: keep current + previous per scope (N=2) with a floor and an age cap (90 d);
  manifest `revision` monotonic; the index records `supersedes` and the host refuses a lower floor.
- **Channel**: GitHub Releases as the primary (assets + checksums + `.minisig`); an OCI artifact is
  a cheap optional mirror (ORAS layout) — not v1. Offline install = the same files on disk.
- **New host with no produce**: the pack is data; consuming needs no model; **produce** needs a
  model the host supplies (models are not in the seed; a `model.ref` digest in the pack).
- **Embed vs reference**: do **not** embed the family pack in the host pack; reference it by digest
  (`requires: [{kind: pack, name: family-…, digest}]`), and the seed builder can bundle them.

## 2. Question

`Q111` archive/chunking/compression + size budget; `Q112` signing, key custody, rotation, detached
ed25519 over the manifest; `Q113` partition granularity (one pack or one per landscape/family);
`Q114` remote-host transport and minimal mechanics (sh-only); `Q115` revision window; `Q116`
distribution channel (git release assets vs OCI, offline); `Q117` native build on a new host, who
supplies the model; `Q118` embed vs reference the family pack.

## 3. Findings

**F1 — deterministic archives are a known, solved discipline.** The practice is universal: sort
entries by path, zero mtime/uid/gid, fix modes, forward-slash paths, a pinned codec version and level
(deterministic_release_packager; nbspec archives; the cargo-ship archive layout; mini_blar notes that
zstd MT output is thread-count-independent — zstd#2079). zstd is the default codec; gzip embeds a
timestamp (avoid for determinism). **Verdict**: use stock `tar.zst`; the determinism must be tested by
a double build (byte-identical).

**F2 — random-access / chunked archives exist (tarzan, seatable-zstd, Fuchsia's chunked frames,
`arXiv:2609.16731`) — a 1.6 % size cost at 16 KiB blocks** — but the gain is for picking a few files
from a multi-GB archive. For a seed of tens to a couple-hundred MB, a single stream is fine; a TOC
in a skippable zstd frame (tarzan) is a cheap optional later (no format break: `zstd -d | tar`
still works).

**F3 — content-defined chunking (casync, FastCDC, restic-style) is for delta/update, not for a
one-shot pack.** casync (systemd) = rsync + content-addressed storage; nix-casync (now archived;
findings flowed into tvix-store) — the mechanism works but the maintenance is uncertain. Binary
deltas (nix-sandwich) can be 4–470× smaller for updates. **Recommendation**: skip chunking in v1;
revisit for incremental revisions only.

**F4 — signing practice**: minisign Ed25519 detached over a manifest is the common light pattern
(MistTerm write-up: verify-before-parse, SHA-256 per asset, a remembered highest version to reject
replays; irui-autoupdate: minisign over exact bytes + a signed trusted comment with version/channel/
expiry). TUF adds the roles (root/targets/snapshot/timestamp), expiry, rollback/freeze defence and
key rotation (TAP 8); **a single detached signature is NOT TUF** (Heaven-Mod_Manager #350). TUF's
attack list (rollback, fast-forward, freeze) is the right checklist; we take the *floor* (highest
seen revision) and *expires* without the four-role ceremony.

**F5 — distribution**: GitHub Releases (assets + `SHA256SUMS` + `.asc`/`.minisig`) is the low-cost
primary; Homebrew tap formulas point at release assets; OCI artifacts via ORAS/GHCR are a working
mirror (Homebrew bottles themselves moved to ghcr.io; `.oci.tar` air-gap bundles). ORAS release
assets are GPG-signed with GitHub attestations (v1.5.0). **Recommendation**: Releases primary; OCI
optional mirror (defer).

**F6 — remote bootstrap without the engine** is standardised practice: `ssh` + POSIX `sh` + `tar` +
`uname` (+ `cksum`/`mktemp`), with the system `ssh` as transport so the user's config/agent apply
(mise bootstrap remote, ssh-obi, binport); an air-gap path is the same archive on disk/USB.
**The remote side should need only `sh` and `tar`**; all verification is done by the engine binary
that the bootstrap lands first.

**F7 — size**: seed v0 (capability + lingual, 10.4×) is 27.7 MB; a full host superpack (docs +
cards + graph + lingual + capability) at the same ratio is in the order of 100–300 MB — a single
stream is fine; the hard budget is "one download, resumable, ≤ ~250 MB compressed per host scope".

## 4. Answers (proposed)

| Q | Answer | Confidence |
|---|---|---|
| Q111 | `tar.zst`, deterministic (sorted, zeroed metadata, fixed modes, pinned zstd version+level ≥ 19 for release); one stream per pack; superpack manifest lists packs + digests; budget ≤ 250 MB compressed per host scope; optional TOC-in-skippable-frame only for big doc packs, later | high |
| Q112 | detached **Ed25519 (minisign)** over the manifest bytes; SHA-256 per pack; **floor** = highest verified revision per scope kept in state (rejects rollback); optional `expires`; key list signed by the previous key (rotation chain); key offline | high |
| Q113 | one **manifest** pack + packs per scope (capability, lingual, docs, graph), family split only if a scope exceeds the budget; each digest in the manifest | medium |
| Q114 | `ssh` + POSIX `sh` + `tar` (+ `uname`, `mktemp`); no other tool assumed; the engine binary goes first, the engine verifies then extracts; nothing else runs remotely | high |
| Q115 | keep current + previous (N = 2) per scope, drop older than 90 days; `revision` monotonic; floor refuses lower | medium |
| Q116 | **GitHub Releases** primary (assets + SHA256SUMS + `.minisig` + provenance attestation); offline install = the same files; OCI via ORAS later | high |
| Q117 | produce is optional on a host: consuming needs no model; a host that produces supplies the model (llama.cpp); the pack records the model digest it was produced with (`model.ref`), never the weights | medium |
| Q118 | **reference** the family pack by digest in the host manifest (`requires`), never embed; the seed builder may bundle them in one download | medium |

## 5. Try-outs

| Try-out | On | Check |
|---|---|---|
| double build | seed builder with fixed metadata | byte-identical sha256 of the `.tar.zst` |
| determinism under threads | zstd -T1 vs -T8 | same digest (zstd#2079) |
| tamper | flip one byte in a pack / manifest | verify fails before extraction |
| rollback | install rev n, then offer rev n−1 | floor refuses |
| offline | archive on disk, no network | installs; verify passes |

## 6. Sources

The Update Framework specification (theupdateframework.github.io, 2026-10-08); TUF roles docs
(2026-04-17); TUF security/attacks (2024-10-12); TAP 8 key rotation; MistTerm "An Auto-Updater That
Doesn't Trust Its Download Server" (2026-10-21, minisign + floor); irui-autoupdate docs; ORAS docs
(installation, verifying binaries, quickstart; v1.5.0 release 2026-12-16); cosign; GitHub Releases /
Homebrew tap practice (supabase CLI release ADR 2026-04-21; nesbitt.io "What Package Registries Could
Borrow from OCI" 2026-02-18; "Wheels, Bottles and Images" 2026-07-30); casync README; nix-casync
(archived); narinfo format (Nix manual); nix-sandwich delta; tarzan (random-access tar.zst) + Fuchsia
chunked archives; `arXiv:2609.16731` (price of random access, 2026-09); mise bootstrap remote
(2026-12-15); zstd determinism (zstd#2079); nbspec archives.rs; deterministic_release_packager.

## 7. Proposed protocol 35 changes

- §11 Q111–Q118 → the answers above as "answered (2-R89)"; §3 manifest gains `revision`, `pack`,
  `digest`, `requires`; §4 adds the 250 MB budget; §6 the transport (ssh + sh + tar; engine first).
