//! The one OS credential-store abstraction (ORD-150; reused by ORD-159 for network node keys).
//!
//! macOS: generic-password items in the login Keychain, service `dev.codex.engine.*`
//! (`security find-generic-password -w -s <service> -a <account>`, `security add-generic-password
//! -U -T <exe> -s <service> -a <account> -w`, `security delete-generic-password`). The `-T`
//! access list limits the item to the codex binary.
//!
//! Elsewhere — and in tests — the store is a 0600 JSON file: `CODEX_KEYCHAIN_FILE` when set
//! (hermetic seam), else `~/.codex/keychain.json` (the documented file fallback; Linux Secret
//! Service via the keyring crate is the carried item).

use std::path::PathBuf;
#[cfg(target_os = "macos")]
use std::process::Command;

use crate::error::{Result, SecretsError};

/// The vault's auto-unlock item service name.
pub const VAULT_SERVICE: &str = "dev.codex.engine.vault";
/// The vault's auto-unlock item account name.
pub const VAULT_ACCOUNT: &str = "vault";

fn secret_char_ok(byte: u8) -> bool {
    (0x21..=0x7e).contains(&byte)
}

fn file_store_path() -> PathBuf {
    if let Some(path) = std::env::var_os("CODEX_KEYCHAIN_FILE").filter(|value| !value.is_empty()) {
        return PathBuf::from(path);
    }
    let home = std::env::var_os("HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    home.join(".codex").join("keychain.json")
}

#[cfg(target_os = "macos")]
fn os_available() -> bool {
    std::env::var_os("CODEX_KEYCHAIN_FILE").is_none()
}

#[cfg(not(target_os = "macos"))]
fn os_available() -> bool {
    false
}

fn read_file_store() -> Result<serde_json::Map<String, serde_json::Value>> {
    let path = file_store_path();
    if !path.is_file() {
        return Ok(serde_json::Map::new());
    }
    let text = std::fs::read_to_string(&path)
        .map_err(|error| SecretsError::Keychain(format!("{}: {error}", path.display())))?;
    let value: serde_json::Value = serde_json::from_str(&text)
        .map_err(|error| SecretsError::Keychain(format!("{}: {error}", path.display())))?;
    Ok(value.as_object().cloned().unwrap_or_default())
}

fn write_file_store(map: &serde_json::Map<String, serde_json::Value>) -> Result<()> {
    let path = file_store_path();
    let text = serde_json::to_string_pretty(&serde_json::Value::Object(map.clone()))
        .map_err(|error| SecretsError::Keychain(error.to_string()))?;
    crate::perms::write_private_atomic(&path, text.as_bytes())
        .map_err(|error| SecretsError::Keychain(error.to_string()))
}

fn item_id(service: &str, account: &str) -> String {
    format!("{service}/{account}")
}

/// Read a secret from the OS credential store (`None` when absent).
pub fn get(service: &str, account: &str) -> Result<Option<String>> {
    if os_available() {
        return macos::get(service, account);
    }
    // the file seam can simulate a locked store (tests): a sibling `<path>.locked` marker
    if file_store_path().with_extension("locked").is_file() {
        return Err(SecretsError::KeychainLocked(
            "the credential store is locked (`.locked` marker)".to_string(),
        ));
    }
    Ok(read_file_store()?
        .get(&item_id(service, account))
        .and_then(|value| value.as_str().map(str::to_string)))
}

/// Store (or replace) a secret in the OS credential store.
pub fn set(service: &str, account: &str, secret: &str) -> Result<()> {
    if !os_available() && file_store_path().with_extension("locked").is_file() {
        return Err(SecretsError::KeychainLocked(
            "the credential store is locked (`.locked` marker)".to_string(),
        ));
    }
    if secret.is_empty() || !secret.bytes().all(secret_char_ok) {
        return Err(SecretsError::Keychain(
            "the secret must be printable ASCII without whitespace".to_string(),
        ));
    }
    if os_available() {
        return macos::set(service, account, secret);
    }
    let mut map = read_file_store()?;
    map.insert(item_id(service, account), serde_json::json!(secret));
    write_file_store(&map)
}

/// Delete a secret from the OS credential store; returns whether an item existed.
pub fn delete(service: &str, account: &str) -> Result<bool> {
    if os_available() {
        return macos::delete(service, account);
    }
    let mut map = read_file_store()?;
    let existed = map.remove(&item_id(service, account)).is_some();
    write_file_store(&map)?;
    Ok(existed)
}

/// Whether a `security` error message names a locked keychain (errSecInteractionNotAllowed
/// -25308, or the keychain was locked mid-operation).
#[cfg(target_os = "macos")]
fn locked_message(stderr: &str) -> bool {
    let lower = stderr.to_ascii_lowercase();
    lower.contains("user interaction is not allowed")
        || lower.contains("keychain is locked")
        || lower.contains("keychain locked")
        || stderr.contains("-25308")
}

#[cfg(target_os = "macos")]
mod macos {
    use super::*;

    pub(super) fn get(service: &str, account: &str) -> Result<Option<String>> {
        let output = Command::new("/usr/bin/security")
            .args(["find-generic-password", "-w", "-s", service, "-a", account])
            .output()
            .map_err(|error| SecretsError::Keychain(format!("security: {error}")))?;
        if output.status.success() {
            let text = String::from_utf8_lossy(&output.stdout)
                .trim_end()
                .to_string();
            return Ok(Some(text));
        }
        let stderr = String::from_utf8_lossy(&output.stderr);
        if stderr.contains("could not be found") || output.status.code() == Some(44) {
            return Ok(None);
        }
        if locked_message(&stderr) {
            return Err(SecretsError::KeychainLocked(format!(
                "security: {}",
                stderr.trim()
            )));
        }
        Err(SecretsError::Keychain(format!(
            "security: {}",
            stderr.trim()
        )))
    }

    pub(super) fn set(service: &str, account: &str, secret: &str) -> Result<()> {
        let exe = std::env::current_exe()
            .map(|path| path.to_string_lossy().to_string())
            .unwrap_or_else(|_| "codex".to_string());
        let output = Command::new("/usr/bin/security")
            .args([
                "add-generic-password",
                "-U",
                "-T",
                &exe,
                "-s",
                service,
                "-a",
                account,
                "-w",
                secret,
            ])
            .output()
            .map_err(|error| SecretsError::Keychain(format!("security: {error}")))?;
        if output.status.success() {
            Ok(())
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr);
            if locked_message(&stderr) {
                return Err(SecretsError::KeychainLocked(format!(
                    "security add-generic-password: {}",
                    stderr.trim()
                )));
            }
            Err(SecretsError::Keychain(format!(
                "security add-generic-password: {}",
                stderr.trim()
            )))
        }
    }

    pub(super) fn delete(service: &str, account: &str) -> Result<bool> {
        let output = Command::new("/usr/bin/security")
            .args(["delete-generic-password", "-s", service, "-a", account])
            .output()
            .map_err(|error| SecretsError::Keychain(format!("security: {error}")))?;
        Ok(output.status.success())
    }
}

#[cfg(not(target_os = "macos"))]
mod macos {
    use super::*;

    pub(super) fn get(_service: &str, _account: &str) -> Result<Option<String>> {
        Err(SecretsError::Keychain(
            "no OS credential store on this platform (set CODEX_KEYCHAIN_FILE)".to_string(),
        ))
    }

    pub(super) fn set(_service: &str, _account: &str, _secret: &str) -> Result<()> {
        Err(SecretsError::Keychain(
            "no OS credential store on this platform (set CODEX_KEYCHAIN_FILE)".to_string(),
        ))
    }

    pub(super) fn delete(_service: &str, _account: &str) -> Result<bool> {
        Err(SecretsError::Keychain(
            "no OS credential store on this platform (set CODEX_KEYCHAIN_FILE)".to_string(),
        ))
    }
}
