# JOB-DIGEST-RESULTS — U3: job digest, action cache, placement (T209 / ORD-205)

Date: 2027-01-01 · Record: D354 · Exit: `tests/JOB-DIGEST-EXIT.md` · Refs: 2-R102 §3.4
(REAPI: content-addressed inputs → action digest → result cache → worker placement), D0349 note
(the `jobs` domain is engine-side), `protocol.rs` (JOB_START/STATUS/CANCEL, MODEL_CAPS, CAPS).

> Reference note: the order's `2-R103 §2` is the auto-tuner section of the 2-R103 research report
> (process-model tuning), not jobs; the design used is 2-R102 §3.4, which names the action digest
> and the result cache explicitly.

## 1. The digest

`D = H(canonical work)` (`crates/codex-jobs/src/action.rs`):

```
canonical = {"args":[…sorted],"bundle":"b1:…","deterministic":true,
             "inputs":[…sorted],"toolchain":{"rustc":"1.101.0"}}
D          = "d1:" + BLAKE3(canonical)          job id = "j-" + the 12 hex after "d1:"
bundle     = "b1:" + the first 16 hex of BLAKE3(script text)
```

No node identity, no capability is in the canonical form: the same work on two nodes gives the
same `D` (and the same job id — the action-digest job id of 2-R102 §3.4), while the provenance
names the node that ran it (`local`, or the node id once `codex net init` ran). Args, inputs and
toolchain pins are sorted; the `deterministic` flag is part of the work (a deterministic result
is the one that is cached).

## 2. The surface

`codex jobs …` (new engine verb, `crates/codex-daemon/src/verbs/jobs.rs`; the front hands `jobs`
off to `codexd`, like `job`/`srv`):

| verb | does |
|---|---|
| `submit <script> [--arg …] [--input …] [--toolchain k=v …] [--need …] [--deterministic] [--reuse exact|class|any] [--no-cache] [--json]` | digest the work; reuse a cached result when the policy allows; else place, run and record |
| `status <id\|d1:…> [--json]` | the ledger record: state, digest, needs, capability class, **provenance** (node, capability, toolchain pins, time), result/error |
| `result <id\|d1:…> [--json]` | the result value (`{id, result}` with `--json`) |
| `cancel <id> [--json]` | cancel a running job; a done or failed job stays as it is |
| `cache list [--json]` / `cache clear [--json]` | the action cache: digest, capability class, node, time; clear returns the count |

The work runs on the local node through the script host (`codex_client::script::evaluate_source`
with the args, JSON output); the result is the JSON value it produced (`1 + 1` → `2`).

## 3. The action cache

`<state>/jobs/action-cache.json`: entries keyed `(D, capability_class)` → `{ digest,
capability_class, needs, result, provenance }`; `provenance = { node, capability, toolchain,
time }`. The **capability class** is the canonical need set (`arch:aarch64,cap:codex.jobs`, or
`default`). Reuse policies:

| policy | hits when |
|---|---|
| `exact` | the cached entry has the same capability class |
| `class` (default) | the same class, or the cached run's needs cover the requested ones |
| `any` | any entry for `D` |

Only a **deterministic** result is written to the cache (`--deterministic`); a re-dispatch with a
different need set can still hit under `class`/`any`. `--no-cache` skips the lookup and runs the
work (the result is still recorded and, when deterministic, cached).

## 4. Placement

Needs (`--need`, repeatable): `model:<id>` (the node's `MODEL_CAPS` lists it), `cap:<x>` (a
catalog descriptor id), `arch:<x>` (`arm64`/`aarch64` canonicalised). The candidates are the
**local node** (its arch, the catalog descriptors, its `MODEL_CAPS` models) and the **mounted
peers** from the roster (their `CAPS` descriptors and `MODEL_CAPS` models when the peer answers;
`RemoteBackend::peer_aliases` / `peer_client`). The scheduler picks the local node first, then
the peers by alias, and the chosen node is the provenance's `node`.

Refusals — all the typed `E_PLACEMENT` (validation code, message prefix):

- a **GPU** need (`gpu:<x>`, `cap:host.gpu`): recorded, never scheduled — owner: GPU out for v1;
- no node satisfies a need: `E_PLACEMENT: no node satisfies `<need>` (candidates: …)`;
- a malformed need: `E_PLACEMENT: `<raw>` is not a need (model:<id> | cap:<x> | arch:<x>)`;
- a peer is the only satisfying node: `E_PLACEMENT: `<alias>` is the node that satisfies … —
  remote dispatch is not wired in this build` (carried: `JOB_START` placement).

## 5. The result as a cell

The ledger (`<state>/jobs/ledger.json`, `Ledger`) holds every submitted job; `JobResolver` is
built `with_actions(store, action_root)` by the engine read path, so the `jobs` domain serves
`jobs.<id>` (the record) and its fields — `jobs.<id>.result`, `jobs.<id>.state`,
`jobs.<id>.digest`, `jobs.<id>.provenance`, `jobs.<id>.needs`, `jobs.<id>.capability_class`,
`jobs.<id>.cached`, … — beside the job definitions (`jobs.<name>` from `jobs.toml`). `codex get
jobs.<id>.result` prints the result; `codex tree jobs` lists the definitions and the submitted
jobs.

## 6. Scope notes

- The order named `crates/codex-netnode/src/**`, `crates/codex-jobs/**`,
  `crates/codex-client/**`, `crates/codex-cli/src/**`, `crates/codex-cli/tests/**`. Also touched,
  necessarily: `crates/codex-daemon/src/verbs/{jobs.rs,mod.rs,engine_read.rs}` (the moved verb
  seam — `jobs` is an engine verb) and `crates/codex-client/src/cli.rs` (the clap tree) plus the
  help registry and the root-page golden (`crates/codex-cli/src/help.rs`,
  `crates/codex-cli/tests/cli_help.rs`).

## Carried

- **Remote dispatch**: placement can choose a peer (its `CAPS`/`MODEL_CAPS` are consulted), but
  executing on it is not wired — the submit refuses with `E_PLACEMENT` when only a peer satisfies
  the needs (`JOB_START` placement is the next step).
- **`arch:` of a peer** is not known (no peer field carries it); a peer satisfies `model:`/`cap:`
  needs only.
- **Cancellation** is a state change on the ledger record; the local execution is synchronous, so
  a submitted job is already `done`/`failed` when `cancel` runs.
- **`srv/jobs`' IDL** (T208) is unchanged; `jobs` is not yet a `srv` method surface.
