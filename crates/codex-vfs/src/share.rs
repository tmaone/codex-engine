//! The share source: a [`Volume`] that serves one netnode share through the op-protocol client.
//!
//! Reads fetch the manifest (`SHARE_GET`) and the content-addressed blocks (`BLOB_GET`); writes
//! follow the same path `codex net share push` uses: the updated manifest goes to the peer
//! (`SHARE_PUT`), the peer answers which blocks it wants (`wanted`), and those blocks are sent
//! (`BLOB_PUT`) — all through the peer's grant gate (`share.read`/`blob.read` for reads,
//! `share.write`/`blob.write` for writes) and recorded in this node's outbound audit log. A denied
//! write is [`VfsError::PermissionDenied`] (POSIX `EACCES`).
//!
//! Nothing here knows FUSE: the source is one [`Volume`] implementation, and any adapter can
//! drive it.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use codex_netnode::catalog::Catalog;
use codex_netnode::client::{NodeClient, Reply};
use codex_netnode::grants::Decision;
use codex_netnode::share::{self, FileEntry};
use codex_netnode::state;

use crate::caps::Capabilities;
use crate::{Attr, DirEntry, Kind, StatFs, VfsError, Volume, join, normalise};

/// How long a manifest is trusted before it is fetched again (a mounted peer may change the
/// share underneath us; the mount shows the changes within this window).
pub const REFRESH_WINDOW_SECS: u64 = 1;

/// What the source needs to open: the share on the peer, where this node's state is, and the
/// mount's read-only flag.
#[derive(Debug, Clone)]
pub struct ShareOptions {
    /// The share name on the peer.
    pub name: String,
    /// The prefix inside the share the mount shows (`""` for the whole share).
    pub prefix: String,
    /// This node's state directory (key, catalog, audit log).
    pub state_dir: PathBuf,
    /// The mount is read-only (`--ro`).
    pub read_only: bool,
    /// The alias the caller used (for messages).
    pub alias: String,
}

struct Inner {
    client: NodeClient,
    manifest: serde_json::Value,
    files: BTreeMap<String, FileEntry>,
    contents: BTreeMap<String, Vec<u8>>,
    dirty: BTreeMap<String, Vec<u8>>,
    /// AppleDouble side files (`._name`) that the macOS NFS client writes beside a file: held on
    /// this side of the mount only, never pushed and never listed (the share stays clean).
    shadow: BTreeMap<String, Vec<u8>>,
    tombstoned: BTreeSet<String>,
    dirs: BTreeSet<String>,
    key: String,
    confidential: bool,
    refreshed_at: u64,
    epoch: u64,
}

/// A share served as a [`Volume`].
pub struct ShareSource {
    name: String,
    prefix: String,
    state_dir: PathBuf,
    peer_principal: String,
    read_only: bool,
    inner: Mutex<Inner>,
}

impl std::fmt::Debug for ShareSource {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ShareSource")
            .field("name", &self.name)
            .field("prefix", &self.prefix)
            .field("state_dir", &self.state_dir)
            .field("read_only", &self.read_only)
            .finish()
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

/// A macOS AppleDouble side file (`._name`): the NFS client writes it beside a real file; the
/// volume keeps it locally and never pushes it to the share.
fn is_shadow(share_path: &str) -> bool {
    share_path
        .rsplit('/')
        .next()
        .is_some_and(|name| name.starts_with("._"))
}

fn io(reason: impl Into<String>) -> VfsError {
    VfsError::Io(reason.into())
}

fn from_reply(reply: Reply, what: &str) -> Result<codex_netnode::Message, VfsError> {
    match reply {
        Reply::Value(message) => Ok(message),
        Reply::Error { code, message } if code == "E_GRANT_DENIED" => Err(
            VfsError::PermissionDenied(format!("{what}: {code}: {message}")),
        ),
        Reply::Error { code, .. } if code == "E_NOT_FOUND" => Err(VfsError::NotFound),
        Reply::Error { code, message } => Err(io(format!("{what}: {code}: {message}"))),
    }
}

impl ShareSource {
    /// Connect to the peer and open the share (the manifest is fetched at once; an unreachable
    /// peer, an absent share or a missing grant is the typed error).
    pub fn open(options: &ShareOptions) -> Result<Self, VfsError> {
        let key = state::load_key(&options.state_dir, false)
            .map_err(|error| io(error.to_string()))?
            .ok_or_else(|| io("no node key in the state directory"))?;
        let network = state::load_meta(&options.state_dir)
            .ok()
            .flatten()
            .map(|meta| meta.network_id)
            .unwrap_or_default();
        let catalog = Catalog::build(&key, &network);
        let Some(alias) = state::load_aliases(&options.state_dir)
            .unwrap_or_default()
            .into_iter()
            .find(|alias| alias.alias == options.alias || alias.node == options.alias)
        else {
            return Err(io(format!("no remote alias `{}`", options.alias)));
        };
        let mut client = NodeClient::connect(&alias.addr, &key, &catalog)
            .map_err(|error| io(format!("{} is unavailable: {error}", alias.addr)))?;
        let _ = client.absorb_roster(&options.state_dir);
        let message = from_reply(
            client
                .share_get(&options.name)
                .map_err(|error| io(error.to_string()))?,
            "share get",
        )?;
        let manifest: serde_json::Value =
            serde_json::from_str(message.text("manifest").unwrap_or("{}"))
                .map_err(|error| io(format!("manifest: {error}")))?;
        let files: BTreeMap<String, FileEntry> = share::manifest_entries(&manifest)
            .into_iter()
            .map(|entry| (entry.path.clone(), entry))
            .collect();
        let key_text = manifest["key"].as_str().unwrap_or("").to_string();
        let confidential = manifest["confidential"].as_bool().unwrap_or(false);
        let epoch = manifest["epoch"].as_u64().unwrap_or(0);
        let mode_read_only = manifest["mirror"].as_bool().unwrap_or(false)
            || matches!(manifest["mode"].as_str(), Some("downstream") | Some("read"));
        Ok(Self {
            name: options.name.clone(),
            prefix: normalise(&options.prefix).unwrap_or_default(),
            state_dir: options.state_dir.clone(),
            peer_principal: options.alias.clone(),
            read_only: options.read_only || mode_read_only,
            inner: Mutex::new(Inner {
                client,
                manifest,
                files,
                contents: BTreeMap::new(),
                dirty: BTreeMap::new(),
                shadow: BTreeMap::new(),
                tombstoned: BTreeSet::new(),
                dirs: BTreeSet::new(),
                key: key_text,
                confidential,
                refreshed_at: now(),
                epoch,
            }),
        })
    }

    /// The share's kind (`files` or `workspace`).
    pub fn kind(&self) -> String {
        self.inner
            .lock()
            .map(|inner| {
                inner.manifest["kind"]
                    .as_str()
                    .unwrap_or("files")
                    .to_string()
            })
            .unwrap_or_else(|_| "files".to_string())
    }

    /// A workspace set's declared home paths (relative); empty for a `files` share or an error.
    pub fn workspace_paths(&self) -> Vec<String> {
        self.inner
            .lock()
            .map(|inner| {
                inner.manifest["paths"]
                    .as_array()
                    .map(|items| {
                        items
                            .iter()
                            .filter_map(|item| item.as_str().map(str::to_string))
                            .collect()
                    })
                    .unwrap_or_default()
            })
            .unwrap_or_default()
    }

    /// The capabilities the share source declares.
    pub fn capabilities(&self) -> Capabilities {
        Capabilities::share()
    }

    /// The share name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The prefix inside the share the mount shows.
    pub fn prefix(&self) -> &str {
        &self.prefix
    }

    /// Whether a write path is open (the share can publish and the mount is not `--ro`).
    pub fn writable(&self) -> bool {
        !self.read_only
    }

    /// Append one decision line to this node's outbound audit log (the caller holds the lock and
    /// passes the epoch: the audit must not re-enter the volume lock).
    fn audit(&self, epoch: u64, capability: &str, op: &str, path: &str, decision: &Decision) {
        let _ = codex_netnode::grants::append_detached(
            &state::audit_out_path(&self.state_dir),
            "out",
            epoch,
            &self.peer_principal,
            capability,
            op,
            path,
            decision,
            now(),
        );
    }

    /// A VFS path → a share path (prefix joined), or `""` for the share root.
    fn share_path(&self, path: &str) -> Result<String, VfsError> {
        let relative = normalise(path)?;
        Ok(if self.prefix.is_empty() {
            relative
        } else {
            join(&self.prefix, &relative)
        })
    }

    /// A share path → a VFS path (the prefix stripped); `None` when it is outside the mount.
    fn vfs_path(&self, share_path: &str) -> Option<String> {
        if self.prefix.is_empty() {
            return Some(share_path.to_string());
        }
        if share_path == self.prefix {
            return Some(String::new());
        }
        share_path
            .strip_prefix(&format!("{}/", self.prefix))
            .map(str::to_string)
    }

    fn refresh(&self, inner: &mut Inner, force: bool) -> Result<(), VfsError> {
        if !force && now().saturating_sub(inner.refreshed_at) < REFRESH_WINDOW_SECS {
            return Ok(());
        }
        let message = from_reply(
            inner
                .client
                .share_get(&self.name)
                .map_err(|error| io(error.to_string()))?,
            "share get",
        )?;
        let manifest: serde_json::Value =
            serde_json::from_str(message.text("manifest").unwrap_or("{}"))
                .map_err(|error| io(format!("manifest: {error}")))?;
        inner.files = share::manifest_entries(&manifest)
            .into_iter()
            .map(|entry| (entry.path.clone(), entry))
            .collect();
        if let Some(key) = manifest["key"].as_str()
            && !key.is_empty()
        {
            inner.key = key.to_string();
        }
        inner.manifest = manifest;
        inner.epoch = inner.manifest["epoch"].as_u64().unwrap_or(inner.epoch);
        inner.refreshed_at = now();
        Ok(())
    }

    /// Is this share path a directory (explicitly made, or a parent of a file)?
    fn is_dir(inner: &Inner, share_path: &str) -> bool {
        if share_path.is_empty() {
            return true;
        }
        if inner.dirs.contains(share_path) {
            return true;
        }
        let prefix = format!("{share_path}/");
        inner.files.keys().any(|path| path.starts_with(&prefix))
            || inner.dirty.keys().any(|path| path.starts_with(&prefix))
    }

    /// The assembled bytes of a share path (dirty buffer, then cache, then the peer's blocks).
    fn content(&self, inner: &mut Inner, share_path: &str) -> Result<Vec<u8>, VfsError> {
        if let Some(bytes) = inner.dirty.get(share_path) {
            return Ok(bytes.clone());
        }
        if let Some(bytes) = inner.contents.get(share_path) {
            return Ok(bytes.clone());
        }
        let Some(entry) = inner.files.get(share_path).cloned() else {
            return Err(VfsError::NotFound);
        };
        if entry.kind != "file" {
            return Err(VfsError::Unsupported(format!(
                "entry `{share_path}` is a {} — only regular files are served",
                entry.kind
            )));
        }
        let mut bytes = Vec::with_capacity(entry.size as usize);
        for block in &entry.blocks {
            let message = from_reply(
                inner
                    .client
                    .blob_get(block)
                    .map_err(|error| io(error.to_string()))?,
                "blob get",
            )?;
            let raw = message
                .get("value")
                .and_then(|value| value.get("data"))
                .and_then(|data| data.as_bytes())
                .unwrap_or(&[])
                .to_vec();
            let plain = if inner.confidential {
                share::decrypt(&inner.key, &raw).map_err(|error| io(error.to_string()))?
            } else {
                raw
            };
            if share::block_id(&plain) != *block {
                return Err(io(format!("block `{block}` does not verify")));
            }
            bytes.extend_from_slice(&plain);
        }
        if share::root_of(&bytes) != entry.hash {
            return Err(io(format!("`{share_path}` does not match its root")));
        }
        inner.contents.insert(share_path.to_string(), bytes.clone());
        Ok(bytes)
    }

    /// Push every buffered change: one manifest (`SHARE_PUT`: new entries + tombstones), then the
    /// blocks the peer asks for (`BLOB_PUT`). A refused grant is `PermissionDenied` (EACCES).
    fn commit(&self, inner: &mut Inner) -> Result<(), VfsError> {
        if inner.dirty.is_empty() && inner.tombstoned.is_empty() {
            return Ok(());
        }
        if self.read_only {
            return Err(VfsError::ReadOnly);
        }
        let epoch = inner.epoch + 1;
        let mtime = now();
        let mut blocks_by_id: BTreeMap<String, Vec<u8>> = BTreeMap::new();
        let mut entries: Vec<serde_json::Value> = inner.manifest["files"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .filter(|entry| {
                let path = entry["path"].as_str().unwrap_or("");
                !inner.dirty.contains_key(path) && !inner.tombstoned.contains(path)
            })
            .collect();
        let mut staged: Vec<(String, FileEntry, Vec<u8>)> = Vec::new();
        for (path, bytes) in &inner.dirty {
            let mut blocks = Vec::new();
            for chunk in bytes.chunks(share::BLOCK_SIZE) {
                let id = share::block_id(chunk);
                blocks_by_id
                    .entry(id.clone())
                    .or_insert_with(|| chunk.to_vec());
                blocks.push(id);
            }
            let entry = FileEntry {
                path: path.clone(),
                hash: share::root_of(bytes),
                size: bytes.len() as u64,
                mtime,
                kind: "file".to_string(),
                blocks,
            };
            entries.push(serde_json::json!({
                "path": entry.path,
                "hash": entry.hash,
                "size": entry.size,
                "mtime": entry.mtime,
                "kind": entry.kind,
                "block_size": share::BLOCK_SIZE,
                "blocks": entry.blocks,
            }));
            staged.push((path.clone(), entry, bytes.clone()));
        }
        let tombstones: Vec<serde_json::Value> = inner
            .tombstoned
            .iter()
            .map(|path| serde_json::json!({"path": path, "epoch": epoch}))
            .collect();
        let mut manifest = inner.manifest.clone();
        manifest["files"] = serde_json::Value::Array(entries);
        manifest["epoch"] = serde_json::json!(epoch);
        manifest["tombstones"] = serde_json::Value::Array(tombstones);

        let reply = match inner.client.share_put(&manifest) {
            Ok(reply) => reply,
            Err(error) => {
                self.audit(
                    epoch,
                    "share.write",
                    "SHARE_PUT",
                    &self.name,
                    &Decision::Deny(error.to_string()),
                );
                inner.dirty.clear();
                inner.tombstoned.clear();
                return Err(io(error.to_string()));
            }
        };
        let message = match from_reply(reply, "share put") {
            Ok(message) => message,
            Err(error) => {
                let decision = Decision::Deny(error.to_string());
                self.audit(epoch, "share.write", "SHARE_PUT", &self.name, &decision);
                // a refused write leaves nothing behind: the volume stays the peer's state
                inner.dirty.clear();
                inner.tombstoned.clear();
                return Err(error);
            }
        };
        self.audit(
            epoch,
            "share.write",
            "SHARE_PUT",
            &self.name,
            &Decision::Allow,
        );
        let wanted: Vec<String> = message
            .get("value")
            .and_then(|value| value.get("wanted"))
            .map(|value| value.to_json())
            .and_then(|value| {
                value.as_array().map(|items| {
                    items
                        .iter()
                        .filter_map(|item| item.as_str().map(str::to_string))
                        .collect()
                })
            })
            .unwrap_or_default();
        let mut sent = 0usize;
        for block in &wanted {
            let Some(plain) = blocks_by_id.get(block) else {
                continue;
            };
            let payload = if inner.confidential {
                share::encrypt(&inner.key, plain).map_err(|error| io(error.to_string()))?
            } else {
                plain.clone()
            };
            let reply = inner
                .client
                .blob_put(block, payload)
                .map_err(|error| io(error.to_string()))?;
            match from_reply(reply, "blob put") {
                Ok(_) => {
                    self.audit(epoch, "blob.write", "BLOB_PUT", block, &Decision::Allow);
                    sent += 1;
                }
                Err(error) => {
                    self.audit(
                        epoch,
                        "blob.write",
                        "BLOB_PUT",
                        block,
                        &Decision::Deny(error.to_string()),
                    );
                    inner.dirty.clear();
                    inner.tombstoned.clear();
                    return Err(error);
                }
            }
        }
        let _ = sent;
        for (path, entry, bytes) in staged {
            inner.files.insert(path.clone(), entry);
            inner.contents.insert(path, bytes);
        }
        for path in std::mem::take(&mut inner.tombstoned) {
            inner.files.remove(&path);
            inner.contents.remove(&path);
        }
        inner.dirty.clear();
        inner.manifest = manifest;
        inner.epoch = epoch;
        inner.refreshed_at = now();
        Ok(())
    }
}

impl Volume for ShareSource {
    fn getattr(&self, path: &str) -> Result<Attr, VfsError> {
        let share_path = self.share_path(path)?;
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| io("the volume lock is poisoned"))?;
        if share_path.is_empty() {
            return Ok(Attr::dir(now()));
        }
        if let Some(bytes) = inner.shadow.get(&share_path) {
            return Ok(Attr::file(bytes.len() as u64, now()));
        }
        if let Some(bytes) = inner.dirty.get(&share_path) {
            return Ok(Attr::file(bytes.len() as u64, now()));
        }
        if let Some(entry) = inner.files.get(&share_path).cloned() {
            return Ok(Attr::file(entry.size, entry.mtime));
        }
        if Self::is_dir(&inner, &share_path) {
            return Ok(Attr::dir(now()));
        }
        // a miss may be a stale manifest: refresh once and ask again
        self.refresh(&mut inner, true)?;
        if let Some(entry) = inner.files.get(&share_path).cloned() {
            return Ok(Attr::file(entry.size, entry.mtime));
        }
        if Self::is_dir(&inner, &share_path) {
            return Ok(Attr::dir(now()));
        }
        Err(VfsError::NotFound)
    }

    fn readdir(&self, path: &str) -> Result<Vec<DirEntry>, VfsError> {
        let share_path = self.share_path(path)?;
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| io("the volume lock is poisoned"))?;
        self.refresh(&mut inner, false)?;
        if !share_path.is_empty()
            && !inner.files.contains_key(&share_path)
            && !Self::is_dir(&inner, &share_path)
        {
            return Err(VfsError::NotFound);
        }
        if inner.files.contains_key(&share_path) {
            return Err(VfsError::NotDir);
        }
        let mut names: BTreeMap<String, Kind> = BTreeMap::new();
        let mut add = |child: &str, is_dir: bool| {
            let Some(relative) = self.vfs_path(child) else {
                return;
            };
            if relative.is_empty() {
                return;
            }
            // the immediate child below the listing directory
            let rest = if share_path.is_empty() {
                relative.as_str()
            } else {
                match relative.strip_prefix(&format!("{share_path}/")) {
                    Some(rest) => rest,
                    None => return,
                }
            };
            if rest.contains('/') {
                let name = rest.split('/').next().unwrap_or("").to_string();
                if !name.is_empty() {
                    names.insert(name, Kind::Dir);
                }
            } else if !rest.is_empty() {
                names.insert(
                    rest.to_string(),
                    if is_dir { Kind::Dir } else { Kind::File },
                );
            }
        };
        for path in inner.files.keys() {
            add(path, false);
        }
        for path in inner.dirs.clone() {
            add(&path, true);
        }
        // a page of the dirty buffers that are new files not yet in the manifest
        for path in inner.dirty.keys() {
            add(path, false);
        }
        names.retain(|name, _| !name.is_empty());
        Ok(names
            .into_iter()
            .map(|(name, kind)| DirEntry { name, kind })
            .collect())
    }

    fn read(&self, path: &str, offset: u64, size: u32) -> Result<Vec<u8>, VfsError> {
        let share_path = self.share_path(path)?;
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| io("the volume lock is poisoned"))?;
        if Self::is_dir(&inner, &share_path) && !inner.files.contains_key(&share_path) {
            return Err(VfsError::IsDir);
        }
        if let Some(bytes) = inner.shadow.get(&share_path) {
            let start = usize::try_from(offset)
                .unwrap_or(usize::MAX)
                .min(bytes.len());
            let end = start.saturating_add(size as usize).min(bytes.len());
            return Ok(bytes[start..end].to_vec());
        }
        if !inner.files.contains_key(&share_path) && !inner.dirty.contains_key(&share_path) {
            self.refresh(&mut inner, true)?;
        }
        let bytes = self.content(&mut inner, &share_path)?;
        self.audit(
            inner.epoch,
            "share.read",
            "SHARE_GET",
            &share_path,
            &Decision::Allow,
        );
        let start = usize::try_from(offset)
            .unwrap_or(usize::MAX)
            .min(bytes.len());
        let end = start.saturating_add(size as usize).min(bytes.len());
        Ok(bytes[start..end].to_vec())
    }

    fn write(&self, path: &str, offset: u64, data: &[u8]) -> Result<u32, VfsError> {
        if self.read_only {
            return Err(VfsError::ReadOnly);
        }
        let share_path = self.share_path(path)?;
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| io("the volume lock is poisoned"))?;
        if is_shadow(&share_path) {
            let bytes = inner.shadow.entry(share_path).or_default();
            let offset = usize::try_from(offset).unwrap_or(usize::MAX);
            if offset.saturating_add(data.len()) > bytes.len() {
                bytes.resize(offset + data.len(), 0);
            }
            bytes[offset..offset + data.len()].copy_from_slice(data);
            return Ok(u32::try_from(data.len()).unwrap_or(u32::MAX));
        }
        if Self::is_dir(&inner, &share_path) {
            return Err(VfsError::IsDir);
        }
        let mut bytes = if inner.dirty.contains_key(&share_path) {
            inner.dirty.get(&share_path).cloned().unwrap_or_default()
        } else if inner.files.contains_key(&share_path) {
            self.content(&mut inner, &share_path)?
        } else {
            return Err(VfsError::NotFound);
        };
        let offset = usize::try_from(offset).unwrap_or(usize::MAX);
        if offset.saturating_add(data.len()) > bytes.len() {
            bytes.resize(offset + data.len(), 0);
        }
        bytes[offset..offset + data.len()].copy_from_slice(data);
        inner.dirty.insert(share_path, bytes);
        Ok(u32::try_from(data.len()).unwrap_or(u32::MAX))
    }

    fn flush(&self, path: &str) -> Result<(), VfsError> {
        let share_path = self.share_path(path)?;
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| io("the volume lock is poisoned"))?;
        if !inner.dirty.contains_key(&share_path) && inner.tombstoned.is_empty() {
            return Ok(());
        }
        self.commit(&mut inner)
    }

    fn create(&self, path: &str, _mode: u32) -> Result<(), VfsError> {
        if self.read_only {
            return Err(VfsError::ReadOnly);
        }
        let share_path = self.share_path(path)?;
        if share_path.is_empty() {
            return Err(VfsError::IsDir);
        }
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| io("the volume lock is poisoned"))?;
        if is_shadow(&share_path) {
            inner.shadow.entry(share_path).or_default();
            return Ok(());
        }
        if inner.files.contains_key(&share_path) || inner.dirty.contains_key(&share_path) {
            return Err(VfsError::Exists);
        }
        inner.dirty.insert(share_path, Vec::new());
        Ok(())
    }

    fn unlink(&self, path: &str) -> Result<(), VfsError> {
        if self.read_only {
            return Err(VfsError::ReadOnly);
        }
        let share_path = self.share_path(path)?;
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| io("the volume lock is poisoned"))?;
        if inner.shadow.remove(&share_path).is_some() {
            return Ok(());
        }
        if !inner.files.contains_key(&share_path) && !inner.dirty.contains_key(&share_path) {
            return Err(VfsError::NotFound);
        }
        inner.dirty.remove(&share_path);
        inner.contents.remove(&share_path);
        inner.tombstoned.insert(share_path);
        self.commit(&mut inner)
    }

    fn mkdir(&self, path: &str, _mode: u32) -> Result<(), VfsError> {
        if self.read_only {
            return Err(VfsError::ReadOnly);
        }
        let share_path = self.share_path(path)?;
        if share_path.is_empty() {
            return Err(VfsError::Exists);
        }
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| io("the volume lock is poisoned"))?;
        if inner.files.contains_key(&share_path) || inner.dirs.contains(&share_path) {
            return Err(VfsError::Exists);
        }
        inner.dirs.insert(share_path);
        Ok(())
    }

    fn rmdir(&self, path: &str) -> Result<(), VfsError> {
        if self.read_only {
            return Err(VfsError::ReadOnly);
        }
        let share_path = self.share_path(path)?;
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| io("the volume lock is poisoned"))?;
        if inner.files.contains_key(&share_path) {
            return Err(VfsError::NotDir);
        }
        let prefix = format!("{share_path}/");
        if inner.files.keys().any(|path| path.starts_with(&prefix))
            || inner.dirty.keys().any(|path| path.starts_with(&prefix))
            || inner.dirs.iter().any(|path| path.starts_with(&prefix))
        {
            return Err(VfsError::NotEmpty);
        }
        if !inner.dirs.remove(&share_path) {
            return Err(VfsError::NotFound);
        }
        Ok(())
    }

    fn rename(&self, from: &str, to: &str) -> Result<(), VfsError> {
        if self.read_only {
            return Err(VfsError::ReadOnly);
        }
        let from_path = self.share_path(from)?;
        let to_path = self.share_path(to)?;
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| io("the volume lock is poisoned"))?;
        if Self::is_dir(&inner, &from_path) && !inner.files.contains_key(&from_path) {
            return Err(VfsError::Unsupported(
                "renaming a directory of the share is not carried by the share model".to_string(),
            ));
        }
        let bytes = self.content(&mut inner, &from_path)?;
        inner.dirty.insert(to_path, bytes);
        inner.dirty.remove(&from_path);
        inner.contents.remove(&from_path);
        inner.tombstoned.insert(from_path);
        self.commit(&mut inner)
    }

    fn truncate(&self, path: &str, size: u64) -> Result<(), VfsError> {
        if self.read_only {
            return Err(VfsError::ReadOnly);
        }
        let share_path = self.share_path(path)?;
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| io("the volume lock is poisoned"))?;
        let mut bytes = if inner.dirty.contains_key(&share_path) {
            inner.dirty.get(&share_path).cloned().unwrap_or_default()
        } else if inner.files.contains_key(&share_path) {
            self.content(&mut inner, &share_path)?
        } else {
            return Err(VfsError::NotFound);
        };
        bytes.resize(usize::try_from(size).unwrap_or(usize::MAX), 0);
        inner.dirty.insert(share_path, bytes);
        Ok(())
    }

    fn statfs(&self) -> Result<StatFs, VfsError> {
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| io("the volume lock is poisoned"))?;
        self.refresh(&mut inner, false)?;
        let files = inner.files.len() as u64;
        let used: u64 = inner.files.values().map(|entry| entry.size).sum();
        Ok(StatFs {
            files,
            used_bytes: used,
            block_size: share::BLOCK_SIZE as u64,
            total_bytes: used.saturating_add(64 * 1024 * 1024 * 1024),
        })
    }

    fn read_only(&self) -> bool {
        self.read_only
    }

    fn capabilities(&self) -> Option<Capabilities> {
        Some(Capabilities::share())
    }
}

/// The default share root for a name under a state directory (for messages only).
pub fn default_share_hint(state_dir: &Path, name: &str) -> String {
    format!(
        "{} (share `{name}` on the peer)",
        state_dir.join("net/shares").display()
    )
}
