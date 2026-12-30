# ORD-149 — Codex config command palette + `.codex/.secrets` encrypted vault (side research task, runs in parallel with M6)

status: side research → then ORD for implementation · milestone: M5/M6 boundary (config/secrets work cuts
across both) · refs: user steering 2026-12-30; research findings from `web_search_plus` (2024-12-30:
age/SOPS, 1Password/Bitwarden CLI, OS keyring via `keyring` crate, dual-KEK wrapping, daemon
pattern, Argon2id/XChaCha20-Poly1305, Fernet, PASETO, PASEO, PASEO); spec §19 (security, secrets),
§19.5 (single secret scrubber), §19.7 (`codex-elevated`), §28 (jobs), §30.13–§30.17 (model config)

## Goal (two deliverables, sequenced)

### A. Deep research report (side activity, starts now)
A concise, cited report on how modern CLI tools and platforms handle:
1. **Secrets vaults** — encrypted file stores (age/SOPS, Fernet, PASETO), OS keyring (keyring crate),
   dual-KEK wrapping (password + recovery), daemon-held keys (fcli, TinyVault, Lockr),
   1Password/Bitwarden CLI integration, SOPS+age for git-friendly secrets.
2. **CLI config command palettes** — section/component grouping, defaults omitted/shown, `--all`
   flag, deterministic output, `get|set|list|edit|defaults|reset`, externalized options.
3. **Password-derived encryption** — Argon2id (preferred, RFC 9106) / scrypt / PBKDF2 →
   AES-256-GCM / XChaCha20-Poly1305 / ChaCha20-Poly1305; nonce management; salt; KDF params;
   key rotation; backup/recovery (BIP39 mnemonic + optional passphrase → Argon2id → recovery KEK);
   dual-KEK wrapping of a DEK (password KEK + recovery KEK).

**Output:** `docs/design/research/2-R99-secrets-vault-config-palette.md` with:
- Comparison table of approaches (security, UX, portability, backup/recovery, daemon vs file)
- Recommended architecture for codex (with rationale from research)
- Threat model and mitigations
- Migration/backup story
- Open questions for the owner

### B. Implementation ORD (after research review, parallel with M6/M8.5)
The **config command palette** and **`.codex/.secrets` vault**:

**Config palette (`codex config`):**
- `codex config get [section] [--json|--all]` — structured, section-grouped, deterministic;
  defaults omitted unless `--all`; section = `daemon`, `models`, `mcp`, `agents`, `network`,
  `pkg`, `jobs`, `elevated`, `ui`, `experimental`.
- `codex config set <section.key> <value>` — validates type, writes to the right file
  (`config.toml`, `agents/<id>.toml`, `comp/<name>.toml`, etc.), records provenance.
- `codex config list [--json|--all]` — all set values + source file; `--all` includes defaults.
- `codex config edit [section]` — opens `$EDITOR` on the right file (creates if absent).
- `codex config defaults [section] [--json]` — prints default values with descriptions.
- `codex config reset <section.key>` — removes the override, restores default.
- Output: deterministic ordering (sections alpha, keys alpha), no "as they come" randomness.

**Secrets vault (`.codex/.secrets`):**
- Single encrypted file at `~/.codex/.secrets` (mode 0600, dir 0700).
- **Encryption:** XChaCha20-Poly1305 (or AES-256-GCM) with a DEK (32 bytes, random per vault).
- **Key wrapping:** DEK wrapped twice — (1) Password KEK from user password via **Argon2id**
  (time_cost=3, memory_cost=64 MiB, parallelism=4, RFC 9106); (2) Recovery KEK from
  **BIP39 mnemonic** (24 words) + optional passphrase → Argon2id (1 pass, 64 MiB, 4 threads).
  Both wrapped DEKs stored in vault header.
- **Vault format:** JSON with `version`, `salt`, `password_wrapped_dek`, `recovery_wrapped_dek`,
  `created_at`, `entries: {key: {value, metadata?, created_at, updated_at}}`.
- **Secrets stored:** `HF_TOKEN`, `GITHUB_TOKEN` (first); later: private keys, certs,
  network auth tokens, leases, file-share access, `codex-elevated` sudo tokens.
- **Access:** `codex secret get <key> [--json]`, `codex secret set <key> [value]`
  (prompts if omitted, no echo), `codex secret list [--json]`, `codex secret rm <key>`,
  `codex secret export --format age|sops|json` (for backup/migration), `codex secret import`.
- **Daemon mode (optional, later):** `codex secret daemon start [--ttl 10m]` holds the
  decrypted DEK in memory; `codex secret daemon stop` zeros it; TTL default 10 min.
- **Backup/migration:** `codex secret export --format age --output vault.age` (age-encrypted,
  portable); import with `codex secret import --format age vault.age` (prompts password).
- **File perms:** `~/.codex/` 0700, `.secrets` 0600; on first run, `codex secret init`
  prompts for password + generates recovery mnemonic (display once, user backs up).
- **Integration:** HF_TOKEN/GITHUB_TOKEN read by the binary at startup (decrypted once)
  and injected into the process env for `hf_hub` / `octocrab` / `reqwest` clients; never
  written to disk plaintext; never in `config.toml`.

## Research methodology (side activity)
- Use `web_search_plus(mode="research", count=20)` for each sub-topic above.
- Fetch and extract key pages (age/SOPS, 1Password/Bitwarden CLI, keyring crate, PASETO,
  dual-KEK, Argon2id params, age identity in password manager).
- Synthesize into `2-R99` with comparison table, threat model, recommended architecture,
  open questions.

## Timeline
- Research starts **now** (parallel with M6 dispatch).
- Research report target: **2026-12-31** (one day).
- Owner review → implementation ORD written → implementation in M5/M6 window (after M6 core).

## Acceptance
Research report `2-R99` committed; implementation ORD written after owner sign-off; no code
changes in this order.

Executor: **researcher** (this session) for research; **development** for implementation ORD
later. Environment: no code changes required for research.

## ACK
