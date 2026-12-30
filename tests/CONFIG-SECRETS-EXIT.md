# CONFIG-SECRETS-EXIT — ORD-150 (T154): `codex config` palette + `.codex/.secrets` vault

Date: 2026-12-30 · Order: `docs/implementation/plans/dispatch/ORD-150-T154-config-palette-secrets-vault.md`
· Record: `D296` · New crate: `crates/codex-secrets` (public keychain helper included)

## What shipped

| Surface | Where | Evidence |
|---|---|---|
| Vault crate: JSON v1 doc, Argon2id (m=64 MiB, t=3, p=4) → HKDF-SHA256 → AES-256-GCM DEK wraps (password, BIP39 12-word recovery, auto-unlock), XChaCha20-Poly1305 entries (192-bit nonce, AAD = key), 0600/0700 perms, atomic writes | `crates/codex-secrets/src/{vault,kdf,mnemonic,perms,error}.rs` | `crates/codex-secrets/tests/vault.rs` (5 tests) |
| Export/import: `age` (scrypt recipient, `age` crate), SOPS-v3-shaped YAML (pure Rust in `sops.rs`), plaintext JSON | `crates/codex-secrets/src/{export,sops}.rs` | `vault.rs::export_import_round_trip_age_sops_and_json` |
| One OS credential-store helper (macOS `security` generic-password items `dev.codex.engine.*` with `-T <exe>`; `CODEX_KEYCHAIN_FILE` file-store seam elsewhere/tests) | `crates/codex-secrets/src/keychain.rs` | `config_secrets.rs::daemon_holds_the_dek_…`, `vault.rs::the_keychain_verdict_constants_are_stable` |
| `codex config get/set/list/defaults/edit/reset/schema` over 10 sections (`agents daemon elevated experimental jobs mcp models network pkg ui`), typed, comment-preserving, provenance per value | `crates/codex-cli/src/config_cmd.rs`, `cli.rs` | `config_secrets.rs::config_palette_sections_…` |
| `codex secret init/set/get/list/rm/recover/rotate-password/unlock/forget/export/import`; password gate (stdin-tty no-echo, `CODEX_SECRET_PASSWORD` ephemeral fallback, `--via-daemon` when unlocked) | `crates/codex-cli/src/secret_cmd.rs`, `cli.rs` | `config_secrets.rs::vault_cli_round_trip_…` |
| Daemon-held DEK: unlock chain store → tty → `CODEX_SECRET_PASSWORD` → locked; `vault.status`/`vault.get` socket ops; `service status --json` `vault.state` + entry names; zeroize on stop (`vault state=zeroized` log) | `crates/codex-cli/src/daemon_cmd.rs` (+ `service_cmd.rs` status merge) | `config_secrets.rs::daemon_holds_the_dek_…` |

## Acceptance rows

| Row | Result |
|---|---|
| init → set → get → list (redacted) → rm → recover (mnemonic) → rotate password | pass (`vault.rs`, `config_secrets.rs`) |
| wrong password fails cleanly (`E_VALIDATION: … does not unlock`, no partial decrypt) | pass |
| tampered ciphertext fails (AEAD tag; unit + CLI export tamper) | pass |
| KDF params recorded and re-read (m/t/p in JSON header, `open` refuses weak/malformed records) | pass |
| perms: 0644 `.secrets` refused on open; create fixes modes (dir 0700, file 0600) | pass |
| export/import round-trips: `age`, `sops`; `json` documented plaintext (warns) | pass |
| daemon unlock at start via credential store, env injection (`HF_TOKEN` served to consumers), zeroize on stop | pass (`vault state=unlocked` → `vault state=zeroized`) |
| fallbacks: `CODEX_SECRET_PASSWORD`; locked-vault error path (daemon runs, reads fail cleanly) | pass |
| `unlock --remember` / `forget` round-trip; `rotate-password` leaves auto-unlock and recovery wraps intact | pass |
| config get/set/list/edit/defaults/reset/schema; defaults omitted vs `--all`; byte-identical repeats; `E_TYPE`/`E_VALIDATION`; provenance strings; all sections round-trip | pass |
| no literal secret-shaped strings in fixtures (values assembled at runtime via `format!`) | pass |

## Verification (macOS, local)

- `cargo fmt --all -- --check` — clean
- `cargo clippy --workspace --all-targets -- -D warnings` — clean
- `cargo test --workspace --no-fail-fast` — exit 0, **1007 passed, 0 failed** (999 prior + 8 new)
- Manual smoke: `codex config set models.coding node.a.models.coding` → `config.toml [models]`;
  `codex secret init` → 0600 vault + 12-word mnemonic; `unlock --remember` → keychain item
  `dev.codex.engine.vault/vault`; `daemon run` → `vault state=unlocked`, `secret get --via-daemon`
  returns the value, SIGTERM → `vault state=zeroized`.

## Carried / limits (honest)

- **SOPS**: pure-Rust SOPS-v3-shaped YAML (AES256_GCM `ENC[…]` values, age-wrapped data key, mac,
  `version: 3.8.1`); **not verified against the upstream `sops` binary** (none installed). Round
  trip tested against our own importer only.
- **age**: implemented with the `age` crate (0.11, scrypt passphrase recipient) — no external
  `age` binary needed; identity-file recipients not wired.
- **Keychain**: macOS uses `/usr/bin/security`; Linux Secret Service via the `keyring` crate is
  carried (the file fallback `~/.codex/keychain.json` exists).
- **Config palette keys are the palette surface**: the stack does not yet read most keys from
  `config.toml` tables (the `pkg.default_manager` key mirrors the existing `CODEX_DEFAULT_MANAGER`
  seam). The palette is consistent, typed and provenance-tracked; wiring consumers is follow-on.
- **Env injection** is spawn-time (`codex_secrets::Unlocked::env_pairs()` / `apply_env(&mut Command)`);
  edition 2024 makes `std::env::set_var` unsafe so the daemon never mutates its own env.
- **REPL parity** for `config` verbs not wired in this pass.
- Daemon unlock in tests uses the `CODEX_KEYCHAIN_FILE` seam; the real macOS `security` path is
  implemented but was NOT exercised by the automated tests (no Keychain prompts in CI).
