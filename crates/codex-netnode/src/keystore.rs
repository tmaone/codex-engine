//! Node-key storage (ORD-159, T163): the OS credential store first, a 0600 file as fallback.
//!
//! macOS Keychain / Linux store via the one [`codex_secrets::keychain`] helper (no second keychain
//! abstraction): the key lives at service `dev.codex.engine.net.<node>` (account `node-key`), with
//! a pointer item `dev.codex.engine.net.pointer` (account `state-<hash of the state dir>`) naming
//! the node whose key belongs to that state dir. When the store is unavailable the key falls back
//! to the 0600 file `net/key` with a warning — never silently. `CODEX_NET_KEYSTORE=file` forces the
//! file, `CODEX_KEYCHAIN_FILE` (in `codex_secrets::keychain`) selects the file-backed store seam.

use std::path::Path;

use codex_secrets::keychain;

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

/// The pointer account of a state directory: `state-<16 hex of blake3(path)>`.
fn state_account(state_dir: &Path) -> String {
    let canonical = state_dir
        .canonicalize()
        .unwrap_or_else(|_| state_dir.to_path_buf());
    let digest = blake3::hash(canonical.to_string_lossy().as_bytes());
    format!("state-{}", &digest.to_hex()[..16])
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
    keychain::set(&service, KEY_ACCOUNT, &base32_encode(&key.seed()))
        .map_err(|error| NetError::State(format!("keystore: {error}")))?;
    keychain::set(POINTER_SERVICE, &state_account(state_dir), &node)
        .map_err(|error| NetError::State(format!("keystore: {error}")))?;
    Ok(())
}

/// Load the key for `state_dir`, creating one when `create` is set (default: credential store,
/// fallback: 0600 file with a warning).
pub fn load_or_create(state_dir: &Path, create: bool) -> Result<Option<(NodeKey, KeySource)>> {
    let path = key_path(state_dir);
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
