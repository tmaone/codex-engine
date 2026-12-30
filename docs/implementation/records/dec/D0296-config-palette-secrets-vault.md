---
id: "D296"
type: "dec"
title: "Config palette and `.codex/.secrets` vault (ORD-150, T154): `codex config` is a code-level section registry (agents, daemon, elevated, experimental, jobs, mcp, models, network, pkg, ui) resolving file → `CODEX_<SECTION>_<KEY>` env → default with provenance; `codex secret` keeps a JSON v1 vault at `~/.codex/.secrets` (Argon2id m=64 MiB t=3 p=4 → HKDF-SHA256 → AES-256-GCM DEK wraps: password, BIP39 12-word recovery, auto-unlock key in the OS credential store; XChaCha20-Poly1305 entries); the codex daemon unlocks at start (store → tty → CODEX_SECRET_PASSWORD → locked), holds the DEK for its lifetime behind `vault.get`/`vault.status`, zeroizes on stop; export age (scrypt recipient), SOPS-v3-shaped YAML (pure Rust, interop unverified), plaintext JSON; `codex_secrets::keychain` is the one OS credential-store helper"
status: "agreed"
defined_in: "Annex D"
reason: "owner-ordered config/secrets delivery (ORD-150, T154), 2-R99 decisions"
refs: ["19", "19.5", "19.7", "30.13", "17"]
---

ORD-150 delivered 2026-12-30: new crate `crates/codex-secrets`, `codex config` and `codex secret`
commands, the daemon vault hook, `tests/CONFIG-SECRETS-EXIT.md`.

- **Config palette**: sections and keys are a static registry in `crates/codex-cli/src/config_cmd.rs`;
  owning files are `config.toml` tables (`[daemon]`, `[experimental]`, `[jobs]`, `[models]`,
  `[network]`, `[pkg]`, `[ui]`), `elevated.toml`, `mcp.toml` and `agents/<id>.toml`. Line-based
  edits preserve comments; `set` validates type/enum before writing (`E_TYPE`/`E_VALIDATION`).
  Defaults are omitted unless `--all` and render as `# source: default (default)`; file values name
  the file, env overrides name `env:CODEX_<SECTION>_<KEY>`. Repeated runs are byte-identical.
- **Vault**: `~/.codex/.secrets` (dir 0700, file 0600, atomic write); a group/world-readable file
  is refused on open. Three DEK wraps (password, recovery, auto-unlock), entry values sealed
  individually with XChaCha20-Poly1305 and AAD = key name.
- **Daemon**: unlock chain OS credential store → tty → `CODEX_SECRET_PASSWORD` → locked; the DEK
  lives in `Shared.vault` and is dropped (zeroized) on shutdown; `vault.get` / `vault.status` on
  the daemon socket back `codex secret get|list --reveal --via-daemon`; `codex service status
  --json` reports `vault.state` and entry names (never values). Env injection to consumers is
  spawn-time (`Unlocked::env_pairs` / `apply_env`), not `std::env::set_var` (unsafe in edition 2024).
- **Keychain**: `codex_secrets::keychain::{get,set,delete}`; macOS uses `security` generic-password
  items `dev.codex.engine.*` with `-T <exe>`; `CODEX_KEYCHAIN_FILE` is the hermetic file-store seam
  used by tests (Linux Secret Service via the keyring crate is the carried item).
- **Export**: `age` via the `age` crate (scrypt recipient); SOPS-shaped YAML is a pure-Rust writer
  (not verified against the upstream `sops` binary); `json` is plaintext and warns.

Carried: Linux Secret Service backend for the keychain; the config keys are a palette surface (only
`pkg.default_manager` maps to an existing seam, `CODEX_DEFAULT_MANAGER`); REPL parity for `config`
verbs; SOPS interop verification against `sops`; per-entry env projection beyond HF_TOKEN /
GITHUB_TOKEN.
