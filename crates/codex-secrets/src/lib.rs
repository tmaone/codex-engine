//! `codex-secrets` — the `.codex/.secrets` encrypted vault (ORD-150, T154) and the one OS
//! credential-store helper the network reuses.
//!
//! Layout: `~/.codex/.secrets` (dir 0700, file 0600), JSON version 1:
//! `{version, created_at, kdf:"argon2id", kdf_params:{m,t,p,salt}, password_wrapped_dek,
//! recovery_wrapped_dek, recovery_salt, autounlock_wrapped_dek?, entries:{NAME:{ciphertext, nonce,
//! created_at, updated_at, kind?, note?}}}`.
//!
//! * DEK — 32 CSPRNG bytes, generated at `init`, never stored in the clear.
//! * Password KEK — Argon2id (m=64 MiB, t=3, p=4) → HKDF-SHA256 → AES-256-GCM wraps the DEK.
//! * Recovery KEK — BIP39 12 words (128-bit entropy) → Argon2id → HKDF → AES-256-GCM wraps the DEK.
//! * Auto-unlock KEK — a random 32-byte key kept in the OS credential store (see [`keychain`]).
//! * Entry values — XChaCha20-Poly1305 under the DEK, random 192-bit nonce, AAD = key name.

pub mod error;
pub mod export;
pub mod kdf;
pub mod keychain;
pub mod mnemonic;
pub mod perms;
pub mod sops;
pub mod vault;

pub use error::{Result, SecretsError};
pub use vault::{EntryMeta, Unlocked, VAULT_VERSION, Vault};
