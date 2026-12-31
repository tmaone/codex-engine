//! The error type of the vault.

use std::fmt;

/// Anything the vault can refuse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SecretsError {
    /// Filesystem or permission failure.
    Io(String),
    /// A malformed vault, export or argument.
    Format(String),
    /// The vault file is readable by group or others.
    Perms(String),
    /// Argon2 / AEAD failure.
    Crypto(String),
    /// The password (or recovery phrase, or auto-unlock key) does not unwrap the DEK.
    WrongPassword,
    /// The vault has no auto-unlock wrap.
    NoAutoUnlock,
    /// A name is not `[A-Z0-9_]+`.
    BadName(String),
    /// No entry with that name.
    NotFound(String),
    /// The OS credential store failed.
    Keychain(String),
    /// The OS credential store is locked (the user is not present to unlock it): the caller
    /// falls back to the file or reports E_KEYRING_LOCKED — never a crash (T187).
    KeychainLocked(String),
    /// Export / import failure.
    Export(String),
}

impl fmt::Display for SecretsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SecretsError::Io(message) => write!(f, "vault io: {message}"),
            SecretsError::Format(message) => write!(f, "vault format: {message}"),
            SecretsError::Perms(message) => write!(f, "vault permissions: {message}"),
            SecretsError::Crypto(message) => write!(f, "vault crypto: {message}"),
            SecretsError::WrongPassword => write!(f, "the password does not unlock this vault"),
            SecretsError::NoAutoUnlock => write!(f, "the vault has no auto-unlock key"),
            SecretsError::BadName(name) => write!(f, "invalid secret name `{name}` ([A-Z0-9_]+)"),
            SecretsError::NotFound(name) => write!(f, "no secret named `{name}`"),
            SecretsError::Keychain(message) => write!(f, "keychain: {message}"),
            SecretsError::KeychainLocked(message) => {
                write!(f, "keychain locked: {message}")
            }
            SecretsError::Export(message) => write!(f, "export: {message}"),
        }
    }
}

impl std::error::Error for SecretsError {}

/// The crate result.
pub type Result<T> = std::result::Result<T, SecretsError>;
