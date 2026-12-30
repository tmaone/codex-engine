//! The state directory (§29.2, §29.4): `CODEX_STATE_DIR` override, platform default, 0700 dirs and
//! 0600 files, non-symlink verification, the content-addressed snapshots, the epoch counter and
//! the per-file history JSONL.

use std::ffi::OsStr;
use std::fs::{DirBuilder, File, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

use codex_proto::{CodexError, ErrorCode};

use crate::bytes_hex;
use crate::{error, error_hint};

/// The state root of §29.2 (`~/.local/state/codex` on Linux, `~/Library/Application
/// Support/codex` on macOS), overridable with `CODEX_STATE_DIR` (tests always use a temp dir and
/// never the real one).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateDir {
    root: PathBuf,
}

impl StateDir {
    /// The state directory from the environment: `CODEX_STATE_DIR`, else
    /// `$XDG_STATE_HOME/codex`, else the platform default under `$HOME`.
    pub fn discover() -> Result<Self, CodexError> {
        let env_state = std::env::var_os("CODEX_STATE_DIR");
        let xdg = std::env::var_os("XDG_STATE_HOME");
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let root = Self::resolve(
            env_state.as_deref().and_then(OsStr::to_str),
            xdg.as_deref().and_then(OsStr::to_str),
            home.as_deref(),
        )
        .ok_or_else(|| {
            error(
                ErrorCode::UnsafePath,
                "cannot locate the codex state directory: set CODEX_STATE_DIR or HOME",
            )
        })?;
        Self::at(root)
    }

    /// The pure resolution rule: `CODEX_STATE_DIR` wins; then `$XDG_STATE_HOME/codex`; then the
    /// platform default under `home` (`~/Library/Application Support/codex` on macOS,
    /// `~/.local/state/codex` elsewhere).
    pub fn resolve(
        env_state: Option<&str>,
        xdg_state_home: Option<&str>,
        home: Option<&Path>,
    ) -> Option<PathBuf> {
        if let Some(state) = env_state
            && !state.is_empty()
        {
            return Some(PathBuf::from(state));
        }
        if let Some(xdg) = xdg_state_home
            && !xdg.is_empty()
        {
            return Some(Path::new(xdg).join("codex"));
        }
        let home = home?;
        if cfg!(target_os = "macos") {
            Some(home.join("Library/Application Support/codex"))
        } else {
            Some(home.join(".local/state/codex"))
        }
    }

    /// Open (creating with 0700) the state root and the M1 sub-directories `snapshots/`,
    /// `run/locks/`, `history/`, verifying that each is a real directory and not a symlink.
    pub fn at(root: impl Into<PathBuf>) -> Result<Self, CodexError> {
        let root = root.into();
        ensure_dir(&root)?;
        let state = Self { root };
        for dir in [
            state.snapshots(),
            state.root.join("run"),
            state.locks(),
            state.history(),
        ] {
            ensure_dir(&dir)?;
        }
        Ok(state)
    }

    /// The state root path.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// `state/snapshots/` — content-addressed raw bytes, 0600.
    pub fn snapshots(&self) -> PathBuf {
        self.root.join("snapshots")
    }

    /// `state/run/locks/` — the never-unlinked sidecar lockfiles.
    pub fn locks(&self) -> PathBuf {
        self.root.join("run/locks")
    }

    /// `state/history/` — one `<key>.jsonl` per committed file.
    pub fn history(&self) -> PathBuf {
        self.root.join("history")
    }

    /// `state/epoch` — the global commit counter.
    pub fn epoch_path(&self) -> PathBuf {
        self.root.join("epoch")
    }

    /// `state/snapshots/<64-hex>` for a hash.
    pub fn snapshot_path(&self, hash: &[u8; 32]) -> PathBuf {
        self.snapshots().join(bytes_hex(hash))
    }

    /// Read a snapshot by its 64-hex handle; `None` when it is not stored.
    pub fn snapshot(&self, hash_hex: &str) -> Option<Vec<u8>> {
        if hash_hex.len() != 64 || !hash_hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let path = self.snapshots().join(hash_hex);
        let metadata = std::fs::symlink_metadata(&path).ok()?;
        if !metadata.file_type().is_file() {
            return None;
        }
        std::fs::read(&path).ok()
    }

    /// Store `bytes` content-addressed in `state/snapshots/<blake3 hex>` (raw bytes, 0600,
    /// written to a temp file and renamed; idempotent when the snapshot is already present).
    pub fn store_snapshot(&self, bytes: &[u8]) -> Result<PathBuf, CodexError> {
        let hash = codex_formats::content_hash(bytes);
        let path = self.snapshot_path(&hash);
        if let Ok(metadata) = std::fs::symlink_metadata(&path)
            && metadata.file_type().is_file()
        {
            return Ok(path);
        }
        let snapshot = SnapshotBuffer { state: self, bytes };
        snapshot.store(&path)?;
        Ok(path)
    }

    /// The current epoch counter (0 when the file does not exist yet).
    pub fn read_epoch(&self) -> Result<u64, CodexError> {
        let path = self.epoch_path();
        if std::fs::symlink_metadata(&path).is_err() {
            return Ok(0);
        }
        let text = std::fs::read_to_string(&path).map_err(|err| {
            error(
                ErrorCode::Validation,
                format!("cannot read the epoch counter `{}`: {err}", path.display()),
            )
        })?;
        text.trim().parse::<u64>().map_err(|_| {
            error(
                ErrorCode::Validation,
                format!(
                    "the epoch counter `{}` is corrupt: `{}`",
                    path.display(),
                    text.trim()
                ),
            )
        })
    }

    /// Atomically replace the epoch counter (temp + rename), 0600.
    pub fn write_epoch(&self, epoch: u64) -> Result<(), CodexError> {
        ensure_dir(&self.root)?;
        let path = self.epoch_path();
        let temp = self.root.join(format!(
            ".epoch.{}.{}.tmp",
            std::process::id(),
            rand_suffix()
        ));
        write_temp_and_rename(&temp, &path, format!("{epoch}\n").as_bytes())?;
        Ok(())
    }

    /// Append one JSON line to `state/history/<key>.jsonl` (0600), syncing the file.
    ///
    /// The history directory is re-created (0700, real directory) immediately before the open,
    /// and the open is retried once if the directory disappeared concurrently; a writer never
    /// assumes an earlier `StateDir::at` left the directory in place.
    pub fn append_history(&self, key: &str, line: &str) -> Result<(), CodexError> {
        let dir = self.history();
        ensure_dir(&dir)?;
        let path = dir.join(format!("{key}.jsonl"));
        let open = || {
            OpenOptions::new()
                .create(true)
                .append(true)
                .mode(0o600)
                .open(&path)
        };
        let mut file = match open() {
            Ok(file) => file,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                ensure_dir(&dir)?;
                open().map_err(|err| {
                    error(
                        ErrorCode::Validation,
                        format!("cannot open the history file `{}`: {err}", path.display()),
                    )
                })?
            }
            Err(err) => {
                return Err(error(
                    ErrorCode::Validation,
                    format!("cannot open the history file `{}`: {err}", path.display()),
                ));
            }
        };
        writeln!(file, "{line}").map_err(|err| {
            error(
                ErrorCode::Validation,
                format!(
                    "cannot append to the history file `{}`: {err}",
                    path.display()
                ),
            )
        })?;
        file.sync_all().map_err(|err| {
            error(
                ErrorCode::Validation,
                format!("cannot sync the history file `{}`: {err}", path.display()),
            )
        })?;
        Ok(())
    }
}

struct SnapshotBuffer<'a> {
    state: &'a StateDir,
    bytes: &'a [u8],
}

impl SnapshotBuffer<'_> {
    fn store(&self, path: &Path) -> Result<(), CodexError> {
        ensure_dir(&self.state.snapshots())?;
        let temp = self.state.snapshots().join(format!(
            ".tmp.{}.{}.tmp",
            std::process::id(),
            rand_suffix()
        ));
        write_temp_and_rename(&temp, path, self.bytes)
    }
}

/// Write `bytes` to `temp` (0600, create-new, sync), then rename onto `path` and sync the
/// parent directory. The parent directory is ensured (0700, real dir) immediately before the
/// temp file is created, so no caller depends on an earlier `StateDir::at`.
fn write_temp_and_rename(temp: &Path, path: &Path, bytes: &[u8]) -> Result<(), CodexError> {
    if let Some(parent) = path.parent() {
        ensure_dir(parent)?;
    }
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(temp)
        .map_err(|err| {
            error(
                ErrorCode::NotWritable,
                format!(
                    "cannot create the temporary file `{}`: {err}",
                    temp.display()
                ),
            )
        })?;
    let written = (|| -> std::io::Result<()> {
        file.write_all(bytes)?;
        file.sync_all()?;
        Ok(())
    })();
    if let Err(err) = written {
        let _ = std::fs::remove_file(temp);
        return Err(error(
            ErrorCode::NotWritable,
            format!(
                "cannot write the temporary file `{}`: {err}",
                temp.display()
            ),
        ));
    }
    drop(file);
    if let Err(err) = std::fs::rename(temp, path) {
        let _ = std::fs::remove_file(temp);
        return Err(error(
            ErrorCode::NotWritable,
            format!(
                "cannot rename `{}` to `{}`: {err}",
                temp.display(),
                path.display()
            ),
        ));
    }
    if let Some(parent) = path.parent()
        && let Ok(dir) = File::open(parent)
    {
        let _ = dir.sync_all();
    }
    Ok(())
}

/// Ensure `dir` exists with mode 0700 and is a real directory (never a symlink). Concurrent
/// creators are tolerated on every step: `AlreadyExists` (or a lost intermediate directory) means
/// re-stat and check the result rather than failing; a symlink or non-directory found by the
/// re-stat is still refused.
pub(crate) fn ensure_dir(dir: &Path) -> Result<(), CodexError> {
    for _ in 0..16 {
        match std::fs::symlink_metadata(dir) {
            Ok(metadata) => return check_real_dir(dir, &metadata),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                match DirBuilder::new().recursive(true).mode(0o700).create(dir) {
                    Ok(()) => {
                        // `recursive(true)` applies the mode to the leaf; make sure it is 0700
                        // even when a permissive umask or a pre-existing intermediate directory
                        // left something else.
                        let _ =
                            std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700));
                        match std::fs::symlink_metadata(dir) {
                            Ok(metadata) => return check_real_dir(dir, &metadata),
                            Err(err) if err.kind() == std::io::ErrorKind::NotFound => continue,
                            Err(err) => {
                                return Err(error(
                                    ErrorCode::UnsafePath,
                                    format!(
                                        "cannot stat the state directory `{}`: {err}",
                                        dir.display()
                                    ),
                                ));
                            }
                        }
                    }
                    Err(create_err)
                        if matches!(
                            create_err.kind(),
                            std::io::ErrorKind::AlreadyExists | std::io::ErrorKind::NotFound
                        ) =>
                    {
                        // Another process created it (or a parent vanished mid-create):
                        // re-stat and validate what is there now.
                        continue;
                    }
                    Err(create_err) => {
                        return Err(error(
                            ErrorCode::NotWritable,
                            format!(
                                "cannot create the state directory `{}`: {create_err}",
                                dir.display()
                            ),
                        ));
                    }
                }
            }
            Err(err) => {
                return Err(error(
                    ErrorCode::UnsafePath,
                    format!("cannot stat the state directory `{}`: {err}", dir.display()),
                ));
            }
        }
    }
    Err(error(
        ErrorCode::UnsafePath,
        format!(
            "the state directory `{}` kept changing while being created",
            dir.display()
        ),
    ))
}

fn check_real_dir(dir: &Path, metadata: &std::fs::Metadata) -> Result<(), CodexError> {
    if metadata.file_type().is_symlink() {
        return Err(error_hint(
            ErrorCode::UnsafePath,
            format!(
                "the state directory `{}` is a symlink: refused (state roots are 0700 and \
                 non-symlink)",
                dir.display()
            ),
            "remove the link and re-create the directory as a real 0700 directory",
        ));
    }
    if !metadata.file_type().is_dir() {
        return Err(error(
            ErrorCode::UnsafePath,
            format!("the state path `{}` is not a directory", dir.display()),
        ));
    }
    Ok(())
}

/// 16 hex digits of OS entropy (`/dev/urandom`) for temp names.
pub(crate) fn rand_suffix() -> String {
    let mut bytes = [0u8; 8];
    let ok = std::fs::File::open("/dev/urandom")
        .and_then(|mut file| std::io::Read::read_exact(&mut file, &mut bytes))
        .is_ok();
    if !ok {
        // /dev/urandom failing is practically impossible; fall back to pid + clock nanoseconds so
        // a temp name never collides silently.
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.subsec_nanos() as u64)
            .unwrap_or(0);
        bytes = ((std::process::id() as u64) << 32 | nanos).to_le_bytes();
    }
    bytes_hex(&bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_prefers_the_override_then_xdg_then_platform_default() {
        let home = Path::new("/Users/tester");
        assert_eq!(
            StateDir::resolve(Some("/tmp/state"), Some("/xdg"), Some(home)),
            Some(PathBuf::from("/tmp/state"))
        );
        assert_eq!(
            StateDir::resolve(None, Some("/xdg"), Some(home)),
            Some(PathBuf::from("/xdg/codex"))
        );
        let default = StateDir::resolve(None, None, Some(home)).unwrap();
        if cfg!(target_os = "macos") {
            assert_eq!(default, home.join("Library/Application Support/codex"));
        } else {
            assert_eq!(default, home.join(".local/state/codex"));
        }
        assert_eq!(StateDir::resolve(None, None, None), None);
        assert_eq!(StateDir::resolve(Some(""), None, Some(home)).unwrap(), {
            if cfg!(target_os = "macos") {
                home.join("Library/Application Support/codex")
            } else {
                home.join(".local/state/codex")
            }
        });
    }

    #[test]
    fn at_creates_private_dirs_and_refuses_symlinks() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("state");
        let state = StateDir::at(&root).unwrap();
        let mode = std::fs::metadata(&root).unwrap().permissions().mode() & 0o7777;
        assert_eq!(mode, 0o700);
        for sub in [state.snapshots(), state.locks(), state.history()] {
            assert!(sub.is_dir());
            let sub_mode = std::fs::metadata(&sub).unwrap().permissions().mode() & 0o7777;
            assert_eq!(sub_mode, 0o700, "{}", sub.display());
        }
        // A symlinked root is refused.
        let elsewhere = dir.path().join("elsewhere");
        std::fs::create_dir(&elsewhere).unwrap();
        let link = dir.path().join("link-state");
        std::os::unix::fs::symlink(&elsewhere, &link).unwrap();
        let err = StateDir::at(&link).unwrap_err();
        assert_eq!(err.code(), ErrorCode::UnsafePath);
        assert!(err.to_payload().message.contains("symlink"));
    }

    #[test]
    fn snapshots_and_epoch_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let state = StateDir::at(dir.path().join("state")).unwrap();
        assert_eq!(state.read_epoch().unwrap(), 0);
        let path = state.store_snapshot(b"old bytes").unwrap();
        let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o7777;
        assert_eq!(mode, 0o600);
        let hex = path.file_name().unwrap().to_str().unwrap().to_string();
        assert_eq!(state.snapshot(&hex).unwrap(), b"old bytes");
        // Idempotent.
        assert_eq!(state.store_snapshot(b"old bytes").unwrap(), path);
        assert!(state.snapshot("not-a-hash").is_none());
        state.write_epoch(1).unwrap();
        assert_eq!(state.read_epoch().unwrap(), 1);
        state.write_epoch(42).unwrap();
        assert_eq!(state.read_epoch().unwrap(), 42);
        state.append_history("abc", "{\"epoch\":1}").unwrap();
        state.append_history("abc", "{\"epoch\":2}").unwrap();
        let history = std::fs::read_to_string(state.history().join("abc.jsonl")).unwrap();
        assert_eq!(history, "{\"epoch\":1}\n{\"epoch\":2}\n");
    }

    #[test]
    fn writers_recreate_removed_state_directories() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("state");
        let state = StateDir::at(&root).unwrap();
        // `StateDir::at` on an existing real directory is Ok and idempotent.
        assert!(StateDir::at(&root).is_ok());

        // Writers do not trust an earlier `StateDir::at`: each re-creates its own directory.
        std::fs::remove_dir_all(state.history()).unwrap();
        std::fs::remove_dir_all(state.snapshots()).unwrap();
        let snapshot = state.store_snapshot(b"bytes after removal").unwrap();
        assert!(snapshot.is_file());
        state.write_epoch(3).unwrap();
        assert_eq!(state.read_epoch().unwrap(), 3);
        state.append_history("k", "{\"epoch\":3}").unwrap();

        for sub in [state.history(), state.snapshots()] {
            assert!(sub.is_dir(), "{}", sub.display());
            let mode = std::fs::metadata(&sub).unwrap().permissions().mode() & 0o7777;
            assert_eq!(mode, 0o700, "{}", sub.display());
        }

        // Even the whole root can vanish between calls: the next writer recreates the chain.
        std::fs::remove_dir_all(&root).unwrap();
        state.append_history("k2", "{\"epoch\":4}").unwrap();
        assert!(state.history().join("k2.jsonl").is_file());
        let root_mode = std::fs::metadata(&root).unwrap().permissions().mode() & 0o7777;
        assert_eq!(root_mode, 0o700);
    }

    #[test]
    fn rand_suffix_is_sixteen_hex_digits() {
        let a = rand_suffix();
        let b = rand_suffix();
        assert_eq!(a.len(), 16);
        assert!(a.bytes().all(|b| b.is_ascii_hexdigit()));
        assert_ne!(a, b);
    }
}
