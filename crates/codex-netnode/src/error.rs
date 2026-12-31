//! The crate's typed error.

use std::fmt;

/// A network-node error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NetError {
    /// DRISL encoding/decoding refused the bytes.
    Drisl(String),
    /// Key material, signatures, seeds.
    Identity(String),
    /// A roster event, invite or log problem.
    Roster(String),
    /// A protocol frame or op problem.
    Protocol(String),
    /// A transport failure (dial, bind, read, write).
    Transport(String),
    /// A grant refusal: capability, scope or expiry.
    Denied(String),
    /// A missing object (path, share, bundle, job).
    NotFound(String),
    /// Invalid input.
    Validation(String),
    /// A state file problem.
    State(String),
    /// The OS credential store is locked: typed, never a crash (the file fallback answers
    /// when a key is already there; the caller may retry with CODEX_NET_KEYSTORE=file).
    KeyringLocked(String),
}

impl fmt::Display for NetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NetError::Drisl(message) => write!(f, "DRISL: {message}"),
            NetError::Identity(message) => write!(f, "identity: {message}"),
            NetError::Roster(message) => write!(f, "roster: {message}"),
            NetError::Protocol(message) => write!(f, "protocol: {message}"),
            NetError::Transport(message) => write!(f, "transport: {message}"),
            NetError::Denied(message) => write!(f, "grant denied: {message}"),
            NetError::NotFound(message) => write!(f, "not found: {message}"),
            NetError::Validation(message) => write!(f, "invalid: {message}"),
            NetError::State(message) => write!(f, "state: {message}"),
            NetError::KeyringLocked(message) => write!(f, "E_KEYRING_LOCKED: {message}"),
        }
    }
}

impl std::error::Error for NetError {}

/// The crate's result.
pub type Result<T> = std::result::Result<T, NetError>;
