---
id: "D314"
type: "dec"
title: "T180 (ORD-176) daemon arbiter — cross-process leases on the daemon socket (acquire/renew/release/list, persisted monotonic fencing token), Engine::run consults the arbiter with E_BUSY blocked_by pid/host and local fallback recorded lease: local, daemon status --json leases"
status: "agreed"
defined_in: "28.2 leases; 18 The daemon; 18.4 socket protocol"
reason: "ORD-176 (T180) delivered; tests/DAEMON-ARBITER-EXIT.md"
refs: ["28.2", "18.1", "18.4", "6.3", "24.6"]
---

ORD-176 delivered; `tests/DAEMON-ARBITER-EXIT.md`; `docs/implementation/plans/DAEMON-ARBITER-RESULTS.md`.

- **Arbiter in the daemon.** `codex_intent::lease::LeaseTable` (leases + monotonic `next_token`,
  expired leases pruned on every op) owned by `daemon_cmd::Shared::arbiter`, persisted atomically
  to `<state>/leases.json` so a restart never reuses a fencing token. Socket ops: `lease.acquire`
  (keys, holder, ttl_secs, pid → `{"ok":true,"lease":…}` stamped with pid and the daemon's host,
  or `{"ok":false,"error":"E_BUSY","blocked":{holder,token,keys,expires_at,pid,host,lease}}`),
  `lease.renew`, `lease.release`, `lease.list`; the `status` reply carries `leases`.
- **Client seam.** `codex_intent::lease::{LeaseSource, LeaseGrant, arbitrated acquire, release_lease_grant, renew_lease_grant}`
  speak the socket protocol over `CODEX_SOCKET` (else the §18.3 default); unreachable daemon →
  process-local table fallback. `Record.lease_source` records `"daemon"` or `"local"`.
- **Engine.** `Engine::run_with` acquires through the arbiter; a collision is `E_BUSY` with
  `blocked_by` naming the holder and `(pid N, host)` when the daemon named the process (a local
  block keeps the bare holder id); dry-run records the source and releases at once.
- **CLI.** `codex daemon status --json` includes `leases` (token, holder, keys, ttl_secs,
  acquired_at, expires_at, age_s, pid, host — no secret); text status adds `leases: N`;
  `codex act report --json` carries `"lease": "local"|"daemon"` and `blocked_by`.
- `LeaseInfo`/`LeaseBlock` gain optional `pid`/`host` (omitted when absent: local leases unchanged).
