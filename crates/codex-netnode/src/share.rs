//! `codex-share` (§37.6, SR-15): shares — manifest, modes, visibility, BLAKE3 block list,
//! conflict copies, tombstones, the per-share key and the mirror role.
//!
//! A share is a graph object on its owning node: `share.<name>.kind` (`files`), `.mode` (`sync` |
//! `upstream` | `downstream` | `read`), `.visibility` (`private` | `shared-with` | `common`),
//! `.members`, `.mirrors`, `.path` (the local root — **never leaves the node**), `.files.<relpath>`
//! `{hash, size, mtime, kind, blocks}`, `.epoch`, `.history`, `.conflicts`, `.ignore`, `.versioning`.
//!
//! Content: the root is the BLAKE3 of the file; the block list is 128 KiB blocks with BLAKE3 hashes
//! so a receiver asks only for the blocks it lacks and verifies each against the block hash and the
//! root. Deletes are signed tombstones. Conflicts are never silent: the losing copy is kept as
//! `name.conflict-<node>-<epoch>` and recorded in `.conflicts`.
//!
//! Confidential shares (`visibility = private | shared-with`) encrypt block payloads with the
//! per-share key under **XChaCha20-Poly1305** (the canonical AEAD for a random 192-bit nonce:
//! `nonce(24) ‖ ciphertext ‖ tag(16)`, T188 replaced the keyed-BLAKE3 keystream + tag of M9.0-B),
//! so a blob-only node (a mirror, a relay) stores ciphertext it cannot read. The key goes only to
//! members (capability distribution); a mirror holds ciphertext and the manifest, never the key.
//!
//! A share may be held as a **mirror** (`Share::mirror`, §37.6/D13): the node holds the manifest
//! and every block and serves them read-only; it originates no write (`Share::can_publish` is
//! false, `Share::role` is `"mirror"`).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::{Value as JsonValue, json};

use crate::drisl::base32_encode;
use crate::error::{NetError, Result};

/// The block size of the block list (128 KiB).
pub const BLOCK_SIZE: usize = 131_072;

/// One file in a share's manifest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileEntry {
    /// The path relative to the share root.
    pub path: String,
    /// The BLAKE3 root of the file (hex).
    pub hash: String,
    /// The size in bytes.
    pub size: u64,
    /// The mtime (unix seconds).
    pub mtime: u64,
    /// `file`, `dir` or `symlink`.
    pub kind: String,
    /// The block hashes (`b3:<hex>`), in order.
    #[serde(default)]
    pub blocks: Vec<String>,
}

/// A recorded conflict.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Conflict {
    /// The contested path.
    pub path: String,
    /// The conflict copy kept beside it (`<path>.conflict-<node>-<epoch>`).
    pub copy: String,
    /// The node short id whose version was kept as the copy.
    pub node: String,
    /// The epoch the conflict was recorded at.
    pub epoch: u64,
}

/// One history entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryEntry {
    /// The epoch.
    pub epoch: u64,
    /// Unix seconds.
    pub at: u64,
    /// The acting node short id.
    pub by: String,
    /// What happened.
    pub summary: String,
}

/// A share (persisted as `net/shares/<name>.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Share {
    /// The share name.
    pub name: String,
    /// `files` or `workspace` (part C: a workspace set — the network-resident home, §37.9).
    pub kind: String,
    /// The workspace set's selected home roots (relative; `kind == "workspace"` only).
    #[serde(default)]
    pub paths: Vec<String>,
    /// Replicas required before a workspace set may be attached (`>= 1` for workspace kinds).
    #[serde(default)]
    pub require_replicas: u32,
    /// `sync`, `upstream`, `downstream` or `read`.
    pub mode: String,
    /// `private`, `shared-with` or `common`.
    pub visibility: String,
    /// The member node ids.
    #[serde(default)]
    pub members: Vec<String>,
    /// The mirror node ids (members holding the full manifest and all blobs).
    #[serde(default)]
    pub mirrors: Vec<String>,
    /// Whether **this node** holds the share as a read-only mirror (§37.6/D13, T188): it keeps the
    /// manifest and every block and serves them, and originates no change.
    #[serde(default)]
    pub mirror: bool,
    /// The local root — never sent over the wire.
    pub path: String,
    /// The known entries.
    #[serde(default)]
    pub files: BTreeMap<String, FileEntry>,
    /// The share epoch.
    #[serde(default)]
    pub epoch: u64,
    /// The history.
    #[serde(default)]
    pub history: Vec<HistoryEntry>,
    /// The conflicts.
    #[serde(default)]
    pub conflicts: Vec<Conflict>,
    /// Ignore globs (simple suffix matches).
    #[serde(default)]
    pub ignore: Vec<String>,
    /// The versioning policy (`none` or `keep-conflicts`).
    #[serde(default = "default_versioning")]
    pub versioning: String,
    /// The per-share key (base32, 32 bytes) for confidential shares.
    pub key: String,
    /// The last-synced hashes (the base for conflict detection).
    #[serde(default)]
    pub base: BTreeMap<String, String>,
    /// Signed tombstone epochs per deleted path.
    #[serde(default)]
    pub tombstones: BTreeMap<String, u64>,
}

fn default_versioning() -> String {
    "keep-conflicts".to_string()
}

impl Share {
    /// Whether the share is confidential (its blocks are encrypted with the per-share key).
    pub fn confidential(&self) -> bool {
        self.visibility != "common"
    }

    /// Whether the share accepts local changes to publish (`sync` or `upstream`); a mirror never
    /// publishes — it holds and serves only (§37.6, D13).
    pub fn can_publish(&self) -> bool {
        !self.mirror && (self.mode == "sync" || self.mode == "upstream")
    }

    /// Whether the share applies remote changes into the local tree (`sync` or `downstream`); a
    /// mirror does not pull either — replication arrives as a push into it.
    pub fn can_apply(&self) -> bool {
        !self.mirror && (self.mode == "sync" || self.mode == "downstream")
    }

    /// The role this node plays for the share: `mirror` (read-only replica, §37.6) or by mode.
    pub fn role(&self) -> &str {
        if self.mirror {
            "mirror"
        } else {
            self.mode.as_str()
        }
    }

    /// The graph-object JSON shape (`share.<name>`).
    pub fn to_json(&self) -> JsonValue {
        json!({
            "name": self.name,
            "kind": self.kind,
            "paths": self.paths,
            "require_replicas": self.require_replicas,
            "mode": self.mode,
            "visibility": self.visibility,
            "members": self.members,
            "mirrors": self.mirrors,
            "mirror": self.mirror,
            "role": self.role(),
            "path": self.path,
            "files": self.files.values().map(|entry| json!({
                "path": entry.path,
                "hash": entry.hash,
                "size": entry.size,
                "mtime": entry.mtime,
                "kind": entry.kind,
                "blocks": entry.blocks,
            })).collect::<Vec<_>>(),
            "epoch": self.epoch,
            "history": self.history,
            "conflicts": self.conflicts,
            "ignore": self.ignore,
            "versioning": self.versioning,
            "confidential": self.confidential(),
        })
    }
}

/// Unix seconds now.
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// A fresh per-share key (32 bytes, base32).
pub fn new_key() -> Result<String> {
    let mut key = [0u8; 32];
    getrandom::getrandom(&mut key).map_err(|error| NetError::Identity(error.to_string()))?;
    Ok(base32_encode(&key))
}

/// The block hash id (`b3:<hex>`).
pub fn block_id(data: &[u8]) -> String {
    format!("b3:{}", blake3::hash(data).to_hex())
}

/// The BLAKE3 root of some file bytes (hex).
pub fn root_of(data: &[u8]) -> String {
    blake3::hash(data).to_hex().to_string()
}

/// Split bytes into 128 KiB blocks.
pub fn blocks_of(data: &[u8]) -> Vec<&[u8]> {
    data.chunks(BLOCK_SIZE).collect()
}

/// Decode a block id (`b3:<hex>`) to the hash hex.
pub fn block_hex(id: &str) -> &str {
    id.strip_prefix("b3:").unwrap_or(id)
}

/// Whether an ignore glob (simple suffix or exact match) matches a path.
fn ignored(path: &str, ignore: &[String]) -> bool {
    ignore.iter().any(|pattern| {
        let pattern = pattern.trim();
        if pattern.is_empty() {
            return false;
        }
        if let Some(suffix) = pattern.strip_prefix("*.") {
            return path.ends_with(&format!(".{suffix}"));
        }
        if let Some(prefix) = pattern.strip_suffix("/") {
            return path.starts_with(prefix);
        }
        path == pattern
    })
}

/// Hash one file on disk.
pub fn hash_file(path: &Path) -> Result<Option<FileEntry>> {
    if !path.is_file() {
        return Ok(None);
    }
    let data = std::fs::read(path).map_err(|error| NetError::State(error.to_string()))?;
    let mtime = std::fs::metadata(path)
        .ok()
        .and_then(|meta| meta.modified().ok())
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    Ok(Some(FileEntry {
        path: String::new(),
        hash: root_of(&data),
        size: data.len() as u64,
        mtime,
        kind: "file".to_string(),
        blocks: blocks_of(&data)
            .iter()
            .map(|block| block_id(block))
            .collect(),
    }))
}

/// Scan a share root into entries (relative path → entry), honouring `ignore`.
pub fn scan(root: &Path, ignore: &[String]) -> Result<BTreeMap<String, FileEntry>> {
    let mut entries = BTreeMap::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let reader = match std::fs::read_dir(&dir) {
            Ok(reader) => reader,
            Err(_) => continue,
        };
        for item in reader.flatten() {
            let path = item.path();
            let relative = path
                .strip_prefix(root)
                .map(|p| p.to_string_lossy().replace('\\', "/"))
                .unwrap_or_default();
            if relative.is_empty() || ignored(&relative, ignore) {
                continue;
            }
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            if let Some(mut entry) = hash_file(&path)? {
                entry.path = relative.clone();
                entries.insert(relative, entry);
            }
        }
    }
    Ok(entries)
}

/// The key bytes from a base32 key string.
fn key_bytes(key: &str) -> Result<[u8; 32]> {
    let bytes = crate::identity::base32_decode(key)?;
    bytes
        .try_into()
        .map_err(|_| NetError::Identity("share key is not 32 bytes".to_string()))
}

/// Encrypt a block payload under the per-share key: `nonce(24) ‖ ciphertext ‖ tag(16)` —
/// XChaCha20-Poly1305 (RFC 8439 construction with the 192-bit nonce extension, RustCrypto).
pub fn encrypt(key: &str, plaintext: &[u8]) -> Result<Vec<u8>> {
    use chacha20poly1305::aead::{Aead, KeyInit};
    use chacha20poly1305::{XChaCha20Poly1305, XNonce};
    let key = key_bytes(key)?;
    let cipher = XChaCha20Poly1305::new_from_slice(&key)
        .map_err(|_| NetError::Identity("share key is not 32 bytes".to_string()))?;
    let mut nonce = [0u8; 24];
    getrandom::getrandom(&mut nonce).map_err(|error| NetError::Identity(error.to_string()))?;
    let sealed = cipher
        .encrypt(XNonce::from_slice(&nonce), plaintext)
        .map_err(|_| NetError::Identity("the block could not be sealed".to_string()))?;
    let mut out = Vec::with_capacity(24 + sealed.len());
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&sealed);
    Ok(out)
}

/// Decrypt a block payload (`nonce(24) ‖ ciphertext ‖ tag(16)`); a wrong key or a tampered block
/// fails authentication.
pub fn decrypt(key: &str, data: &[u8]) -> Result<Vec<u8>> {
    use chacha20poly1305::aead::{Aead, KeyInit};
    use chacha20poly1305::{XChaCha20Poly1305, XNonce};
    if data.len() < 24 + 16 {
        return Err(NetError::Drisl("encrypted block is too short".to_string()));
    }
    let key = key_bytes(key)?;
    let cipher = XChaCha20Poly1305::new_from_slice(&key)
        .map_err(|_| NetError::Identity("share key is not 32 bytes".to_string()))?;
    let (nonce, sealed) = data.split_at(24);
    cipher
        .decrypt(XNonce::from_slice(nonce), sealed)
        .map_err(|_| {
            NetError::Identity("the share key does not authenticate this block".to_string())
        })
}

/// The manifest sent over the wire: no local `path`, optional `key` for members, the block list
/// per file.
pub fn manifest_json(share: &Share, include_key: bool) -> JsonValue {
    let mut value = json!({
        "name": share.name,
        "kind": share.kind,
        "paths": share.paths,
        "require_replicas": share.require_replicas,
        "mode": share.mode,
        "visibility": share.visibility,
        "members": share.members,
        "mirrors": share.mirrors,
        "epoch": share.epoch,
        "confidential": share.confidential(),
        "files": share.files.values().map(|entry| json!({
            "path": entry.path,
            "hash": entry.hash,
            "size": entry.size,
            "mtime": entry.mtime,
            "kind": entry.kind,
            "block_size": BLOCK_SIZE,
            "blocks": entry.blocks,
        })).collect::<Vec<_>>(),
        "tombstones": share.tombstones.keys().collect::<Vec<_>>(),
    });
    if include_key {
        value["key"] = json!(share.key);
    }
    value
}

/// A workspace set's rules (§37.9): a non-empty set of relative home paths, never public
/// (`visibility != common`), and at least one required replica.
pub fn validate_workspace(share: &Share) -> Result<()> {
    if share.kind != "workspace" {
        return Ok(());
    }
    if share.visibility == "common" {
        return Err(NetError::Validation(
            "a workspace set is never public (visibility `common` is refused)".to_string(),
        ));
    }
    if share.paths.is_empty() {
        return Err(NetError::Validation(
            "a workspace set names at least one home path (--home-path)".to_string(),
        ));
    }
    if share.require_replicas == 0 {
        return Err(NetError::Validation(
            "a workspace set requires at least one replica (`--require-replicas >= 1`)".to_string(),
        ));
    }
    for path in &share.paths {
        if path.starts_with('/')
            || path
                .split('/')
                .any(|segment| segment.is_empty() || segment == "." || segment == "..")
        {
            return Err(NetError::Validation(format!(
                "workspace path `{path}` must be a normalised path relative to the home root"
            )));
        }
    }
    Ok(())
}

/// Parse a manifest into entries and names.
pub fn manifest_entries(manifest: &JsonValue) -> Vec<FileEntry> {
    let mut entries: Vec<FileEntry> = manifest["files"]
        .as_array()
        .map(|items| {
            items
                .iter()
                .map(|item| FileEntry {
                    path: item["path"].as_str().unwrap_or("").to_string(),
                    hash: item["hash"].as_str().unwrap_or("").to_string(),
                    size: item["size"].as_u64().unwrap_or(0),
                    mtime: item["mtime"].as_u64().unwrap_or(0),
                    kind: item["kind"].as_str().unwrap_or("file").to_string(),
                    blocks: item["blocks"]
                        .as_array()
                        .map(|blocks| {
                            blocks
                                .iter()
                                .filter_map(|b| b.as_str().map(str::to_string))
                                .collect()
                        })
                        .unwrap_or_default(),
                })
                .collect()
        })
        .unwrap_or_default();
    // an entry without a path is malformed: drop it rather than carry an empty path
    entries.retain(|entry| !entry.path.is_empty());
    entries
}

/// A file waiting for its blocks to arrive (server-side assembly).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingFile {
    /// The share name.
    pub share: String,
    /// The path relative to the share root.
    pub path: String,
    /// The expected BLAKE3 root.
    pub root: String,
    /// The block ids in order.
    pub blocks: Vec<String>,
}

/// The shares directory under a node state directory.
pub fn shares_dir(state_dir: &Path) -> PathBuf {
    state_dir.join("net").join("shares")
}

/// Load a share by name.
pub fn load_share(state_dir: &Path, name: &str) -> Result<Option<Share>> {
    let path = shares_dir(state_dir).join(format!("{name}.json"));
    if !path.is_file() {
        return Ok(None);
    }
    let text =
        std::fs::read_to_string(&path).map_err(|error| NetError::State(error.to_string()))?;
    serde_json::from_str(&text)
        .map(Some)
        .map_err(|error| NetError::State(error.to_string()))
}

/// Save a share.
pub fn save_share(state_dir: &Path, share: &Share) -> Result<()> {
    let dir = shares_dir(state_dir);
    std::fs::create_dir_all(&dir).map_err(|error| NetError::State(error.to_string()))?;
    let path = dir.join(format!("{}.json", share.name));
    let text =
        serde_json::to_string_pretty(share).map_err(|error| NetError::State(error.to_string()))?;
    std::fs::write(&path, text).map_err(|error| NetError::State(error.to_string()))
}

/// List the share names.
pub fn list_shares(state_dir: &Path) -> Result<Vec<String>> {
    let dir = shares_dir(state_dir);
    let mut names = Vec::new();
    if let Ok(reader) = std::fs::read_dir(&dir) {
        for item in reader.flatten() {
            let file = item.file_name().to_string_lossy().to_string();
            if let Some(name) = file.strip_suffix(".json") {
                names.push(name.to_string());
            }
        }
    }
    names.sort();
    Ok(names)
}

/// Record a history entry and advance the epoch.
pub fn bump(share: &mut Share, by: &str, summary: &str) {
    share.epoch += 1;
    share.history.push(HistoryEntry {
        epoch: share.epoch,
        at: now(),
        by: by.to_string(),
        summary: summary.to_string(),
    });
}

/// The conflict-copy name: `<path>.conflict-<node>-<epoch>`.
pub fn conflict_copy(path: &str, node_short: &str, epoch: u64) -> String {
    format!("{path}.conflict-{node_short}-{epoch}")
}
