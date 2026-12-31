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

/// Linux: the Secret Service on the session bus (T191). `CODEX_KEYCHAIN_FILE` (tests) or no
/// session bus / no Secret Service → the file seam (`os_available` false), never an error.
#[cfg(target_os = "linux")]
fn os_available() -> bool {
    std::env::var_os("CODEX_KEYCHAIN_FILE").is_none() && linux::secret_service_reachable()
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn os_available() -> bool {
    false
}

/// The credential-store backend this build and host use (for status output and the tests):
/// `macos-keychain`, `secret-service`, `file` (the fallback) or `none` (no OS store, no file).
pub fn backend() -> &'static str {
    if std::env::var_os("CODEX_KEYCHAIN_FILE").is_some() {
        return "file";
    }
    #[cfg(target_os = "macos")]
    {
        "macos-keychain"
    }
    #[cfg(target_os = "linux")]
    {
        if linux::secret_service_reachable() {
            "secret-service"
        } else {
            "file"
        }
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        "none"
    }
}

/// Whether a credential-store error message names a locked store (macOS `security` /
/// Secret Service wording). One rule for every backend, so the typed `E_KEYRING_LOCKED` is the
/// same on both.
fn locked_message(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    lower.contains("user interaction is not allowed")
        || lower.contains("keychain is locked")
        || lower.contains("keychain locked")
        || lower.contains("no storage access")
        || lower.contains("collection is locked")
        || lower.contains("locked")
        || text.contains("-25308")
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
        return native::get(service, account);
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
        return native::set(service, account, secret);
    }
    let mut map = read_file_store()?;
    map.insert(item_id(service, account), serde_json::json!(secret));
    write_file_store(&map)
}

/// Delete a secret from the OS credential store; returns whether an item existed.
pub fn delete(service: &str, account: &str) -> Result<bool> {
    if os_available() {
        return native::delete(service, account);
    }
    let mut map = read_file_store()?;
    let existed = map.remove(&item_id(service, account)).is_some();
    write_file_store(&map)?;
    Ok(existed)
}

/// Whether a credential-store error message names a locked store (macOS `security` /
/// Secret Service wording). One rule for every backend, so the typed `E_KEYRING_LOCKED` is the
/// same on both. The backend modules call it (`use super::*`).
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

/// Linux: the Secret Service on the session bus through the `keyring` crate (zbus, no libdbus).
/// A locked collection is the typed `SecretsError::KeychainLocked` (`E_KEYRING_LOCKED`); no
/// session bus / no Secret Service is not an error here — `os_available` is false and the caller
/// uses the file seam.
#[cfg(target_os = "linux")]
mod linux {
    use super::*;

    /// Whether a session bus (and so a Secret Service) is reachable: `DBUS_SESSION_BUS_ADDRESS`
    /// or the per-user bus socket `$XDG_RUNTIME_DIR/bus`.
    pub(super) fn secret_service_reachable() -> bool {
        if std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_some_and(|value| !value.is_empty()) {
            return true;
        }
        if let Some(dir) = std::env::var_os("XDG_RUNTIME_DIR").filter(|value| !value.is_empty()) {
            return PathBuf::from(dir).join("bus").exists();
        }
        false
    }

    fn map_error(action: &str, error: keyring::Error) -> SecretsError {
        let text = error.to_string();
        let locked = matches!(error, keyring::Error::NoStorageAccess(_)) || locked_message(&text);
        if locked {
            SecretsError::KeychainLocked(format!("secret-service {action}: {text}"))
        } else {
            SecretsError::Keychain(format!("secret-service {action}: {text}"))
        }
    }

    pub(super) fn get(service: &str, account: &str) -> Result<Option<String>> {
        let entry =
            keyring::Entry::new(service, account).map_err(|error| map_error("entry", error))?;
        match entry.get_password() {
            Ok(secret) => Ok(Some(secret)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(error) => Err(map_error("get", error)),
        }
    }

    pub(super) fn set(service: &str, account: &str, secret: &str) -> Result<()> {
        let entry =
            keyring::Entry::new(service, account).map_err(|error| map_error("entry", error))?;
        entry
            .set_password(secret)
            .map_err(|error| map_error("set", error))
    }

    pub(super) fn delete(service: &str, account: &str) -> Result<bool> {
        let entry =
            keyring::Entry::new(service, account).map_err(|error| map_error("entry", error))?;
        match entry.delete_credential() {
            Ok(()) => Ok(true),
            Err(keyring::Error::NoEntry) => Ok(false),
            Err(error) => Err(map_error("delete", error)),
        }
    }
}

#[cfg(target_os = "linux")]
use linux as native;
#[cfg(target_os = "macos")]
use macos as native;
#[cfg(not(any(target_os = "macos", target_os = "linux")))]
use unsupported as native;

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
mod unsupported {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locked_message_recognises_every_backend_wording() {
        // macOS `security`
        assert!(locked_message("security: User interaction is not allowed."));
        assert!(locked_message("errSecInteractionNotAllowed -25308"));
        // Secret Service (zbus) on Linux
        assert!(locked_message(
            "no storage access: the collection is locked"
        ));
        assert!(locked_message("the keyring is locked"));
        // not a lock
        assert!(!locked_message("no such entry"));
        assert!(!locked_message("failed to connect to the session bus"));
    }

    #[test]
    fn backend_names_the_compiled_store() {
        let name = backend();
        assert!(
            ["macos-keychain", "secret-service", "file", "none"].contains(&name),
            "unexpected backend `{name}`"
        );
    }
}
