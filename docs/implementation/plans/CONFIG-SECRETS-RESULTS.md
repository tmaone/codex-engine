# Config palette + `.codex/.secrets` vault — sign-off (2026-12-31)

**Status:** closed · **Order:** ORD-150 (T154) · **Tests:** 1007 passing · **Exit:**
`tests/CONFIG-SECRETS-EXIT.md` · **Decisions:** D296

## What landed

| Piece | Where | Note |
|---|---|---|
| Secrets crate | `crates/codex-secrets/` | JSON v1 vault at `~/.codex/.secrets` (0700 dir, 0600 file, refuse group/world readable); Argon2id (m=64 MiB, t=3, p=4) → HKDF-SHA256 → AES-256-GCM DEK wraps (password, BIP39 12-word recovery, auto-unlock); XChaCha20-Poly1305 entries; export/import age + SOPS-shaped + json |
| Keychain helper | `crates/codex-secrets/src/keychain.rs` | `get/set/delete`; macOS `security` generic-password `dev.codex.engine.*` with `-T <exe>` ACL; `CODEX_KEYCHAIN_FILE` test seam (for ORD-159) |
| CLI secret | `codex-cli/src/secret_cmd.rs` | `init|set|get|list|rm|recover|rotate-password|unlock [--remember]|forget|export|import`; password gate (tty no-echo, `CODEX_SECRET_PASSWORD` ephemeral, `--via-daemon`); daemon holds the DEK (unlock chain store → tty → env → locked; zeroize on stop; `vault.status`/`vault.get` socket ops) |
| CLI config | `codex-cli/src/config_cmd.rs` | `get|set|list|defaults|edit|reset|schema` over 10 sections (alpha), typed, comment-preserving, provenance per value, defaults omitted unless `--all`, byte-identical repeats, `E_TYPE`/`E_VALIDATION` |

## Acceptance
All rows in `tests/CONFIG-SECRETS-EXIT.md` pass (init→set→get→list→rm→recover→rotate,
wrong password, tamper, KDF params, perms, export/import round-trips, daemon unlock + env
injection + zeroize, fallbacks, `unlock --remember`/`forget`/rotate keeps wraps, config palette).
Independent verification: fmt clean, clippy `-D warnings` clean, **1007 passed / 0 failed**.

## Carried (from the order RESULT / exit doc)
- SOPS export is a pure-Rust v3-shaped writer (no sops binary here; interop unverified); age uses
  the `age` crate (scrypt recipient).
- Linux Secret Service backend for the keychain is carried (macOS `security` + file seam only).
- (see `tests/CONFIG-SECRETS-EXIT.md` for the rest of the limits).

## Next
M9.0-C (ORD-159, T163): iroh transport, keychain node keys (reusing `codex_secrets::keychain`),
workspace sets / `codex home attach`, mounts.
