//! The in-memory transport: a [`Volume`] over a `BTreeMap` (ORD-191 / T195). It is the CI target of
//! the conformance suite and the fixture the RPC and mountd tests mount; a `refuse_writes` switch
//! reproduces a gate refusal (`E_GRANT_DENIED`) at the fixture level.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::caps::Capabilities;
use crate::{Attr, DirEntry, Kind, StatFs, VfsError, Volume, normalise};

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

#[derive(Default)]
struct State {
    files: BTreeMap<String, Vec<u8>>,
    dirs: BTreeSet<String>,
    read_only: bool,
    refuse_writes: Option<String>,
}

/// An in-memory volume (fixture + CI conformance target).
pub struct MemVolume {
    name: String,
    state: Mutex<State>,
}

impl std::fmt::Debug for MemVolume {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("MemVolume")
            .field("name", &self.name)
            .finish()
    }
}

impl Default for MemVolume {
    fn default() -> Self {
        Self::new()
    }
}

impl MemVolume {
    /// A new empty in-memory volume named `memory`.
    pub fn new() -> Self {
        Self {
            name: "memory".to_string(),
            state: Mutex::new(State::default()),
        }
    }

    /// A named in-memory volume.
    pub fn named(name: &str) -> Self {
        Self {
            name: name.to_string(),
            state: Mutex::new(State::default()),
        }
    }

    /// Seed a file (the path is normalised).
    pub fn seed(&self, path: &str, bytes: &[u8]) -> Result<(), VfsError> {
        let path = normalise(path)?;
        let mut state = self.lock();
        state.files.insert(path, bytes.to_vec());
        Ok(())
    }

    /// The volume's declared capabilities.
    pub fn capabilities(&self) -> Capabilities {
        Capabilities::memory()
    }

    /// The volume's kind for [`crate::rpc::info_json`].
    pub fn kind(&self) -> &'static str {
        "memory"
    }

    /// The volume's name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Serve read-only.
    pub fn set_read_only(&self, read_only: bool) {
        self.lock().read_only = read_only;
    }

    /// Refuse every write with `E_GRANT_DENIED` and this reason (`None` lifts the refusal).
    pub fn refuse_writes(&self, reason: Option<&str>) {
        self.lock().refuse_writes = reason.map(str::to_string);
    }

    /// The content of a file (for assertions).
    pub fn content(&self, path: &str) -> Option<Vec<u8>> {
        self.lock().files.get(&normalise(path).ok()?).cloned()
    }

    /// The paths present (files and directories).
    pub fn paths(&self) -> Vec<String> {
        let state = self.lock();
        let mut out: Vec<String> = state.files.keys().cloned().collect();
        out.extend(state.dirs.iter().cloned());
        out.sort();
        out
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn write_gate(state: &State) -> Result<(), VfsError> {
        if state.read_only {
            return Err(VfsError::ReadOnly);
        }
        if let Some(reason) = &state.refuse_writes {
            return Err(VfsError::PermissionDenied(reason.clone()));
        }
        Ok(())
    }

    fn is_dir(state: &State, path: &str) -> bool {
        if path.is_empty() {
            return true;
        }
        if state.dirs.contains(path) {
            return true;
        }
        let prefix = format!("{path}/");
        state
            .files
            .keys()
            .any(|candidate| candidate.starts_with(&prefix))
            || state
                .dirs
                .iter()
                .any(|candidate| candidate.starts_with(&prefix))
    }

    fn parent_exists(state: &State, path: &str) -> bool {
        match path.rsplit_once('/') {
            Some((parent, _)) => Self::is_dir(state, parent),
            None => true,
        }
    }
}

impl Volume for MemVolume {
    fn getattr(&self, path: &str) -> Result<Attr, VfsError> {
        let path = normalise(path)?;
        let state = self.lock();
        if let Some(bytes) = state.files.get(&path) {
            return Ok(Attr::file(bytes.len() as u64, now()));
        }
        if Self::is_dir(&state, &path) {
            return Ok(Attr::dir(now()));
        }
        Err(VfsError::NotFound)
    }

    fn readdir(&self, path: &str) -> Result<Vec<DirEntry>, VfsError> {
        let path = normalise(path)?;
        let state = self.lock();
        if !Self::is_dir(&state, &path) {
            return Err(if state.files.contains_key(&path) {
                VfsError::NotDir
            } else {
                VfsError::NotFound
            });
        }
        let mut names: BTreeMap<String, Kind> = BTreeMap::new();
        let prefix = if path.is_empty() {
            String::new()
        } else {
            format!("{path}/")
        };
        for candidate in state.files.keys() {
            if let Some(rest) = candidate.strip_prefix(&prefix) {
                match rest.split_once('/') {
                    Some((name, _)) => {
                        names.insert(name.to_string(), Kind::Dir);
                    }
                    None => {
                        names.insert(rest.to_string(), Kind::File);
                    }
                }
            }
        }
        for candidate in &state.dirs {
            if let Some(rest) = candidate.strip_prefix(&prefix) {
                let name = rest.split('/').next().unwrap_or("");
                if !name.is_empty() {
                    names.insert(name.to_string(), Kind::Dir);
                }
            }
        }
        Ok(names
            .into_iter()
            .map(|(name, kind)| DirEntry { name, kind })
            .collect())
    }

    fn read(&self, path: &str, offset: u64, size: u32) -> Result<Vec<u8>, VfsError> {
        let path = normalise(path)?;
        let state = self.lock();
        if let Some(bytes) = state.files.get(&path) {
            let start = usize::try_from(offset)
                .unwrap_or(usize::MAX)
                .min(bytes.len());
            let end = start.saturating_add(size as usize).min(bytes.len());
            return Ok(bytes[start..end].to_vec());
        }
        if Self::is_dir(&state, &path) {
            return Err(VfsError::IsDir);
        }
        Err(VfsError::NotFound)
    }

    fn write(&self, path: &str, offset: u64, data: &[u8]) -> Result<u32, VfsError> {
        Self::write_gate(&self.lock())?;
        let path = normalise(path)?;
        let mut state = self.lock();
        Self::write_gate(&state)?;
        let Some(bytes) = state.files.get_mut(&path) else {
            if Self::is_dir(&state, &path) {
                return Err(VfsError::IsDir);
            }
            return Err(VfsError::NotFound);
        };
        let offset = usize::try_from(offset).unwrap_or(usize::MAX);
        if offset.saturating_add(data.len()) > bytes.len() {
            bytes.resize(offset + data.len(), 0);
        }
        bytes[offset..offset + data.len()].copy_from_slice(data);
        Ok(u32::try_from(data.len()).unwrap_or(u32::MAX))
    }

    fn flush(&self, _path: &str) -> Result<(), VfsError> {
        Ok(())
    }

    fn create(&self, path: &str, _mode: u32) -> Result<(), VfsError> {
        let path = normalise(path)?;
        let mut state = self.lock();
        Self::write_gate(&state)?;
        if state.files.contains_key(&path) || state.dirs.contains(&path) {
            return Err(VfsError::Exists);
        }
        if !Self::parent_exists(&state, &path) {
            return Err(VfsError::NotFound);
        }
        state.files.insert(path, Vec::new());
        Ok(())
    }

    fn unlink(&self, path: &str) -> Result<(), VfsError> {
        let path = normalise(path)?;
        let mut state = self.lock();
        Self::write_gate(&state)?;
        if state.files.remove(&path).is_none() {
            return Err(if state.dirs.contains(&path) {
                VfsError::IsDir
            } else {
                VfsError::NotFound
            });
        }
        Ok(())
    }

    fn mkdir(&self, path: &str, _mode: u32) -> Result<(), VfsError> {
        let path = normalise(path)?;
        let mut state = self.lock();
        Self::write_gate(&state)?;
        if path.is_empty() || state.files.contains_key(&path) || state.dirs.contains(&path) {
            return Err(VfsError::Exists);
        }
        if !Self::parent_exists(&state, &path) {
            return Err(VfsError::NotFound);
        }
        state.dirs.insert(path);
        Ok(())
    }

    fn rmdir(&self, path: &str) -> Result<(), VfsError> {
        let path = normalise(path)?;
        if path.is_empty() {
            return Err(VfsError::Invalid("the root is not removable".to_string()));
        }
        let mut state = self.lock();
        Self::write_gate(&state)?;
        if !state.dirs.contains(&path) {
            return Err(if state.files.contains_key(&path) {
                VfsError::NotDir
            } else {
                VfsError::NotFound
            });
        }
        let prefix = format!("{path}/");
        if state
            .files
            .keys()
            .any(|candidate| candidate.starts_with(&prefix))
            || state
                .dirs
                .iter()
                .any(|candidate| candidate.starts_with(&prefix))
        {
            return Err(VfsError::NotEmpty);
        }
        state.dirs.remove(&path);
        Ok(())
    }

    fn rename(&self, from: &str, to: &str) -> Result<(), VfsError> {
        let from = normalise(from)?;
        let to = normalise(to)?;
        let mut state = self.lock();
        Self::write_gate(&state)?;
        if let Some(bytes) = state.files.remove(&from) {
            state.files.insert(to, bytes);
            return Ok(());
        }
        if state.dirs.contains(&from) {
            let capabilities = Capabilities::memory();
            capabilities.require_rename_dirs("memory")?;
            let prefix = format!("{from}/");
            let files: Vec<(String, Vec<u8>)> = state
                .files
                .iter()
                .filter(|(path, _)| path.starts_with(&prefix))
                .map(|(path, bytes)| (path.clone(), bytes.clone()))
                .collect();
            for (path, bytes) in files {
                state.files.remove(&path);
                state
                    .files
                    .insert(format!("{to}{}", &path[from.len()..]), bytes);
            }
            let dirs: Vec<String> = state
                .dirs
                .iter()
                .filter(|path| *path == &from || path.starts_with(&prefix))
                .cloned()
                .collect();
            for dir in dirs {
                state.dirs.remove(&dir);
                state.dirs.insert(format!("{to}{}", &dir[from.len()..]));
            }
            return Ok(());
        }
        Err(VfsError::NotFound)
    }

    fn truncate(&self, path: &str, size: u64) -> Result<(), VfsError> {
        let path = normalise(path)?;
        let mut state = self.lock();
        Self::write_gate(&state)?;
        let Some(bytes) = state.files.get_mut(&path) else {
            return if Self::is_dir(&state, &path) {
                Err(VfsError::IsDir)
            } else {
                Err(VfsError::NotFound)
            };
        };
        bytes.resize(usize::try_from(size).unwrap_or(usize::MAX), 0);
        Ok(())
    }

    fn statfs(&self) -> Result<StatFs, VfsError> {
        let state = self.lock();
        let used: u64 = state.files.values().map(|bytes| bytes.len() as u64).sum();
        Ok(StatFs {
            files: state.files.len() as u64,
            used_bytes: used,
            block_size: 4096,
            total_bytes: used.saturating_add(64 * 1024 * 1024),
        })
    }

    fn read_only(&self) -> bool {
        self.lock().read_only
    }

    fn getxattr(&self, _path: &str, _name: &str) -> Result<Option<Vec<u8>>, VfsError> {
        self.capabilities().require_xattr("memory")?;
        Ok(None)
    }

    fn setxattr(&self, _path: &str, _name: &str, _value: &[u8]) -> Result<(), VfsError> {
        self.capabilities().require_xattr("memory")
    }

    fn listxattr(&self, _path: &str) -> Result<Vec<String>, VfsError> {
        self.capabilities().require_xattr("memory")?;
        Ok(Vec::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_memory_volume_creates_writes_and_refuses() {
        let volume = MemVolume::new();
        volume.mkdir("/d", 0o755).expect("mkdir");
        volume.create("/d/a.txt", 0o644).expect("create");
        assert_eq!(volume.write("/d/a.txt", 0, b"hello").expect("write"), 5);
        assert_eq!(volume.read("/d/a.txt", 0, 64).expect("read"), b"hello");
        assert_eq!(volume.read("/d/a.txt", 2, 2).expect("read"), b"ll");
        assert!(
            matches!(volume.readdir("/").expect("readdir").as_slice(), [DirEntry { name, kind: Kind::Dir }] if name == "d")
        );
        volume.refuse_writes(Some("share.write denied"));
        assert!(matches!(
            volume.create("/d/b.txt", 0o644),
            Err(VfsError::PermissionDenied(_))
        ));
        volume.refuse_writes(None);
        volume.truncate("/d/a.txt", 2).expect("truncate");
        assert_eq!(volume.read("/d/a.txt", 0, 64).expect("read"), b"he");
        assert!(matches!(
            volume.getxattr("/d/a.txt", "user.x"),
            Err(VfsError::Unsupported(_))
        ));
        assert!(crate::join("d", "a.txt") == "d/a.txt");
    }
}
