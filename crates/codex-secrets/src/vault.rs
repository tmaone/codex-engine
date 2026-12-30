//! The vault document: header (KDF + three DEK wraps) + encrypted entries.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::error::{Result, SecretsError};
use crate::kdf::{self, KdfParams, Wrapped};
use crate::perms;

/// The vault format version.
pub const VAULT_VERSION: u32 = 1;
/// Default Argon2id memory (64 MiB, in KiB).
pub const DEFAULT_M_KIB: u32 = 65_536;
/// Default Argon2id iterations.
pub const DEFAULT_T: u32 = 3;
/// Default Argon2id parallelism.
pub const DEFAULT_P: u32 = 4;

/// One encrypted entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// XChaCha20-Poly1305 ciphertext (base64).
    pub ciphertext: String,
    /// The 192-bit nonce (base64).
    pub nonce: String,
    /// When the entry was first written (unix seconds).
    pub created_at: u64,
    /// When it was last written (unix seconds).
    pub updated_at: u64,
    /// An optional kind (`token`, `private-key`, `cert`, `join-token`, `lease`, …).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// An optional one-line note.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// The on-disk vault (JSON, version 1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VaultDoc {
    /// Format version (1).
    pub version: u32,
    /// When the vault was created (unix seconds).
    pub created_at: u64,
    /// The KDF name (`argon2id`).
    pub kdf: String,
    /// The recorded KDF parameters.
    pub kdf_params: KdfParams,
    /// DEK wrapped by the password KEK.
    pub password_wrapped_dek: Wrapped,
    /// DEK wrapped by the recovery KEK (BIP39 entropy).
    pub recovery_wrapped_dek: Wrapped,
    /// The recovery salt (base64, 16 bytes).
    pub recovery_salt: String,
    /// DEK wrapped by the auto-unlock key from the OS credential store.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub autounlock_wrapped_dek: Option<Wrapped>,
    /// The encrypted entries, by name.
    #[serde(default)]
    pub entries: BTreeMap<String, Entry>,
}

/// A vault file and its parsed header.
#[derive(Debug, Clone)]
pub struct Vault {
    path: PathBuf,
    doc: VaultDoc,
}

/// The unwrapped DEK, held for the lifetime of its owner (daemon or CLI command).
#[derive(Debug, Clone)]
pub struct Unlocked {
    dek: Zeroizing<[u8; 32]>,
}

impl Unlocked {
    fn new(dek: [u8; 32]) -> Self {
        Self {
            dek: Zeroizing::new(dek),
        }
    }

    /// The raw DEK bytes (for wrapping in tests and for `apply_env`).
    pub fn dek_bytes(&self) -> &[u8] {
        self.dek.as_ref()
    }
}

/// The metadata of one entry (never the value).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntryMeta {
    /// The entry name.
    pub name: String,
    /// When it was first written (unix seconds).
    pub created_at: u64,
    /// When it was last written (unix seconds).
    pub updated_at: u64,
    /// The optional kind.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// The optional note.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// The ciphertext length in bytes (what the vault stores).
    pub ciphertext_bytes: usize,
}

/// Validate a secret name: `[A-Z0-9_]+`.
pub fn validate_name(name: &str) -> Result<()> {
    let ok = !name.is_empty()
        && name.len() <= 64
        && name
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_');
    if ok {
        Ok(())
    } else {
        Err(SecretsError::BadName(name.to_string()))
    }
}

/// The default vault path: `~/.codex/.secrets`.
pub fn default_path(home: &Path) -> PathBuf {
    home.join(".codex").join(".secrets")
}

impl Vault {
    /// The vault path.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The parsed document.
    pub fn doc(&self) -> &VaultDoc {
        &self.doc
    }

    /// Whether an auto-unlock wrap is present.
    pub fn has_auto_unlock(&self) -> bool {
        self.doc.autounlock_wrapped_dek.is_some()
    }

    /// The KDF parameters recorded in the header.
    pub fn kdf_params(&self) -> &KdfParams {
        &self.doc.kdf_params
    }

    /// Create a new vault: random DEK, password wrap, 12-word recovery wrap. Returns the vault, the
    /// unlocked DEK and the recovery mnemonic (shown once).
    pub fn init(path: &Path, password: &str, now: u64) -> Result<(Self, Unlocked, String)> {
        if path.exists() {
            return Err(SecretsError::Format(format!(
                "a vault already exists at `{}`",
                path.display()
            )));
        }
        if password.is_empty() {
            return Err(SecretsError::Format(
                "the password cannot be empty".to_string(),
            ));
        }
        let dek_vec = kdf::random_bytes(32)?;
        let mut dek = [0u8; 32];
        dek.copy_from_slice(&dek_vec);
        let salt = kdf::b64(&kdf::random_bytes(16)?);
        let params = KdfParams {
            m: DEFAULT_M_KIB,
            t: DEFAULT_T,
            p: DEFAULT_P,
            salt,
        };
        let password_kek = kdf::password_kek(password, &params)?;
        let password_wrapped_dek = kdf::wrap(&password_kek, &dek)?;
        let (phrase, entropy) = crate::mnemonic::new_mnemonic()?;
        let recovery_salt = kdf::b64(&kdf::random_bytes(16)?);
        let recovery_kek = kdf::recovery_kek(
            &entropy,
            &kdf::unb64(&recovery_salt)?,
            DEFAULT_M_KIB,
            DEFAULT_T,
            DEFAULT_P,
        )?;
        let recovery_wrapped_dek = kdf::wrap(&recovery_kek, &dek)?;
        let doc = VaultDoc {
            version: VAULT_VERSION,
            created_at: now,
            kdf: "argon2id".to_string(),
            kdf_params: params,
            password_wrapped_dek,
            recovery_wrapped_dek,
            recovery_salt,
            autounlock_wrapped_dek: None,
            entries: BTreeMap::new(),
        };
        let vault = Self {
            path: path.to_path_buf(),
            doc,
        };
        vault.save()?;
        Ok((vault, Unlocked::new(dek), phrase))
    }

    /// Open an existing vault: permission check, parse, header validation.
    pub fn open(path: &Path) -> Result<Self> {
        if !path.is_file() {
            return Err(SecretsError::Io(format!(
                "no vault at `{}`: run `codex secret init`",
                path.display()
            )));
        }
        perms::check_private_file(path)?;
        let text = std::fs::read_to_string(path)
            .map_err(|error| SecretsError::Io(format!("{}: {error}", path.display())))?;
        let doc: VaultDoc = serde_json::from_str(&text)
            .map_err(|error| SecretsError::Format(format!("vault JSON: {error}")))?;
        if doc.version != VAULT_VERSION {
            return Err(SecretsError::Format(format!(
                "unsupported vault version {} (this build reads {VAULT_VERSION})",
                doc.version
            )));
        }
        if doc.kdf != "argon2id" {
            return Err(SecretsError::Format(format!(
                "unsupported KDF `{}`",
                doc.kdf
            )));
        }
        if doc.kdf_params.m < 16 || doc.kdf_params.t < 1 || doc.kdf_params.p < 1 {
            return Err(SecretsError::Format(
                "the vault records KDF parameters that are too weak or malformed".to_string(),
            ));
        }
        Ok(Self {
            path: path.to_path_buf(),
            doc,
        })
    }

    /// Write the vault (atomic, 0600, directory 0700).
    pub fn save(&self) -> Result<()> {
        let text = serde_json::to_string_pretty(&self.doc)
            .map_err(|error| SecretsError::Format(error.to_string()))?;
        perms::write_private_atomic(&self.path, text.as_bytes())
    }

    /// Unlock with the password.
    pub fn unlock(&self, password: &str) -> Result<Unlocked> {
        let kek = kdf::password_kek(password, &self.doc.kdf_params)?;
        let dek = kdf::unwrap(&kek, &self.doc.password_wrapped_dek)?;
        Ok(Unlocked::new(dek))
    }

    /// Unlock with the 12-word recovery phrase.
    pub fn unlock_recovery(&self, phrase: &str) -> Result<Unlocked> {
        let entropy = crate::mnemonic::entropy_of(phrase)?;
        let kek = kdf::recovery_kek(
            &entropy,
            &kdf::unb64(&self.doc.recovery_salt)?,
            self.doc.kdf_params.m,
            self.doc.kdf_params.t,
            self.doc.kdf_params.p,
        )?;
        let dek = kdf::unwrap(&kek, &self.doc.recovery_wrapped_dek)?;
        Ok(Unlocked::new(dek))
    }

    /// Unlock with the 32-byte auto-unlock key from the OS credential store.
    pub fn unlock_auto(&self, key: &[u8; 32]) -> Result<Unlocked> {
        let wrapped = self
            .doc
            .autounlock_wrapped_dek
            .as_ref()
            .ok_or(SecretsError::NoAutoUnlock)?;
        let kek = kdf::autounlock_kek(key)?;
        let dek = kdf::unwrap(&kek, wrapped)?;
        Ok(Unlocked::new(dek))
    }

    /// Seal `value` under `NAME` (create or replace) and save.
    pub fn set(&mut self, unlocked: &Unlocked, name: &str, value: &str, now: u64) -> Result<()> {
        validate_name(name)?;
        let (ciphertext, nonce) = kdf::seal_entry(&unlocked.dek, name, value.as_bytes())?;
        let existing = self.doc.entries.get(name).cloned();
        let entry = Entry {
            ciphertext,
            nonce,
            created_at: existing
                .as_ref()
                .map(|entry| entry.created_at)
                .unwrap_or(now),
            updated_at: now,
            kind: existing.as_ref().and_then(|entry| entry.kind.clone()),
            note: existing.as_ref().and_then(|entry| entry.note.clone()),
        };
        self.doc.entries.insert(name.to_string(), entry);
        self.save()
    }

    /// Set the optional kind/note metadata of an existing entry.
    pub fn annotate(
        &mut self,
        name: &str,
        kind: Option<String>,
        note: Option<String>,
    ) -> Result<()> {
        let entry = self
            .doc
            .entries
            .get_mut(name)
            .ok_or_else(|| SecretsError::NotFound(name.to_string()))?;
        entry.kind = kind;
        entry.note = note;
        self.save()
    }

    /// Reveal one value (needs the unlocked DEK).
    pub fn get(&self, unlocked: &Unlocked, name: &str) -> Result<String> {
        let entry = self
            .doc
            .entries
            .get(name)
            .ok_or_else(|| SecretsError::NotFound(name.to_string()))?;
        let plain = kdf::open_entry(&unlocked.dek, name, &entry.ciphertext, &entry.nonce)?;
        String::from_utf8(plain)
            .map_err(|_| SecretsError::Format(format!("`{name}` is not UTF-8 text")))
    }

    /// Every entry's metadata, by name.
    pub fn list(&self) -> Vec<EntryMeta> {
        self.doc
            .entries
            .iter()
            .map(|(name, entry)| EntryMeta {
                name: name.clone(),
                created_at: entry.created_at,
                updated_at: entry.updated_at,
                kind: entry.kind.clone(),
                note: entry.note.clone(),
                ciphertext_bytes: entry.ciphertext.len() * 3 / 4,
            })
            .collect()
    }

    /// Remove an entry; `true` when it existed.
    pub fn remove(&mut self, name: &str) -> Result<bool> {
        let existed = self.doc.entries.remove(name).is_some();
        if existed {
            self.save()?;
        }
        Ok(existed)
    }

    /// Re-wrap the DEK under a new password (recovery and auto-unlock wraps untouched).
    pub fn rotate_password(
        &mut self,
        unlocked: &Unlocked,
        new_password: &str,
        new_salt: Option<&str>,
    ) -> Result<()> {
        if new_password.is_empty() {
            return Err(SecretsError::Format(
                "the password cannot be empty".to_string(),
            ));
        }
        let mut params = self.doc.kdf_params.clone();
        if let Some(salt) = new_salt {
            params.salt = salt.to_string();
        }
        let dek: [u8; 32] = unlocked
            .dek_bytes()
            .try_into()
            .map_err(|_| SecretsError::Format("internal: DEK is not 32 bytes".to_string()))?;
        let kek = kdf::password_kek(new_password, &params)?;
        self.doc.kdf_params = params;
        self.doc.password_wrapped_dek = kdf::wrap(&kek, &dek)?;
        self.save()
    }

    /// Recover with the mnemonic: unlock via the recovery wrap, then re-wrap the password.
    pub fn recover(&mut self, phrase: &str, new_password: &str) -> Result<Unlocked> {
        let unlocked = self.unlock_recovery(phrase)?;
        self.rotate_password(&unlocked, new_password, None)?;
        Ok(unlocked)
    }

    /// Enable auto-unlock: wrap the DEK under the 32-byte key from the OS credential store.
    pub fn enable_auto_unlock(&mut self, unlocked: &Unlocked, key: &[u8; 32]) -> Result<()> {
        let dek: [u8; 32] = unlocked
            .dek_bytes()
            .try_into()
            .map_err(|_| SecretsError::Format("internal: DEK is not 32 bytes".to_string()))?;
        let kek = kdf::autounlock_kek(key)?;
        self.doc.autounlock_wrapped_dek = Some(kdf::wrap(&kek, &dek)?);
        self.save()
    }

    /// Drop the auto-unlock wrap (the keychain item itself is deleted by the caller).
    pub fn disable_auto_unlock(&mut self) -> Result<bool> {
        let existed = self.doc.autounlock_wrapped_dek.take().is_some();
        if existed {
            self.save()?;
        }
        Ok(existed)
    }
}
