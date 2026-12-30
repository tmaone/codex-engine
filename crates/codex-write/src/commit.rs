//! The commit half of the write gate (§24.5 steps 1–9, §24.4 W7, §9.4, §29.2, §29.4): sidecar
//! lock, re-read + compare-and-swap, temp file in the same directory, metadata copy, durability,
//! content-addressed snapshots of old and new bytes, atomic rename, post-rename verification and
//! the publish record (epoch + history line).
//!
//! | step | what happens | errors |
//! |---|---|---|
//! | 0 | `new_bytes == old_bytes` → [`CommitOutcome::Unchanged`] (INV1: no write, no rename, no snapshot, mtime untouched) | — |
//! | 1 | sidecar lock `state/run/locks/<key>.lock` (`key = blake3(dev_le ‖ ino_le ‖ nfc(basename))`), `flock(LOCK_EX \| LOCK_NB)` retried up to `lock_wait_ms` (250 ms), never unlinked | `E_BUSY` + hint `retry after N ms` |
//! | 2 | open the leaf `O_RDONLY\|O_NOFOLLOW\|O_CLOEXEC`, re-verify `(st_dev, st_ino)`, hash the disk bytes against `patch.base_hash` | `E_UNSAFE_PATH` (symlink appeared), `E_CONFLICT` (hash / inode / file vanished) — no retry inside commit |
//! | 3 | temp `.codex.<pid>.<rand>.tmp` with `O_RDWR\|O_CREAT\|O_EXCL\|O_NOFOLLOW\|O_CLOEXEC`, 0600; dead-PID stale temps swept at start and on every error path | `E_DIR_NOT_WRITABLE` |
//! | 4 | write the new bytes, then metadata: Linux `fchown` (best effort) → `fchmod` → xattrs (`user.*`, `system.posix_acl_access` last); macOS immutable-flag check → `fcopyfile(COPYFILE_STAT\|COPYFILE_ACL)` → xattrs (skipping `com.apple.provenance`, `com.apple.decmpfs`, `com.apple.macl`) → mtime set to now | `E_FORBIDDEN` (immutable flags) |
//! | 5 | durability: `fcntl(F_BARRIERFSYNC)` on macOS, `fdatasync` on Linux | — |
//! | 6 | store the old and new bytes content-addressed in `state/snapshots/<blake3 hex>` | — |
//! | 7 | `renameat(parent, tmp, parent, leaf)`, then `fcntl(F_FULLFSYNC)` on the parent dir (macOS) / `fsync` (Linux) | — |
//! | 8 | re-open the leaf `O_RDONLY\|O_NOFOLLOW`, hash; a mismatch is an external concurrent modification | `E_CONFLICT` with message `overwritten_by_other: …`, hint names `state/snapshots/<old_hash>`; never auto-restored |
//! | 9 | publish: append one JSON line to `state/history/<key>.jsonl`, then `state/epoch` += 1 (atomic temp+rename, first commit 1); each writer ensures its own directory (0700) right before use | `E_VALIDATION` / `E_DIR_NOT_WRITABLE` if the record write fails after the rename |
//!
//! Decisions:
//!
//! * **mtime** — the commit advances it: on Linux the write sets mtime to now; on macOS
//!   `COPYFILE_STAT` would carry the old times over, so the tmp file's mtime is explicitly set to
//!   `SystemTime::now()` after the copy (pinned by a test). Mode, owner, flags, ACLs and xattrs
//!   are copied.
//! * **`E_CONFLICT_POST_COMMIT`** is named in §24.5 but is not a §17.3 code → `E_CONFLICT` with
//!   the message starting `overwritten_by_other:`.
//! * **deferred** — the `clonefile`/`FICLONE` fast path and `.zst` compression for large
//!   snapshots; step 9's daemon-only parts (`own_writes` registry, node invalidation, index
//!   delta, audit line, change event) — a single-process CLI needs none of them in M1.
//! * `ts` is the caller's millisecond timestamp (`CommitOptions::ts`); the epoch increments per
//!   commit, never per call.

use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::AsFd;
#[cfg(target_os = "macos")]
use std::os::fd::AsRawFd;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use codex_formats::{Op, content_hash};
use codex_proto::{CodexError, ErrorCode};
use rustix::fs::{AtFlags, Mode, OFlags};
use unicode_normalization::UnicodeNormalization;

use crate::gate::WritePlan;

use crate::state::{StateDir, ensure_dir};
use crate::{bytes_hex, error, error_hint};

/// Options for [`commit_plan`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitOptions {
    /// The state directory (`CODEX_STATE_DIR` or the platform default; tests use a temp dir).
    pub state: StateDir,
    /// The agent recorded in the history line (`CodexOptions::agent`).
    pub agent: String,
    /// The commit timestamp in milliseconds (injectable for tests).
    pub ts: u64,
    /// How long to retry `flock(LOCK_EX | LOCK_NB)` before `E_BUSY` (default 250 ms).
    pub lock_wait_ms: u64,
}

impl CommitOptions {
    /// Options with the default 250 ms lock wait.
    pub fn new(state: StateDir, agent: impl Into<String>, ts: u64) -> Self {
        Self {
            state,
            agent: agent.into(),
            ts,
            lock_wait_ms: 250,
        }
    }

    /// Override the lock wait.
    pub fn with_lock_wait_ms(mut self, lock_wait_ms: u64) -> Self {
        self.lock_wait_ms = lock_wait_ms;
        self
    }
}

/// The result of a commit attempt.
///
/// `Committed` carries the record by value (the API shape the order names); the one large variant
/// is the point of the type, so the size lint is allowed.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommitOutcome {
    /// The write landed (or was verified) and the record published.
    Committed(CommitRecord),
    /// INV1: the plan changes no bytes — nothing was written, renamed, snapshotted or published.
    Unchanged,
}

/// The published record of a committed write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitRecord {
    /// The file (the canonical path the plan targeted).
    pub file: PathBuf,
    /// The canonical path of the file after the commit.
    pub canonical_path: PathBuf,
    /// The new epoch (the first commit is 1).
    pub epoch: u64,
    /// `blake3` of the bytes before the commit.
    pub old_hash: [u8; 32],
    /// `blake3` of the bytes after the commit.
    pub new_hash: [u8; 32],
    /// The operation (`"set"`, `"append"`, `"remove"`, `"rollback"`).
    pub op: &'static str,
    /// The agent recorded in the history line.
    pub agent: String,
    /// The commit timestamp (ms).
    pub ts: u64,
    /// The snapshot of the old bytes (`state/snapshots/<old_hash>`).
    pub snapshot_old: PathBuf,
    /// The snapshot of the new bytes (`state/snapshots/<new_hash>`).
    pub snapshot_new: PathBuf,
    /// Non-fatal metadata-copy notices (e.g. an xattr that could not be copied).
    pub warnings: Vec<String>,
}

/// A request to commit bytes to a file: the shared shape of the §24.5 sequence.
///
/// A [`WritePlan`] converts into one (`From<&WritePlan>`); `rollback --file` builds one directly
/// for its three-way-merged bytes, so both go through the same lock / CAS / temp / metadata /
/// durability / snapshot / rename / verify / publish code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitRequest {
    /// The file to replace (the canonical target).
    pub file: PathBuf,
    /// `blake3` of the bytes the request was made against (the CAS base).
    pub base_hash: [u8; 32],
    /// `blake3` of `new_bytes`.
    pub result_hash: [u8; 32],
    /// The exact bytes to write.
    pub new_bytes: Vec<u8>,
    /// The history op: `"set"`, `"append"`, `"remove"` or `"rollback"`.
    pub op: &'static str,
    /// The cell the write addresses, when there is one (`None` for a whole-file restore).
    pub cell: Option<String>,
    /// The identity the commit re-verifies `(st_dev, st_ino)` against, when known.
    pub meta: Option<crate::FileMeta>,
}

impl CommitRequest {
    /// Build a request from a plan with an explicit history op (a plan's own op is `"set"`-style;
    /// rollback re-plans with `Op::Set` but records `"rollback"`).
    pub fn from_plan(plan: &WritePlan, op: &'static str) -> Self {
        Self {
            file: plan.file.clone(),
            base_hash: plan.patch.base_hash,
            result_hash: plan.patch.result_hash,
            new_bytes: plan.new_bytes.clone(),
            op,
            cell: Some(plan.cell.clone()),
            meta: Some(plan.meta),
        }
    }
}

impl From<&WritePlan> for CommitRequest {
    fn from(plan: &WritePlan) -> Self {
        Self::from_plan(plan, op_name(plan.op))
    }
}

/// Commit a plan: the §24.5 sequence, steps 1–9.
pub fn commit_plan(plan: &WritePlan, opts: &CommitOptions) -> Result<CommitOutcome, CodexError> {
    commit_request(&CommitRequest::from(plan), opts)
}

/// Commit a [`CommitRequest`]: the §24.5 sequence, steps 1–9 — the same code path for a plan and
/// for a three-way file restore (`op = "rollback"`, `cell = None`).
pub fn commit_request(
    req: &CommitRequest,
    opts: &CommitOptions,
) -> Result<CommitOutcome, CodexError> {
    // INV1: a request whose result equals its base is a no-op (no lock, no write, no snapshot,
    // same mtime). `result_hash` is the caller's declared result: the post-rename verification
    // compares the bytes on disk with it, so a doctored hash surfaces as `overwritten_by_other`.
    if req.result_hash == req.base_hash {
        return Ok(CommitOutcome::Unchanged);
    }
    let parent_path = req.file.parent().ok_or_else(|| {
        error(
            ErrorCode::UnsafePath,
            format!(
                "the target `{}` has no parent directory",
                req.file.display()
            ),
        )
    })?;
    let parent = File::open(parent_path).map_err(|err| {
        error(
            ErrorCode::UnsafePath,
            format!(
                "cannot open the parent directory `{}`: {err}",
                parent_path.display()
            ),
        )
    })?;
    let dir_meta = parent.metadata().map_err(|err| {
        error(
            ErrorCode::UnsafePath,
            format!("cannot stat the parent directory: {err}"),
        )
    })?;
    let basename = req
        .file
        .file_name()
        .and_then(OsStr::to_str)
        .ok_or_else(|| {
            error(
                ErrorCode::UnsafePath,
                format!("the target `{}` has no UTF-8 file name", req.file.display()),
            )
        })?;
    let key = lock_key(dir_meta.dev(), dir_meta.ino(), basename);
    let lock_path = opts.state.locks().join(format!("{key}.lock"));
    let lock = acquire_lock(&lock_path, opts.lock_wait_ms, &req.file)?;
    // Stale dead-PID temps are swept at commit start and again on every error path.
    sweep_stale_tmp(parent_path);
    let result = commit_locked(req, opts, &parent, parent_path, &key);
    if result.is_err() {
        sweep_stale_tmp(parent_path);
    }
    // The lock is released here (dropping the file closes the flock); the lockfile stays.
    drop(lock);
    result
}

/// The lock key: `blake3(dev_le ‖ ino_le ‖ nfc(basename))`, 64 hex digits.
pub fn lock_key(dev: u64, ino: u64, basename: &str) -> String {
    let nfc: String = basename.nfc().collect();
    let mut input = Vec::with_capacity(16 + nfc.len());
    input.extend_from_slice(&dev.to_le_bytes());
    input.extend_from_slice(&ino.to_le_bytes());
    input.extend_from_slice(nfc.as_bytes());
    bytes_hex(&content_hash(&input))
}

/// The sidecar lockfile path for a target file: `state/run/locks/<key>.lock`.
pub fn lock_path(state: &StateDir, file: &Path) -> Result<PathBuf, CodexError> {
    let parent = file.parent().ok_or_else(|| {
        error(
            ErrorCode::UnsafePath,
            format!("the target `{}` has no parent directory", file.display()),
        )
    })?;
    let dir_meta = std::fs::metadata(parent).map_err(|err| {
        error(
            ErrorCode::UnsafePath,
            format!("cannot stat `{}`: {err}", parent.display()),
        )
    })?;
    let basename = file
        .file_name()
        .and_then(OsStr::to_str)
        .ok_or_else(|| error(ErrorCode::UnsafePath, "the target has no UTF-8 file name"))?;
    let key = lock_key(dir_meta.dev(), dir_meta.ino(), basename);
    Ok(state.locks().join(format!("{key}.lock")))
}

/// Take the never-unlinked sidecar lock: `O_CREAT | O_NOFOLLOW`, `flock(LOCK_EX | LOCK_NB)`
/// retried every 5 ms up to `wait_ms`, then `E_BUSY`.
fn acquire_lock(lock_path: &Path, wait_ms: u64, file: &Path) -> Result<File, CodexError> {
    // The lock directory is ensured (0700, real dir) immediately before the open: a concurrent
    // creator or a missing directory never turns step 1 into a spurious failure.
    if let Some(parent) = lock_path.parent() {
        ensure_dir(parent)?;
    }
    let fd = rustix::fs::openat(
        rustix::fs::CWD,
        lock_path,
        OFlags::RDWR | OFlags::CREATE | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::from_raw_mode(0o600),
    )
    .map_err(|err| {
        error(
            ErrorCode::NotWritable,
            format!("cannot open the lockfile `{}`: {err}", lock_path.display()),
        )
    })?;
    let lock = File::from(fd);
    let deadline = Instant::now() + Duration::from_millis(wait_ms);
    loop {
        match rustix::fs::flock(
            lock.as_fd(),
            rustix::fs::FlockOperation::NonBlockingLockExclusive,
        ) {
            Ok(()) => return Ok(lock),
            Err(rustix::io::Errno::WOULDBLOCK) => {
                if Instant::now() >= deadline {
                    return Err(error_hint(
                        ErrorCode::Busy,
                        format!(
                            "another commit holds the lock for `{}` (E_BUSY after {wait_ms} ms)",
                            file.display()
                        ),
                        format!(
                            "retry after {wait_ms} ms; the lockfile `{}` stays on disk (never \
                             unlinked)",
                            lock_path.display()
                        ),
                    ));
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(errno) => {
                return Err(error(
                    ErrorCode::NotWritable,
                    format!(
                        "cannot lock the lockfile `{}`: {errno}",
                        lock_path.display()
                    ),
                ));
            }
        }
    }
}

/// Steps 2–9 with the lock held.
fn commit_locked(
    req: &CommitRequest,
    opts: &CommitOptions,
    parent: &File,
    parent_path: &Path,
    key: &str,
) -> Result<CommitOutcome, CodexError> {
    let leaf: OsString = req
        .file
        .file_name()
        .ok_or_else(|| error(ErrorCode::UnsafePath, "the target has no file name"))?
        .to_os_string();
    // Step 2: re-open the leaf without following a symlink and compare-and-swap.
    let old_fd = rustix::fs::openat(
        parent,
        &leaf,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map_err(|errno| match errno {
        rustix::io::Errno::LOOP => error_hint(
            ErrorCode::UnsafePath,
            format!(
                "the target `{}` is now a symlink: refused (the plan targeted a regular file)",
                req.file.display()
            ),
            "re-plan; a symlink that appeared after the plan is never followed (W7)",
        ),
        rustix::io::Errno::NOENT => error_hint(
            ErrorCode::Conflict,
            format!(
                "the target `{}` vanished since the plan: nothing to compare-and-swap against",
                req.file.display()
            ),
            "re-plan against the current content (§9.4: one re-plan allowed)",
        ),
        other => error(
            ErrorCode::UnsafePath,
            format!("cannot open the target `{}`: {other}", req.file.display()),
        ),
    })?;
    let mut old_file = File::from(old_fd);
    let old_meta = old_file.metadata().map_err(|err| {
        error(
            ErrorCode::UnsafePath,
            format!("cannot stat the target `{}`: {err}", req.file.display()),
        )
    })?;
    if let Some(meta) = &req.meta
        && (meta.dev != 0 || meta.ino != 0)
        && (old_meta.dev() != meta.dev || old_meta.ino() != meta.ino)
    {
        return Err(error_hint(
            ErrorCode::Conflict,
            format!(
                "conflict: the target `{}` was replaced by another inode since the plan (st_dev \
                 {}, st_ino {} vs planned {}, {})",
                req.file.display(),
                old_meta.dev(),
                old_meta.ino(),
                meta.dev,
                meta.ino
            ),
            "re-plan against the current content (§9.4: one re-plan allowed)",
        ));
    }
    let mut disk = Vec::new();
    old_file.read_to_end(&mut disk).map_err(|err| {
        error(
            ErrorCode::UnsafePath,
            format!("cannot read the target `{}`: {err}", req.file.display()),
        )
    })?;
    let disk_hash = content_hash(&disk);
    if disk_hash != req.base_hash {
        let planned = bytes_hex(&req.base_hash);
        let actual = bytes_hex(&disk_hash);
        return Err(error_hint(
            ErrorCode::Conflict,
            format!(
                "conflict: the file changed since the plan: planned base blake3 {} but the disk \
                 is {} (E_CONFLICT)",
                &planned[..16],
                &actual[..16]
            ),
            "re-plan against the current content (§9.4: one re-plan allowed)",
        ));
    }
    // Step 3: temp file in the same directory.
    let pid = std::process::id();
    let mut temp: Option<(File, String)> = None;
    for _ in 0..4 {
        let name = format!(".codex.{pid}.{}.tmp", crate::state::rand_suffix());
        match rustix::fs::openat(
            parent,
            name.as_str(),
            OFlags::RDWR | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::from_raw_mode(0o600),
        ) {
            Ok(fd) => {
                temp = Some((File::from(fd), name));
                break;
            }
            Err(rustix::io::Errno::EXIST) => continue,
            Err(errno) => return Err(temp_create_error(parent_path, errno)),
        }
    }
    let Some((tmp_file, tmp_name)) = temp else {
        return Err(error(
            ErrorCode::DirNotWritable,
            format!(
                "cannot create a unique temporary file in `{}`",
                parent_path.display()
            ),
        ));
    };
    // Steps 4–9; any error removes the temp (before the rename it still exists; after the rename
    // the name is gone, so the unlink is a harmless ENOENT).
    let outcome = commit_steps(
        req,
        opts,
        parent,
        parent_path,
        &leaf,
        &old_file,
        &old_meta,
        &disk,
        &tmp_file,
        &tmp_name,
        key,
    );
    if outcome.is_err() {
        drop(tmp_file);
        let _ = rustix::fs::unlinkat(parent, tmp_name.as_str(), AtFlags::empty());
    }
    outcome
}

fn temp_create_error(parent: &Path, errno: rustix::io::Errno) -> CodexError {
    match errno {
        rustix::io::Errno::ACCESS | rustix::io::Errno::PERM | rustix::io::Errno::ROFS => {
            error_hint(
                ErrorCode::DirNotWritable,
                format!(
                    "the directory `{}` is not writable: a temporary file cannot be created \
                     beside the target ({errno})",
                    parent.display()
                ),
                "the commit replaces the file through a temporary file in the same directory",
            )
        }
        other => error(
            ErrorCode::NotWritable,
            format!(
                "cannot create a temporary file in `{}`: {other}",
                parent.display()
            ),
        ),
    }
}

#[allow(clippy::too_many_arguments)]
fn commit_steps(
    req: &CommitRequest,
    opts: &CommitOptions,
    parent: &File,
    parent_path: &Path,
    leaf: &OsStr,
    old_file: &File,
    old_meta: &std::fs::Metadata,
    disk: &[u8],
    tmp_file: &File,
    tmp_name: &str,
    key: &str,
) -> Result<CommitOutcome, CodexError> {
    // Step 4: bytes first, then metadata.
    let mut writer = tmp_file;
    writer.write_all(&req.new_bytes).map_err(|err| {
        error(
            ErrorCode::NotWritable,
            format!("cannot write the temporary file: {err}"),
        )
    })?;
    let mut warnings = Vec::new();
    copy_metadata(old_file, old_meta, tmp_file, &req.file, &mut warnings)?;
    // Step 5: durability of the temp file.
    sync_file_data(tmp_file).map_err(|err| {
        error(
            ErrorCode::NotWritable,
            format!("cannot sync the temporary file: {err}"),
        )
    })?;
    // Step 6: snapshots of the old and the new bytes.
    let snapshot_old = opts.state.store_snapshot(disk)?;
    let snapshot_new = opts.state.store_snapshot(&req.new_bytes)?;
    // Step 7: the atomic rename, then the parent directory's flush.
    rustix::fs::renameat(parent, tmp_name, parent, leaf).map_err(|errno| {
        error(
            ErrorCode::NotWritable,
            format!(
                "cannot rename the temporary file onto `{}`: {errno}",
                req.file.display()
            ),
        )
    })?;
    sync_parent_dir(parent);
    // Step 8: verify the leaf by re-reading it.
    verify_leaf(parent, leaf, req, &snapshot_old)?;
    // Step 9: publish — history line and epoch.
    //
    // Failure semantics: both record writes happen *after* the rename (step 7) and the
    // verification read (step 8), so if either fails the file on disk is already the new
    // content while the epoch/history record is missing. The caller sees `E_VALIDATION` (history
    // open/write) or `E_DIR_NOT_WRITABLE` (epoch temp/rename) — never a false "unchanged". A
    // retry of the same request is refused at step 2 with `E_CONFLICT` (hash mismatch), so no
    // duplicate publish can happen. The state is self-repairable: both snapshots were stored at
    // step 6, and the history line is a pure function of the outcome (epoch = `read_epoch() + 1`,
    // canonical path, base/result hashes, op, agent, ts, snapshot hashes), so it can be
    // re-appended after the fact without touching the leaf. Nothing is lost silently: the error
    // names the stage and every writer re-ensures its own 0700 directory immediately before
    // use, so the remaining failures are real I/O errors.
    let epoch = opts.state.read_epoch()? + 1;
    let canonical_path = std::fs::canonicalize(&req.file).unwrap_or_else(|_| req.file.clone());
    let history_line = history_json(
        epoch,
        &canonical_path,
        &req.base_hash,
        &req.result_hash,
        req.op,
        &opts.agent,
        opts.ts,
        &snapshot_old,
        &snapshot_new,
    );
    opts.state.append_history(key, &history_line)?;
    opts.state.write_epoch(epoch)?;
    let _ = parent_path;
    Ok(CommitOutcome::Committed(CommitRecord {
        file: req.file.clone(),
        canonical_path,
        epoch,
        old_hash: req.base_hash,
        new_hash: req.result_hash,
        op: req.op,
        agent: opts.agent.clone(),
        ts: opts.ts,
        snapshot_old,
        snapshot_new,
        warnings,
    }))
}

fn op_name(op: Op) -> &'static str {
    match op {
        Op::Set => "set",
        Op::SetAppend => "append",
        Op::SetRemove => "remove",
        Op::Rollback => "rollback",
    }
}

/// Step 4, platform metadata copy.
#[cfg_attr(not(target_os = "macos"), allow(unused_variables))]
fn copy_metadata(
    old_file: &File,
    old_meta: &std::fs::Metadata,
    tmp_file: &File,
    file: &Path,
    warnings: &mut Vec<String>,
) -> Result<(), CodexError> {
    #[cfg(target_os = "macos")]
    {
        use std::os::macos::fs::MetadataExt as MacMetadataExt;
        let flags = old_meta.st_flags();
        if flags & crate::sys::IMMUTABLE_MASK != 0 {
            return Err(error_hint(
                ErrorCode::Forbidden,
                format!(
                    "`{}` has the immutable flag set (st_flags 0x{flags:x}): refused (E_FORBIDDEN)",
                    file.display()
                ),
                format!("clear it first: `chflags nouchg {}`", file.display()),
            ));
        }
        crate::sys::copyfile_stat_acl(old_file.as_raw_fd(), tmp_file.as_raw_fd()).map_err(
            |err| {
                error(
                    ErrorCode::NotWritable,
                    format!("cannot copy the stat/ACL metadata: {err}"),
                )
            },
        )?;
        copy_xattrs(old_file, tmp_file, macos(), warnings);
        // The commit advances mtime: COPYFILE_STAT carried the old times over, so set now.
        tmp_file
            .set_times(std::fs::FileTimes::new().set_modified(std::time::SystemTime::now()))
            .map_err(|err| {
                error(
                    ErrorCode::NotWritable,
                    format!("cannot set the new file's mtime: {err}"),
                )
            })?;
        Ok(())
    }
    #[cfg(not(target_os = "macos"))]
    {
        // Linux: fchown (best effort, EPERM ignored) → fchmod first → xattrs (ACL last).
        let uid = rustix::process::Uid::from_raw(old_meta.uid());
        let gid = rustix::process::Gid::from_raw(old_meta.gid());
        if let Err(errno) = rustix::fs::fchown(tmp_file, Some(uid), Some(gid))
            && errno != rustix::io::Errno::PERM
        {
            warnings.push(format!("fchown not applied: {errno}"));
        }
        let mode = Mode::from_raw_mode(old_meta.mode() & 0o7777);
        rustix::fs::fchmod(tmp_file, mode).map_err(|errno| {
            error(
                ErrorCode::NotWritable,
                format!("cannot fchmod the temporary file: {errno}"),
            )
        })?;
        copy_xattrs(old_file, tmp_file, &[], warnings);
        Ok(())
    }
}

/// The xattr names never copied on macOS (kernel-managed).
#[cfg(target_os = "macos")]
fn macos_skip() -> &'static [&'static str] {
    &[
        "com.apple.provenance",
        "com.apple.decmpfs",
        "com.apple.macl",
    ]
}

#[cfg(target_os = "macos")]
fn macos() -> &'static [&'static str] {
    macos_skip()
}

/// Copy extended attributes fd-to-fd: `system.posix_acl_access` last (after `fchmod`), skip the
/// platform's kernel-managed names, `EOPNOTSUPP` is a clean no-op, any other failure is a warning.
fn copy_xattrs(old: &File, tmp: &File, skip: &[&str], warnings: &mut Vec<String>) {
    use xattr::FileExt;
    let mut names: Vec<OsString> = match old.list_xattr() {
        Ok(names) => names.collect(),
        Err(err) if is_unsupported(&err) => return,
        Err(err) => {
            warnings.push(format!("cannot list xattrs: {err}"));
            return;
        }
    };
    // `system.posix_acl_access` last: fchmod must not run after the ACL is set.
    names.sort_by_key(|name| {
        let text = name.to_string_lossy();
        (text == "system.posix_acl_access", text.into_owned())
    });
    for name in names {
        let text = name.to_string_lossy();
        if skip.contains(&text.as_ref()) {
            continue;
        }
        let value = match old.get_xattr(&name) {
            Ok(Some(value)) => value,
            Ok(None) => continue,
            Err(err) if is_unsupported(&err) => continue,
            Err(err) => {
                warnings.push(format!("xattr `{text}` not copied: {err}"));
                continue;
            }
        };
        if let Err(err) = tmp.set_xattr(&name, &value)
            && !is_unsupported(&err)
        {
            warnings.push(format!("xattr `{text}` not copied: {err}"));
        }
    }
}

fn is_unsupported(err: &std::io::Error) -> bool {
    // EOPNOTSUPP is 45 on macOS and 95 on Linux; `ErrorKind::Unsupported` is not mapped from it
    // on every platform.
    err.kind() == std::io::ErrorKind::Unsupported
        || matches!(err.raw_os_error(), Some(45) | Some(95))
}

/// Step 5: `F_BARRIERFSYNC` on macOS, `fdatasync` on Linux.
fn sync_file_data(file: &File) -> Result<(), std::io::Error> {
    #[cfg(target_os = "macos")]
    {
        crate::sys::fcntl_barrier_sync(file.as_raw_fd())
    }
    #[cfg(not(target_os = "macos"))]
    {
        rustix::fs::fdatasync(file).map_err(std::io::Error::from)
    }
}

/// Step 7: `F_FULLFSYNC` on the parent directory (macOS; unsupported filesystems are tolerated),
/// `fsync` on Linux.
fn sync_parent_dir(parent: &File) {
    #[cfg(target_os = "macos")]
    {
        if let Err(err) = crate::sys::fcntl_full_sync(parent.as_raw_fd()) {
            // A directory on a filesystem without F_FULLFSYNC returns EINVAL/EBADF; the rename's
            // ordering is still durable after the temp file's barrier flush.
            if !matches!(
                err.raw_os_error(),
                Some(22) | Some(9) // EINVAL, EBADF
            ) {
                // Best effort: the bytes and the rename are durable; record nothing to abort on.
            }
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = rustix::fs::fsync(parent);
    }
}

/// Step 8: re-read the leaf and compare with the plan's `result_hash`.
fn verify_leaf(
    parent: &File,
    leaf: &OsStr,
    req: &CommitRequest,
    snapshot_old: &Path,
) -> Result<(), CodexError> {
    let fd = rustix::fs::openat(
        parent,
        leaf,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map_err(|errno| {
        error_hint(
            ErrorCode::Conflict,
            format!(
                "overwritten_by_other: the committed file `{}` cannot be re-opened for \
                 verification: {errno}",
                req.file.display()
            ),
            format!(
                "the pre-commit bytes are in {}; they were never auto-restored",
                snapshot_old.display()
            ),
        )
    })?;
    let mut file = File::from(fd);
    let mut after = Vec::new();
    file.read_to_end(&mut after).map_err(|err| {
        error_hint(
            ErrorCode::Conflict,
            format!(
                "overwritten_by_other: cannot re-read `{}` for verification: {err}",
                req.file.display()
            ),
            format!(
                "the pre-commit bytes are in {}; they were never auto-restored",
                snapshot_old.display()
            ),
        )
    })?;
    if content_hash(&after) != req.result_hash {
        let expected = bytes_hex(&req.result_hash);
        let actual = bytes_hex(&content_hash(&after));
        return Err(error_hint(
            ErrorCode::Conflict,
            format!(
                "overwritten_by_other: post-rename verification failed: expected blake3 {}, the \
                 file on disk is {} (an external concurrent modification; never auto-restored)",
                &expected[..16],
                &actual[..16]
            ),
            format!(
                "the pre-commit bytes are in {}; the third party's file was left in place",
                snapshot_old.display()
            ),
        ));
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn history_json(
    epoch: u64,
    canonical_path: &Path,
    old_hash: &[u8; 32],
    new_hash: &[u8; 32],
    op: &str,
    agent: &str,
    ts: u64,
    snapshot_old: &Path,
    snapshot_new: &Path,
) -> String {
    let mut map: BTreeMap<&str, serde_json::Value> = BTreeMap::new();
    map.insert("agent", serde_json::Value::String(agent.to_string()));
    map.insert(
        "canonical_path",
        serde_json::Value::String(canonical_path.display().to_string()),
    );
    map.insert("epoch", serde_json::Value::Number(epoch.into()));
    map.insert("new_hash", serde_json::Value::String(bytes_hex(new_hash)));
    map.insert("old_hash", serde_json::Value::String(bytes_hex(old_hash)));
    map.insert("op", serde_json::Value::String(op.to_string()));
    map.insert(
        "snapshot_new",
        serde_json::Value::String(snapshot_new.display().to_string()),
    );
    map.insert(
        "snapshot_old",
        serde_json::Value::String(snapshot_old.display().to_string()),
    );
    map.insert("ts", serde_json::Value::Number(ts.into()));
    serde_json::to_string(&map).unwrap_or_else(|_| "{}".to_string())
}

/// The stale sweep: remove `.codex.<pid>.<rand>.tmp` files in `dir` whose `<pid>` is not alive
/// (never a live PID's temp, never the current process's own).
pub fn sweep_stale_tmp(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let current = std::process::id();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        let Some(middle) = name
            .strip_prefix(".codex.")
            .and_then(|rest| rest.strip_suffix(".tmp"))
        else {
            continue;
        };
        let Some(pid_text) = middle.split('.').next() else {
            continue;
        };
        let Ok(pid) = pid_text.parse::<u32>() else {
            continue;
        };
        if pid == current || pid_is_alive(pid) {
            continue;
        }
        let _ = std::fs::remove_file(entry.path());
    }
}

fn pid_is_alive(pid: u32) -> bool {
    let Some(pid) = rustix::process::Pid::from_raw(pid as i32) else {
        return false;
    };
    match rustix::process::test_kill_process(pid) {
        Ok(()) => true,
        Err(rustix::io::Errno::SRCH) => false,
        Err(_) => true, // EPERM: the process exists
    }
}
