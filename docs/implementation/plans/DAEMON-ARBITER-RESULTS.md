# Daemon arbiter — cross-process leases (T180 / ORD-176)

Short record; the acceptance table with evidence is `tests/DAEMON-ARBITER-EXIT.md`.

**What landed.**

1. **Lease table and arbiter service on the daemon socket** — `codex_intent::lease::LeaseTable`
   (leases + monotonic `next_token`; `acquire`, `renew`, `release`, `live`; expired leases pruned
   on every operation) is owned by the daemon (`daemon_cmd.rs`: `Shared::arbiter`, `ArbiterSlot`
   with the daemon's host label) and persisted to `leases.json` under the state root (atomic
   replace), so the fencing token survives a restart and is never reused. The socket gains four
   ops in `respond`: `lease.acquire` (keys, holder, ttl, pid → lease with pid/host, or
   `{"ok":false,"error":"E_BUSY","blocked":…}` naming the holder, its pid/host and the colliding
   keys), `lease.renew`, `lease.release`, `lease.list`; the `status` reply carries `leases`.
   `LeaseInfo` gains optional `pid`/`host` (skipped when absent — a local lease is byte-identical
   to before).
2. **`Engine::run` consults the arbiter** — `acquire_plan_lease_arbitrated` sends `lease.acquire`
   on `CODEX_SOCKET` (else the §18.3 default socket); a collision returns `E_BUSY` with
   `blocked_by` = `"<holder> (pid N, <host>)"` when the daemon named the holder's process (local
   blocks keep the bare holder id); when the daemon is unreachable the process-local table is the
   fallback and the grant is recorded `LeaseSource::Local`. `Record` gains
   `lease_source: Option<LeaseSource>` (`"daemon"` / `"local"`); `act report --json` carries
   `"lease": "local"|"daemon"` and `blocked_by`. Release and renew go through the arbiter that
   granted the lease (`release_lease_grant`, `renew_lease_grant`). Dry-run records the lease
   source and releases at once.
3. **`codex daemon status --json`** carries `"leases": [{token, holder, keys, ttl_secs,
   acquired_at, expires_at, age_s, pid, host}]`; the text status adds a `leases: N` line.
4. **New daemon domain only** — `codex daemon run` serves the arbiter; no new top-level verbs.

**Files.** `crates/codex-intent/src/lease.rs` (table, source, grant, socket client seam),
`crates/codex-intent/src/{lib.rs, engine.rs}` (record field, arbitrated acquire/release,
`blocked_by_label`), `crates/codex-cli/src/daemon_cmd.rs` (arbiter slot, persistence, four socket
ops, status `leases`), `crates/codex-cli/src/service_cmd.rs` (`status --json` leases, text line),
`crates/codex-cli/src/intent_cmd.rs` (report json `lease` / `blocked_by`),
`crates/codex-cli/tests/daemon_arbiter.rs` (3 tests).

**Tests.** `daemon_arbiter.rs`: two `codex act run` children on the same write set against one
temp daemon (the second `E_BUSY` + `blocked_by` naming the first's pid; after release the next
caller proceeds; `daemon status --json` lists the live lease); fencing tokens monotonic across
clients and across a daemon restart, expired leases granted to the next caller, renew extends,
renewing an expired token fails; unreachable daemon → local fallback recorded `lease: "local"`.
Prior suite unchanged (convergence A lease tests still green — the local table is the fallback).

**Carried / notes.** The arbiter is advisory: a client that cannot reach the daemon falls back to
its own table (the documented behaviour); the daemon is the single serialization point only when
it runs. `lease.release` on an expired token answers `released: false`, `ok: true`. No lease
renewal heartbeat is driven by the executor yet (a long run relies on the 120 s TTL;
`renew_lease_grant` is the seam).

**Sign-off (2026-12-31).** Verified by the researcher: fmt clean, clippy `-D warnings` clean,
`cargo test --workspace --no-fail-fast` **1221 passed / 0 failed** (1218 + 3 net), exit doc rows
1–6 PASS. Commit `f3b2de1`. Closed; next is ORD-177 (TUI wiring A).
