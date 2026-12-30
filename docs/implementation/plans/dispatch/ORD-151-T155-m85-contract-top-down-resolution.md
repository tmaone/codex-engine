# ORD-151 — T155: M8.5 — Contract and top-down resolution

status: queued (dispatch when M6 is verified) · milestone: M8.5 · refs: Annex D M8.5 row;
R172–R185; spec §16.0–§16.9 (envelope §16.2, nodes §16.3, modes §16.5, arbitration §16.6,
jobs §16.7, result chain §16.8, errors §16.9), §14.0–§14.8 (grounding: §14.2 skeleton, §14.3
slot kinds, §14.4 constraints, §14.6 candidate index, §14.7 `net`), §27.3 (slots and resolvers),
§28.2 (leases); D281 (TUI slices of M8.5 follow M3/M3.5 — **the TUI ghost/popup UI is out of
this order**); deliverable `tests/M8.5-EXIT.md`

## Goal
The execution contract between frontends and the daemon, and top-down grounding: a contract
(envelope + nodes) that the daemon arbitrates with leases and executes into a result chain; a
slot resolver that turns a sentence into a chain skeleton with typed slots, constrains them, and
never picks silently; the `net.*` root-domain cells. CPU-only, no GPU, no extraction text.

## Scope (allowed paths)
`crates/codex-contract/**` (new: envelope, node kinds, contract states, executor, result chain,
arbitration/leases), `crates/codex-slots/**` (new: slot kinds, constraints, candidate index),
`crates/codex-net/**` (new: `net.*` cells) — or fold the three into `codex-contract` if the
crates prove too small (say so in the RESULT), `crates/codex-cli/src/{contract_cmd.rs,
slot_cmd.rs, net_cmd.rs?, cli.rs, main.rs}`, `crates/codex-ground` only if a cell seam needs it,
`crates/codex-cli/tests/*`, `tests/M8.5-EXIT.md`, `README.md`, this order, `plans/NEXT-STEPS.md`.
No `unsafe`; no `unwrap`/`expect` in library code; no literal secret-shaped strings; no network.

## What to build

### 1. Contract envelope and states (§16.2)
- Envelope fields: `id` (uuidv7), `idem_key`, `from` (`user:<uid>`, `agent:<id>`,
  `session:<id>`, `cron:<job>`, `tui:<client>`), `on_behalf_of`, `session`, `mode`
  (`dry-run` · `check` · `apply`), verbosity (`silent` · `report` · `verbose`), `priority`
  (`interactive` · `foreground` · `background` · `idle`), `deadline`, `wait` (`return` ·
  `stream` · `detach`), `nodes`, `postconditions`, `rollback` (`auto` · `manual` · `never`;
  strategy `reverse` · `snapshot` · `none`), `satisfiable`, `report` (`summary` · `evidence` ·
  `diffs` · `full`), `secrets` (handles only, `@secret:name` — never values), `annotations`.
- States as a typed ADT: `Skeleton` (unbound slots, cannot run), `Resolved` (all slots grounded,
  `satisfiable` evaluated; `dry-run` may be sent), `Anchored` (plan hash + graph epoch bound;
  the only form `mode: apply` accepts).

### 2. Node kinds (§16.3)
`cell` (read a cell path), `tool` (grounded binary + argv from its card), `expr` (our language),
`contract` (nested contract, `ref: plan:…`), `condition` (`if`/`then`/`else`), `iterate`
(`over`/`as`/`parallel` cap/`do`), `parallel` (`branches`/`join`), `sequence`, `wait`
(`until`/`max`), `assert` (`check`), `report` (`format`), `ask` (interactive only).
Shared attributes on every node: `id`, `when`, `timeout`, `retries` (+`backoff`), `on_fail`
(`next` · `stop` · `rollback` · `ask`), `depends_on`, `evidence`, `postcondition`, `undo`,
`silent`/`verbose` override, `label`.

### 3. Execution and result chain (§16.8)
- Execute a `Resolved`/`Anchored` contract: `cell` via the graph, `tool` via the host seam
  (typed refusal before spawn as in M2.5), `expr` via `codex-lang`, `condition`/`iterate`/
  `parallel`/`sequence`/`wait`/`assert`/`report` as specified, nested `contract` chains,
  `ask` only in interactive mode.
- Result tree with the same shape as the contract: per-node `state` (`ok` · `failed` ·
  `skipped` · `cancelled` · `deferred` · `uncertain` — ran but postcondition not evaluable,
  never retried blindly), `out`, `evidence` (bounded: counts, bytes, sample), `attempts`,
  `duration_ms`, `started`/`ended`, `error` (message + kind), `postcondition` results, `undo`
  handle, `exit`, `stdout`/`stderr` only when verbose; `child_chains`; `summary`; top-level
  `postconditions` results. `wait: stream` emits progress events keyed by node id.
- `mode: dry-run` runs no writes and returns the plan + preview; `check` validates only.

### 4. Arbitration (§16.6, §28.2)
- Priority classes with fairness across sessions; FIFO within class.
- **Leases** per write set (paths, cells, packages, containers) — token + TTL, renewed while
  running, released on end/expiry, monotonic `fencing_token`; targets lower to canonical keys
  (file dev+ino, pending file parent+name, canonical prefix, package manager, container,
  defaults domain); multi-key acquisition atomic in strict `Ord` order, all-or-nothing.
- Conflict → `queued (blocked by <id>)` with presentation fields `blocking_key`, `holder`
  (contract id + label), `lease_remaining`, `queue_position`; a higher-priority contract may
  preempt a queued lower one, never a running node (drain, don't kill).
- Dedupe on `idem_key` within a window (same sender → existing contract); optimistic
  re-validation — a queued dry-run is `stale` when the graph epoch moved (§15.5); cancellation
  cancels queued nodes at once and signals the running node; mid-write with `undo` rolls back.

### 5. Top-down grounding: slot resolver (§14.2–§14.6, §27.3)
- Sentence → chain skeleton with typed slots.
- Slot kinds: `enum`, `path`, `glob`, `type`, `date`, `filter`, `number`/`math`, `tool`,
  `lang`, `chain`, `condition`, `env`, `arg`/`switch`, `choice`; typed further by the op
  (`path<dir>`, `number<int>`); `inherit` (TERM/ENV/PATH, proxies, CC/PKG_CONFIG_PATH) resolved
  from the planes and unioned, marked `inherited`.
- Constraints: **specificity** per op; **deny sets** as data (`slot.deny.read`,
  `slot.deny.write` — `/bin`, `/usr/bin`, `/usr/sbin`, `/sbin`, `/etc`, …) — never offered,
  refusal says why; **uniqueness** over parse ∧ type ∧ safety ∧ domain with provenance ≠
  `inferred` and read-only effect → fills silently; zero → `unresolved` with closest candidates
  and why excluded; more than one → always shown with a counter (`2/5`), never a silent pick.
- Candidate index from the graph (fs, `ctx.history`, `type.*`, `capability.*@providers`,
  `pkg.*.catalog.*`, planes, tool cards): pure function of the graph, cached; ranked
  `match × provenance × context × capability fit`; never alphabetical-only; an inferred
  proposal is never the single accepted fill.
- Never rules (§14.8): never resolve a denied path, never fill from a catalogue without showing
  the ensure step, never pick silently between two, never treat grammar as a slot.

### 6. `net` root domain cells (§14.7)
- `net.iface.<dev>` (addr, addr6, mac, mtu, state), `net.link.<dev>` (rx, tx, errs),
  `net.route.default`, `net.routes`, `net.dns` (servers, search, resolver[]),
  `net.port.listen` (`{proto, addr, port, pid, proc}`), `net.conns`, `net.proc.<pid>`,
  `net.proxy`, `net.firewall`, `net.neigh`, `net.dhcp.lease`, `net.wifi` (SSID, quality),
  `net.host`, `net.addr.local`, `net.addr.public` (opt-in), `net.probe`, reconfig writes.
- Sources: macOS — `lsof` primary for listeners (netstat has no TCP table on 27.3), `airport -I`
  absent, `SPAirPortDataType` never on the prompt path; Linux — `ss`/`nmcli` text, `ip -j route`
  JSON with text fallback.
- Privileges declared per cell; **partial cells marked** — `net.port.listen` own sockets only
  unprivileged, the cell says `partial`; root-only cells refuse cleanly.

### 7. CLI surface
- `codex contract run|check|dry-run <file|-> [--json]` — read an envelope JSON, report the
  result chain or the refusal (`E_*`), show queue state (`blocked by`, `holder`,
  `lease_remaining`, `queue_position`).
- `codex contract status [--json]` — queue/leases (blocked contracts show holder + lease).
- `codex slot resolve <kind> <query> [--json]` — candidates with counter and provenance, or
  `unresolved` with reasons; `codex plan "<sentence>" [--json]` — skeleton with slots.
- `codex get net.*` / `codex tree net` — the cells through the existing `get`/`tree` path.

## Acceptance (Annex D M8.5, TUI slice deferred per D281)
1. a contract with nested conditional/iterate/parallel runs and returns the chain;
2. a blocked contract shows holder and lease;
3. an ambiguous slot shows 2/5 candidates — via CLI/JSON (the TUI ghost/popup and
   "Enter never accepts ghost" move with the TUI family after M3/M3.5);
4. `/usr/bin` is never offered (deny set, with the reason);
5. `net.port.listen` marked `partial` unprivileged;
6. `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
   `cargo test --workspace --no-fail-fast` green (prior suite unchanged); `tests/M8.5-EXIT.md`
   (tables + smoke); `## ACK` / `## RESULT`; commit + push `main`.

Executor: **development** session (sequential, `main`); persona per `AGENTS.md`.

## ACK

T155 acknowledged. Mode: Principal Rust Architect + Principal Database Architect. Scope: the
three new crates (`codex-contract`, `codex-slots`, `codex-net`), the CLI surfaces
(`contract_cmd`, `slot_cmd`, `cli.rs`, `main.rs`), tests, `tests/M8.5-EXIT.md`, `README.md`,
this order, one line in `plans/NEXT-STEPS.md`. Out of scope: the TUI ghost/popup slice (D281),
any network access, any write path beyond the contract executor's existing seams.

## RESULT

T155 landed (932 tests green, was 889; fmt + clippy clean; `tests/M8.5-EXIT.md`).

- `codex-contract` (2,097 lines, 8 files): envelope (§16.2) + states (`Skeleton`/`Resolved`/
  `Anchored`), node kinds (§16.3), executor + result chain (§16.8; `uncertain` when a
  postcondition is not evaluable), lease arbitration (§16.6/§28.2; priority classes, TTL,
  fencing token, `blocked_by` / `holder` / `lease_remaining` / `queue_position`, dedupe on
  `idem_key`, stale re-validation, cancellation).
- `codex-slots` (841 lines): slot kinds (§14.3), deny sets (`slot.deny.read`/`slot.deny.write`),
  ranking `match × provenance × context × capability fit` with the `2/5` counter, never-silent
  rules, `plan()` sentence → skeleton.
- `codex-net` (997 lines): the `net` domain resolver + parsers (macOS `lsof`/`ifconfig`/
  `netstat`/`scutil --dns`; Linux `ss`, `ip -j route` with text fallback, `/etc/resolv.conf`);
  `net.port.listen` `@status = partial` unprivileged; root-only cells null with reason.
- CLI: `codex contract run|check|dry-run|status`, `codex slot resolve`, `codex plan`;
  `NetResolver` mounted in the host graph.
- Serde fix: `LeaseKey` / `SlotValue` adjacently tagged (internally tagged newtype variants
  cannot serialize).
- Deferred per D281: TUI ghost/popup (R181 partial); carried: R178 (Nix installer/`writes[]`).
