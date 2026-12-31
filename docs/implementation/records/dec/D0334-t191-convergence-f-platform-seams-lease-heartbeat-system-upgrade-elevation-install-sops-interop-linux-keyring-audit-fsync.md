---
id: "D334"
type: "dec"
title: "T191 (ORD-187) convergence F — the six platform seams: `codex daemon lease` renewal heartbeat (renew every ttl/3, release at exit), `service upgrade --system` runs the same handoff in the system scope (the T176 refusal is lifted), `codex elevated install|status|remove` (--yes consent, sudo -n install for a real root install, idempotent, E_NOT_FOUND when absent), SOPS interop verified-absent against sops 3.13.3 (lastmodified RFC3339 fixed; the age stanza/recipient and the value AAD are not upstream's), Linux Secret Service keyring backend (keyring 3.6 zbus, E_KEYRING_LOCKED, file seam fallback), audit append O(1) + buffered group commit (one fsync per 50 ms window); RTT unchanged within noise, per-request fsync rejected at 8.8 ms"
status: "agreed"
defined_in: "18.2 the daemon and the lease arbiter; 18.3 the service and the upgrade handoff; 19 secrets (external vaults, the keyring seam); 17.4 the audit log; 37.2 the M9 bench"
reason: "ORD-187 (T191) delivered; tests/CONVERGENCE-F-EXIT.md; benches/M9.md T191 section; results docs/implementation/plans/CONVERGENCE-F-RESULTS.md"
refs: ["18.2", "18.3", "19", "17.4", "37.2"]
---

ORD-187 delivered; `tests/CONVERGENCE-F-EXIT.md` is the acceptance record, the account is
`docs/implementation/plans/CONVERGENCE-F-RESULTS.md`, the measurements are in `benches/M9.md`.

1. **Lease renewal heartbeat.** The arbiter already had `lease.renew` on its socket; what was
   missing was a holder that renews while it runs. `codex daemon lease --key <k> [--ttl <s>]
   [--no-renew] -- <cmd>` (`daemon_cmd.rs::run_lease`) acquires through `lease.acquire`, runs the
   command, renews every `max(ttl/3, 1)` s on a background thread until the child exits, releases
   with `lease.release`, and reports `{lease, holder, ttl_secs, heartbeat, renewals, exit, released}`
   (holder `lease:<pid>`). A blocked acquire is `E_BUSY` naming `blocked_by` and the expiry; no
   daemon is a typed validation error (the arbiter lives in the daemon — no process-local
   fallback, since a lease nobody else can see does not arbitrate). `--no-renew` is the control.
   Tested with ttl 4 s and a child `sleep 8` (the heartbeat is observed by the lease's `expires_at`
   moving past its first value; a second caller arriving then is still refused `E_BUSY` with
   `blocked_by`; the holder reports `renewals >= 2`, `released: true`); the `--no-renew` control
   (ttl 2 s, `sleep 6`) drops out of the live lease list at its TTL and the next caller is granted
   it while the child still runs.
2. **`service upgrade --system` — implemented, not deferred.** The T176 refusal was lifted: the
   system unit runs as the installing user and the socket and state directory are the same in both
   scopes, so `run_upgrade` now builds `ServiceContext::new(manager, resolve_scope(options.system))`
   and runs the same drain → spawn → verify → commit. The result and `--print` JSON carry `scope`
   and `unit`; tested in `crates/codex-cli/tests/convergence_f.rs` (plan names the system unit and
   writes nothing; the handoff completes generation 1 with `scope: "system"`).
3. **`codex-elevated` installation.** `codex elevated install|status|remove [--yes] [--json]`
   (`elevated_cmd.rs`). Layout: helper at `<root>/libexec/codex-elevated` (0755), sudoers rule at
   `<root>/etc/sudoers.d/codex-elevated` (0440) naming that exact path. For the real root (`/`) the
   files go through `sudo -n install -o root -g wheel|root -m …` and a refusal without sudo is
   `E_NEEDS_ELEVATION` with the commands; `CODEX_ELEVATED_ROOT` is the hermetic seam (a temp prefix
   needs no sudo and drives the same code). Install and remove require `--yes` (never silent), a
   second install reports `up_to_date` with empty `changed`/`commands`, `status` reports
   installed/mode/setuid/content-matches and never errors when absent, and `remove` when nothing is
   installed is `E_NOT_FOUND`. `crates/codex-elevated/src/main.rs` is the helper's entry point.
4. **SOPS interop — verified absent against the real binary.** `sops` 3.13.3 was installed with
   Homebrew and exercised by `crates/codex-secrets/tests/sops_interop.rs` (the test runs when
   `sops` is on PATH and asserts the recorded outcome; CI runners have no `sops`). One defect was
   fixed: `lastmodified` is now RFC3339 (`1970-01-01T00:00:00Z`) — `sops` rejected `"0"` before
   anything else. After that fix `sops --decrypt` of our export fails with *"Failed to get the data
   key … scrypt: FAILED … invalid armor: invalid first line: ENC[AES256_GCM…"*: `sops` reads our
   `recipient: scrypt` as an age recipient and expects `enc` to be an **age armor** blob, while
   ours is an `ENC[…]` token; upstream has no passphrase recipient at all. In the other direction
   our `sops::decrypt` of a `sops --encrypt --age <age1…>` document fails with a typed export
   error (`bad SOPS age stanza`) — upstream writes `recipient: age1…` with a `|` block, and the
   value AAD (`path:<name>`) and `mac` construction are not upstream's either. Real interop needs
   an age x25519 recipient on the export side and upstream's stanza/mac/AAD shapes on both: left
   as the carried gap, precisely stated here.
5. **Linux Secret Service keyring backend.** `keychain.rs` now dispatches to a `linux` module
   (`keyring` 3.6: `async-secret-service` + `crypto-rust` + `async-io` → zbus, no libdbus system
   library; Linux-only dependency). `secret_service_reachable()` (session bus address or
   `$XDG_RUNTIME_DIR/bus`) decides; no bus → the file seam (the documented fallback, never an
   error); a locked collection or `NoStorageAccess` → `SecretsError::KeychainLocked` (already
   mapped to `E_KEYRING_LOCKED` in `codex_netnode::keystore::store_error`). `keychain::backend()`
   names the store in use (`macos-keychain`, `secret-service`, `file`, `none`); `locked_message`
   is shared by both platforms and unit-tested on macOS. Compiled for
   `x86_64-unknown-linux-gnu` in this window (`cargo check -p codex-secrets --tests --target
   x86_64-unknown-linux-gnu`, rustc 1.101) as well as natively on macOS; `tests/keyring_linux.rs`
   runs on the CI Linux leg (no bus there → the file fallback).
6. **Audit batching — measured, and the premise corrected.** `grants::append_detached` derives the
   chain head from the tail line alone (O(1); 113 µs vs 513 µs for `AuditLog::open`+`append` at 500
   records, `--release`, `tests/audit_append_cost.rs`), and the node server runs
   `AuditLog::open_buffered` with `group_commit()` per request: the request's records are one
   `write`, and the fsync happens at most once per **50 ms** window (before T191 there was no
   fsync at all). Measured with `m9_bench`, the two binaries run alternately three times each
   (host load 11–54): read RTT median **1.468 → 1.450 ms**, write **1.504 → 1.501 ms**, dispatch
   1.443 → 1.448 ms — **no measurable change**: the ~1.5 ms loopback RTT is not audit fsync on this
   host, which corrects the M9.1-B reading recorded in `benches/M9.md`. A per-request fsync variant
   was measured and rejected (read RTT 8.8 ms — the fsync costs ~7 ms). Durability is now better
   than before (bounded 50 ms) at no RTT cost.

Carried: real SOPS interop (item 4); the coding-gate/characterisation real measures (D333, GPU).
