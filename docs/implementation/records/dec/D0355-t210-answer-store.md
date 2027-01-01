---
id: "D355"
type: "dec"
title: "T210 (ORD-206) U3b — the answer store: key (kind, digest(normalised request), revision pins) with six kinds, entry {answer, provenance{node, capability_class, runtime, model_hash, clock}, determinism, confidence, state}, tiers LRU → cache → pinned ledger with LFU promotion at 3 uses and a ledger.json snapshot, consult-before-compute in the engine model calls and the capability judgment, the codex answers get|pin|unpin|list|prune|share|judge surface, the read-only answers/ control-FS view and the ANSWER_SHARE op"
status: "agreed"
defined_in: "2-R102 (content-addressed answers); ORD-205 (the d1: digest); 2-R101 §10"
reason: "ORD-206 (T210) delivered; tests/ANSWER-STORE-EXIT.md; results docs/implementation/plans/ANSWER-STORE-RESULTS.md"
refs: ["2-R102", "2-R101", "D0354"]
---

The implementation of ORD-206 / T210 (U3b).

1. **Key** (`crates/codex-models/src/answers.rs`): `(kind, digest(normalised request), pins)`,
   kinds `model.infer | model.embed | model.rerank | judgment.capability | eval.result |
   job.result`; the request is normalised (sorted keys, collapsed whitespace) and hashed with
   BLAKE3; the key text is `<kind>:<16 hex>[@<8 hex of the pins>]`.
2. **Entry**: `{answer, provenance {node, capability_class, runtime, model_hash, clock},
   determinism, confidence, state}` plus `hits`, `created`, `updated`; the states are `computed`,
   `pinned`, `stale`.
3. **Tiers**: an in-process LRU (64), the prunable cache `<answers>/cache/`, the pinned ledger
   `<answers>/pinned/` with the snapshot `ledger.json`; a cache entry is promoted to the ledger at
   `PROMOTE_HITS` = 3 uses; pinned entries are never evicted until unpinned.
4. **Consult-before-compute** (`crates/codex-netnode/src/answers.rs`): `infer`, `embed`, `rerank`
   (the netnode `MODEL_*` replies and the local `codex net model …` path) and `judge` (the
   capability judgment "does binary B satisfy config C") consult the store first; the reuse
   policy is `exact | class | any` (default `class`); a stochastic call (temperature > 0, no
   seed) reuses only a pinned answer; a seeded call is keyed with the seed.
5. **Surface**: `codex answers get|pin|unpin|list|prune|share|judge` (engine verb
   `codex-daemon/src/verbs/answers.rs`); `get` is a use (it bumps the hits and may promote);
   `share` publishes `<answers>/share/answers.json`, `--import <file>` imports a snapshot,
   `--from <alias>` fetches a mounted peer's over the netnode op `ANSWER_SHARE` (`answers.read`).
6. **Control FS**: the read-only `answers/` view in `crates/codex-vfs/src/graph.rs`
   (`answers/<file>` is the entry JSON; write/create/truncate are `ReadOnly`).
7. **Touched beyond the order's list (necessary)**: `crates/codex-daemon/**` (the verb seam and
   the local model path of `net.rs`), `crates/codex-cli/src/{main.rs,help.rs}` + the root-page
   golden (the `answers` domain), `crates/codex-models/src/lib.rs` + `Cargo.toml` (chrono).
8. **Carried**: a streaming `MODEL_INFER` still computes outside the store; `share --from <alias>`
   is wired but not CLI-tested (needs two live nodes); `eval.result`/`job.result` have no
   producer yet; a model answer pins the model id and runtime version, not a weight hash.
