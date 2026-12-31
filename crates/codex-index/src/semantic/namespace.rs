//! Semantic namespaces, the `refs/semantic` pointer and the blue-green flip / rollback (M3-DoR
//! D5).
//!
//! Layout under `<index>/semantic/`:
//!
//! ```text
//! refs/semantic        the active namespace directory name (one line)
//! refs/semantic.prev   the previous active name, kept for rollback (N-1 kept)
//! <contract_hash>/     the active namespace (vectors.bin + vectors.meta.json)
//! <contract_hash>@<epoch>   a previous build of the same contract, moved aside on a flip
//! .shadow-<contract_hash>   a build in progress (never read by a query)
//! ```
//!
//! `flip_shadow` renames the shadow into place, then rewrites `refs/semantic.prev` and
//! `refs/semantic` atomically (temp file + fsync + rename). A rebuild never writes into the live
//! namespace: an existing `<hash>` directory is moved aside first. `rollback` swaps the two refs,
//! so the rollback itself can be rolled back.

use std::fs;
use std::path::{Path, PathBuf};

use codex_proto::{CodexError, ErrorCode, ErrorPayload};

use crate::layout::{IndexLayout, ensure_private_dir, io_error, write_private_file};
use crate::semantic::format::{SEMANTIC_DIR_NAME, VectorMeta, read_meta};

/// The directory under the semantic root that holds the pointer files.
pub const REFS_DIR_NAME: &str = "refs";
/// The active-namespace pointer file.
pub const REF_FILE_NAME: &str = "semantic";
/// The previous-namespace pointer file (rollback target).
pub const PREV_REF_FILE_NAME: &str = "semantic.prev";
/// The prefix of a shadow (in-progress) namespace directory.
pub const SHADOW_PREFIX: &str = ".shadow-";

fn not_found(message: String) -> CodexError {
    CodexError::Coded(ErrorPayload::new(ErrorCode::NotFound, message))
}

fn refused(message: String) -> CodexError {
    CodexError::Coded(ErrorPayload::new(ErrorCode::Validation, message))
}

/// `<index>/semantic`.
#[must_use]
pub fn semantic_root(layout: &IndexLayout) -> PathBuf {
    layout.index_root().join(SEMANTIC_DIR_NAME)
}

/// `<index>/semantic/<name>`.
#[must_use]
pub fn namespace_dir(layout: &IndexLayout, name: &str) -> PathBuf {
    semantic_root(layout).join(name)
}

/// `<index>/semantic/refs`.
#[must_use]
pub fn refs_dir(layout: &IndexLayout) -> PathBuf {
    semantic_root(layout).join(REFS_DIR_NAME)
}

/// `<index>/semantic/refs/semantic`.
#[must_use]
pub fn ref_path(layout: &IndexLayout) -> PathBuf {
    refs_dir(layout).join(REF_FILE_NAME)
}

/// `<index>/semantic/refs/semantic.prev`.
#[must_use]
pub fn prev_ref_path(layout: &IndexLayout) -> PathBuf {
    refs_dir(layout).join(PREV_REF_FILE_NAME)
}

/// `<index>/semantic/.shadow-<contract_hash>`.
#[must_use]
pub fn shadow_dir(layout: &IndexLayout, contract_hash: &str) -> PathBuf {
    semantic_root(layout).join(format!("{SHADOW_PREFIX}{contract_hash}"))
}

fn read_pointer(path: &Path) -> Option<String> {
    let text = fs::read_to_string(path).ok()?;
    let name = text.trim();
    if name.is_empty() {
        None
    } else {
        Some(name.to_string())
    }
}

fn write_pointer(path: &Path, value: &str) -> Result<(), CodexError> {
    let mut bytes = value.trim().as_bytes().to_vec();
    bytes.push(b'\n');
    write_private_file(path, &bytes)
        .map_err(|error| io_error("cannot write the semantic namespace pointer", path, &error))
}

/// The active namespace directory name from `refs/semantic`, if any.
#[must_use]
pub fn active_name(layout: &IndexLayout) -> Option<String> {
    read_pointer(&ref_path(layout))
}

/// The previous namespace directory name from `refs/semantic.prev`, if any.
#[must_use]
pub fn previous_name(layout: &IndexLayout) -> Option<String> {
    read_pointer(&prev_ref_path(layout))
}

/// A namespace directory and its metadata.
#[derive(Debug, Clone)]
pub struct Namespace {
    /// The directory name (`<contract_hash>` or `<contract_hash>@<epoch>`).
    pub name: String,
    /// The directory path.
    pub dir: PathBuf,
    /// The namespace metadata.
    pub meta: VectorMeta,
}

/// Read `<index>/semantic/<name>/vectors.meta.json` into a [`Namespace`].
pub fn open_namespace(layout: &IndexLayout, name: &str) -> Result<Namespace, CodexError> {
    let dir = namespace_dir(layout, name);
    if !dir.is_dir() {
        return Err(not_found(format!(
            "semantic namespace `{name}` is not on disk at `{}`",
            dir.display()
        )));
    }
    let meta = read_meta(&dir)?;
    Ok(Namespace {
        name: name.to_string(),
        dir,
        meta,
    })
}

/// The active namespace, if `refs/semantic` names one that exists on disk.
pub fn open_active(layout: &IndexLayout) -> Result<Option<Namespace>, CodexError> {
    let Some(name) = active_name(layout) else {
        return Ok(None);
    };
    open_namespace(layout, &name).map(Some)
}

/// The outcome of flipping a shadow namespace into place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlipOutcome {
    /// The namespace that is now active (`<contract_hash>`).
    pub namespace: String,
    /// Its directory.
    pub path: PathBuf,
    /// The namespace to restore on rollback: the previous active one, or the moved-aside
    /// directory of the same contract when the contract was already active.
    pub previous: Option<String>,
}

fn free_aside_name(root: &Path, contract_hash: &str, epoch: u64) -> String {
    let mut candidate = format!("{contract_hash}@{epoch}");
    let mut suffix = 1u32;
    while root.join(&candidate).exists() {
        candidate = format!("{contract_hash}@{epoch}-{suffix}");
        suffix += 1;
    }
    candidate
}

/// Flip `<semantic>/.shadow-<hash>` into the live namespace and point `refs/semantic` at it
/// atomically. An existing `<hash>` directory is renamed to `<hash>@<epoch>` (N-1 kept) rather
/// than overwritten.
pub fn flip_shadow(
    layout: &IndexLayout,
    contract_hash: &str,
    epoch: u64,
) -> Result<FlipOutcome, CodexError> {
    let root = semantic_root(layout);
    ensure_private_dir(&root)
        .map_err(|error| io_error("cannot create the semantic root", &root, &error))?;
    let shadow = shadow_dir(layout, contract_hash);
    if !shadow
        .join(crate::semantic::format::VECTORS_FILE_NAME)
        .is_file()
    {
        return Err(refused(format!(
            "shadow namespace `{}` is not ready to flip",
            shadow.display()
        )));
    }
    let active_before = active_name(layout);
    let canonical = root.join(contract_hash);
    let mut aside: Option<String> = None;
    if canonical.exists() {
        let moved = free_aside_name(&root, contract_hash, epoch);
        fs::rename(&canonical, root.join(&moved)).map_err(|error| {
            io_error(
                "cannot move the existing semantic namespace aside",
                &canonical,
                &error,
            )
        })?;
        aside = Some(moved);
    }
    fs::rename(&shadow, &canonical).map_err(|error| {
        io_error(
            "cannot move the shadow namespace into place",
            &shadow,
            &error,
        )
    })?;
    let previous = match active_before.as_deref() {
        Some(name) if name == contract_hash => aside.clone(),
        other => other.map(str::to_string),
    };
    if let Some(parent) = canonical.parent()
        && let Ok(dir) = fs::File::open(parent)
    {
        let _ = dir.sync_all();
    }
    // the previous pointer first, then the active pointer: a crash between the two leaves the old
    // namespace active and readable.
    write_pointer(&prev_ref_path(layout), previous.as_deref().unwrap_or(""))?;
    write_pointer(&ref_path(layout), contract_hash)?;
    Ok(FlipOutcome {
        namespace: contract_hash.to_string(),
        path: canonical,
        previous,
    })
}

/// The outcome of a rollback.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RollbackOutcome {
    /// The namespace that was active before the rollback.
    pub from: String,
    /// The namespace that is active after it.
    pub to: String,
    /// The directory now active.
    pub path: PathBuf,
}

/// Point `refs/semantic` back at the previous namespace (the two pointers swap, so a rollback can
/// be undone by another rollback).
pub fn rollback(layout: &IndexLayout) -> Result<RollbackOutcome, CodexError> {
    let from = active_name(layout).ok_or_else(|| {
        not_found(format!(
            "no active semantic namespace at `{}` — build one with `codex graph index semantic-build`",
            ref_path(layout).display()
        ))
    })?;
    let to = previous_name(layout).ok_or_else(|| {
        not_found(
            "no previous semantic namespace to roll back to (the previous build is kept as N-1)"
                .to_string(),
        )
    })?;
    let target = namespace_dir(layout, &to);
    if !target.is_dir() {
        return Err(not_found(format!(
            "the previous semantic namespace `{to}` is not on disk at `{}`",
            target.display()
        )));
    }
    write_pointer(&prev_ref_path(layout), &from)?;
    write_pointer(&ref_path(layout), &to)?;
    Ok(RollbackOutcome {
        from,
        to,
        path: target,
    })
}

/// Remove the shadow directory for a contract hash (a failed or abandoned build).
pub fn discard_shadow(layout: &IndexLayout, contract_hash: &str) -> Result<(), CodexError> {
    let shadow = shadow_dir(layout, contract_hash);
    if shadow.exists() {
        fs::remove_dir_all(&shadow)
            .map_err(|error| io_error("cannot remove the shadow namespace", &shadow, &error))?;
    }
    Ok(())
}
