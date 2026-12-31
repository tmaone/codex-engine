# CONVERGENCE-F-EXIT — the platform seams (T191 / ORD-187)

Date: 2026-12-31 · Order: ORD-187 (T191) · Record: D334 ·
Results: `docs/implementation/plans/CONVERGENCE-F-RESULTS.md` ·
Measured: `benches/M9.md` (T191 — audit path batching) ·
Host: macOS 27.3.1 arm64 (Apple M1), rustc 1.101.0; Linux target check
`x86_64-unknown-linux-gnu` (rustc 1.101); `sops` 3.13.3 (Homebrew).

## Acceptance rows

| # | Criterion | Verdict | Evidence |
|---|---|---|---|
| 1 | A holder with a short TTL renews and keeps the lease past the TTL; an unrenewed lease expires and is granted to the next caller (test) | **PASS** | `crates/codex-cli/tests/convergence_f.rs::lease_heartbeat_keeps_a_short_lease_past_its_ttl_and_an_unrenewed_one_expires` — ttl 4 s, heartbeat every `max(ttl/3, 1)` s, child `sleep 8`: the lease's `expires_at` is observed moving past its first value (the renewal), and a second `daemon lease` on the same key then fails with `blocked_by`/`E_BUSY`; the holder's JSON reports `heartbeat: true`, `renewals >= 2`, `exit: 0`, `released: true`; the next caller is then granted. Control `--no-renew`, ttl 2 s, `sleep 6`: the lease leaves the live list at its TTL and the next caller is granted while the child still runs; `heartbeat: false`, `renewals: 0`. `…::lease_without_a_daemon_is_a_typed_error` — no daemon → `the daemon is not running…`. `crates/codex-cli/src/daemon_cmd.rs` (`DaemonCommand::Lease`, `run_lease`), `cli.rs`, `help.rs` (`daemon lease` row; the root page's daemon verbs are unchanged, the verb is on the domain page and in `help all`). |
| 2 | `daemon upgrade --system` either upgrades the system-scope install (test with the fixture unit) or the decision is recorded in D0334 with the reason | **PASS (implemented)** | `crates/codex-cli/src/service_cmd.rs` `run_upgrade`: the T176 `E_UNSUPPORTED` refusal replaced by `ServiceContext::new(manager, resolve_scope(options.system))`; `scope` + `unit` added to the result and to `--print --json`. `convergence_f.rs::service_upgrade_system_scope_runs_the_handoff_and_reports_the_system_unit` — `service upgrade --system --to <bin> --print --json` → `scope: "system"`, `unit` under `LaunchDaemons` (macOS) / `systemd/system`, no `upgrade.json` written; the handoff itself → `ok: true`, `scope: "system"`, `generation: 1`, no `handoff.json` left. |
| 3 | `codex-elevated` install/status/remove works through the consented command (fixture), idempotent, typed error when absent | **PASS** | `convergence_f.rs::elevated_install_status_remove_is_consented_idempotent_and_typed_when_absent` (with `CODEX_ELEVATED_ROOT` + `CODEX_ELEVATED_HELPER`): status before → `installed: false`, mode null, exit 0; `install` without `--yes` → refused (`--yes` named), nothing written; `install --yes --json` → `changed: ["helper","sudoers"]`, helper mode `0755`, rule `0440`, rule text `ALL ALL=(root) NOPASSWD: <root>/libexec/codex-elevated`; second install → `up_to_date: true`, `changed: []`, `commands: []`; status → installed, `mode: "0755"`, `matches_source: true`, `content_matches: true`; `remove` without `--yes` refused; `remove --yes` → `removed: ["helper","sudoers"]`, files gone; `remove --yes` again → `E_NOT_FOUND`, non-zero. Real root install path: `sudo -n install -o root -g wheel\|root -m 0755\|0440`, refusal → `E_NEEDS_ELEVATION` with the commands. Helper entry `crates/codex-elevated/src/main.rs`. |
| 4 | SOPS interop: verified against the real `sops` (test or recorded check), or a recorded explanation of the gap | **PASS (recorded gap, verified against sops 3.13.3)** | `crates/codex-secrets/tests/sops_interop.rs` (runs when `sops` is on PATH, prints why and passes otherwise): our export → `sops --decrypt` exits non-zero with `Failed to get the data key … scrypt: FAILED … invalid armor … ENC[AES256_GCM…`; a `sops --encrypt --age <age1…>` document → our `sops::decrypt` errors (typed SOPS export error, `bad SOPS age stanza`). Fix landed on the way: `lastmodified` is RFC3339 (sops rejected `"0"` before anything else). D334 item 4 records the gap precisely: upstream has no passphrase recipient, our `enc` is an `ENC[...]` token not age armor, value AAD `path:<name>` and our `mac` are not upstream's shapes. |
| 5 | Linux Secret Service backend compiles for Linux (CI leg) with the file fallback on macOS; `E_KEYRING_LOCKED` typed | **PASS** | `crates/codex-secrets/src/keychain.rs`: `linux` module behind `keyring` 3.6 (`async-secret-service`, `crypto-rust`, `async-io`, zbus — cfg(target_os = "linux") dependency in `crates/codex-secrets/Cargo.toml`); `secret_service_reachable()` (bus address or `$XDG_RUNTIME_DIR/bus`) else the file seam; `NoStorageAccess` / locked wording → `SecretsError::KeychainLocked` (mapped to `E_KEYRING_LOCKED` in `codex_netnode::keystore::store_error`); `backend()` = `macos-keychain` \| `secret-service` \| `file`; shared `locked_message` unit test `keychain::tests::locked_message_recognises_every_backend_wording` (macOS-runnable). `tests/keyring_linux.rs` (`#![cfg(target_os = "linux")]`) asserts the backend contract on the CI Linux leg. `cargo check -p codex-secrets --tests --target x86_64-unknown-linux-gnu` (rustc 1.101) clean; natively on macOS clean. |
| 6 | Audit fsync batching: `benches/M9.md` records the remote-op RTT before/after with host/commit | **PASS** | `benches/M9.md` § "T191 — audit path batching (before / after)": before `6703d6a`, after the T191 tree, same host (Apple M1, macOS 27.3.1, release), three alternating runs each under load 11–54: remote read RTT median **1.468 → 1.450 ms**, write **1.504 → 1.501 ms**, dispatch 1.443 → 1.448 ms — no measurable change; per-request fsync variant **8.8 ms** read (rejected); `tests/audit_append_cost.rs` (`--release`): append at 500 records `AuditLog::open`+`append` **512.8 µs** vs `append_detached` **113.2 µs**, reopened 700-record chain verifies. Code: `grants.rs` (`open_buffered`, `flush`, `group_commit` 50 ms window, `sync`, `append_detached`, `last_record`), `server.rs` (one `group_commit` per request), `net_cmd.rs` (`audit_out` → `append_detached`). |
| 7 | `cargo fmt --check`, `clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace --no-fail-fast` green; exit doc; record D0334; `## ACK` / `## RESULT`; commit + push `main` | **PASS (commit; push left to the researcher)** | See § Suite state. `docs/implementation/records/dec/D0334-…md`; `## ACK`/`## RESULT` in ORD-187; committed on `main` with explicit paths; not pushed (development-session protocol), flagged in the RESULT. |

## Suite state

- `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D warnings` clean.
- `cargo test --workspace --no-fail-fast`: green — see § Counts.
- `cargo check -p codex-secrets --tests --target x86_64-unknown-linux-gnu`: clean (rustc 1.101).
- `python3 tools/docs/build.py`: clean (`unknown ids 1` is the pre-existing note).
- Bench (release, ignored tests): `m9_bench` before/after; `audit_append_cost`.

## Counts

- `cargo test --workspace --no-fail-fast`: **1278 passed, 0 failed, 2 ignored**
  (prior 1271 + 4 `crates/codex-cli/tests/convergence_f.rs` + 1 `sops_interop.rs` + 2
  `keychain::tests`; the 2 ignored are the measurements `m9_bench` and `audit_append_cost`;
  `keyring_linux.rs` compiles to an empty test binary on macOS — it runs on the Linux leg).
- `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D warnings` clean;
  `python3 tools/docs/build.py` 910 records (D334 added), 507 sections.

## Open / carried

| item | state |
|---|---|
| SOPS real interop | **carried** — age x25519 recipient + upstream `sops.age` stanza / `mac` / value AAD (D334 item 4); `tests/sops_interop.rs` fails loudly if interop becomes real |
| live Secret Service on a session bus | **not exercised on this host** — the Linux backend compiles for the target; CI runners have no bus, so the file fallback runs there; a live-bus run is the CI leg's job |
| per-request audit fsync | **rejected by measurement** (8.8 ms read RTT) — durability is the 50 ms group-commit window |
| push | left to the researcher |
