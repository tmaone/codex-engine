# 2-R102 — Modern Plan-9-style transparency: resource namespaces, capability RPC, remote execution, distributed inference, and the cross-OS file view

**Date:** 2027-01-01 · **Status:** draft (owner review) · **Related:** 2-R100 (macOS transports),
2-R101 (process model), spec §37.2 (DRISL), §37.7 (remote filesystem access), §6.2–§6.3;
`crates/codex-netnode/src/protocol.rs` (the op vocabulary); D346 (§6.3 codex home)

**Research question.** Beyond what we already run — DRISL on the wire, iroh + libp2p under it,
`codex-vfs` with FUSE-T / `fuser` / NFS / 9P adapters, the net op vocabulary (GET/SET/TREE,
DISPATCH, EVAL, RUN_EXTERNAL, BUNDLE_PUT, JOB_*, MODEL_INFER/EMBED/RERANK, STREAM, SUBSCRIBE) —
what **modern** libraries, tools, protocols and frameworks exist to expose a node's resources
(CPU, files, graph state, services, models) transparently to another node, in the spirit of Plan 9's
"everything is a file" / per-process namespaces, across **Linux and Darwin** hosts? And which of
them are alive in 2026–27, not museum pieces?

## 1. Verdict

**Our architecture is the current best practice, and the 2026 evidence confirms it — the field has
come back round to "filesystem as the interface" and "content-addressed actions".** The pieces
worth adding are a **`srv` namespace** (services as files, the one Plan 9 idea we don't yet
expose), a **placement layer over the existing job ops**, and **borrowing the *shape* of REAPI
(content-addressed action → cache → worker) and of Cap'n Proto / OCapN capability handoff —
without adopting their wire**. Nothing surveyed is a reason to replace DRISL, iroh or `codex-vfs`.

For the cross-OS requirement the finding is sharp and matches our T197 bake-off: **NFSv4.1 is the
only kernel-native protocol present on both Linux and Darwin kernels**; 9P has a Linux kernel
client only (macOS can only reach it through a FUSE bridge), FUSE is user-space on both (different
implementations: FUSE-T / macFUSE on Darwin, fuse3 on Linux), virtio-fs is a VM-guest transport
(Linux guests only), FSKit is Darwin-only. Our `fuser`-based NFSv4.1 server is therefore the
"same mount, both kernels" path; 9P is the Linux convenience path; FUSE adapters are the
default per OS.

## 2. Method and yield

Fan-out on 2027-01-01. **Multi-provider research mode** (`web_search_plus`, mode `research`,
20 results per query): **12 queries**, each auto-routed across two providers — the headers named
`brave, exa` (6), `exa, tavily` (4), `brave, tavily` (2). Queries covered: 9P/Plan 9 modern
alternatives; Cap'n Proto vs gRPC; OCapN/CapTP; Bazel REAPI; WASI P2 / wasmCloud; distributed LLM
inference; iroh blobs/docs; NFS/9P/FUSE/SMB cross-platform; Varlink; remote-execution build
systems; "everything is a file" agents 2026; FUSE io_uring / FSKit status.

**Per-provider sweep** (one core query, `detail=links`, count 10) to check coverage: **brave 10,
exa 10, parallel 10, keenable 10, tavily 10**; **firecrawl 0 — "out of credits or quota", skipped
for an hour**. So five of six configured search providers answered; one failed on quota and is
recorded as a gap.

**Primary extraction** (`web_extract_plus`, 9 pages): universal-computer.com (c9), back9
README, DaoStream, nifeos decision 93, Pi Stack virtiofs/9p/NFS 2026, LWN "FUSE status and plans"
(2026-08-05), plus the passages the search tool carried for the others. Evidence classes: all
**published** (URL + date); no host probes were run, so no **measured** claim is made here.

## 3. Findings

### 3.1 The file view, per OS (what can actually mount what)

| Transport | Darwin | Linux | Kernel or user space | 2026 state |
|---|---|---|---|---|
| **FUSE-T** (1.2.9 installed here) | ✓ | — | user space; NFSv4 / SMB3 / FSKit backend | FSKit backend added 1.1.0 (Mar 2026); kext-less; non-commercial licence |
| **macFUSE 5.x FSKit backend** | ✓ (≤26) | — | user space (FSKit, XPC mount since 5.2.0, 2026-04-09) | `MFMount` API, sandboxable; 5.1.0 added "non-local volume" mounting on macOS 26 (distributed FS); our T197 row was blocked only by the extension toggle |
| **FSKit** (Apple native) | ✓ | — | user-space app extension | public API since macOS 15.4; `FSUnaryFileSystem`, `FSModule`; the entitlement is the cost |
| **FUSE (fuse3)** | — (FUSE-T/macFUSE) | ✓ | user space | very active: **FUSE-over-io_uring and passthrough merged for kernel 7.2**; io_uring zero-copy patches in flight; a clean-slate API (`fusex`) is being drafted (LWN 2026-08-05) |
| **NFSv4.1** | ✓ (`mount_nfs`) | ✓ (`mount -t nfs`) | kernel | the only **cross-OS kernel-native** protocol; NFSv4.2 adds server-side copy, sparse files |
| **9P2000.L** | ✗ (only via `9pfuse` = FUSE) | ✓ (`v9fs`) | kernel on Linux only | alive; virtio-9p in QEMU, WSL2, Docker Desktop; slow for metadata work |
| **virtio-fs** | ✗ (no macOS driver) | ✓ (guest kernel 5.4+) | shared-memory FUSE | the VM-local default in 2026 (DAX); irrelevant to a bare-metal mesh |
| **SMB3** | ✓ | ✓ | kernel | the Windows-compatible option; not our model |

Two 2026 sources say the same thing independently: a Pi Stack comparison (2026-11-18) — virtiofs
for local VM shares, NFS for anything across a network, 9P "only for compatibility"; and
`docs/mounting.md` of a 9P implementation (2026-09): "**Linux mounts 9P natively. macOS and
Windows cannot mount it at all**" — the workaround is a container that re-exports over SMB. Also
noted there: macOS gates network volumes **per application** (TCC), something our FUSE-T/NFS
mounts have to live with.

A useful precedent for our own decision: **nifeos decision 93** (2026-08-17) — "The filesystem
wire protocol is ours, and 9P is an adapter at the edge". It reaches our conclusion from the
other side: it declines to adopt 9P because its framing (size-prefixed byte stream, serialization)
is incompatible with its shared-page transport, and because 9P "has no per-fid rights" (base 9P;
9P2000.L adds xattrs and errno-shaped errors); the standard belongs where a foreign client is on
the end. Their record also names the interop they forgo (nothing can be mounted by v9fs today).

### 3.2 The 2026 revival: "filesystem as the agent interface"

The search surfaced a genuine current movement — several independent projects built in 2026 on the
same thesis, most of them citing Plan 9's per-process namespaces and 9P:

- **c9** (universal-computer.com, 2026): "There is no cluster. There is a filesystem." One
  namespace per user: `/machine/` for each machine, `cd` is join, `mkdir team` is a pool (signed
  directory; membership is the capability), **`run` is a file** (`run cmd=… cores=2` → job id,
  stream `stdout`, `wait`, `kill`), the workspace follows jobs, `runc` backend for OCI images.
  Transport: **9P over TLS 1.3 with Ed25519**, mDNS presence. Three parts: agent per machine,
  rendezvous registry, namespace. This is the closest thing to the owner's "expose cpu, files, srv
  transparently and dispatch a job among joined nodes" that exists as a designed system in 2026.
- **back9** (Dec 2026, MIT, Rust-era "Tektite"): Plan 9-style remote compute with one static
  sidecar over stdin/stdout (`back9-mux` + 9P2000.L): `fore` = remote CPU/GPU with your local
  `$PWD` served over 9P (tiered: kernel v9fs → `/dev/fuse` → zero-privilege), `wedge` = inject a
  Nix store closure into a pod/container, `hook`/`chip`/`slice` = `/net` borrow (egress,
  mounts, inbound), `fairway` = `/k8s` as a FUSE tree. Linux + `aarch64-darwin`.
- **AWCP** (arXiv 2602.20493, Feb 2026): "workspace delegation protocol" — everything-is-a-file
  inspired, control plane + pluggable transports; projects a workspace tree to a remote executor
  who runs its own tools on the shared files; MCP integration.
- **agent-fabric** (Stacklok draft, 2026): resource model from 9P, invocation/discovery shape
  from MCP, over HTTP/JSON, mountable through FUSE.
- **mcpfs** (OpenAI, mentioned in the typicalset post): MCP servers mounted over FUSE / virtio-fs
  as a read-only file tree with executable tool scripts.
- **agfs** (c4pt0r): every service (redis, sqs, s3, sql) unified as filesystem operations.
- **9share** (moebiusV): share a directory over 9P through ssh, one command each side.
- **dotfs** (progrium): sync/mount over 9P2000.L + a small extension.
- **9Frank** (moebiusV): proposed semantic superset of 9P dialects (capability negotiation, TLS
  1.3), design only (r2, 2026-09-16).
- **FS9** (c4pt0r): a Plan 9-inspired distributed FS in Rust; **DaoStream** (datom.world):
  critiques 9P's server-kept offsets/fids and proposes "everything is a log" with reader-owned
  cursors.
- An academic paper: "From 'Everything is a File' to 'Files Are All You Need'" (arXiv 2601.11672,
  Jan 2026) — tracing the Unix idea into agentic systems.

None of the small projects is a dependency candidate (experimental, tiny, or design-only), but
they validate the **srv + namespace + job-as-a-file** shape we are planning. c9 is the fullest
contemporary sketch of it; back9 the most complete "borrow remote CPU with local files over 9P".

### 3.3 Capability / service protocols (how "srv" is exposed, modern style)

- **Varlink** is now systemd's IPC of choice: JSON over `AF_UNIX` (NUL-delimited), self-describing
  IDL, `varlinkctl` introspect/call, **UAPI.20** spec (v0.1), HTTP transport binding; new systemd
  APIs are varlink-first, D-Bus is in maintenance (LWN, OSS EU 2026 talk; `sd-varlink`, systemd
  ≥ 242). Its virtue is exactly ours: broker-less, plain text, discoverable, fd-passing,
  per-connection socket activation. It is a local IPC idiom, not a remote resource layer — a model
  for *describing* `srv` entries, not a replacement for our RPC.
- **Cap'n Proto RPC**: capabilities as first-class values, promise pipelining, three-party
  handoff. 1.0 released 2023-07-28; production at Cloudflare (millions of messages/s). The
  three-party handoff (level 3) is still not landed in C++ (PR #2958 open, draft, Nov 2026) or
  the Go/OCaml implementations; the idea is what matters. Contrast with gRPC: no capabilities,
  no promise pipelining.
- **OCapN** (Spritely / Object Capability Network): CapTP spec draft, Goblins reference,
  third-party handoff via certificates, netlayers (Tor, I2P, libp2p, TCP+TLS); **still
  pre-standard** — the docs say "do not rely on the protocol being stable", and Goblins 0.18/0.19
  changed it incompatibly (2026). Design grounding only.
- **WASI Preview 2 / component model**: capabilities as resources/handles (stabilised Jan 2024),
  **WASI P3** async with streams/futures; **wasmCloud v2** (Mar 2026) — a lattice of hosts with
  components + capability providers, WASI P3 on by default (2.5, Jul 2026); Wasmtime 25+.
  Interesting for "send a function of ours to a peer and run it sandboxed"; our `codex-lang` +
  bundles already occupy that slot in the codex world.

### 3.4 Distributed execution (the "dispatch the job across joined nodes" scenario)

- **Bazel Remote Execution API v2 (REAPI)** is the de-facto standard for remote execution:
  content-addressed storage (CAS) keyed by SHA-256 digest, an **Action** identified by a digest of
  its encoding, an **ActionCache** keyed by the action digest, an `Execute` RPC; implementations:
  Buildbarn (Go), Buildfarm, Buildgrid, **NativeLink** (Rust; v1.0 GA 2026-03-23, v1.3.2
  2026-05-30; Nix-powered, one binary), BuildBuddy/EngFlow/Aspect (commercial). Shape worth
  borrowing: *inputs addressed by content → action digest → result cache → worker placement by
  size class and platform*. We already have blobs + `BUNDLE_PUT` + `JOB_*`; adding an
  **action-digest job id** would give idempotent re-dispatch and a result cache for free.
- **Nix remote builders** (`nix build --builders`, `nix copy --to ssh-ng://`): package sets
  shipped by closure, built on other nodes — the reference for "send package sets". The
  Nix+Bazel bridge exists (Tweag PoC).
- **distcc/icecream/sccache-dist**: per-compile offload — the smallest instance of the pattern.
- **Schedulers**: Nomad, Slurm, HTCondor, Ray, Dask, Temporal/Restate/Hatchet (durable
  execution), BOINC and the crypto compute markets (not our model).

### 3.5 Distributed inference (the ML scenario, measured claims from the 2026 literature)

The field splits by what you are short of: **capacity** (model does not fit one machine → split
it: tensor parallel within a box, pipeline parallel across) vs **throughput** (model fits → route
whole requests).

| tool | split | where it runs | notes (2026) |
|---|---|---|---|
| **vLLM** | TP/PP over Ray + NCCL | NVIDIA, datacenter | production-grade; 10GbE costs ~15–20 % vs NVLink |
| **llama.cpp RPC** (`ggml-rpc-server`) | layer split, row split | any (Metal, CUDA, CPU) | most portable; its README says **proof-of-concept, fragile and insecure — never on an open network**; manual endpoints |
| **exo** | layer + tensor, auto topology | Apple Silicon (MLX), cross-OS mix claimed | ~49k stars, v1.0.71 Apr 2026; Thunderbolt 5 RDMA on Macs is the enabler; Python overhead |
| **Petals** | layer shards over a public swarm (Hivemind/libp2p DHT) | internet volunteers | ~6 tok/s on 70B; prompts pass through others; **no commits since Sep 2024** |
| **MLX distributed** | ring all-reduce over MPI / Thunderbolt | Macs | Apple's own; the CLI to a 2–4 Mac cluster |

Network math from the 2026 guides: one token's activations (≈32 KB) ≈ 0.26 ms on 1GbE, 0.10 ms
on 2.5GbE, 0.01 ms on Thunderbolt 4 — **pipeline parallelism over a home LAN works; the network
is the bottleneck, not the bandwidth**. Our engine's `MODEL_INFER / MODEL_CAPS / STREAM + quotas`
is a **request-routing** layer today (whole request to a whole node that holds the model) — which
is the right and simple design for "dispatch an ML task to a node with GPU". True capacity
pooling (split one model across nodes) is a different, much heavier proposition and none of the
2026 tools makes it reliable on a heterogeneous mesh except exo on Macs; the recommendation is
to stay with request routing + `MODEL_CAPS` placement.

### 3.6 Content and state (graph state, package sets, blobs)

- **iroh-blobs** (BLAKE3-verified streaming, request/response ranges, `GetMany`, connection pool,
  content-addressed; 0.9x series, 1.0 planned), **iroh-docs** (CRDT key-value with a
  `Capability::Read(NamespaceId) | Write(NamespaceSecret)` enum — a capability model literally in
  the API), **iroh-gossip** (topic broadcast), `iroh-automerge` experimental; a DHT for iroh is
  being written (blog 2025-09). These are the tools we already sit on; they cover "send content,
  share a mutable doc, broadcast".
- **willow** (CRDT), **Automerge**, **Loro**, **yrs** — the multi-writer convergence choices if the
  graph needs CRDT semantics; our op-log + claims already give a linearisable story.

## 4. The synthesis — what to adopt, borrow, or refuse

| Layer | Our thing | 2026 landscape | Call |
|---|---|---|---|
| Wire | DRISL + net ops | REAPI / Varlink / Cap'n Proto / OCapN | **keep ours**; borrow REAPI's *action-digest* job identity; 9P/NFS/FUSE at the edge only (nifeos 93 does the same) |
| File view, Darwin | FUSE-T 1.2.9; macFUSE FSKit; fuser-nfs | FUSE-T FSKit backend (1.1.0); macFUSE 5.2 (XPC mount); **FSKit** native | FSKit stays the long-term primary; NFSv4.1 stays the cross-OS kernel path |
| File view, Linux | fuse3 adapter; 9P adapter | FUSE-over-io_uring + passthrough in kernel 7.2; fusex prototype | adopt io_uring FUSE when the kernel is common; 9P stays the kernel-native fallback |
| Cross-OS | — | NFS v4.1 (both kernels) the only one; 9P Linux-only kernel; virtiofs Linux guests only | **serve NFSv4.1 on Linux too** from the same server (`mount -t nfs -o vers=4.1`) — the "seamless" claim made true without FUSE |
| Service namespace | unix sockets in `/run/codex` | `/srv` in Plan 9; Varlink IDL; c9's `/`; AWCP | **add `srv`**: names → endpoints → grants, visible in the control FS (like `/srv`); describe entries with a Varlink-like IDL in our own docs, not their wire |
| Jobs | DISPATCH / JOB_START/STATUS/CANCEL, leases, audit | REAPI (digest-addressed action → cache → worker), c9 `run` as a file, Nomad/Ray | **add a scheduler policy** reading `MODEL_CAPS`/GPU capability and a **job digest**; results as cells |
| Compute across nodes | `RUN_EXTERNAL` / `EVAL` / bundles | back9 `fore`, c9 `run`, AWCP | already in vocabulary; expose as `codex srv cpu`-like (PTY + env + cwd + lease); AWCP is the same idea for agents |
| Content | shares/blobs (XChaCha), `BUNDLE_PUT/GET` | iroh-blobs/docs, Nix store closures | keep; borrow Nix closure copy for `codex pkg` |
| Model pooling | MODEL_INFER + caps + quotas (routing) | exo / llama.cpp RPC / vLLM (capacity) | stay with routing; capacity splitting is a separate order only if a model never fits one node |
| Capabilities | grants, shares, leases | Cap'n Proto (capabilities, 3PH), OCapN (pre-standard), WASI P2 resources | **borrow the idea** (hand a capability to a third peer) — no dependency |

## 5. Concrete proposals for codex (not dispatched)

1. **`srv` registry** (the one Plan 9 piece we lack): a directory of named services (endpoint,
   interface IDL, grants) served in the control FS like `/srv`; `codex srv list|describe`;
   modelled on Varlink's self-describing interface in form, on our JSON-RPC in wire.
2. **NFSv4.1 on Linux from the same `fuser-nfs` server** — a `codex mount --driver nfs` on Linux
   that relies on the kernel client, giving one protocol that works identically on Darwin and
   Linux without FUSE on either.
3. **Job digest + placement**: give jobs a content digest (`Action`-style: inputs + code + env),
   cache the `ActionResult` keyed by it (REAPI's ActionCache idea), place by `MODEL_CAPS`/GPU
   capability and lease; results returned as graph cells ("call by cell").
4. **Remote session ("cpu")**: a `codex srv cpu`-like surface — PTY + env + cwd over the mesh,
   the transcript an object in the graph (the back9 `fore` / c9 `run` shape).
5. **Cross-OS matrix doc**: one page — which transport works on which kernel; NFSv4.1 the only
   both-native; 9P Linux-only; FUSE per-OS; macOS TCC gates network volumes per app.
6. **Watch, don't adopt**: OCapN (pre-standard), WASI P3 / wasmCloud lattice (function-from-peer
   sandbox), FUSE io_uring (kernel 7.2), macFUSE FSKit / FSKit native (entitlement cost stands).

## 6. Confidence and what would change it

**Confidence: high** on the factual picture (multiple independent sources per item, dates 2026
mostly), **medium** on the recommendation to add `srv`/digest jobs before measuring demand (no
probe — this report ran no host experiments). What would change the advice: (a) a requirement
for **thousands** of nodes or untrusted volunteers → REAPI-scale scheduler / Ray / HTCondor, not
our mesh; (b) a need for one mount visible identically on a Linux and a Darwin box *at once* →
NFSv4.1 first, FUSE second (already proposed); (c) OCapN reaching a stable 1.0 with a Rust
implementation → reconsider capability handoff natively; (d) a hard requirement to run untrusted
functions from a peer → WASI P2/P3 + wasmCloud-style capability providers.

## 7. Sources (published; accessed 2027-01-01)

- 9P (protocol) — Wikipedia, 2026-11-29 — https://en.wikipedia.org/wiki/9P_(protocol)
- v9fs: Plan 9 Resource Sharing for Linux — kernel docs — https://docs.kernel.org/filesystems/9p.html
- Pi Stack, virtiofs vs 9p vs NFS in 2026 — 2026-11-18 — https://www.pistack.xyz/posts/2026-11-18-virtiofs-vs-9p-vs-nfs-vm-file-sharing/
- 9P mounting on macOS/Windows (9p-csharp) — 2026-09-11 — https://github.com/petar-stupar/9p-csharp/blob/main/docs/mounting.md
- LWN, FUSE status and plans — 2026-08-05 — https://lwn.net/Articles/1086336/
- nifeos decision 93 — 2026-08-17 — https://nifeos.org/decisions/93/
- c9 — one namespace, every machine — https://universal-computer.com/
- back9 — https://github.com/jpetrucciani/back9 (Dec 2026)
- AWCP — arXiv 2602.20493, 2026-02-24 — https://arxiv.org/abs/2602.20493
- agent-fabric-protocol draft — https://github.com/stacklok/mecatl/blob/main/docs/drafts/agent-fabric-protocol.md
- DaoStream — 2026-08-28 — https://datom.world/blog/plan9-9p-daostream.blog
- 9share — https://moebiusv.github.io/9share/ ; 9Frank — https://moebiusv.github.io/9Frank/9Frank-plan.html
- agfs — https://github.com/c4pt0r/agfs ; FS9 — https://github.com/c4pt0r/fs9 ; dotfs — https://github.com/progrium/dotfs
- Varlink — https://varlink.org/, UAPI.20 — https://uapi-group.org/specifications/specs/varlink/ ; LWN varlink+systemd 2026 — https://lwn.net/Articles/1107815
- Cap'n Proto RPC — https://capnproto.org/rpc ; 1.0 news 2023-07-28 — https://capnproto.org/news/ ; 3PH PR #2958 (2026-11-25)
- OCapN — https://ocapn.org/, CapTP draft — https://github.com/ocapn/ocapn , Spritely paper 2025-05-21
- WASI P2 capability — https://www.systemshardening.com/articles/wasm/wasi-preview-2-capabilities/ (2026-04-27); wasmCloud v2 — https://wasmcloud.com/blog/wasmcloud-v2-is-here/ (2026-03-23)
- REAPI — https://github.com/bazelbuild/remote-apis ; Buildbarn — https://buildbarn.dev/ ; NativeLink (v1.3.2, 2026-05-30) — https://sparkles-docs.pages.dev/research/monorepo-tooling/nativelink/
- Nix remote builders — https://github.com/Malix-Labs/Nix_Remote-Builders-Distributed ; Nix+Bazel PoC — https://github.com/tweag/nix-bazel-remote-execution-infra
- Distributed inference 2026 — https://localaimaster.com/blog/distributed-inference-local-ai ; nexlab survey 2026-09-20 — https://www.nexlab.net/articles/self-hosted-inference-orchestrators-compared-2026/ ; llama.cpp RPC README — https://github.com/ggml-org/llama.cpp/blob/master/tools/rpc/README.md
- iroh — https://docs.iroh.computer/protocols/blobs , /protocols/documents , https://www.iroh.computer/blog/iroh-blobs-0-95-new-features
- macFUSE 5.2.0 — https://macfuse.github.io/2026/04/09/macfuse-5.2.0.html ; 5.1.0 — https://macfuse.github.io/2025/10/30/macfuse-5.1.0.html ; FSKit on macOS 26 — https://sidemount.app/blog/fskit-macos-26
- "From Everything is a File to Files Are All You Need" — arXiv 2601.11672 (2026-01-16)

## 8. Gaps recorded by this fan-out

- **firecrawl** returned 0 (out of credits) on the per-provider sweep — five providers covered the
  query, one did not.
- No host measurement in this report (published evidence only); the numbers quoted (network per
  token, FUSE kernel versions, stars) are the sources' own and not re-measured here.
- Several 2026 artefacts are **design-only or single-author** (9Frank r0.2, DaoStream, AWCP,
  agent-fabric v0.1) and are cited as ideas, not as dependable tools.
