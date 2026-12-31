# ORD-176 — T180: The daemon arbiter — cross-process leases

status: queued · milestone: daemon domain (carried from convergence A: "the lease table is process-wide, not cross-process; cross-process leases — the daemon arbiter") · refs: convergence A `lease.rs` (`LEASE_TTL_SECS = 120`, fencing token, `E_BUSY`, `blocked_by`); §28.2 (leases); §18 (the daemon); ORD-172 (the daemon domain); deliverable `tests/DAEMON-ARBITER-EXIT.md`

CLI paths: from ORD-171 the CLI is domains + surfaces — use the new paths in all new code,
help text and tests (`codex graph …`, `codex act …`, `codex machine <packages|tools|devenv|containers|providers> …`,
`codex config …`, `codex net …`, `codex daemon …`, `codex trust …`; surfaces `i/e/s/j/m`). Old
spellings survive only as hidden compatibility aliases and must not appear in new text.

## Goal
Two CLI processes touching the same write set must serialize — the lease table moves from the
process to the daemon:

1. **Lease service on the daemon socket** (`CODEX_SOCKET`): acquire (keys, holder pid, TTL,
   fencing token), renew, release, live-list. The daemon keeps the table; a monotonic fencing
   token is issued across processes (persisted so restarts do not reuse tokens).
2. **`Engine::run` consults the arbiter** when the daemon answers: a collision returns
   `E_BUSY` with `blocked_by` naming the holder (pid/host) and the lease; expired leases are
   pruned; when the daemon is unreachable the process-local table (today's behaviour) is the
   fallback, recorded in the result (`lease: "local"`).
3. **`codex daemon status --json`** lists the live leases (keys, holder, age; no secret).
4. Works in the new daemon domain: `codex daemon run` serves it; no new top-level verbs.

## Scope (allowed paths)
`crates/codex-intent/**` (`lease.rs` client seam), `crates/codex-cli/src/` (`daemon_cmd.rs`, `contract_cmd.rs`, `intent_cmd.rs`), the daemon server (socket protocol in `crates/codex-contract/**` or wherever the arbiter lives) + `crates/codex-cli/tests/*` (new `daemon_arbiter.rs`), `docs/implementation/plans/DAEMON-ARBITER-RESULTS.md` (short), new record D0314, `tests/DAEMON-ARBITER-EXIT.md`, this order, `plans/NEXT-STEPS.md`. No `unsafe`; no `unwrap`/`expect` in library code; temp roots only; no real service manager in tests.

## Acceptance
1. Two child processes run `codex act run "<write intent>"` on the same write set against one
   temp daemon: the second gets `E_BUSY` + `blocked_by` naming the first's pid; after the first
   releases, the second proceeds.
2. Fencing tokens are monotonic across processes (persisted across a daemon restart); an expired
   lease is granted to the next caller.
3. Daemon unreachable → process-local fallback, recorded (`lease: "local"`); behaviour otherwise
   unchanged (existing convergence-A tests pass).
4. `codex daemon status --json` includes the live leases.
5. `cargo fmt --check`, `clippy --workspace --all-targets -- -D warnings`, `cargo test
   --workspace --no-fail-fast` green (prior suite unchanged); exit doc; record D0314;
   `## ACK` / `## RESULT`; commit + push `main`.

Executor: **development** session (sequential, `main`); persona per `AGENTS.md`.

## ACK

ACK — ORD-176 (T180) taken: lease table + daemon arbiter on `CODEX_SOCKET` (`crates/codex-intent/src/lease.rs`,
`crates/codex-cli/src/daemon_cmd.rs`: `lease.acquire|renew|release|list`, persisted `leases.json`),
engine consult + local fallback (`crates/codex-intent/src/{engine.rs, lib.rs}`), `daemon status --json`
leases (`service_cmd.rs`), `act report --json` lease source (`intent_cmd.rs`), new
`crates/codex-cli/tests/daemon_arbiter.rs`, `plans/DAEMON-ARBITER-RESULTS.md`, record D314,
`tests/DAEMON-ARBITER-EXIT.md`, NEXT-STEPS.

## RESULT

Delivered on `main`; `tests/DAEMON-ARBITER-EXIT.md`; `docs/implementation/plans/DAEMON-ARBITER-RESULTS.md`;
record D314; NEXT-STEPS entry added.

- **Arbiter** — `codex_intent::lease::LeaseTable` (leases + monotonic `next_token`, expired pruned
  on every op) owned by `daemon_cmd::Shared::arbiter`, persisted atomically to `<state>/leases.json`
  (loaded at start, `next_token` kept above every token on disk). Socket ops: `lease.acquire`
  (keys, holder, ttl_secs, pid → `{"ok":true,"lease":…}` with pid and the daemon's host, or
  `{"ok":false,"error":"E_BUSY","blocked":{…holder, pid, host, keys, lease}}`), `lease.renew`,
  `lease.release`, `lease.list`; the `status` reply carries `leases`.
- **Client seam** — `codex_intent::{LeaseSource, LeaseGrant, LeaseTable, acquire_plan_lease_arbitrated,
  release_lease_grant, renew_lease_grant, arbiter_socket_path}`: one JSON line on `CODEX_SOCKET`
  (else the §18.3 default), 2 s timeouts; unreachable daemon → process-local table fallback.
- **Engine** — `Engine::run_with` acquires through the arbiter; a collision is `E_BUSY` with
  `blocked_by` `"<holder> (pid N, <host>)"` when the daemon named the process (local blocks keep
  the bare holder id); `Record.lease_source = "daemon" | "local"`; dry-run records the source and
  releases at once; release/renew go through the granting arbiter. `LeaseInfo`/`LeaseBlock` gain
  optional `pid`/`host` (omitted when absent).
- **CLI** — `codex daemon status --json` includes `leases` (token, holder, keys, ttl_secs,
  acquired_at, expires_at, age_s, pid, host — no secret); text status adds `leases: N`;
  `codex act report --json` carries `"lease": "local"|"daemon"` and `blocked_by`. No new
  top-level verbs; `codex daemon run` serves the arbiter.
- Tests: `crates/codex-cli/tests/daemon_arbiter.rs` (3): two `codex act run` children serialize on
  the same write set (`E_BUSY` + `blocked_by` naming the first's pid), `daemon status --json`
  lists the live lease, the next caller proceeds after release with a higher token; fencing
  tokens monotonic across clients and a daemon restart, renew/list, expired lease granted to the
  next caller; unreachable daemon → local fallback recorded `lease: "local"`. Prior convergence-A
  lease tests unchanged and green.
- `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D warnings`
  clean; `cargo test --workspace --no-fail-fast` **1221 passed, 0 failed**; docs built.
- Carried: a lease renewal heartbeat for runs longer than the 120 s TTL (`renew_lease_grant` is
  the seam).

