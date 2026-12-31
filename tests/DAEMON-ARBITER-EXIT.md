# Daemon arbiter — exit (T180 / ORD-176)

Cross-process leases: the lease table moves from the process to the daemon on `CODEX_SOCKET`.

## What was built

| # | Piece | Where |
|---|---|---|
| 1 | **Lease table** — `LeaseTable { leases, next_token }` with `acquire` / `renew` / `release` / `live` (expired pruned on every op); `LeaseInfo`/`LeaseBlock` gain optional `pid`/`host` (omitted when absent); `LeaseSource { Daemon, Local }`, `LeaseGrant`, `acquire_plan_lease_arbitrated`, `release_lease_grant`, `renew_lease_grant`, `arbiter_socket_path` (client seam, one JSON line per call, 2 s timeouts). | `crates/codex-intent/src/lease.rs`, `crates/codex-intent/src/lib.rs` |
| 2 | **Arbiter in the daemon** — `Shared::arbiter: Mutex<ArbiterSlot>` (table + host label); loaded from `<state>/leases.json` at start (expired pruned, `next_token` kept above every token on disk), persisted atomically after every mutation; socket ops `lease.acquire`, `lease.renew`, `lease.release`, `lease.list`; `status` reply carries `leases`; audit log `lease acquire/renew/release/blocked`. | `crates/codex-cli/src/daemon_cmd.rs` |
| 3 | **Engine** — `Engine::run_with` acquires through `acquire_plan_lease_arbitrated`; a daemon block is `E_BUSY` with `blocked_by` `"<holder> (pid N, <host>)"` (local blocks keep the bare holder id); `Record.lease_source: Option<LeaseSource>` records `"daemon"` / `"local"`; dry-run records the source and releases at once; release/renew go through the granting arbiter. | `crates/codex-intent/src/engine.rs` |
| 4 | **CLI** — `codex daemon status --json` carries `leases` (`token`, `holder`, `keys`, `ttl_secs`, `acquired_at`, `expires_at`, `age_s`, `pid`, `host` — no secret); text status adds `leases: N`; `codex act report --json` carries `"lease": "local"|"daemon"` and `blocked_by`. No new top-level verbs: `codex daemon run` serves the arbiter. | `crates/codex-cli/src/{daemon_cmd.rs, service_cmd.rs, intent_cmd.rs}` |
| 5 | **Docs** — `plans/DAEMON-ARBITER-RESULTS.md`, record D314, this doc, NEXT-STEPS, order ACK/RESULT. | `docs/implementation/…` |

## Acceptance

| # | Acceptance | Verdict | Evidence |
|---|---|---|---|
| 1 | Two child processes run `codex act run "<write intent>"` on the same write set against one temp daemon: the second gets `E_BUSY` + `blocked_by` naming the first's pid; after the first releases, the second proceeds | **PASS** | `daemon_arbiter.rs::two_processes_serialize_on_the_same_write_set_and_the_second_names_the_first_pid`: temp daemon; child 1 `codex act run "copy ~/src to ~/dst" --yes --json` holds the lease while its fake `cp` sleeps (marker `cp-started`); while held, `codex daemon status --json` lists one lease with the holder, `pid` = child 1's pid, a `write:…/dst` key, `age_s`, and only the documented fields; child 2 on the same write set fails with `E_BUSY` and `blocked_by` naming `pid <child 1 pid>` and the holder; child 1 exits (`lease_source: "daemon"`, `lease.pid` = its pid); child 3 then succeeds with a strictly higher fencing token. |
| 2 | Fencing tokens are monotonic across processes (persisted across a daemon restart); an expired lease is granted to the next caller | **PASS** | `daemon_arbiter.rs::fencing_tokens_are_monotonic_across_processes_and_a_restart_and_expired_leases_are_granted`: separate socket clients acquire (`pid`, `host` stamped), `lease.renew` extends the TTL and `lease.list` shows it, `lease.release` frees the key, the next acquire has a strictly higher token; a live lease blocks with the holder and its pid; the daemon is stopped (SIGTERM) and restarted on the same state root — the next token is still strictly higher (`leases.json`); a 1 s TTL lease expires and the next caller is granted it with a higher token; renewing the expired token answers `ok: false`. |
| 3 | Daemon unreachable → process-local fallback, recorded (`lease: "local"`); behaviour otherwise unchanged (existing convergence-A tests pass) | **PASS** | `daemon_arbiter.rs::daemon_unreachable_falls_back_to_the_process_local_table_and_records_local`: `CODEX_SOCKET` points at a non-existent socket; `codex act run "copy ~/src to ~/dst" --yes --json` succeeds, the record has `lease_source: "local"`, a token, no `pid`; `codex act report <id> --json` has `"lease": "local"`; the copy ran. Existing `crates/codex-intent/tests/convergence_a.rs` (lease table, `blocked_by` = holder) and `crates/codex-cli/tests/convergence_a.rs` pass unchanged. |
| 4 | `codex daemon status --json` includes the live leases | **PASS** | first test asserts `status --json` → `leases` array with the live lease (holder, pid, keys, age_s) while held; `DaemonStatus.leases` fed by the `status` op reply; text status adds `leases: N`. |
| 5 | `cargo fmt --check`, `clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace --no-fail-fast` green (prior suite unchanged); exit doc; record D0314; `## ACK` / `## RESULT`; commit + push `main` | **PASS** | `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo test --workspace --no-fail-fast` **1221 passed, 0 failed** (prior 1218 + 3 `daemon_arbiter.rs`); this doc; D314; `## RESULT`; commit on `main` (push left to the researcher). |

## Notes

- `leases.json` holds `{leases, next_token}`; a restart prunes expired leases and keeps
  `next_token` above every token on disk, so fencing tokens never repeat.
- `lease.acquire` without keys or holder is `E_VALIDATION`; `ttl_secs` defaults to
  `LEASE_TTL_SECS` (120) and is clamped to ≥ 1.
- The arbiter is advisory by design: a client that cannot reach the daemon falls back to its own
  process-local table (recorded `lease: "local"`), which is the pre-T180 behaviour.
- Release on an unknown/expired token answers `{"ok": true, "released": false}` (idempotent);
  renew on an unknown/expired token answers `{"ok": false, "error": "E_NOT_FOUND"}`.
- No renewal heartbeat is driven by the executor yet (a run longer than the TTL relies on
  `renew_lease_grant` being called by a future long-run path).
