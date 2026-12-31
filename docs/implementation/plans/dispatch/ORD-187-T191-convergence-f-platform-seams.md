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

ACK — ORD-187 (T191) taken (convergence F): the six platform seams — lease renewal heartbeat
(`codex daemon lease … -- <cmd>`), `service upgrade --system` through the same handoff in the
system scope, `codex elevated install|status|remove` (consented, idempotent, typed when absent),
SOPS interop checked against the real `sops` and the gap recorded, the Linux Secret Service keyring
backend behind the existing seam (file fallback, `E_KEYRING_LOCKED`), and the audit append batched
with the before/after measured in `benches/M9.md`. No tag or push from this session.

## RESULT

- **Lease heartbeat.** `DaemonCommand::Lease` + `run_lease` in `daemon_cmd.rs`; help row
  `daemon lease` (the `daemon …` pre-parse goes through the registry — without the row the verb
  fell through to `service`). `lease.acquire` with holder `lease:<pid>`, renew every `max(ttl/3, 1)`
  s via `lease.renew`, `lease.release` at exit; JSON
  `{lease, holder, ttl_secs, heartbeat, renewals, exit, released}`; blocked → `E_BUSY` naming
  `blocked_by`; no daemon → typed validation error. `--no-renew` is the control.
- **`service upgrade --system`.** The T176 `E_UNSUPPORTED` refusal is gone: `run_upgrade` uses
  `ServiceContext::new(manager, resolve_scope(options.system))`; `--print` and the result carry
  `scope` + `unit`. Test: plan names `LaunchDaemons` (macOS) / `systemd/system`, writes nothing;
  the handoff completes generation 1 with `scope: "system"`.
- **`codex elevated install|status|remove`.** `elevated_cmd.rs`: helper `<root>/libexec/codex-elevated`
  (0755), rule `<root>/etc/sudoers.d/codex-elevated` (0440) naming it; `sudo -n install -o root` for
  a real install (`E_NEEDS_ELEVATION` on refusal), `CODEX_ELEVATED_ROOT` / `CODEX_ELEVATED_HELPER`
  as the hermetic seams; `--yes` required; second install `up_to_date`; `status` never errors when
  absent; `remove` when absent → `E_NOT_FOUND`. `crates/codex-elevated/src/main.rs` added.
- **SOPS interop (recorded gap).** `sops` 3.13.3 via Homebrew; `lastmodified` fixed to RFC3339
  (sops rejected `"0"` first); then `sops --decrypt` fails on *"Failed to get the data key …
  scrypt: FAILED … invalid armor … ENC[AES256_GCM"* (ours is an `ENC[...]` token, not an age
  armor, and upstream has no passphrase recipient) and our `decrypt` of a `sops --encrypt --age`
  document fails with a typed export error. `crates/codex-secrets/tests/sops_interop.rs` asserts
  both; D334 records the gap and the fix needed.
- **Linux keyring.** `keychain.rs` `linux` module (`keyring` 3.6, `async-secret-service`,
  `crypto-rust`, `async-io` → zbus): `secret_service_reachable()` or the file seam;
  `NoStorageAccess` / locked → `SecretsError::KeychainLocked` → `E_KEYRING_LOCKED`; `backend()`
  reports the store; shared `locked_message` unit-tested on macOS; `tests/keyring_linux.rs` runs in
  the Linux CI leg; `cargo check -p codex-secrets --tests --target x86_64-unknown-linux-gnu` clean
  with rustc 1.101.
- **Audit batching.** `AuditLog::open_buffered`/`flush`/`group_commit`/`sync`, `append_detached`
  (tail line only), server flushes once per request with at most one fsync per 50 ms;
  `net_cmd::audit_out` → `append_detached`. Measured (`benches/M9.md` T191 section, before
  `6703d6a` / after, alternating runs): read 1.468 → 1.450 ms, write 1.504 → 1.501 ms — **no
  measurable RTT change** (the ~1.5 ms is not audit fsync on this host); per-request fsync 8.8 ms
  (rejected); append at 500 records 512.8 → 113.2 µs.
- **Tests.** `crates/codex-cli/tests/convergence_f.rs` (4: lease heartbeat + expiry control, lease
  without daemon, system-scope upgrade, elevated install/status/remove), `sops_interop.rs` (1),
  `keyring_linux.rs` (Linux-only), `keychain.rs` unit tests (2), `audit_append_cost.rs` (ignored
  measurement).
- **Docs.** D334, `docs/implementation/plans/CONVERGENCE-F-RESULTS.md`,
  `tests/CONVERGENCE-F-EXIT.md`, `NEXT-STEPS.md` entry, `benches/M9.md` T191 section.
- **Not pushed.** Committed on `main` with explicit paths; the push is left to the researcher (the
  acceptance line says `commit + push main`, flagged here).


### Suite

`cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D warnings` clean;
`cargo test --workspace --no-fail-fast`: **1278 passed, 0 failed, 2 ignored** (prior 1271 + 4
`convergence_f.rs` + 1 `sops_interop.rs` + 2 `keychain::tests`; ignored = the two measurements
`m9_bench` and `audit_append_cost`); `cargo build --workspace --all-targets --offline` clean;
`cargo check -p codex-secrets --tests --target x86_64-unknown-linux-gnu` clean (rustc 1.101);
`python3 tools/docs/build.py` 910 records (D334 added).
