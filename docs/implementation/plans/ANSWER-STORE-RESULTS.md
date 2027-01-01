# ANSWER-STORE-RESULTS — U3b: the answer store (T210 / ORD-206)

Date: 2027-01-01 · Record: D355 · Exit: `tests/ANSWER-STORE-EXIT.md` · Refs: 2-R102 (content-
addressed answers), ORD-205 (the digest `d1:`), 2-R101 §10.

## 1. The key

`crates/codex-models/src/answers.rs`:

```
key     = (kind, digest(normalised request), revision pins)
kinds   = model.infer | model.embed | model.rerank | judgment.capability | eval.result | job.result
normalise = sorted JSON keys, collapsed whitespace (trim, runs → one space), compact
digest  = BLAKE3 hex of the normalised request (64 hex)
key text = <kind>:<16 hex of the digest>[@<8 hex of the BLAKE3 of the sorted pins>]
file name = the key text with `:` and `@` written `-`
```

The pins are the revisions the answer was computed against (e.g. `model:coding`,
`runtime:codex-netnode 0.1.0-rc.1`; for a judgment the binary's version). The pins are sorted and
deduplicated; the pins digest is the first 8 hex of the BLAKE3 of the sorted pins joined by `\n`.

## 2. The entry

```
{ key, kind, digest, pins, answer,
  provenance { node, capability_class, runtime, model_hash, clock },
  determinism, confidence, state, hits, created, updated }
```

`state`: `computed` (the cache tier), `pinned` (the ledger) or `stale` (a stored entry whose
request was answered again under different pins, or a lookup result whose pins differ from the
request). `determinism`: `deterministic` (temperature 0 or absent), `seeded` (temperature > 0 with
a seed), `stochastic` (temperature > 0, no seed). `model_hash` is `m1:` + the first 16 hex of the
BLAKE3 of the model id (`-` for a judgment). `clock` is RFC 3339 UTC.

## 3. The tiers

| tier | where | behaviour |
|---|---|---|
| in-process LRU | the `AnswerStore` struct | 64 entries (`DEFAULT_CAPACITY`), touched on every hit |
| prunable cache | `<answers>/cache/<file>.json` | every computed answer; `codex answers prune` drops it |
| pinned ledger | `<answers>/pinned/<file>.json` + `ledger.json` | LFU promotion at `PROMOTE_HITS` = 3 uses; never evicted until unpinned; the snapshot file `ledger.json` lists the pinned keys with hits, states and times |

`<answers>` is `$CODEX_ANSWERS_DIR`, else `<codex home>/answers` (`~/.codex/answers`). Each CLI
call is a fresh process, so the ledger's survival across restarts is inherent: the pinned entries
and `ledger.json` are on disk, and a reopened store reads them back.

`share`: `share_snapshot()` exports `{name: "answers", kind: "answers", count, digest: "s1:…",
entries: [pinned…]}`; `share_publish()` writes it to `<answers>/share/answers.json`;
`share_import()` pins a peer's entries into the local ledger. The netnode op `ANSWER_SHARE`
(capability `answers.read`) serves the local snapshot; `codex answers share --from <alias>` fetches
a mounted peer's snapshot over it.

## 4. Consult-before-compute in the engine

`crates/codex-netnode/src/answers.rs` (the bridge; `*_with` variants take an explicit store for
the tests):

| call | request fields | pins | where it is consulted |
|---|---|---|---|
| `infer` | kind, model, prompt, max_tokens, schema, temperature, seed | `model:<id>`, `runtime:<codex-netnode version>` | the netnode `MODEL_INFER` reply (`model_execute`) and the local `codex net model infer` path |
| `embed` | kind, model, input | the same | `MODEL_EMBED` and `codex net model embed` |
| `rerank` | kind, model, query, documents | the same | `MODEL_RERANK` and `codex net model rerank` |
| `judge` | kind, binary, config | `runtime:<the binary's --version line>` | `codex answers judge` |

The reuse rule: a **stochastic** call (temperature > 0, no seed) reuses an answer only when the
answer is pinned; a **seeded** call is keyed normally (the seed is in the request); a
deterministic call reuses under the policy (`exact | class | any`, default `class`; the engine
calls use `class`). A netnode `MODEL_INFER`/`MODEL_EMBED`/`MODEL_RERANK` reply carries
`answer_reused` and `answer_key`; the CLI local path carries `answer: {key, reused, state, hits}`.

Under the default `class` policy the pins are not part of the match, so a request whose
revision moved (e.g. the binary's version changed, the runtime upgraded) reuses the older answer
and is reported `state: stale` — the caller sees that the revision differs. `exact` (the CLI
`--reuse exact`) is the strict form: only the full key text matches. A `store` of an answer with
new pins for the same request marks the older entry `stale` in place.

## 5. The capability judgment

`codex answers judge <binary> --config <file>` — config JSON: `min_version` (numeric dotted
compare against the first line of `<binary> --version`), `requires` (capability ids that must be
in the catalog's descriptors), `forbids` (ids that must not be). The answer is
`{binary, version, config, satisfied, reasons}` stored as a `judgment.capability` answer with its
provenance (`runtime` = the binary's version line, `capability_class` = `judgment.capability`).

## 6. The surface

`codex answers get|pin|unpin|list|prune|share|judge` (engine verb
`codex-daemon/src/verbs/answers.rs`):

| verb | does |
|---|---|
| `get <key> [--reuse exact\|class\|any] [--json]` | the best stored answer under the policy; **a use** (bumps the hits, may promote); text form prints the provenance |
| `pin <key>` / `unpin <key>` | move the entry between the pinned ledger and the cache tier (ledger snapshot rewritten) |
| `list [--json]` | the entries (cache + pinned) with state, hits, determinism, node; `--json` carries the root, count and pinned count |
| `prune [--json]` | drop the cache tier (the pinned ledger is kept); returns the count |
| `share [--json]` / `share --import <file>` / `share --from <alias>` | publish the pinned set, import a snapshot file, or fetch a peer's over `ANSWER_SHARE` |
| `judge <binary> --config <file> [--json]` | the capability judgment, stored with provenance |

Control FS: `crates/codex-vfs/src/graph.rs` adds the read-only `answers/` view at the volume root
— `answers/` lists the stored answers by file name, `answers/<file>` is the entry JSON; write,
create and truncate on it are `ReadOnly`.

## 7. Acceptance (ORD-206)

| # | criterion | evidence |
|---|---|---|
| 1 | a repeated identical request does not recompute | `codex-netnode/tests/answers.rs::a_repeated_infer_does_not_recompute` (`reused: true`, hits 2, one entry); CLI `answer_store.rs::a_repeated_request_is_reused_…` (`reused: true` on the second judge) |
| 2 | pin/unpin | CLI `pin_unpin_and_prune_keep_the_pinned_ledger`; unit `pin_and_unpin_move_the_entry_between_the_tiers` |
| 3 | LFU promotion + the pinned ledger survive a restart | unit `the_lfu_promotion_and_the_pinned_ledger_survive_a_restart`; CLI `the_lfu_promotion_and_the_pinned_ledger_survive_a_restart` (3 uses → `pinned`; `ledger.json` count 1; `prune` 0; the next judge reuses with hits 4) |
| 4 | a capability judgment is stored with provenance | CLI `a_repeated_request_is_reused_and_the_judgment_is_stored_with_provenance` (kind `judgment.capability`, provenance `{node: local, capability_class, runtime: fake-tool 1.2.3, model_hash: "-", clock}`); netnode `embed_and_rerank_consult_the_store_and_the_judgment_is_stored_with_provenance` |
| 5 | reuse policy exact/class/any respected | CLI `the_reuse_policy_is_respected` (exact needs the full key; class matches the kind+digest; any matches the kind; a stale entry after a pin change); unit `the_reuse_policy_and_the_stochastic_rule` |
| 6 | share round-trip | CLI `the_share_round_trips_into_another_home` (publish → `share/answers.json` → import into another home → pinned entry → the same judge reuses it); unit `the_share_snapshot_round_trips_into_another_store` |
| 7 | control FS `answers/<key>` read-only view | `codex-vfs/src/graph.rs::the_answers_view_lists_the_stored_answers_read_only` (readdir, read the entry JSON, write → `ReadOnly`, readdir of a file → `NotDir`) |
| 8 | fmt/clippy/tests green, exit doc, D0355, ACK/RESULT, commit + push | see `tests/ANSWER-STORE-EXIT.md` |

## 8. Scope notes and carried

- Touched beyond the order's list (necessary): `crates/codex-daemon/**` (the engine verb
  `answers`, the local model path of `net.rs`), `crates/codex-cli/src/{main.rs,help.rs}` + the
  root-page golden (the new `answers` domain), `crates/codex-models/src/lib.rs` + `Cargo.toml`
  (chrono for the clock).
- **Carried**: a streaming `MODEL_INFER` (`stream: true`) still computes outside the store (the
  `STREAM` frames are not keyed); `codex answers share --from <alias>` is wired to `ANSWER_SHARE`
  but not covered by a CLI test (it needs two live nodes — the file round-trip is covered);
  `eval.result` and `job.result` are defined kinds with no producer wired yet (T209's job results
  live in the action cache; an `eval.result` producer is not wired).
- The pins of a model answer are the model id and the runtime version; a model's weight hash is
  not in the pin (the stub runtime has no weights; a real runtime should pin its weight hash).
