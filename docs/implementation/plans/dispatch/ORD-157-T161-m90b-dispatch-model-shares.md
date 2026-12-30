# ORD-157 — T161: M9.0-B — The codex network: dispatch, model serving, shares

status: queued → dispatch after M9.0-A verified · milestone: M9.0 part B of three · refs: Annex D
M9.0 row; SR-14, SR-15 (§37); spec §37.5 (dispatch, namespace overlays, model capability),
§37.6 (shares — manifest, modes, visibility, BLAKE3 block list, conflicts, mirror role), §30.17
(model serving, `models.serve`), §8.7 (`run_external`, `write_cell`), §19.2 (grants), §19.6
(audit); follows ORD-156 (part A); deliverable `tests/M9.0-B-EXIT.md`

## Goal (part B)
Turn the part-A foundation into the working network: **dispatch** (`codex dispatch <peer>
<script|expr>` evaluated on the remote node, namespace overlays, `node.<alias>.*` forwarded
through the Host seam), the remaining op-protocol ops (`DISPATCH`, `EVAL`, `RUN_EXTERNAL`,
`PLAN`/`COMMIT`/`ROLLBACK`, `SUBSCRIBE`, `BLOB_*`, `BUNDLE_*`, `JOB_*`, `CANCEL`), **model
serving** (`MODEL_CAPS`/`MODEL_INFER`/`MODEL_EMBED`/`MODEL_RERANK`, `models.serve` grant), and
**`codex-share`** (manifests, blobs, BLAKE3 block delta, modes, conflicts, mirror role).

## Scope (allowed paths)
`crates/codex-netnode/**` (protocol ops, dispatch/eval bridge, model serving ops, share
manifest/blob store/block delta), a new `crates/codex-share/**` if it stands alone,
`crates/codex-cli/src/{net_cmd.rs, dispatch_cmd.rs?, cli.rs, main.rs}`,
`crates/codex-lang` / `crates/codex-graph` only where the Host seam needs the `node.<alias>.*`
forwarding, `crates/codex-cli/tests/*`, `README.md`, this order, `plans/NEXT-STEPS.md`,
`tests/M9.0-B-EXIT.md`. No `unsafe`; no `unwrap`/`expect` in library code; no literal
secret-shaped strings; loopback-only tests, two/three local daemons with temp state; no model
weights fetched (model serving uses a stub/fixture model or the documented local seam).

## What to build

### 1. Dispatch and namespace overlays (§37.5, R)
- `codex dispatch <peer> <script|expr>`: evaluates a codex program **on the remote node** (its
  CPU, its namespace, its gate): the remote binds the operation to its own addressable
  configuration (`pkg.docker`, `config."/etc/…"`, `proc.*`) and executes it, returning the
  value, logs and artifacts. Failures come back as `EvalValue::Error` with the remote code.
- **Composability**: a local script may reference `node.<alias>.*` addresses; the local
  evaluator forwards those reads/writes/executions to the remote through the same `Host` seam
  (`run_external`, `write_cell`), so `set node.titan.…` is a remote gate write with the caller
  as principal.
- **Namespace overlays**: a dispatch may carry the caller's namespace — "run on titan's CPU
  with my `seed`/`fn` mounted read-only" — so code and namespace compose per request.
- Protocol: `DISPATCH`, `EVAL`, `RUN_EXTERNAL`, `PLAN`, `COMMIT`, `ROLLBACK`, `SUBSCRIBE`,
  `JOB_START/STATUS/CANCEL`, `CANCEL` served; errors in the §17.3 envelope.

### 2. Model serving (§37.5, §30.17, SR-16)
- `models.serve` grant `{classes, max_concurrent, ctx_max, allow_remote_context}`; ops
  `MODEL_CAPS`, `MODEL_INFER`, `MODEL_EMBED`, `MODEL_RERANK`.
- `node.<alias>.llm.infer(model = "…", prompt = …)` — whole-request routing with streaming and
  quotas; the catalog advertises models, context and queue depth; prompts cross the trust
  boundary and are visible to the remote node (stated in the grant); **weights never travel**.
- A bound remote model (`models.coding.default = node.<alias>.models.coding`) answers a request
  over the network with audit on both sides. (A stub/fixture inference seam is acceptable where
  no local model exists; the transport, grant and audit paths are the point.)

### 3. `codex-share` (§37.6, SR-15)
- A **share** is a graph object: `share.<name>.kind` (`files` | `workspace`),
  `.mode` (`sync` | `upstream` | `downstream` | `read`), `.visibility` (`private` |
  `shared-with` | `common`), `.members`, `.mirrors`, `.path` (local root, never leaves the
  node), `.files.<relpath>` `{hash, size, mtime, kind, blocks: {size: 131072, hashes}}`,
  `.epoch`, `.history`, `.conflicts`, `.ignore[]`, `.versioning`.
- **Modes** (Syncthing's set): `upstream` publish local changes only (explicit `override`);
  `downstream` apply remote changes only; `sync` two-way; `read` view without a local copy.
- **Visibility**: capability distribution — the namespace write key goes to writing members,
  read-only members get the namespace id; **confidential shares encrypt entry payloads with a
  per-share key**, so a blob-storing node sees nothing.
- **Content**: BLAKE3 root; BLAKE3 verified streaming (content-defined extension field
  allowed); **block list** of 128 KiB blocks with BLAKE3 hashes so a receiver asks only for the
  blocks it lacks and verifies each against the root; deletes are signed tombstones;
  **conflicts are never silent** (`name.conflict-<node>-<epoch>` kept and recorded in
  `.conflicts`); versioning per-share; `introducer` shares reach introduced nodes.
- **Mirror role**: a member in `.mirrors` holds the full manifest and all blobs (read-only
  replica).
- Protocol ops: `BLOB_GET/PUT(cid)`, `BUNDLE_PUT/GET` (a bundle — dataset/tree — reaches a
  remote and runs there).

## Acceptance (part B — Annex D M9.0 rows that part B owns)
1. a dispatch edits the remote fish PATH (`codex dispatch <peer> …` → remote `config` write,
   audited both sides);
2. a bundle (dataset/tree) reaches a remote and runs there;
3. a share syncs two nodes with a conflict copy (`name.conflict-<node>-<epoch>`) and a masked
   secret (per-share key; a blob-only node sees nothing);
4. a bound remote model (`models.coding.default = node.<alias>.models.coding`) answers a
   request over the network with audit on both sides;
5. a mirror holds the full manifest and blobs and serves another member;
6. `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
   `cargo test --workspace --no-fail-fast` green (prior suite unchanged, 991 at M9.0-A);
   `tests/M9.0-B-EXIT.md`; `## ACK` / `## RESULT`; commit + push `main`.

Executor: **development** session (sequential, `main`); persona per `AGENTS.md`.

## ACK

T161 (M9.0-B, ORD-157) acknowledged — development session, sequential on `main`; persona:
Principal Rust Architect + Principal AI Architect.

- **Goal**: turn the part-A foundation into the working network — dispatch (`codex dispatch
  <peer|local> <script>`, namespace overlays, `node.<alias>.*` forwarding through the backend),
  the remaining op-protocol ops, model serving (`MODEL_CAPS/INFER/EMBED/RERANK`, `models.serve`),
  and `codex-share` (manifests, 128 KiB BLAKE3 block list, modes, conflicts, mirrors, per-share key).
- **In scope**: `crates/codex-netnode/**` (protocol ops, dispatch, model stub, share/bundle),
  `crates/codex-cli/src/{net_cmd.rs, cli.rs, main.rs}`, `crates/codex-cli/tests/*`,
  `tests/M9.0-B-EXIT.md`, `README.md`, this order, `plans/NEXT-STEPS.md`.
- **Out of scope**: iroh transport (still the loopback `Transport` seam), FUSE/FSKit mounts,
  workspace sets, libp2p federation (part C), model weights (the deterministic stub seam), any
  public network.

## RESULT

T161 landed. 8 new tests (1 `script` unit, 1 `model` unit, 5 `crates/codex-netnode/tests/share.rs`,
1 four-daemon `crates/codex-cli/tests/m90b.rs`); workspace **999 passed, 0 failed** (991 at M9.0-A).
fmt + clippy `-D warnings` clean.

### What landed

- `crates/codex-netnode/src/script.rs` — dispatch language (`get`/`set`/`append`/`run`/`bundle`,
  overlay reads, `DispatchResult`), unit-tested.
- `crates/codex-netnode/src/model.rs` — model catalog + deterministic stub `infer`/`embed`/`rerank`,
  unit-tested.
- `crates/codex-netnode/src/share.rs` — share model: `Share`, `FileEntry`, `Conflict`,
  `HistoryEntry`, `PendingFile`; 128 KiB blocks with `b3:` BLAKE3 ids; BLAKE3 root; keyed-BLAKE3
  `encrypt`/`decrypt`; manifest without the local path (key only for members); `conflict_copy`.
- `crates/codex-netnode/src/bundle.rs` — bundle `from_dir`/`store`/`load`/`run` (`sh <entry>` in the
  bundle dir).
- `crates/codex-netnode/src/server.rs` — serves DISPATCH/EVAL, RUN_EXTERNAL, PLAN/COMMIT/ROLLBACK,
  SUBSCRIBE, JOB_START/STATUS/CANCEL/CANCEL, BLOB_GET/PUT (pending assembly, hash + root verify),
  BUNDLE_PUT/GET, SHARE_GET/PUT (conflict copies, tombstones, block delta), MODEL_* with
  `models.serve` bounds, all gated + audited with the roster epoch.
- `protocol.rs` (31 implemented ops, `E_EXEC`/`E_NO_JOB`/`E_CANCELLED`, SHARE ops); `grants.rs`
  (`Grant` gains `classes`/`max_concurrent`/`ctx_max`/`allow_remote_context`, `models.serve`
  family); `state.rs` (`audit_out_path`).
- `client.rs` — the new ops; `backend.rs` — `node.<alias>.models.caps`, `write_value` strips the
  `config` domain.
- CLI: `codex dispatch <peer|local> <script> [--overlay k=v]`; `codex net peer`; `codex net model
  caps|infer`; `codex net share create|add-member|add-mirror|list|info|join|push|pull|stash|
  fetch-blob`; `codex net bundle put|get`; `codex net job start|status|cancel`; `net audit` verifies
  both chains (inbound `audit.jsonl` + outbound `audit-out.jsonl`) and merges them.
- `tests/M9.0-B-EXIT.md` (Table A acceptance 1–6, limits).

### Verification

- Acceptance 1–5 pass (Table A). Acceptance 6: `cargo fmt --all -- --check` clean; `cargo clippy
  --workspace --all-targets -- -D warnings` clean; `cargo test --workspace --no-fail-fast` → exit
  0, **999 passed, 0 failed** (991 prior + 8 new).

### Errors fixed on the way

- `Grant` initializers missing the new fields → `Grant::default()` derive + `..Grant::default()` in
  tests; CLI `net grant` passes the new flags.
- `NetCommand` sub-enums (`NetModelCommand`, `NetShareCommand`, `NetBundleCommand`,
  `NetJobCommand`) were not visible in `net_cmd.rs` → imported inside `run_net`.
- Dispatch CLI exited 0 on an in-result error → non-zero with `E_*` code; `run_denied` test fixed
  to expect failure.
- `node.<alias>.config.<path>` vs `net config <path>` key mismatch → `write_value` strips a leading
  `config` segment.
- Origin never stored its own blocks (`BLOB_GET` from a joiner failed with `E_NOT_FOUND`) →
  `seed_local_blobs` on create/push/pull, `Inner::store_blocks` for the conflict copy, conflict
  copies recorded as files so they propagate and are served.
- `net audit` reported `verified: false` when the daemon and the CLI interleaved one chain →
  inbound and outbound logs are split (`audit.jsonl` / `audit-out.jsonl`), `net audit` merges.
- clippy: `too_many_arguments` (allowed), `collapsible_if` (`let`-chain), unused `principal`,
  `unused mut` in the test, unused import `bundle`.

### Limits / carried items

Stated in `tests/M9.0-B-EXIT.md` ("Known limits"): loopback transport (iroh still a seam; HELLO
principal asserted, JOIN is the signed handshake); the dispatch language is a small statement
language (not the full codex grammar; overlay = caller-supplied read-only map); PLAN/COMMIT/
ROLLBACK stage config writes only; SUBSCRIBE is a snapshot poll; jobs run synchronously at start
(cancel flips state); model serving is the deterministic stub (class/ctx/context enforced,
concurrency not sampled); shares are `kind = files`, encryption is keyed-BLAKE3 keystream + tag
(not a standard AEAD), key delivered to members/roster members on SHARE_GET, tombstones are
manifest path entries under the session principal, conflict copies keep the receiver's losing
version as `<path>.conflict-<own-short>-<epoch>`, mirror = member joined with `--mirror`, no
`introducer` shares. Part C (T162) remains: FUSE/FSKit mounts, workspace sets, libp2p federation,
iroh, the full acceptance battery.
