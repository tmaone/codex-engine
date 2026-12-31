# Convergence F — the platform seams (T191 / ORD-187)

**Status:** closed · **Order:** ORD-187 (T191) · **Record:** D334 · **Exit:**
`tests/CONVERGENCE-F-EXIT.md` · **Measured:** `benches/M9.md` (T191 section)

## What landed

| Seam | Where | What it does |
|---|---|---|
| 1 · lease renewal heartbeat | `crates/codex-cli/src/daemon_cmd.rs` (`DaemonCommand::Lease`, `run_lease`), `cli.rs`, `help.rs` (`daemon lease`) | `codex daemon lease --key <k> [--ttl <s>] [--no-renew] -- <cmd>`: acquires through the arbiter socket (`lease.acquire`, holder `lease:<pid>`), runs the command, renews every `max(ttl/3, 1)` s on a background thread (`lease.renew`), releases at exit (`lease.release`); JSON `{lease, holder, ttl_secs, heartbeat, renewals, exit, released}`; a blocked acquire is `E_BUSY` naming `blocked_by`; no daemon → typed validation error |
| 2 · system-scope upgrade | `crates/codex-cli/src/service_cmd.rs` (`run_upgrade`, `upgrade_print`) | the T176 `E_UNSUPPORTED` refusal is lifted: `ServiceContext::new(manager, resolve_scope(options.system))` — the same drain → spawn → verify → commit in the system scope (unit runs as the installing user; socket and state are shared); result and `--print` JSON carry `scope` and `unit` |
| 3 · `codex-elevated` installation | `crates/codex-cli/src/elevated_cmd.rs` (`run_elevated_install/status/remove`, `elevated_status_value`), `cli.rs` (`ElevatedCommand::Install|Status|Remove`), `crates/codex-elevated/src/main.rs` | helper at `<root>/libexec/codex-elevated` (0755), sudoers rule at `<root>/etc/sudoers.d/codex-elevated` (0440) naming that path; real root install via `sudo -n install -o root -g wheel|root -m …` (refusal without sudo → `E_NEEDS_ELEVATION` with the commands); `CODEX_ELEVATED_ROOT` hermetic seam; `--yes` consent required; idempotent (second install: `up_to_date`, empty `changed`/`commands`); `status` never errors when absent; `remove` when nothing is installed → `E_NOT_FOUND` |
| 4 · SOPS interop | `crates/codex-secrets/src/sops.rs` (RFC3339 `lastmodified`), `crates/codex-secrets/tests/sops_interop.rs` | verified against the real `sops` 3.13.3 (installed with Homebrew): **interop is absent** and the test asserts it — `sops --decrypt` of our export fails ("Failed to get the data key … scrypt: FAILED … invalid armor: invalid first line: ENC[AES256_GCM…"), and our `decrypt` of a `sops --encrypt --age` document fails with a typed error (`bad SOPS age stanza`); the gap and its fix are recorded in D334 |
| 5 · Linux Secret Service keyring | `crates/codex-secrets/src/keychain.rs` (`linux` module, `backend()`, `locked_message`), `crates/codex-secrets/Cargo.toml` (cfg-linux `keyring` 3.6 `async-secret-service`/`crypto-rust`/`async-io`), `tests/keyring_linux.rs` | Secret Service through zbus (no libdbus); no session bus / no service → the file seam fallback; locked collection or `NoStorageAccess` → `SecretsError::KeychainLocked` → `E_KEYRING_LOCKED`; `backend()` names the store; compiled for `x86_64-unknown-linux-gnu` (rustc 1.101) and natively on macOS; the Linux test runs on the CI Linux leg |
| 6 · audit batching | `crates/codex-netnode/src/grants.rs` (`AuditLog::open_buffered/flush/group_commit/sync`, `append_detached`, `last_record`), `crates/codex-netnode/src/server.rs` (one `group_commit` per request), `crates/codex-cli/src/net_cmd.rs` (`audit_out` → `append_detached`), `crates/codex-netnode/tests/audit_append_cost.rs`, `benches/M9.md` | client append O(1) (tail line only: 113 µs vs 513 µs at 500 records); server buffers a request's records into one write with at most one fsync per 50 ms window; **RTT unchanged within noise** (read 1.468 → 1.450 ms, write 1.504 → 1.501 ms); a per-request fsync variant measured 8.8 ms and rejected |
| Tests | `crates/codex-cli/tests/convergence_f.rs` (4), `crates/codex-secrets/tests/sops_interop.rs` (1), `crates/codex-secrets/tests/keyring_linux.rs` (linux-only), `crates/codex-secrets/src/keychain.rs` unit tests (2), `crates/codex-netnode/tests/audit_append_cost.rs` (ignored: a measurement) | lease heartbeat + expiry control, system-scope upgrade, elevated install/status/remove, the sops check, the Linux backend contract, the lock-message rule, the append-cost measurement |

## Measurements (`benches/M9.md`, T191 section)

- **Before/after RTT**, two binaries run alternately three times each (host load 11–54, a
  co-running `llama-server` at ~400 % CPU): remote read 1.468 → 1.450 ms median, remote write
  1.504 → 1.501 ms, dispatch 1.443 → 1.448 ms. **No measurable change** — the loopback RTT on
  this host is not audit-bound, which corrects the M9.1-B note in `benches/M9.md`.
- **Per-request fsync costs ~7 ms**: the fsync-per-request variant measured read RTT 8.8 ms median
  (n=200) → the 50 ms group-commit window keeps durability bounded without paying it per op.
- **Append cost at 500 records** (`--release`): `AuditLog::open`+`append` 512.8 µs (O(records))
  vs `append_detached` 113.2 µs (O(1)); the reopened 700-record chain verifies.

## Decisions

- **Lease heartbeat is a holder-side command, not engine-internal.** `codex daemon lease -- <cmd>`
  is the placement that arbitrates across processes; a lease renewed inside the engine's own run
  would be invisible to other processes. `--no-renew` is the control for the expiry test.
- **`--system` upgrade was implemented rather than deferred** — the handoff is scope-independent
  once the unit runs as the installing user; the `E_UNSUPPORTED` refusal had no remaining reason.
- **Elevation install is one layout (sudoers), not setuid.** The helper and the rule are placed
  root-owned through `sudo -n install`; the sudoers rule names the exact installed helper path.
- **SOPS interop recorded as absent, not approximated** — a SOPS-*shaped* format round-tripping
  with its own `decrypt` is what exists; real interop needs an age x25519 recipient and upstream's
  stanza/mac/AAD shapes. `sops` 3.13.3 was installed and the exact failures captured.
- **Linux keyring uses zbus (`async-secret-service`, `crypto-rust`, `async-io`)**, not
  `sync-secret-service`: no libdbus system dependency to break the CI leg.
- **50 ms group-commit window** for the audit fsync: durable within 50 ms, no per-op fsync; the
  pre-T191 path did no fsync, so this is strictly more durable at the same measured RTT.

## Verification

- `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D warnings`
  clean.
- `cargo test --workspace --no-fail-fast`: counts in `tests/CONVERGENCE-F-EXIT.md`.
- `cargo check -p codex-secrets --tests --target x86_64-unknown-linux-gnu` (rustc 1.101):
  clean.
- `cargo test -p codex-cli --test m9_bench --release -- --ignored --nocapture` (before/after) and
  `cargo test -p codex-netnode --test audit_append_cost --release -- --ignored --nocapture`.
- `python3 tools/docs/build.py` clean.

## Carried / open

- **SOPS real interop** (D334 item 4): needs an age x25519 recipient on export and upstream's
  `sops.age` stanza / `mac` / value AAD shapes on both sides. The test that proves the gap today
  will fail loudly if interop becomes real (`sops` unexpectedly decrypted our export).
- **Linux CI leg**: the Linux backend compiles for the target and the test is in place; the
  `secret-service` path itself (a live bus) is not exercised on the macOS host — CI runners have
  no session bus, so the file fallback is what runs there.
- Push of this commit is left to the researcher (development-session protocol).

**Sign-off (2026-12-31).** Verified by the researcher after the continuation: fmt clean, clippy
`-D warnings` clean, `cargo test --workspace --no-fail-fast` **1278 passed / 0 failed** (1271 + 7
net), `tests/CONVERGENCE-F-EXIT.md` rows 1–7 PASS. Honest measurement kept as recorded: the
remote-op RTT did not move (1.468 → 1.450 ms, within noise); the audit append cost dropped from
O(records) 512.8 µs to O(1) 113.2 µs (`audit_append_cost.rs`). Commit `7cc8207`. Closed; next is
ORD-188 (hardening — fuzz, DRISL floats, pty flake).
