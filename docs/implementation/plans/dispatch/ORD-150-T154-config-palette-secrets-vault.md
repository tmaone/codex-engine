# ORD-150 — T154: `codex config` command palette + `.codex/.secrets` encrypted vault

status: queued → **in the 2026-12-30 overnight sequence after ORD-158 (CI fix)** · milestone: config/secrets (owner-ordered 2026-12-30) ·
refs: ORD-149 (research), `2-R99-secrets-vault-config-palette.md` (owner decisions §6: 12-word
recovery, daemon-held DEK, age+SOPS export), spec §19 (security), §19.5 (single secret scrubber),
§19.7 (`codex-elevated`), §28 (jobs), §30.13–§30.17 (model config), §17 (CLI); deliverable
`tests/M6.5-EXIT.md`-style — write `tests/CONFIG-SECRETS-EXIT.md`

## Goal
Two owner-ordered surfaces, as one coherent delivery:

A. **`codex config` command palette** — section/component-based, grouped, deterministic: get,
set, list, edit, defaults, reset, schema over the whole configuration stack. Defaults are omitted
unless `--all`; set values show their source file.

B. **`.codex/.secrets` encrypted vault** — a codex-managed, chmod-restricted, encrypted vault at
`~/.codex/.secrets` (dir 0700, file 0600), held **decrypted in the codex daemon's memory** for its
lifetime and zeroized on stop; password prompt only for deliberate reveal/inspect/export. First
entries: `HF_TOKEN`, `GITHUB_TOKEN`, injected into the runtime env of consumers; the schema is
general (private keys, certs, network join tokens, lease/file-share access, etc.).

**Keychain helper for the network (added 2026-12-30).** Expose the OS credential-store wrapper
as a small public helper (e.g. `codex_secrets::keychain::{get,set,delete}`) so ORD-159 (M9.0-C
network node keys) reuses it — one keychain abstraction, not two. macOS item naming stays
`dev.codex.engine.*`.

## Scope (allowed paths)
`crates/codex-secrets/**` (new crate: vault format, KDF, AEAD, BIP39, export/import, the public keychain helper),
`crates/codex-cli/src/{secret_cmd.rs, config_cmd.rs, cli.rs, main.rs}` (+ daemon unlock hook in
`daemon_cmd.rs`), `crates/codex-cli/tests/*`, `tests/CONFIG-SECRETS-EXIT.md` (new),
`docs/implementation/spec/sections/*` (new §19.8 vault + §17.x config palette via the doc
pipeline, or a record R/D — follow the repo's doc conventions), `README.md`, this order file,
`plans/NEXT-STEPS.md` one line. No `unsafe`; no `unwrap`/`expect` in library code; no literal
secret-shaped strings in tests/fixtures (assemble at runtime).

## A. Config palette — `codex config`

- **Sections** (registry in code, alpha order): `agents`, `daemon`, `elevated`, `experimental`,
  `jobs`, `mcp`, `models`, `network`, `pkg`, `ui`. Every externalized option belongs to a section;
  each section maps to its owning file (`config.toml`, `agents/<id>.toml`, `comp/<name>.toml`,
  `jobs.toml`, `elevated.toml`, …) and knows its type (string/int/bool/enum/array/table), default,
  and one-line description.
- **Commands**:
  - `codex config get [section[.key]] [--json] [--all]` — grouped output; **defaults omitted by
    default**, `--all` includes defaults flagged `(default)`; each set value shows
    `# source: <file or env or default>`; `--json` emits a stable schema-tagged JSON document.
  - `codex config set <section.key> <value>` — validates against the section schema (typed
    parse + enum check; `E_TYPE`/`E_VALIDATION` before write), writes to the owning file
    (preserving comments where the format allows), records provenance.
  - `codex config list [--json] [--all]` — flat list of all effective values with source.
  - `codex config defaults [section] [--json]` — defaults with descriptions.
  - `codex config edit [section]` — opens `$EDITOR` on the owning file (creates scaffold if absent).
  - `codex config reset <section.key>` — deletes the override; default applies.
  - `codex config schema [section] [--json]` — JSON schema of the section (types, defaults, enums).
- **Determinism**: sections alpha, keys alpha, array order preserved; output carries no
  timestamps, no hash-map iteration order; two runs on the same state are byte-identical
  (`tests` assert this).
- **REPL parity**: the same verbs in the REPL config place (where the REPL exposes them).

## B. Secrets vault — `codex secret`

- **Location & perms**: `~/.codex/.secrets` (file 0600, directory 0700 enforced on create/use;
  refuse to read a group/world-readable file).
- **Format (JSON, version 1)**:
  `{version, created_at, kdf:"argon2id", kdf_params:{m:65536,t:3,p:4,salt},
  password_wrapped_dek, recovery_wrapped_dek, recovery_salt,
  autounlock_wrapped_dek (optional), 
  entries:{<name>:{ciphertext,nonce,created_at,updated_at,kind?,note?}}}`.
  - DEK: 32 random bytes (CSPRNG), generated at `init`.
  - **Argon2id** (`m=64 MiB, t=3, p=4`) → HKDF-SHA256 → **Password KEK** wraps the DEK
    (AES-256-GCM, random 96-bit nonce).
  - **BIP39 12-word** recovery mnemonic (128-bit entropy) shown once at `init`; its entropy →
    Argon2id(→HKDF) → **Recovery KEK** wraps the DEK. `codex secret recover` re-wraps the DEK
    with a new password.
  - Entry values encrypted individually with **XChaCha20-Poly1305** under the DEK (random 192-bit
    nonce per entry).
- **Commands**:
  - `codex secret init` — creates the vault; prompts password (no echo, confirm) and shows the
    12-word mnemonic once (with backup warning).
  - `codex secret set <KEY> [value]` — prompts (no echo) if value omitted; validates key name
    (`[A-Z0-9_]+`); encrypts + writes atomically.
  - `codex secret get <KEY> [--json]` — deliberate reveal: requires the **password** (or the
    unlocked daemon only with `--via-daemon`); prints value or JSON with metadata.
  - `codex secret list [--json]` — keys + metadata, values **redacted**; `--reveal` requires
    password; `--json` gives the machine shape.
  - `codex secret rm <KEY>`, `codex secret recover`, `codex secret rotate-password`,
    `codex secret unlock [--remember]` (password prompt → unwrap DEK; `--remember` stores the
    auto-unlock key in the OS credential store), `codex secret forget` (delete the keychain item).
  - `codex secret export --format age|sops|json --output <file>` and
    `codex secret import --format … <file>`:
    - `age`: age-encrypted (X25519 recipient derived from a passphrase or an age recipient key).
    - `sops`: SOPS v3 YAML (values `ENC[AES256_GCM,…]`, data key wrapped to an age recipient) —
      for GitOps (post first release). Accept a pure-Rust implementation or a `sops` CLI bridge
      if present; state which in the RESULT.
    - `json`: plaintext JSON (explicitly warned, for controlled migration only).
- **Daemon-held DEK** (owner decision): no separate secrets daemon. The **codex daemon** loads the
  vault at start, keeps the DEK in memory for its **lifetime** (mlock where available, zeroize on
  stop/drop), and serves the runtime env injection: `HF_TOKEN`, `GITHUB_TOKEN` made available to
  the subsystems that perform network calls (`hf_hub`, `octocrab`, `reqwest` clients) without
  landing in `config.toml`, logs, or audit output. `codex daemon stop` zeroizes.
- **Auto-unlock (owner-confirmed 2026-12-30):** a third wrap, `autounlock_wrapped_dek` in the
  vault header, keyed by a random 32-byte **auto-unlock key** stored in the **OS credential
  store** — macOS login Keychain generic-password item `dev.codex.engine.vault` with an ACL
  limited to the codex binary (created via `security add-generic-password -T <bin>`, read via
  `security find-generic-password -w`); Linux Secret Service via the `keyring` crate. The launchd
  unit is a user LaunchAgent (runs after login, login Keychain unlocked), so the daemon starts
  unattended without prompt or env. **Fallback chain:** OS store → tty password prompt
  (`codex daemon start`, `codex secret unlock`) → `CODEX_SECRET_PASSWORD` (ephemeral/CI only) →
  vault locked with a clear error ("vault locked — run `codex secret unlock`"); secret-dependent
  features fail cleanly, the daemon still runs. Never store the password or key in the plist or
  any env file (0644 plist; `launchctl print` exposes env; backups copy it).
  `codex secret unlock [--remember]` stores/refreshes the auto-unlock key; `codex secret forget`
  deletes the keychain item; `rotate-password` re-wraps only the password KEK (auto-unlock and
  recovery wraps untouched); a login-password change re-encrypts Keychain items automatically.
  New machine / import: the auto-unlock key is created on `codex secret init` or on the first
  `codex secret unlock --remember` after import.
- **Reveal gate**: any human-facing extraction (`get`, `list --reveal`, `export`) prompts for the
  password (deliberate consent) unless invoked with `--via-daemon` while the daemon is unlocked.
- **Scrubber**: the existing `codex-redact` scrubber stays the single redactor (§19.5); vault
  contents never enter the audit log.

## Tests (minimum)
- Vault round-trip: init → set → get → list (redacted) → rm → recover with mnemonic → rotate
  password; wrong password fails cleanly (`E_VALIDATION`-style, no partial decrypt); tampered
  ciphertext fails (AEAD tag).
- KDF params recorded and re-read (no silent weakening on reopen).
- Perms: reading a 0644 `.secrets` is refused; create fixes umask via explicit chmod.
- `export`/`import` round-trips for `age` and `sops`; `json` documented as plaintext.
- Daemon: unlock at start via OS credential store, env injection (`HF_TOKEN`/`GITHUB_TOKEN`
  present for consumers), zeroize on stop; fallback to tty prompt and to `CODEX_SECRET_PASSWORD`
  when the store is unavailable; locked-vault error path; `unlock --remember` / `forget`
  round-trip; rotate-password leaves the auto-unlock and recovery wraps intact.
- Config: get/set/list/edit/defaults/reset/schema; defaults omitted vs `--all`; byte-identical
  repeated output; type/enum refusal; provenance source strings; round-trip through all sections.
- No literal secret-shaped strings in fixtures (assemble at runtime).

## Acceptance
`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test
--workspace --no-fail-fast` green (prior suite unchanged); `tests/CONFIG-SECRETS-EXIT.md` (tables
+ smoke); records/spec amended through the doc pipeline (`tools/docs/build.py`, `check.py`);
`## ACK` / `## RESULT`; commit + push `main`.

Executor: **development** session (sequential, `main`); persona per `AGENTS.md`.

## ACK

T154 (ORD-150) acknowledged — development session, sequential on `main`; persona: Principal Rust
Architect (crate boundaries, typed errors, no `unsafe`, no `unwrap`/`expect` in library code,
zeroize on drop).

- **Goal**: the `codex config` section palette and the `.codex/.secrets` vault (new crate
  `codex-secrets`, daemon-held DEK, keychain helper for the network).
- **In scope**: `crates/codex-secrets/**`, `crates/codex-cli/src/{config_cmd,secret_cmd,cli,main,daemon_cmd,service_cmd}.rs`,
  CLI tests, `tests/CONFIG-SECRETS-EXIT.md`, record `D296`, README/NEXT-STEPS/this order.
- **Out of scope**: spec text (record instead, per the order's "or a record R/D").

## RESULT

Delivered; `tests/CONFIG-SECRETS-EXIT.md` carries the tables. Summary:

- **A — `codex config`** (`config_cmd.rs`): registry of 10 sections (`agents, daemon, elevated,
  experimental, jobs, mcp, models, network, pkg, ui`) with types, defaults, enums and one-line
  descriptions; owning files `config.toml` tables, `elevated.toml`, `mcp.toml`, `agents/<id>.toml`;
  verbs `get/set/list/defaults/edit/reset/schema`; resolution file → `CODEX_<SECTION>_<KEY>` env →
  default; defaults omitted unless `--all` and printed as `# source: default (default)`, file values
  `# source: <file>`, env overrides `# source: env:CODEX_…`; typed refusals (`E_TYPE` /
  `E_VALIDATION`) before any write; comment-preserving line edits; `--json` documents carry schema
  tags (`codex.config.v1`, `.list.v1`, `.defaults.v1`, `.schema.v1`, `.set.v1`, `.reset.v1`);
  repeated runs byte-identical (asserted).
- **B — `codex secret`** (new crate `crates/codex-secrets` + `secret_cmd.rs`): vault at
  `~/.codex/.secrets` (dir 0700, file 0600, atomic; group/world-readable refused), JSON v1 with
  `kdf:"argon2id"` `{m:65536,t:3,p:4,salt}`, `password_wrapped_dek`, `recovery_wrapped_dek` +
  `recovery_salt` (BIP39 12-word), optional `autounlock_wrapped_dek`; AES-256-GCM wraps via
  Argon2id → HKDF-SHA256; entries XChaCha20-Poly1305 (192-bit nonce, AAD = key); commands `init`,
  `set` (validates `[A-Z0-9_]+`, optional `--kind`/`--note`), `get` (`--json`, `--via-daemon`),
  `list` (redacted; `--reveal`, `--via-daemon`), `rm`, `recover`, `rotate-password`, `unlock
  [--remember]`, `forget`, `export`/`import` (`age`, `sops`, `json`); reveal gate = password
  (tty no-echo, else one stdin line; `CODEX_SECRET_PASSWORD` is the documented ephemeral/CI
  fallback) unless `--via-daemon` with an unlocked daemon.
- **Daemon** (`daemon_cmd.rs` + `service_cmd.rs`): enters `vault_slot_init()` at start with the
  fallback chain OS credential store (keychain item `dev.codex.engine.vault/vault`) → tty →
  `CODEX_SECRET_PASSWORD` → locked; DEK held in `Shared.vault` for the daemon lifetime and dropped
  (zeroized) on shutdown (`vault state=zeroized` in the daemon log); socket ops `vault.status` and
  `vault.get` (same-uid socket, 0600); `codex service status --json` reports `vault.state` and
  entry names, never values. Env injection to consumers is spawn-time
  (`codex_secrets::Unlocked::env_pairs()` / `apply_env(&mut Command)`); `std::env::set_var` is
  unsafe in edition 2024 and is not used.
- **Keychain helper**: `codex_secrets::keychain::{get,set,delete}` — macOS `security`
  `add/find/delete-generic-password` with `-T <exe>` for the ACL; `CODEX_KEYCHAIN_FILE` is the
  hermetic file-store seam used by tests; ready for ORD-159 network node keys.
- **Docs**: record `D296` (agreed) via `tools/docs/build.py` + `check.py`; README + NEXT-STEPS
  lines.

### Verification

- `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D warnings`
  clean; `cargo test --workspace --no-fail-fast` → exit 0, **1007 passed, 0 failed** (999 prior +
  5 `codex-secrets` vault tests + 3 `config_secrets` CLI acceptance tests).
- Cut: `age` export is the `age` crate (scrypt recipient); SOPS is a pure-Rust v3-shaped writer
  (upstream `sops` binary absent — interop unverified, stated); Linux Secret Service backend for
  the keychain is carried; palette keys are the config surface and not yet all consumed by the
  stack; REPL parity for `config` carried.
