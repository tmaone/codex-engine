# ORD-187 — T191: Convergence F — the platform seams (lease heartbeat, system upgrade, elevation install, SOPS interop, Linux keyring, audit fsync)

status: queued · milestone: convergence F (carried from T180, T176, T184, M9.1-B, config-secrets) · refs: `DAEMON-ARBITER-RESULTS.md` carried; `DAEMON-DOMAIN-RESULTS.md` carried; `M6-RESULTS.md` carried; `CONFIG-SECRETS-RESULTS.md` carried; `M9.1-B-RESULTS.md` carried; §18.2 (daemon), §19 (secrets), §17.4 (audit)

CLI paths: domain/surface arrangement (`codex daemon …`, `codex config …`, `codex trust …`,
`codex graph …`; surfaces `i/e/s/j/m`). Old spellings only as hidden aliases.

## Goal

Close the six platform seams the later milestones carried:

1. **Lease renewal heartbeat** (carried from T180: "a renewal heartbeat for runs longer than the
   TTL"): a holder whose run outlives the lease TTL renews through the arbiter
   (`renew` exists on the socket); a renewed lease keeps `blocked_by` away from other processes;
   an expired (not renewed) lease is still granted to the next caller; tested with a short TTL.
2. **`daemon upgrade --system`** (carried from T176: returns `E_UNSUPPORTED`): either implement it
   through the system-scope install path (stop the unit, replace the binary, restart, report the
   version) or record the decision with the reason — one of the two, not a silent gap.
3. **`codex-elevated` installation** (carried from M6: "documented, not automated"): the
   installation (the helper + its sudoers rule / setuid bit) runs through an explicit consented
   command (`codex trust elevated install|status|remove` or the existing trust verb), idempotent,
   never silent; the status reports whether the helper is installed and its mode; absent → typed
   error, not a panic.
4. **SOPS interop verified** (carried from config-secrets: "pure-Rust v3-shaped writer … interop
   unverified"): if a `sops` binary is available (install via brew in this window) verify our
   export decrypts with it, and a file sops wrote decrypts with us; else record precisely what
   was tried and why it could not be verified.
5. **Linux Secret Service keyring backend** (carried from config-secrets: macOS `security` + file
   seam only): a Linux backend behind the keyring seam (the `secret-service`/`zbus` crate or the
   `keyring` crate), compiled for `cfg(target_os = "linux")`, the file seam as fallback; a
   test that compiles on macOS and runs in the CI Linux leg; `E_KEYRING_LOCKED` typed.
6. **Audit fsync batching** (carried from M9.1-B: "RTT dominated by audit fsync ~10 ms per remote
   op"): the two audit appends per remote op are batched/group-committed (or fsync is deferred to
   the end of the request) so a remote op's RTT drops measurably; re-measure with the M9 bench
   harness and record the before/after in `benches/M9.md`.

## Scope (allowed paths)

`crates/codex-netnode/**`, `crates/codex-secrets/**`, `crates/codex-elevated/**`,
`crates/codex-cli/src/{daemon_cmd.rs, trust_cmd.rs, …}`, `crates/codex-cli/tests/**`,
`benches/M9.md`, `docs/implementation/plans/CONVERGENCE-F-RESULTS.md`, record `D0334`,
`tests/CONVERGENCE-F-EXIT.md`, `docs/implementation/plans/NEXT-STEPS.md`.

## Acceptance

1. A holder with a short TTL renews and keeps the lease past the TTL; an unrenewed lease expires
   and is granted to the next caller (test).
2. `daemon upgrade --system` either upgrades the system-scope install (test with the fixture
   unit) or the decision is recorded in D0334 with the reason.
3. `codex-elevated` install/status/remove works through the consented command (fixture), idempotent,
   typed error when absent.
4. SOPS interop: verified against the real `sops` (test or recorded check), or a recorded
   explanation of the gap.
5. Linux Secret Service backend compiles for Linux (CI leg) with the file fallback on macOS;
   `E_KEYRING_LOCKED` typed.
6. Audit fsync batching: `benches/M9.md` records the remote-op RTT before/after with host/commit.
7. `cargo fmt --check`, `clippy --workspace --all-targets -- -D warnings`, `cargo test
   --workspace --no-fail-fast` green; exit doc; record D0334; `## ACK` / `## RESULT`; commit +
   push `main`.

Executor: **development** session (sequential, `main`); persona per `AGENTS.md`.

## ACK

## RESULT
