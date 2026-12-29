# codex-engine-implementation-research — the implementation research roadmap from Specification v2.6 to a running system

**Status:** master roadmap for the materialisation of the Codex Engine specification (v2.6,
2026-12-22). **Notation:** this node is `20`; the intermediate work packages are `20-11`, `20-12`,
`20-13`, … . Each intermediate round is a self-contained package: research questions, detailed
component spec, implementation, tests, review — then the next round. The research agenda of this
roadmap (§6, `R-IMPL-1`…`R-IMPL-14`) is executed as implementation research; its per-item reports
are `2-R1`…`2-R14` under `docs/2-research/`, and the consolidated report is
`docs/2-research/2-10-implementation-research-report.md`.

---

## 1. Verdict

The specification is now buildable. Not because every line is implemented — nothing is — but
because the three things that usually derail a system of this kind are now decided: (1) the data
and write contract is explicit (a typed graph, a validated byte-exact write gate, a three-way
rollback); (2) the agent-facing layer is one typed execution IR (`Contract<S>`) with a resolver
between a model's suggestion and any argv; (3) the model layer is an engine-owned runtime with
soft memory tiers and a separate, inspectable learning subsystem (§30–§31). The remaining work is
engineering, measurement and calibration, not existential design.

The highest-risk items are now measurable rather than rhetorical: resident memory against the
soft tiers, constrained-decoding fidelity for our own `Contract` schema on 0.8B–4B local models,
and whether the learning stores produce a measurable lift without trust eroding. The roadmap
below puts each of those in its own round with an exit criterion.

## 2. What the specification now commits to (the scholarly reading)

The design is a **three-register system**:

1. **A deterministic kernel** — the graph (§7), the language (§8), the write gate (§24), the
   contract/scheduler (§16, §28). Its virtue is that it never needs a model: lexical + fuzzy
   resolution, explicit adapters, typed contracts. This is the part that makes the system
   trustworthy.
2. **A model runtime** — §30 — which the engine owns: content-addressed assets, our loaders,
   parameter registry, memory governor, grammar-constrained decoding. It is an *accelerator* of
   the kernel, never its replacement (the grammar/lexical path stands without it).
3. **A learning subsystem** — §31 — whose object is not model parameters but *decisions*:
   preferences, cases, procedural recipes and calibrated statistics distilled from the journal,
   with optional offline LoRA as the last, gated step. It is, in the literature's terms, a
   non-parametric deployment-time learning layer (CASCADE, 2026; MemToolAgent, 2026) with
   episodic/procedural memory (Memp, ACL Findings 2026; Skill-Pro, 2026) and explicit forgetting
   governance (Forgetful but Faithful, 2025; auditable personal memory, 2026).

The key architectural bet is the **seam between (1) and (2/3)**: a model may propose only typed
fragments (`IntentFrame`, `Contract<Skeleton>`, rankings over candidates), and the deterministic
kernel disposes — resolution, validation, confirmation, write gate, postcondition. This is what
makes local small models viable despite imperfect instruction-following: the engine supplies the
grammar, the schema, the evidence and the veto.

The scholarly framing: the system is a *grounded, reflexive machine* — it observes the machine
(graph), acts through a validated calculus (contracts), records itself (journal), and refines its
own priors from those records (learning). It is deliberately not an autonomous model-driven
agent: provenance, confidence and reversibility are first-class, which is the direction the 2026
agent-memory literature converges on (typed stores, provenance, deletion, audit).

## 3. The Rust architecture, concretely

### 3.1 Workspace

One Cargo workspace, edition 2024, MSRV tracked; one multicall binary `codex` plus the small
`codex-elevated` helper (§29.1). Crates follow the seams the spec already argues for:

```
codex-proto        values, cells, facets, epochs, Contract<S>, errors, IDs, units
codex-lang        tokenizer, parser, AST, evaluator (EvalBudget, streams)
codex-graph       resolvers, domains, mounts, scope poset, sys snapshot
codex-formats     adapters (TOML, JSON/YAML, env, shell, plist, systemd, nix…), validators
codex-write       sidecar locks, temp+rename commit, snapshot store, merge3, rollback (§24A)
codex-run         slot resolution, argv synthesis, child sandboxes, job-shim
codex-pkg         package managers, catalogues, seeds, describe
codex-ground      toolcards, help-probe sandbox, completions AST, grounding (§11)
codex-index       tantivy schema, vector segments, fusion, calibration (§25–§26)
codex-redact      the single SecretScrubber (§19.5)
codex-contract    Contract compiler, scheduler, ResourceCoordinator, leases, job states (§16, §28)
codex-journal     session records, state.db, hash chain, queries (§22)
codex-jobs        job records, adoption, status files
codex-ipc         frames, handles, subscriptions, UDS transport
codex-daemon      wiring, upgrade handoff, health, memory governor ownership
codex-models      AssetStore, Manifest, ModelRuntime (ort / llama.cpp), ParamRegistry (§30)
codex-learn       signals, learned stores, distillation, bandit, eval gates (§31)
codex-mcp         MCP bridge (`resolve children recall mutate exec …`, §17.2)
codex-tui         Ring 3 workspace (§21)
codex-cli         CLI/REPL, verbs, service shims
codex-elevated    allowlisted sudo helper only (§19.7)
```

**Dependency rule (from §6.1):** `codex-proto` depends on no crate of ours; `codex-lang` and
`codex-graph` on proto; `codex-write` on proto/formats; `codex-contract` on proto/write/graph;
`codex-daemon` may depend on all except UI; `codex-tui`/`codex-cli`/`codex-mcp` only on
`codex-ipc` + `codex-proto` (never on daemon internals). `codex-models` and `codex-learn` are
leaves of the domain layer (they depend on proto/index/journal but not on contract or daemon).

### 3.2 The invariants enforced in the type system

- **`Contract<S>` states are distinct types** (`Skeleton` has `SlotValue::Unbound`; `Resolved`
  cannot; `Anchored` carries `GraphAnchor`). Only `Anchored` implements `apply`. It is a
  compile-time barrier: the daemon cannot execute a skeleton.
- **`DataValue` vs `EvalValue`** (§7.1) — serialisable data never contains a closure or stream.
- **`ResourceKey` has a total order**; the lease table takes a `BTreeSet<ResourceKey>` and its
  `try_acquire_all` is the only public constructor of `LeaseSet`.
- **`Path` grants are `OwnedFd`-backed**; a `GrantedPath` cannot be constructed from a string
  (`openat2`/`openat` walks are the only constructors).
- **Epochs are generational** (`Epoch { t0, user }`), every cached answer carries one; a read
  cannot return data without an epoch check.
- **No model type in the kernel's dependencies** — `codex-ground` accepts an
  `Arc<dyn SlotScorer>`; the implementation may be deterministic, a learned reranker, or the
  LLM; a no-model build links without `ort`/`llama.cpp`.

### 3.3 Threads and IO

A `tokio` current-thread runtime per connection group is *not* the design; §29.4 already fixes
four planes: (a) 2–4 worker tokio runtime for UDS/IPC/timers; (b) bounded `rayon` CPU pool for
nucleo, embeddings, tree-sitter, blake3; (c) dedicated single-writer threads for sqlite WAL,
journal batching and per-file commit actors; (d) an ONNX/GGUF inference worker owned by
`codex-models`, with `intra_op` bounded to the tier. `mutate`/`contract.apply` hand work to a
detached actor and await a `oneshot` reply, so client cancellation never aborts a commit. Read hot
paths use `ArcSwap`/`DashMap`; IPC subscriber queues are bounded at 256 frames.

### 3.4 Error model

One `ErrorCode` enum in `codex-proto` (the §17.3 list + round-14 additions), a total mapping to
`ContractErrorClass`, `is_retryable()`, and a `#[non_exhaustive]` `Error` struct carrying
`{code, message, context: Map, cause: Box<dyn Error>}`. No `anyhow` in public crate APIs; `thiserror`
for domain errors; the CLI renders the human message and the JSON keeps the code. Every
`unwrap`/`expect` in daemon code is denied by clippy per crate except tests (`#![deny(clippy::unwrap_used)]`).

### 3.5 The first compile target

A round-trip slice that exercises the hardest contracts, not a toy: `codex-proto` → `codex-lang`
→ `codex-graph`/`codex-formats` → `codex-write` on a real TOML file, with snapshot + three-way
rollback + fuzz seeds, exercised through `codex` CLI. If that slice is honest, everything else is
elaboration.

## 4. Memory arithmetic for the soft tiers

The spec's tiers (§26.8, §30.6, Annex I.6) are targets; here is what they mean for the governor
before any measurement is done.

- **`slim` 400–700 MB**: embedder 32–162 MB + tokenizer/arena (~80–150 MB) + optional 0.8B Q4
  LLM weights ~0.45–0.55 GB + runtime arenas ~0.15–0.25 GB + KV cache at 4K ctx (a few tens of
  MB) + index pages (mapped, resident budget ~50–100 MB). Without the LLM this lands ~250–420 MB;
  with the slim LLM ~0.65–0.9 GB — which is why the tier is a *range* and the governor may keep
  the LLM off on a loaded machine.
- **`standard` 2.0–2.5 GB**: code embedder 162 MB + reranker lazy 80–150 MB + 0.8B/2B Q4 LLM
  (0.5–1.3 GB) + arenas 0.2–0.35 GB + index resident pages 150–250 MB + KV cache at 8K ctx
  (~0.1–0.25 GB). A 2B Q4 is at the top; the degrade step pulls it to 0.8B.
- **`max` 4–5 GB**: EmbeddingGemma-2 Q8 ~0.3 GB + bge-reranker-v2-m3-int8 0.57 GB +
  2B/4B Q4 (1.3–2.7 GB) or 0.8B + LoRA (0.5 + 0.05 GB) + arenas 0.3–0.45 GB + index 0.25–0.35 GB
  + KV cache at 16K ctx 0.2–0.5 GB. A 4B Q4 at 8K sits ~3.4–4.3 GB; the upper bound exists for it.
- "Soft" means the governor samples the resident set (`smaps_rollup`/`task_info`), compares to the
  target, and steps down in the fixed order; it never OOM-kills and never blocks the user. The base
  daemon without models stays under NFR5 (≤ 60 MB idle) — the tier is the *working set after
  models load*, not the idle process.

These are hypotheses, not measurements. Research task 1 below is to measure them on M-series and
x86_64 with our own assets before the defaults are frozen.

## 5. The intermediate rounds

The numbering follows the spec's rings (§6.1, Annex D). Each round ends with a review pass of
the kind that produced round 14.

### 20-11 — Workspace, contracts and the language core (Ring 1)
**Goal:** a compiling workspace with the type spine and a tested language evaluator.
**Deliverables:** Cargo workspace + CI (fmt, clippy deny-unwrap, cargo-deny licenses);
`codex-proto` (`DataValue`/`EvalValue`, `CellPath`, `Facet`, `Epoch`, `Contract<S>` skeleton,
`ErrorCode`, `PlanDigest`); `codex-lang` tokenizer/parser/AST/evaluator with `EvalBudget`, the
§8.2 grammar and grammar-vs-code corpus tests; `serde` round-trip property tests; a fuzz target
for the parser.
**Exit:** parser + evaluator pass the fixture corpus and INV11; a `Contract<Skeleton>` can be
serialised, parsed and validated but not applied (type-level test); `cargo miri` clean on core
data types.

### 20-12 — The write gate and file formats (Ring 1)
**Goal:** the commit contract is real on macOS and Linux.
**Deliverables:** `codex-formats` adapters for TOML, JSON/YAML, env, shell (fish/posix/bashrc),
plist and systemd units (validation W1–W7, parsers in-process, no `eval`); `codex-write` with
sidecar locks, O_EXCL temp, the Linux/macOS metadata ordering, snapshots (+clonefile fast path),
`merge3` rollback, `E_VERIFY` handling; fixture corpus; fuzz for truncation/torn tails.
**Exit:** INV4, INV5, INV14, INV15 pass; a crash-injection harness loses no committed bytes; a
three-way merge preserves a third-party hunk; benchmark on APFS/ext4.
**Research:** durability of `F_BARRIERFSYNC` vs `F_FULLFSYNC` on macOS 27 APFS; ext4/xfs clonefile
behaviour; lock behaviour on NFS/FUSE.

### 20-13 — Graph, planes, sys and the daemon skeleton (Ring 1)
**Goal:** live graph with resolvers, planes, `sys` and a working IPC daemon.
**Deliverables:** `codex-graph` resolvers for `env fs bin config shell pkg comp ctx fn jobs`,
scope poset, mounts; `sys` snapshot with async background init (Annex L sources) and cgroup
limits; watchers with parent-dir strategy; epochs; `codex-ipc` frames + subscriptions + stream
handles; `codex` CLI one-shot reads; `resolve`/`children`; `codex doctor`.
**Exit:** `resolve env.PATH` ≤ 25 ms one-shot, ≤ 80 ms cold daemon p50; a watched file change
invalidates exactly its cell and dependents; planted secret never appears in a read; `sys`
background init never blocks the socket.
**Research:** per-platform `sys` source cost and failure modes (macOS 27.3, Linux systemd vs
OpenRC); kqueue/FSEvents/inotify overflow; euid/peer token APIs on 27.x.

### 20-14 — Contracts, scheduler, leases and the job-shim (Ring 1)
**Goal:** `Contract<Anchored>` executes under the scheduler, with leases and the write gate.
**Deliverables:** `codex-contract` compiler (resolve → anchor → validate), scheduler with four
priorities, `ResourceCoordinator` (ordered atomic leases, fencing), job records + `codex job-shim`,
`state.db` migrations (expand/contract), `codex session` journal record v1.
**Exit:** scheduler virtual-clock stress passes INV13; no AB-BA under random graphs; job survives
daemon restart through the shim; `state.db` snapshot rolls back a failed upgrade; `mutate` never
deadlocks with `contract.apply`.

### 20-15 — Grounding: toolcards, help, seeds, catalogues (Ring 1→2)
**Goal:** the grounding layer with provenance.
**Deliverables:** toolcard JSONL schema + registry + parameters; sandboxed `--help` probe
(T0/T1, no net, 500 ms, denylist), static completion AST parser; man-page parser; seeds and
Nix-substrate import; `pkg.describe` fetch (opt-in); `codex-ground` verdict.
**Exit:** the `brew`/`rg`/`git`/`systemctl` cards pass the fixture corpus; a T2 binary is never
executed at index time; every option has provenance; dry-run provenance flagged.

### 20-16 — Recall, semantics and the evaluation set (Ring 2)
**Goal:** the hybrid retrieval stack and its evidence.
**Deliverables:** `codex-index` tantivy schema (code-aware tokens), vector store (immutable
segments + delta + int8 rescore), fusion, query analysis, calibrated `p_relevant` (fit from
held-out pairs), `codex recall`; build-time seed embeddings; a **250–500 query eval set** and a
per-kind frozen regression set; `codex eval`.
**Exit:** the gates of §J and Annex I.2/I.5 pass on the host; the calibration curve beats the
deterministic baseline; a re-embedding contract change is blue-green with rollback.
**Research:** the eval set construction (synthetic vs captured traces); chunk sizes on our card
corpus; calibration data requirements.

### 20-17 — Models and assets runtime (Ring 2)
**Goal:** §30 in code.
**Deliverables:** `codex-models` AssetStore (blobs/snapshots/manifests/assets.db), fetcher
(pinned, resumable, verified, licence-gated), `ModelRuntime` over `ort` (embed/rerank/classify)
and llama.cpp (GGUF, GBNF/LLGuidance), ParamRegistry, MemoryGovernor with tiers/degrade/metrics,
grammar cache, `codex models` verbs.
**Exit:** the three soft tiers measured on one M-series and one x86_64 host, resident report vs
target; `model.degraded` on a forced load; a 0.8B model decodes a valid `Contract<Skeleton>` for
our schema ≥ 99 % of 200 prompts; no network at runtime with `--offline`; no Python dependency.
**Research:** this is the biggest measurement round — RSS/KV math, grammar coverage, CPU tax,
0.8B vs 2B vs 4B structured-output accuracy, engine choice (`ort` RC, llama.cpp bindings,
mistral.rs).

### 20-18 — Intent and agent surface (Ring 2)
**Goal:** NL → `IntentFrame` → `Contract<Skeleton>` — with the model and without it.
**Deliverables:** `codex-ground` slot resolvers and ambiguity policy; IntentFrame/span
provenance; `codex-lang` plan builder; prompt templates and grammar for the LLM path;
deterministic fallback; MCP manifest (all 13 tools) and confirm-token; `codex intent`.
**Exit:** the 200-query NL eval: ≥ the agreed schema-valid rate on the LLM path, ≥ baseline on
the fallback, no command from a model reaches `exec` without resolver+confirmation; `codex ask`
works in TUI and CLI; a prompt-injection corpus turns nothing into a write.

### 20-19 — Learning subsystem and governance (Ring 2)
**Goal:** §31 in code, proved end to end on a small corpus.
**Deliverables:** `codex-learn` signals deriver, four stores (sqlite + tantivy), case/recipe
distillation, contextual bandit ranker, calibration, eval gate with counterfactual replay,
`codex learn show/export/forget`, deletion propagation + receipts, `learn.off`, `eng.metrics.learn`.
**Exit:** INV16/INV17; on a held-out set the learned ranker improves accept rate on at least one
task without regression elsewhere; a planted secret never enters a store; deleting a preference
removes it from cases/recipes/evals and yields a receipt; a recipe is demoted after two failures;
the store stays within NFR69.
**Research:** which signals predict acceptance; bandit exploration bounds that don't annoy users;
recipes vs templates; deletion propagation through embeddings; LoRA feasibility on 0.8B/2B.

### 20-20 — Workspace, packaging and upgrades (Ring 3)
**Goal:** the TUI and the release/upgrade reality.
**Deliverables:** `codex-tui` pane tree, relay + handover, micro-panes, bars, themes, motion,
sanitizer; `codex service` install/upgrade (launchd/systemd/OpenRC, `job-shim`, `state.db`
snapshot); `.app` bundle + TCC doctor; `codex self-update`; packaging for macOS/Linux.
**Exit:** NFR17–NFR35 budgets on the benchmark; a live upgrade with a running job loses nothing;
the PTY sanitizer corpus passes; install/upgrade/rollback on both OSes.

### 20-21+ — Hardening and the long tail
Fuzz and soak runs (write gate, parser, IPC), performance budgets, security review, the
`open-questions` burn-down, TUI test matrix, cross-platform CI. Every round's output is a review
pass of the kind that produced round 14, before the next ring.

## 6. Research agenda (fan-out deep research)

Each item is a concrete question with a decision it changes. They can run in parallel; none blocks
20-11.

| # | Question | Why / what it changes |
|---|---|---|
| R-IMPL-1 | **Tier RSS, measured**: 0.8B/2B/4B Q4 and the embedders on M-series + x86_64 (p90 across 5 min), weights+arenas+KV at 4K/8K/16K ctx; `smaps_rollup` vs `task_info` | freezes the `slim/standard/max` numbers and the default; tests the `max`-as-default question |
| R-IMPL-2 | **Grammar coverage**: compile the full `Contract` JSON Schema to GBNF/LLGuidance; coverage, compile time, CPU tax on 0.8B/2B; unsupported constructs | decides whether the LLM emits `Contract` directly or a smaller `IntentFrame` the engine lowers |
| R-IMPL-3 | **Engine choice**: `ort` 2.0 RC + CoreML EP vs CPU; llama.cpp bindings vs mistral.rs vs ONNX GenAI for 0.8B GGUF; binary size, cold load, determinism | D140 was provisional; pins versions and the trait shape |
| R-IMPL-4 | **Constrained decoding failure modes**: markdown fences, empty output, schema-valid-but-wrong values on our prompt; repair ladder success rate | settles the sampling policy and whether one re-ask is enough |
| R-IMPL-5 | **Eval-set construction**: how many queries, synthetic vs captured traces, inter-annotator agreement, contamination risk | the entire recall/language quality claim depends on it |
| R-IMPL-6 | **Learning lift**: does a case/recipe/bandit layer improve accept rate on the eval set over deterministic baselines, at what signal volume? | gates whether §31 ships on or as a research feature |
| R-IMPL-7 | **Deletion propagation**: enumerate every derived artifact (features, embeddings, recipes, adapters, shadow evals) and test end-to-end forget with receipts | D138/NFR68; GDPR direction |
| R-IMPL-8 | **Poisoning**: how untrusted tool output can be turned into a signal; minimum corroboration rule | §31.9 policy |
| R-IMPL-9 | **LoRA on-device**: 0.8B/2B, r16, 200–3k rows, mlx-lm/unsloth; adapter size, eval gain, deletion path | whether D139 ships as a feature or a research switch |
| R-IMPL-10 | **Write-gate durability** on APFS/ext4/xfs (F_BARRIERFSYNC/F_FULLFSYNC, clonefile, power-loss) and NFS/FUSE semantics | confirms §24.5; may change the opt-in flags |
| R-IMPL-11 | **Platform divergence audit** on macOS 27.3 and current Ubuntu/Alpine: peer token APIs, cgroup v2 scopes, kqueue, `defaults export` latency | the real fixture matrix |
| R-IMPL-12 | **Card/grounding corpus**: how many toolcards can be auto-built at 95 % field accuracy from man/help/completions; failure taxonomy | scope of 20-15 and the seed |
| R-IMPL-13 | **TUI relay corpus** for the sanitizer: adversarial ESC/OSC/Bidi samples; real TUI behaviour on SIGWINCH | §21.5/§19.1 acceptance |
| R-IMPL-14 | **Licence/distribution audit** of every asset candidate (Qwen3.5, Gemma 4, EmbeddingGemma-2, rerankers) + manifest signature policy | which assets can ship, and under what terms |

## 7. Risks and mitigations

| Risk | Likelihood | Mitigation |
|---|---|---|
| Local 0.8B model fails our schema/tool calls often enough to be useless | medium | grammar-constrained decoding + small `IntentFrame` schema + deterministic fallback; measure in 20-17 before committing; `max` can carry 2B/4B |
| Soft tiers are exceeded on 8 GB machines | medium | governor degrades; tier is config; `slim` alone is a valid product |
| Write gate hides a durability bug | low–medium | adversarial crash/fuzz harness in 20-12; three-way rollback + verify; real filesystem matrix |
| Learning stores are ignored or harmful | medium | eval gate + shadow + rollback; small stores; no silent promotion |
| Scope creep into a cloud assistant | — | §30.12/§31.12 non-goals; no egress by default; no shared training |
| Cross-platform drift (macOS vs Linux) | high | platform fixture matrix in CI; INV18 cross-platform table; per-platform feature gates |
| The spec drifts from the code | medium | every round's review updates spec + verification log; checksum the generated tables |

## 8. Definition of done for Ring 1 (the headless kernel)

A user can, on a clean macOS or Linux machine with no Python: install the binary, start the user
daemon, `codex resolve env.PATH`, `codex recall "the config that sets my prompt"`, `codex get
fs."~/.config/fish/config.fish"`, `codex set …` with validation, snapshot and undo, run a
multi-node contract with a lease and a postcondition, query the session journal, and have an agent
do the same over MCP — with the write gate holding under crashed commits, a third-party editor's
concurrent change preserved by rollback, and the tests of Annex J green.

## 9. Next atomic step

**20-11** starts the workspace and the type spine. Before writing code, freeze the *interface
contracts* in `codex-proto` (values, `Contract<S>`, `ResourceKey`, `ErrorCode`, `Epoch`,
`PlanDigest`) against §7.1, §8.2, §16.2–§16.3, §17.3 and §30.2, because everything else compiles
against them. Then build the round-trip slice: parse a TOML file, mutate one cell in memory,
commit it through `codex-write` with a snapshot, roll it back with `merge3`, and prove it on the
fixture corpus. That slice is the minimum proof that the architecture is real.

## 10. Closing note — the research step is concluded (round 16, v3.0)

The agenda `R-IMPL-1`…`R-IMPL-14` is answered and the blocked probes were reopened and closed
(`docs/2-research/data/closeout/P1`…`P8`). The consolidated record is
`docs/2-research/2-10-implementation-research-report.md` (§1–§18 the round, §19 the close-out), the
per-item reports are `2-R1`…`2-R14`, and the claims are `IR-V1`…`IR-V35` in
`2-research/verification-log.md`. Everything is folded into **spec v3.0** — body amendments plus
**Annex O** — with D141–D146, R247–R252, NFR70–NFR73.

**Exit criteria restated by the evidence** (the round's §17.3 changes, kept):

- **20-17**: the gate is met at 0.8B **iff** the grammar bounds the worst-case document below
  `max_tokens` — 200/200 schema-valid ∧ non-empty with 0 truncation on the bounded compact
  IntentFrame (P8); value accuracy is reported separately (20 % exact at 0.8B, 42 % at 4B).
- **20-17 cold load**: sub-second on Metal (0.64–0.81 s), 1.37–1.45 s CPU-only; the first-run
  Metal pipeline compile (~10 s) is warmed by `doctor`/`ensure`.
- **20-19**: LoRA n=200 is 21 → 180/200 exact with no field regression and the GGUF round-trip
  works on unmerged-name bases; D139's remaining gate is the retrieval comparator, counterfactual
  replay, 2B and a held-out template.
- **20-13 / write gate**: Linux cells measured (ext4/xfs fsync, no `FICLONE` on ext4, no
  `RWF_ATOMIC`, NFS `flock` behaves locally, `dm-flakey` crash results, inotify semantics,
  `SO_PEERPIDFD` ≥ 6.5 with a musl caveat); refuse network/FUSE mounts by mount type.

Still unmeasured: x86_64 hardware, power-loss durability, semantic adequacy on real traffic.
The next step stands as §9: **20-11** opens the workspace and the type spine.
