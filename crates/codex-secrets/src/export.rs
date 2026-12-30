//! Export / import: `age` (scrypt passphrase recipient), SOPS-shaped YAML, plaintext JSON.

use std::collections::BTreeMap;
use std::io::{Read, Write};

use serde_json::{Value as JsonValue, json};

use crate::error::{Result, SecretsError};
use crate::vault::{Unlocked, Vault};

/// The plaintext JSON payload shape: `{version, entries: {NAME: value}}`.
pub fn payload(unlocked: &Unlocked, vault: &Vault) -> Result<BTreeMap<String, Vec<u8>>> {
    let mut entries = BTreeMap::new();
    for meta in vault.list() {
        entries.insert(
            meta.name.clone(),
            vault.get(unlocked, &meta.name)?.into_bytes(),
        );
    }
    Ok(entries)
}

/// Apply imported values into the vault (validating names, sealing each entry).
pub fn apply(
    vault: &mut Vault,
    unlocked: &Unlocked,
    entries: &BTreeMap<String, Vec<u8>>,
    now: u64,
) -> Result<usize> {
    let mut count = 0;
    for (name, value) in entries {
        let text = String::from_utf8(value.clone())
            .map_err(|_| SecretsError::Export(format!("`{name}` is not UTF-8 text")))?;
        vault.set(unlocked, name, &text, now)?;
        count += 1;
    }
    Ok(count)
}

/// age-encrypt bytes under a passphrase (scrypt recipient, work factor 18) → base64.
pub fn age_encrypt(passphrase: &str, plaintext: &[u8]) -> Result<String> {
    let secret = age::secrecy::SecretString::from(passphrase.to_string());
    let recipient = age::scrypt::Recipient::new(secret);
    let recipients: [&dyn age::Recipient; 1] = [&recipient];
    let encryptor = age::Encryptor::with_recipients(recipients.into_iter())
        .map_err(|error| SecretsError::Export(format!("age recipient: {error}")))?;
    let mut out = Vec::new();
    let mut writer = encryptor
        .wrap_output(&mut out)
        .map_err(|error| SecretsError::Export(format!("age wrap: {error}")))?;
    writer
        .write_all(plaintext)
        .map_err(|error| SecretsError::Export(format!("age write: {error}")))?;
    writer
        .finish()
        .map_err(|error| SecretsError::Export(format!("age finish: {error}")))?;
    Ok(crate::kdf::b64(&out))
}

/// age-decrypt a base64 blob under a passphrase.
pub fn age_decrypt(passphrase: &str, blob_b64: &str) -> Result<Vec<u8>> {
    let data = crate::kdf::unb64(blob_b64)?;
    let decryptor = age::Decryptor::new(&data[..])
        .map_err(|error| SecretsError::Export(format!("age decryptor: {error}")))?;
    let secret = age::secrecy::SecretString::from(passphrase.to_string());
    let identity = age::scrypt::Identity::new(secret);
    let identities: [&dyn age::Identity; 1] = [&identity];
    let mut reader = decryptor
        .decrypt(identities.into_iter())
        .map_err(|error| SecretsError::Export(format!("age decrypt: {error}")))?;
    let mut out = Vec::new();
    reader
        .read_to_end(&mut out)
        .map_err(|error| SecretsError::Export(format!("age read: {error}")))?;
    Ok(out)
}

/// Export the vault as an age-encrypted payload.
pub fn export_age(unlocked: &Unlocked, vault: &Vault, passphrase: &str) -> Result<Vec<u8>> {
    let entries = payload(unlocked, vault)?;
    let mut map = serde_json::Map::new();
    for (name, value) in entries {
        let text = String::from_utf8(value)
            .map_err(|_| SecretsError::Export(format!("`{name}` is not UTF-8 text")))?;
        map.insert(name, JsonValue::String(text));
    }
    let document = json!({"version": 1, "entries": JsonValue::Object(map)});
    let text = serde_json::to_string(&document)
        .map_err(|error| SecretsError::Export(error.to_string()))?;
    age_encrypt(passphrase, text.as_bytes()).map(String::into_bytes)
}

/// Import an age-encrypted payload; returns how many entries were applied.
pub fn import_age(
    vault: &mut Vault,
    unlocked: &Unlocked,
    data: &[u8],
    passphrase: &str,
    now: u64,
) -> Result<usize> {
    let blob = String::from_utf8(data.to_vec())
        .map_err(|_| SecretsError::Export("the age export is not base64 text".to_string()))?;
    let plain = age_decrypt(passphrase, &blob)?;
    let text = String::from_utf8(plain)
        .map_err(|_| SecretsError::Export("the age payload is not UTF-8".to_string()))?;
    import_json(vault, unlocked, &text, now)
}

/// Export the vault as plaintext JSON (explicitly warned: controlled migration only).
pub fn export_json(unlocked: &Unlocked, vault: &Vault) -> Result<String> {
    let entries = payload(unlocked, vault)?;
    let mut map = serde_json::Map::new();
    for (name, value) in entries {
        let text = String::from_utf8(value)
            .map_err(|_| SecretsError::Export(format!("`{name}` is not UTF-8 text")))?;
        map.insert(name, JsonValue::String(text));
    }
    serde_json::to_string_pretty(&json!({"version": 1, "entries": JsonValue::Object(map)}))
        .map_err(|error| SecretsError::Export(error.to_string()))
}

/// Import a plaintext JSON payload (`{entries: {NAME: value}}` or a bare map).
pub fn import_json(vault: &mut Vault, unlocked: &Unlocked, text: &str, now: u64) -> Result<usize> {
    let value: JsonValue = serde_json::from_str(text)
        .map_err(|error| SecretsError::Export(format!("JSON: {error}")))?;
    let object = value
        .get("entries")
        .and_then(JsonValue::as_object)
        .or_else(|| value.as_object())
        .ok_or_else(|| SecretsError::Export("the JSON has no entries object".to_string()))?;
    let mut entries = BTreeMap::new();
    for (name, entry) in object {
        let text = entry
            .as_str()
            .ok_or_else(|| SecretsError::Export(format!("`{name}` is not a string")))?;
        entries.insert(name.clone(), text.as_bytes().to_vec());
    }
    apply(vault, unlocked, &entries, now)
}

/// Export the vault as SOPS-shaped YAML.
pub fn export_sops(unlocked: &Unlocked, vault: &Vault, passphrase: &str) -> Result<String> {
    let entries = payload(unlocked, vault)?;
    crate::sops::encrypt(passphrase, &entries)
}

/// Import a SOPS-shaped YAML document.
pub fn import_sops(
    vault: &mut Vault,
    unlocked: &Unlocked,
    yaml: &str,
    passphrase: &str,
    now: u64,
) -> Result<usize> {
    let entries = crate::sops::decrypt(passphrase, yaml)?;
    apply(vault, unlocked, &entries, now)
}
