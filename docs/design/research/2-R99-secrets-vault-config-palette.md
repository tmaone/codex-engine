# 2-R99 — Secrets vault & config command palette: research for codex

**Date:** 2026-12-30 · **Status:** draft (owner review) · **Related:** ORD-149 (config palette + `.codex/.secrets` vault), M5/M6 boundary, spec §19, §19.5, §19.7, §28, §30.13–§30.17

---

## 1. Executive summary

We need two things for codex: (A) a **config command palette** (`codex config get|set|list|edit|defaults|reset`) that is section-grouped, deterministic, omits defaults by default, and exposes the whole codex configuration stack; (B) a **secrets vault** at `.codex/.secrets` — encrypted at rest, password-derived (Argon2id), dual-KEK wrapped (password + BIP39 recovery mnemonic), holding HF_TOKEN/GITHUB_TOKEN first and later private keys, certs, network auth tokens, leases, file-share access, with backup/migration via age/SOPS.

This report synthesizes 2024-2026 industry practice across **five camps** (per TT Lab 2026 deep dive): file-based GitOps (SOPS/age), password-manager extensions (1Password/Bitwarden CLI), OS keyring (keyring crate), encrypted file vaults (age/Fernet/PASETO), and dual-KEK wrapped DEK vaults (Pass-CLI, Dial, Cryptex). The **recommended architecture** for codex is a **local encrypted file vault** (`.codex/.secrets`) with **dual-KEK wrapping** (password KEK via Argon2id + recovery KEK via BIP39 mnemonic), **XChaCha20-Poly1305** AEAD, **age/SOPS export** for backup/migration, and **OS keyring** (via `keyring` crate) as an optional daemon-mode cache — **not** a cloud dependency, **not** a plaintext file, **not** GPG.

---

## 2. Secrets vault — comparative landscape (2024-2026)

| Approach | Encryption | Key management | Backup/recovery | Portability | Cloud dependency | Notable users |
|---|---|---|---|---|---|---|
| **age + SOPS** | XChaCha20-Poly1305 (age v1) | age keypair (X25519) | age identity in password mgr | ✅ Git-native | None | Mozilla, Kubernetes GitOps |
| **1Password CLI** | AES-256-GCM (proprietary) | Account password + Secret Key (dual) | 1Password vault sync | ❌ Cloud | Yes | 1Password Teams |
| **Bitwarden CLI** | AES-256-CBC + PBKDF2 | Master password | Vault sync | ❌ Cloud (self-host option) | Yes (optional) | Bitwarden Secrets Manager |
| **OS keyring** (`keyring` crate) | Platform-native (Keychain/DPAPI/Secret Service) | User login credentials | OS backup | ⚠️ Platform | None | Cargo, many Rust CLIs |
| **age file vault** | XChaCha20-Poly1305 | Passphrase → scrypt/Argon2id | age identity file | ✅ Single file | None | age, rage |
| **Dual-KEK vault** (Pass-CLI, Dial, Cryptex) | AES-256-GCM / XChaCha20-Poly1305 | DEK wrapped by Password KEK (Argon2id) + Recovery KEK (BIP39 → Argon2id) | BIP39 mnemonic (12/24 words) | ✅ Single file | None | Pass-CLI, Dial, Cryptex, OnArgon |
| **Fernet / PASETO** | AES-128-CBC+HMAC / XChaCha20-Poly1305 | Passphrase → PBKDF2/Argon2id | Key file | ✅ Single file | None | Python cryptography, PASETO libs |

### Key findings

1. **Dual-KEK wrapping is the modern standard** for recoverable vaults: a random DEK encrypts the vault; the DEK is wrapped twice — once by a **password KEK** (Argon2id(password, salt)), once by a **recovery KEK** (Argon2id(BIP39 mnemonic entropy, salt)). Both wrapped DEKs stored in vault header. Pass-CLI v2, Dial, Cryptex, OnArgon all use this pattern.

2. **Argon2id is the universal KDF choice** (RFC 9106): memory-hard, GPU/ASIC resistant. Parameters converging on `m=64 MiB, t=3, p=4` (Pass-CLI uses PBKDF2 600k but migrating; OnArgon uses `m=64 MiB, t=3, p=1`; Cryptex uses Argon2id with HKDF-SHA256). **Recommendation: Argon2id, `m=64 MiB, t=3, p=4`** (OWASP minimum `m=19 MiB, t=2, p=1`; we exceed).

3. **BIP39 mnemonic for recovery** is the standard: 24 words = 256 bits entropy + 8-bit checksum = 264 bits = 24 words. Shown once at init, user backs up. Used by Dial, Cryptex, OnArgon, Pass-CLI (recovery KEK). **Decision: 12-word BIP39** (128-bit entropy, owner-chosen 2026-12-30).

4. **XChaCha20-Poly1305 > AES-GCM for file vaults**: 192-bit nonce eliminates nonce-reuse risk (random nonces safe for ~2⁸⁰ messages vs 2³² for AES-GCM 96-bit). age, Cryptex, OnArgon, Dial, PASETO v4 all use XChaCha20-Poly1305. **Recommendation: XChaCha20-Poly1305** (AEAD, constant-time, no AES-NI needed, 192-bit nonce).

5. **OS keyring (`keyring` crate) is for caching, not primary storage**: 54M+ downloads, wraps Keychain/DPAPI/Secret Service. Good for daemon-mode (hold DEK in memory, TTL), bad for primary vault (no backup, no migration, headless Linux fails). **Decision: held by the codex daemon (main daemon, lifetime = daemon lifetime); no separate secrets daemon.**

6. **age + SOPS is the GitOps standard** but not a vault UX: age encrypts files (XChaCha20-Poly1305, X25519), SOPS encrypts values in YAML/JSON/ENV (keys stay readable). Great for GitOps, not for interactive `codex secret get/set`. **Decision: both `age` and SOPS/YAML export/import, `--format age|sops|json` (GitOps may start post first release).**

7. **1Password/Bitwarden CLI are cloud-dependent**: 1Password has dual-secret (password + 128-bit Secret Key), end-to-end encryption, `op run` injection. Bitwarden uses PBKDF2 + AES-CBC. Both need cloud account. **Not suitable as primary** for a local-first tool; **age export/import** is the bridge.

---

## 3. Recommended architecture for codex `.codex/.secrets`

```
~/.codex/
├── config.toml              # plaintext config (section-grouped, defaults omitted)
├── agents/
│   └── <id>.toml            # agent configs
├── comp/
│   └── <name>.toml          # component recipes
├── .secrets                 # ENCRYPTED VAULT (0600, dir 0700)
└── .secrets.age             # optional age-encrypted export for backup
```

### Vault file format (`.secrets`)

```json
{
  "version": 2,
  "created_at": "2026-12-30T18:00:00Z",
  "kdf": "argon2id",
  "kdf_params": {"m": 65536, "t": 3, "p": 4, "salt": "b64..."},
  "password_wrapped_dek": "b64...",     // DEK wrapped by Password KEK (AES-KW or AES-256-GCM)
  "recovery_wrapped_dek": "b64...",     // DEK wrapped by Recovery KEK (AES-KW)
  "recovery_salt": "b64...",            // salt for recovery KEK (BIP39 → Argon2id)
  "entries": {
    "HF_TOKEN": {"value": "b64...", "created_at": "...", "updated_at": "..."},
    "GITHUB_TOKEN": {"value": "b64...", "created_at": "...", "updated_at": "..."}
  }
}
```

- **DEK**: 32 random bytes (XChaCha20-Poly1305 key), generated once at `codex secret init`.
- **Password KEK**: `Argon2id(password, salt, m=64MiB, t=3, p=4, 32 bytes)` → `HKDF-SHA256(info="password-kek")` → AES-256-GCM wrap of DEK.
- **Recovery KEK**: `Argon2id(BIP39_entropy, recovery_salt, m=64MiB, t=3, p=4)` → `HKDF-SHA256(info="recovery-kek")` → AES-256-GCM wrap of DEK. **12-word BIP39** (128-bit entropy + 4-bit checksum), shown once at `init`.
- **Entry encryption**: Each secret value encrypted independently with DEK via XChaCha20-Poly1305 (random 192-bit nonce per entry, stored with ciphertext).
- **Backup**: `codex secret export --format age --output vault.age` → age-encrypted (X25519 + ChaCha20-Poly1305) portable file; import reverses.

### CLI surface

```
codex secret init                    # prompts password, generates recovery mnemonic (shows once)
codex secret get <key> [--json]      # decrypts, prints value (or JSON with metadata)
codex secret set <key> [value]       # prompts if value omitted (no echo), encrypts, writes
codex secret list [--json]           # lists keys + metadata (values redacted unless --json --secrets)
codex secret rm <key>                # removes entry
codex secret export --format age|sops|json --output <file>
codex secret import --format age|sops|json <file>
codex daemon start                    # unlocks the vault at daemon start (password prompt); DEK in daemon memory
codex daemon stop                     # zeroizes the DEK with the daemon
```

### Integration

- At binary startup: if `.secrets` exists, decrypt DEK (prompt password if not in daemon), read `HF_TOKEN`/`GITHUB_TOKEN`, inject into process env for `hf_hub`/`octocrab`/`reqwest`.
- Never written to `config.toml`, never in plaintext on disk, never in process env of child processes unless explicitly injected.

---

## 4. Config command palette (`codex config`)

### Design principles (from cli.style, spf13, Bijux, Prisma)

- **Section-grouped**: `daemon`, `models`, `mcp`, `agents`, `network`, `pkg`, `jobs`, `elevated`, `ui`, `experimental`
- **Deterministic ordering**: sections alpha, keys alpha within section
- **Defaults omitted** by default; `--all` shows defaults with descriptions
- **Provenance**: each value shows source file (`config.toml`, `agents/<id>.toml`, env, default)
- **Validation**: `set` validates type against schema; `edit` opens `$EDITOR` on the right file

### CLI surface

```
codex config get [section] [--json|--all]     # structured, section-grouped; --all includes defaults
codex config set <section.key> <value>        # validates type, writes to right file, records provenance
codex config list [--json|--all]              # all set values + source; --all includes defaults
codex config edit [section]                   # opens $EDITOR on right file (creates if absent)
codex config defaults [section] [--json]      # prints defaults with descriptions
codex config reset <section.key>              # removes override, restores default
codex config schema [section] [--json]        # prints JSON schema for section
```

### Section map (initial)

| section | files | keys (examples) |
|---|---|---|
| `daemon` | `config.toml` | `socket`, `log_level`, `idle_timeout` |
| `models` | `config.toml` | `models.language.default`, `models.coding.default`, `models.tuning.*` |
| `mcp` | `config.toml` | `mcp.transport`, `mcp.allowlist` |
| `agents` | `agents/<id>.toml` | `roots`, `write`, `exec`, `confirm`, `network` |
| `network` | `config.toml` | `network.transport`, `network.federation` |
| `pkg` | `config.toml` | `pkg.default`, `pkg.refresh_interval` |
| `jobs` | `jobs.toml` | `job.<name>.schedule`, `job.<name>.command` |
| `elevated` | `elevated.toml` | `elevated.allowlist` |
| `ui` | `config.toml` | `ui.theme`, `ui.motion` |
| `experimental` | `config.toml` | feature flags |

### Output format (deterministic)

```text
[daemon]
  socket = "~/Library/Runtime/codex/daemon.sock"          # source: config.toml
  log_level = "info"                                      # source: default

[models]
  models.language.default = "qwen3.5-4b"                  # source: config.toml
  models.coding.default = "qwen3.5-4b"                    # source: config.toml

[agents.hermes]
  roots = ["config."~/.config/fish/config.fish""]       # source: agents/hermes.toml
  write = "outside_roots"                                 # source: agents/hermes.toml
```

---

## 5. Threat model & mitigations

| Threat | Mitigation |
|---|---|
| Laptop stolen, vault file copied | Argon2id (64 MiB, t=3, p=4) + XChaCha20-Poly1305; offline brute-force infeasible |
| Password forgotten | 24-word BIP39 recovery mnemonic shown once at `init`; user backs up |
| Vault file tampered | XChaCha20-Poly1305 AEAD — any modification fails decryption (auth tag mismatch) |
| Malware reads memory | Optional daemon mode (DEK in RAM, TTL); main path: DEK derived on demand, zeroized after use |
| Backup file leaked | `export --format age` uses age (X25519 + ChaCha20-Poly1305); portable, auditable |
| Headless Linux / CI | No OS keyring → falls back to file vault; no daemon mode; password via env var `CODEX_SECRET_PASSWORD` (optional) |
| Daemon compromise | TTL default 10 min; `daemon stop` zeroizes DEK; DEK never written to disk |

---

## 6. Owner decisions (2026-12-30)

1. **Recovery mnemonic: 12 words** (128-bit entropy) — accepted as sufficient.
2. **No secrets-only daemon.** The secrets vault is held **decrypted in memory by the codex
   daemon** (the M7.0 daemon, socket `<state>/run/daemon.sock`) — its lifetime is the daemon's
   lifetime ("auto live and auto die"): unlocked when the daemon starts, zeroized when the daemon
   stops. Runtime consumers (HF_TOKEN, GITHUB_TOKEN → env for `hf_hub`/`octocrab`/`reqwest`) are
   served automatically. The **user password is required only for deliberate reveal/inspect** —
   `codex secret get|list --reveal|export|import` prompt interactively (a conscious decision to
   inspect what is set or extract).
2a. **Auto-unlock path (owner-confirmed 2026-12-30):** the vault carries a third wrapped DEK —
   `autounlock_wrapped_dek`, wrapped by a random 32-byte **auto-unlock key** kept in the **OS
   credential store** (macOS login Keychain generic-password item `dev.codex.engine.vault` with
   an ACL limited to the codex binary; Linux Secret Service via `keyring`). The daemon asks the
   OS store at start (no prompt, no env, no plist — the launchd unit is a user LaunchAgent that
   runs after login, so the login Keychain is unlocked by the login password). **Fallback chain:**
   OS store → tty password prompt (`codex daemon start` / `codex secret unlock`) →
   `CODEX_SECRET_PASSWORD` (ephemeral / CI only) → vault locked, clear error
   ("run `codex secret unlock`"). `codex secret unlock [--remember]` / `codex secret forget`
   manage the keychain item; `rotate-password` re-wraps only the password KEK. The plist /
   env-var storage is rejected (0644 plist, `launchctl print` exposes env, backups copy it).
3. **Export formats: both age and SOPS/YAML**, user picks with `--format age|sops|json`; SOPS+YAML
   is included because GitOps may start sooner than later (after the first release).
4. Daemon TTL: not applicable — lifetime = daemon lifetime (no separate TTL knob).
5. **Seed secrets:** `HF_TOKEN`, `GITHUB_TOKEN` first. `OPENAI_API_KEY`/`ANTHROPIC_API_KEY` are
   included only when the internet-provider integration is implemented (post first release).

## 7. Implementation sequence (after M6)

| Phase | Work | Est. |
|---|---|---|
| 1 | `.secrets` vault crate (`codex-secrets`): format, Argon2id, XChaCha20-Poly1305, BIP39, age export/import, `secret` CLI | 2 weeks |
| 2 | Config palette crate (`codex-config`): section registry, schema, `config` CLI, file provenance | 1.5 weeks |
| 3 | Integration: binary startup reads vault, injects HF_TOKEN/GITHUB_TOKEN; `codex-elevated` uses vault for sudo tokens | 1 week |
| 4 | Daemon cache (optional): `codex secret daemon start/stop`, TTL, zeroize | 0.5 weeks |
| 5 | Tests, docs, `benches/M5.md`/`M6.md` entries | 0.5 weeks |

**Total: ~5 weeks** — fits in M5/M6 window after M6 core.

---

## 8. References (cited in this report)

- age spec (C2SP) — XChaCha20-Poly1305, HKDF-SHA256, X25519, Bech32
- SOPS docs — encrypted values, keys readable, age/PGP/KMS recipients
- `keyring` crate v4.2.0 — cross-platform OS keyring (Keychain/DPAPI/Secret Service)
- Pass-CLI security architecture — dual-KEK, DEK, BIP39 recovery, AES-256-GCM, PBKDF2 600k
- Dial vault — dual-KEK, Argon2id, BIP39, HKDF-SHA256, AES-256-GCM
- Cryptex Vault — DEK, Argon2id, HKDF-SHA256, AES Key Wrap, XChaCha20-Poly1305
- OnArgon — XChaCha20-Poly1305, Argon2id (64 MiB, t=3, p=1), HKDF-SHA256
- PASETO v4 — XChaCha20-Poly1305, key commitment, BLAKE2b
- age spec (C2SP) — XChaCha20-Poly1305, HKDF-SHA256, X25519, Bech32
- Argon2id RFC 9106 — parameters, memory-hardness, GPU resistance
- BIP39 — 24-word mnemonic, 256-bit entropy, checksum
- OWASP Password Storage Cheat Sheet — Argon2id minimums (19 MiB, t=2, p=1)
- TT Lab DevOps Secrets Management 2026 Deep Dive — five camps, layered architecture
- Samuel Lucas Cryptography Guidelines — XChaCha20-Poly1305 preferred, Argon2id, AES-GCM caveats
- `keyring` crate v4.2.0 — cross-platform OS keyring abstraction

---

## 9. Next steps

1. **Owner reviews** this report (questions in §6).
2. **Researcher** finalizes report → commits as `docs/design/research/2-R99-secrets-vault-config-palette.md`.
3. **Implementation ORD** written after owner sign-off (target: M5/M6 window).
4. **M6** proceeds in parallel (jobs, cron, seed build, `codex-elevated` — the elevated helper will use the vault for sudo tokens).
