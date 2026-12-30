//! Key derivation and wrapping: Argon2id → HKDF-SHA256 → AES-256-GCM.

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use argon2::{Algorithm, Argon2, Params, Version};
use hkdf::Hkdf;
use serde::{Deserialize, Serialize};
use sha2::Sha256;

use crate::error::{Result, SecretsError};

/// A wrapped (encrypted) key: nonce + ciphertext, base64.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wrapped {
    /// The 96-bit nonce (base64).
    pub nonce: String,
    /// The ciphertext with its tag (base64).
    pub ciphertext: String,
}

/// The recorded Argon2id parameters (so a reopen never weakens them silently).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KdfParams {
    /// Memory in KiB.
    pub m: u32,
    /// Iterations.
    pub t: u32,
    /// Parallelism.
    pub p: u32,
    /// The salt (base64, 16 bytes).
    pub salt: String,
}

const WRAP_AAD: &[u8] = b"codex-vault-dek-v1";
const HKDF_SALT: &[u8] = b"codex-vault-v1";

/// Fill a buffer from the CSPRNG.
pub fn random_bytes(len: usize) -> Result<Vec<u8>> {
    let mut bytes = vec![0u8; len];
    getrandom::getrandom(&mut bytes)
        .map_err(|error| SecretsError::Crypto(format!("csprng: {error}")))?;
    Ok(bytes)
}

/// Base64 encode the standard alphabet.
pub fn b64(bytes: &[u8]) -> String {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

/// Base64 decode the standard alphabet.
pub fn unb64(text: &str) -> Result<Vec<u8>> {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD
        .decode(text)
        .map_err(|error| SecretsError::Format(format!("base64: {error}")))
}

/// Argon2id over `secret` with the recorded parameters → 32 bytes.
pub fn argon2id(secret: &[u8], salt: &[u8], m: u32, t: u32, p: u32) -> Result<[u8; 32]> {
    let params = Params::new(m, t, p, Some(32))
        .map_err(|error| SecretsError::Crypto(format!("argon2 params: {error}")))?;
    let argon = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut out = [0u8; 32];
    argon
        .hash_password_into(secret, salt, &mut out)
        .map_err(|error| SecretsError::Crypto(format!("argon2: {error}")))?;
    Ok(out)
}

fn hkdf(ikm: &[u8], info: &[u8]) -> Result<[u8; 32]> {
    let hk = Hkdf::<Sha256>::new(Some(HKDF_SALT), ikm);
    let mut out = [0u8; 32];
    hk.expand(info, &mut out)
        .map_err(|error| SecretsError::Crypto(format!("hkdf: {error}")))?;
    Ok(out)
}

/// The password KEK: Argon2id(password, salt) → HKDF.
pub fn password_kek(password: &str, params: &KdfParams) -> Result<[u8; 32]> {
    let salt = unb64(&params.salt)?;
    let stretched = argon2id(password.as_bytes(), &salt, params.m, params.t, params.p)?;
    hkdf(&stretched, b"password-kek")
}

/// The recovery KEK: Argon2id(mnemonic entropy, recovery_salt) → HKDF.
pub fn recovery_kek(entropy: &[u8], salt: &[u8], m: u32, t: u32, p: u32) -> Result<[u8; 32]> {
    let stretched = argon2id(entropy, salt, m, t, p)?;
    hkdf(&stretched, b"recovery-kek")
}

/// The auto-unlock KEK: HKDF over the 32-byte key from the OS credential store.
pub fn autounlock_kek(key: &[u8; 32]) -> Result<[u8; 32]> {
    hkdf(key, b"autounlock-kek")
}

/// AES-256-GCM wrap of the DEK under a KEK.
pub fn wrap(kek: &[u8; 32], dek: &[u8; 32]) -> Result<Wrapped> {
    let cipher = Aes256Gcm::new_from_slice(kek)
        .map_err(|error| SecretsError::Crypto(format!("aes-gcm key: {error}")))?;
    let nonce = random_bytes(12)?;
    let ciphertext = cipher
        .encrypt(
            Nonce::from_slice(&nonce),
            Payload {
                msg: dek,
                aad: WRAP_AAD,
            },
        )
        .map_err(|error| SecretsError::Crypto(format!("aes-gcm wrap: {error}")))?;
    Ok(Wrapped {
        nonce: b64(&nonce),
        ciphertext: b64(&ciphertext),
    })
}

/// Unwrap the DEK; a wrong KEK or a tampered ciphertext is [`SecretsError::WrongPassword`].
pub fn unwrap(kek: &[u8; 32], wrapped: &Wrapped) -> Result<[u8; 32]> {
    let cipher = Aes256Gcm::new_from_slice(kek)
        .map_err(|error| SecretsError::Crypto(format!("aes-gcm key: {error}")))?;
    let nonce = unb64(&wrapped.nonce)?;
    if nonce.len() != 12 {
        return Err(SecretsError::Format(
            "wrap nonce is not 96 bits".to_string(),
        ));
    }
    let ciphertext = unb64(&wrapped.ciphertext)?;
    let plain = cipher
        .decrypt(
            Nonce::from_slice(&nonce),
            Payload {
                msg: &ciphertext,
                aad: WRAP_AAD,
            },
        )
        .map_err(|_| SecretsError::WrongPassword)?;
    plain
        .try_into()
        .map_err(|_| SecretsError::Format("unwrapped DEK is not 32 bytes".to_string()))
}

/// XChaCha20-Poly1305 seal one entry value under the DEK (AAD = the key name).
pub fn seal_entry(dek: &[u8; 32], key: &str, value: &[u8]) -> Result<(String, String)> {
    use chacha20poly1305::{XChaCha20Poly1305, XNonce};
    let cipher = XChaCha20Poly1305::new_from_slice(dek)
        .map_err(|error| SecretsError::Crypto(format!("xchacha key: {error}")))?;
    let nonce = random_bytes(24)?;
    let ciphertext = cipher
        .encrypt(
            XNonce::from_slice(&nonce),
            Payload {
                msg: value,
                aad: key.as_bytes(),
            },
        )
        .map_err(|error| SecretsError::Crypto(format!("xchacha seal: {error}")))?;
    Ok((b64(&ciphertext), b64(&nonce)))
}

/// Open one entry value; a tampered ciphertext (or a renamed key) fails the tag.
pub fn open_entry(dek: &[u8; 32], key: &str, ciphertext: &str, nonce: &str) -> Result<Vec<u8>> {
    use chacha20poly1305::{XChaCha20Poly1305, XNonce};
    let cipher = XChaCha20Poly1305::new_from_slice(dek)
        .map_err(|error| SecretsError::Crypto(format!("xchacha key: {error}")))?;
    let nonce = unb64(nonce)?;
    if nonce.len() != 24 {
        return Err(SecretsError::Format(
            "entry nonce is not 192 bits".to_string(),
        ));
    }
    let ciphertext = unb64(ciphertext)?;
    cipher
        .decrypt(
            XNonce::from_slice(&nonce),
            Payload {
                msg: &ciphertext,
                aad: key.as_bytes(),
            },
        )
        .map_err(|_| SecretsError::Crypto("entry failed authentication".to_string()))
}
