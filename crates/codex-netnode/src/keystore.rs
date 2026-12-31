//! Node-key storage (ORD-159, T163): the OS credential store first, a 0600 file as fallback.
//!
//! macOS Keychain / Linux store via the one [`codex_secrets::keychain`] helper (no second keychain
//! abstraction): the key lives at service `dev.codex.engine.net.<node>` (account `node-key`), with
//! a pointer item `dev.codex.engine.net.pointer` (account `state-<hash of the state dir>`) naming
//! the node whose key belongs to that state dir. When the store is unavailable the key falls back
//! to the 0600 file `net/key` with a warning — never silently. `CODEX_NET_KEYSTORE=file` forces the
//! file, `CODEX_KEYCHAIN_FILE` (in `codex_secrets::keychain`) selects the file-backed store seam.

use std::path::Path;

use codex_secrets::{SecretsError, keychain};

use crate::drisl::base32_encode;
use crate::error::{NetError, Result};
use crate::identity::{NodeKey, base32_decode, key_path};

/// The service prefix of a node-key item: `dev.codex.engine.net.<node>`.
pub const SERVICE_PREFIX: &str = "dev.codex.engine.net.";
/// The account name of a node-key item.
pub const KEY_ACCOUNT: &str = "node-key";
/// The pointer item's service (which node key belongs to a state dir).
pub const POINTER_SERVICE: &str = "dev.codex.engine.net.pointer";

/// Where a node key was found (or stored).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeySource {
    /// The OS credential store (or its file seam).
    Keychain,
    /// The 0600 file `net/key` (fallback).
    File,
}

impl KeySource {
    /// The name reported in `codex net status`.
    pub fn name(self) -> &'static str {
        match self {
            KeySource::Keychain => "keychain",
            KeySource::File => "file",
        }
    }
}

fn file_mode() -> bool {
    matches!(std::env::var("CODEX_NET_KEYSTORE").as_deref(), Ok("file"))
}

/// `CODEX_NET_KEYSTORE=file`: the file is the store (a locked store never falls back silently).
fn lock_fallback() -> bool {
    matches!(std::env::var("CODEX_NET_KEYSTORE").as_deref(), Ok("file"))
}

/// The pointer account of a state directory: `state-<16 hex of blake3(path)>`.
fn state_account(state_dir: &Path) -> String {
    let canonical = state_dir
        .canonicalize()
        .unwrap_or_else(|_| state_dir.to_path_buf());
    let digest = blake3::hash(canonical.to_string_lossy().as_bytes());
    format!("state-{}", &digest.to_hex()[..16])
}

/// Map a credential-store error: a locked store is the typed `E_KEYRING_LOCKED`, anything else
/// stays a state error.
fn store_error(error: SecretsError) -> NetError {
    match error {
        SecretsError::KeychainLocked(message) => NetError::KeyringLocked(message),
        other => NetError::State(format!("keystore: {other}")),
    }
}

/// The migration marker: `<state>/net/node.key.migrated.json` records the one step that moved
/// an existing 0600 file key into the credential store (node id, time, from → to).
fn migration_marker(state_dir: &Path) -> std::path::PathBuf {
    state_dir.join("net").join("node.key.migrated.json")
}

/// Migrate an existing 0600 file key into the credential store (T187): one recorded step. The
/// key is stored under its node id, the pointer item is set, the marker is written and the file
/// is removed. A locked or unavailable store leaves the file untouched and returns `Ok(None)`
/// (the file key keeps working); `Err(KeyringLocked)` is returned only when the store is locked
/// and `strict` is set.
pub fn migrate_file_key(state_dir: &Path, strict: bool) -> Result<Option<NodeKey>> {
    if file_mode() {
        return Ok(None);
    }
    let path = key_path(state_dir);
    if !path.is_file() {
        return Ok(None);
    }
    let key = NodeKey::load_or_create(&path)?;
    match store(state_dir, &key) {
        Ok(()) => {
            let marker = migration_marker(state_dir);
            if let Some(parent) = marker.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let record = serde_json::json!({
                "migrated": true,
                "node": key.node_id(),
                "at": std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(0),
                "from": "file (0600 net/node.key)",
                "to": "keychain",
            });
            let _ = std::fs::write(&marker, record.to_string());
            let _ = std::fs::remove_file(&path);
            Ok(Some(key))
        }
        Err(NetError::KeyringLocked(message)) => {
            if strict {
                Err(NetError::KeyringLocked(message))
            } else {
                Ok(None)
            }
        }
        Err(_) => Ok(None),
    }
}

fn from_store(state_dir: &Path) -> Option<NodeKey> {
    let node = keychain::get(POINTER_SERVICE, &state_account(state_dir))
        .ok()
        .flatten()?;
    let service = format!("{SERVICE_PREFIX}{node}");
    let text = keychain::get(&service, KEY_ACCOUNT).ok().flatten()?;
    let seed = base32_decode(text.trim()).ok()?;
    let seed: [u8; 32] = seed.try_into().ok()?;
    Some(NodeKey::from_seed(&seed))
}

/// Store a node key in the credential store (pointer updated to `key`'s node id).
pub fn store(state_dir: &Path, key: &NodeKey) -> Result<()> {
    if file_mode() {
        return key.save(&key_path(state_dir));
    }
    let node = key.node_id();
    let service = format!("{SERVICE_PREFIX}{node}");
    keychain::set(&service, KEY_ACCOUNT, &base32_encode(&key.seed())).map_err(store_error)?;
    keychain::set(POINTER_SERVICE, &state_account(state_dir), &node).map_err(store_error)?;
    Ok(())
}

/// Load the key for `state_dir`, creating one when `create` is set (default: credential store,
/// fallback: 0600 file with a warning).
pub fn load_or_create(state_dir: &Path, create: bool) -> Result<Option<(NodeKey, KeySource)>> {
    let path = key_path(state_dir);
    // T187: an existing 0600 file key is migrated into the credential store as one recorded step
    if path.is_file()
        && !file_mode()
        && let Some(key) = migrate_file_key(state_dir, create)?
    {
        return Ok(Some((key, KeySource::Keychain)));
    }
    if !file_mode()
        && let Some(key) = from_store(state_dir)
    {
        return Ok(Some((key, KeySource::Keychain)));
    }
    if path.is_file() {
        return NodeKey::load_or_create(&path).map(|key| Some((key, KeySource::File)));
    }
    if !create {
        return Ok(None);
    }
    let key = NodeKey::generate()?;
    if !file_mode() {
        match store(state_dir, &key) {
            Ok(()) => return Ok(Some((key, KeySource::Keychain))),
            Err(error @ NetError::KeyringLocked(_)) if create && !lock_fallback() => {
                return Err(error);
            }
            Err(error) => {
                eprintln!(
                    "warning: the OS credential store is unavailable ({error}); the node key falls back to the 0600 file {}",
                    path.display()
                );
            }
        }
    }
    key.save(&path)?;
    Ok(Some((key, KeySource::File)))
}

/// Where a key currently lives for `state_dir` (without creating one).
pub fn source(state_dir: &Path) -> Option<KeySource> {
    // T187: an existing 0600 file key moves into the credential store as one recorded step
    if !file_mode() && key_path(state_dir).is_file() {
        let _ = migrate_file_key(state_dir, false);
    }
    if !file_mode() && from_store(state_dir).is_some() {
        return Some(KeySource::Keychain);
    }
    if key_path(state_dir).is_file() {
        return Some(KeySource::File);
    }
    // the keychain may hold the key under a pointer we cannot see without the store being usable
    if !file_mode()
        && keychain::get(POINTER_SERVICE, &state_account(state_dir))
            .ok()
            .flatten()
            .is_some()
    {
        return Some(KeySource::Keychain);
    }
    None
}
