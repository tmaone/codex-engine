//! BIP39 12-word recovery mnemonics (128-bit entropy).

use crate::error::{Result, SecretsError};

/// A fresh 12-word mnemonic and its 16-byte entropy.
pub fn new_mnemonic() -> Result<(String, [u8; 16])> {
    let bytes = crate::kdf::random_bytes(16)?;
    let mut entropy = [0u8; 16];
    entropy.copy_from_slice(&bytes);
    let mnemonic = bip39::Mnemonic::from_entropy(&entropy)
        .map_err(|error| SecretsError::Crypto(format!("mnemonic: {error}")))?;
    Ok((mnemonic.to_string(), entropy))
}

/// The 16-byte entropy of a 12-word phrase.
pub fn entropy_of(phrase: &str) -> Result<[u8; 16]> {
    let normalized = phrase.split_whitespace().collect::<Vec<_>>().join(" ");
    let mnemonic = bip39::Mnemonic::parse(normalized)
        .map_err(|error| SecretsError::Format(format!("recovery phrase: {error}")))?;
    let bytes = mnemonic.to_entropy();
    bytes
        .try_into()
        .map_err(|_| SecretsError::Format("recovery phrase is not 12 words".to_string()))
}
