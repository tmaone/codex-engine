//! Node identity (§37.1): an Ed25519 keypair, the node id (the public key fingerprint), the
//! network id (the founding node's fingerprint + the network name) and the key store.
//!
//! The key file is a 0600 file under the node's state directory; the macOS Keychain / Linux
//! kernel keyring backends are the carried item (the store takes an explicit path so a secret
//! service backend can replace the file without touching the callers). Keys are assembled at
//! runtime and never printed: the node id is the fingerprint, which is public by design.

use std::path::{Path, PathBuf};

use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};

use crate::drisl::base32_encode;
use crate::error::{NetError, Result};

/// A node's keypair.
#[derive(Debug, Clone)]
pub struct NodeKey {
    signing: SigningKey,
}

impl NodeKey {
    /// A fresh keypair from the OS entropy source.
    pub fn generate() -> Result<Self> {
        let mut seed = [0u8; 32];
        getrandom::getrandom(&mut seed).map_err(|error| NetError::Identity(error.to_string()))?;
        Ok(Self {
            signing: SigningKey::from_bytes(&seed),
        })
    }

    /// A keypair from a 32-byte seed.
    pub fn from_seed(seed: &[u8; 32]) -> Self {
        Self {
            signing: SigningKey::from_bytes(seed),
        }
    }

    /// The 32-byte public key.
    pub fn public(&self) -> [u8; 32] {
        self.signing.verifying_key().to_bytes()
    }

    /// The 32-byte seed (only for persistence; never log it).
    pub fn seed(&self) -> [u8; 32] {
        self.signing.to_bytes()
    }

    /// The node id: base32 of the public key (full fingerprint).
    pub fn node_id(&self) -> String {
        node_id_of(&self.public())
    }

    /// The short node id for display: the first 8 characters of the fingerprint.
    pub fn short_id(&self) -> String {
        short_id_of(&self.node_id())
    }

    /// Sign DRISL bytes (or any message).
    pub fn sign(&self, message: &[u8]) -> [u8; 64] {
        self.signing.sign(message).to_bytes()
    }

    /// Load a key from `path`, creating one when absent (file mode 0600).
    pub fn load_or_create(path: &Path) -> Result<Self> {
        if path.is_file() {
            let text = std::fs::read_to_string(path)
                .map_err(|error| NetError::State(error.to_string()))?;
            let bytes = decode_seed(text.trim())?;
            return Ok(Self::from_seed(&bytes));
        }
        let key = Self::generate()?;
        key.save(path)?;
        Ok(key)
    }

    /// Save the key to `path` with mode 0600.
    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|error| NetError::State(error.to_string()))?;
        }
        let text = base32_encode(&self.seed());
        std::fs::write(path, format!("{text}\n"))
            .map_err(|error| NetError::State(error.to_string()))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = std::fs::metadata(path)
                .map_err(|error| NetError::State(error.to_string()))?
                .permissions();
            perms.set_mode(0o600);
            std::fs::set_permissions(path, perms)
                .map_err(|error| NetError::State(error.to_string()))?;
        }
        Ok(())
    }
}

/// The node id of a public key: base32 of the 32 key bytes.
pub fn node_id_of(public: &[u8; 32]) -> String {
    base32_encode(public)
}

/// The short display form: the first 8 characters of the fingerprint.
pub fn short_id_of(node_id: &str) -> String {
    node_id.chars().take(8).collect()
}

/// The network id: `<name>:<founder short id>`.
pub fn network_id(name: &str, founder: &[u8; 32]) -> String {
    format!("{name}:{}", short_id_of(&node_id_of(founder)))
}

/// Verify a signature by a public key (base32 node id).
pub fn verify_signature(node_id: &str, message: &[u8], signature: &[u8]) -> Result<()> {
    let public = decode_public(node_id)?;
    let verifying = VerifyingKey::from_bytes(&public)
        .map_err(|error| NetError::Identity(format!("bad public key: {error}")))?;
    let sig_bytes: [u8; 64] = signature
        .try_into()
        .map_err(|_| NetError::Identity("signature is not 64 bytes".to_string()))?;
    let signature = Signature::from_bytes(&sig_bytes);
    verifying
        .verify(message, &signature)
        .map_err(|_| NetError::Identity("signature does not verify".to_string()))
}

/// Decode a base32 public key (the full node id) back to 32 bytes.
pub fn decode_public(node_id: &str) -> Result<[u8; 32]> {
    let bytes = base32_decode(node_id)?;
    let array: [u8; 32] = bytes
        .try_into()
        .map_err(|_| NetError::Identity("node id is not a 32-byte key".to_string()))?;
    Ok(array)
}

fn decode_seed(text: &str) -> Result<[u8; 32]> {
    let bytes = base32_decode(text)?;
    let array: [u8; 32] = bytes
        .try_into()
        .map_err(|_| NetError::Identity("seed is not 32 bytes".to_string()))?;
    Ok(array)
}

/// Decode lowercase base32 without padding (the inverse of `drisl::base32_encode`).
pub fn base32_decode(text: &str) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    let mut buffer: u32 = 0;
    let mut bits = 0u32;
    for c in text.chars() {
        if c.is_whitespace() {
            continue;
        }
        let value = match c {
            'a'..='z' => c as u32 - 'a' as u32,
            'A'..='Z' => c as u32 - 'A' as u32,
            '2'..='7' => c as u32 - '2' as u32 + 26,
            _ => return Err(NetError::Identity(format!("not base32: {c}"))),
        };
        buffer = (buffer << 5) | value;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push(((buffer >> bits) & 0xff) as u8);
        }
    }
    Ok(out)
}

/// The default key path under a state directory.
pub fn key_path(state_dir: &Path) -> PathBuf {
    state_dir.join("net").join("node.key")
}
