//! The models-root operations: artefact enumeration, the manifest, copy + hash verification,
//! verify, prune and fetch (T206 / ORD-202; §30.3 store layout, §30.4 verification).
//!
//! A **manifest** is `<root>/.codex-models.json`: `{version, root, created, files: [{path, bytes,
//! sha256}]}` — one row per model file (relative path). State files (`enlisted.json`,
//! `bindings.json`, `tuning.json`, `bench/`) and dot-entries are not model artefacts and never
//! enter a manifest or a relocate.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::dir::sha256_file;
use crate::domain::ModelError;
use crate::runtime::unix_secs;

/// The manifest file name inside a models root.
pub const MANIFEST_NAME: &str = ".codex-models.json";
/// The manifest format version.
pub const MANIFEST_VERSION: u32 = 1;
/// Top-level names inside a models root that are state, not model artefacts.
pub const STATE_ENTRIES: &[&str] = &["enlisted.json", "bindings.json", "tuning.json", "bench"];
/// The deepest directory nesting the enumeration follows (a symlink loop guard).
const MAX_DEPTH: usize = 16;

/// One model file: its path relative to the root, its size and its sha256.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileRow {
    /// The relative path (`bge-small-en-v1.5/model.onnx`, `Qwen3.5-2B-Q4_K_M.gguf`).
    pub path: String,
    /// The size in bytes.
    pub bytes: u64,
    /// The sha256, lowercase hex.
    pub sha256: String,
}

/// The manifest of a models root.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    /// Format version ([`MANIFEST_VERSION`]).
    pub version: u32,
    /// The root the manifest describes (informational; the file travels with the root).
    #[serde(default)]
    pub root: String,
    /// When the manifest was written (unix seconds).
    #[serde(default)]
    pub created: u64,
    /// The files, sorted by path.
    pub files: Vec<FileRow>,
}

/// Read the manifest of a root; `None` when absent or unreadable.
pub fn load_manifest(root: &Path) -> Option<Manifest> {
    let text = std::fs::read_to_string(root.join(MANIFEST_NAME)).ok()?;
    serde_json::from_str(&text).ok()
}

/// Write the manifest of a root (sorted by path).
pub fn write_manifest(root: &Path, mut files: Vec<FileRow>) -> Result<Manifest, ModelError> {
    files.sort_by(|a, b| a.path.cmp(&b.path));
    let manifest = Manifest {
        version: MANIFEST_VERSION,
        root: root.display().to_string(),
        created: unix_secs(std::time::SystemTime::now()),
        files,
    };
    let text = serde_json::to_string_pretty(&manifest).map_err(|error| {
        ModelError::validation(format!("cannot serialize the manifest: {error}"))
    })?;
    std::fs::write(root.join(MANIFEST_NAME), format!("{text}\n")).map_err(|error| {
        ModelError::validation(format!(
            "cannot write {}: {error}",
            root.join(MANIFEST_NAME).display()
        ))
    })?;
    Ok(manifest)
}

fn is_state_entry(name: &str) -> bool {
    STATE_ENTRIES.contains(&name) || name.starts_with('.')
}

/// Walk a directory collecting the files under it (relative to `base`), following symlinks with
/// a depth cap.
fn walk(
    base: &Path,
    dir: &Path,
    rel: &str,
    depth: usize,
    out: &mut Vec<String>,
) -> Result<(), ModelError> {
    if depth > MAX_DEPTH {
        return Ok(());
    }
    let entries = std::fs::read_dir(dir).map_err(|error| {
        ModelError::validation(format!("cannot read {}: {error}", dir.display()))
    })?;
    let mut names: Vec<String> = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| {
            ModelError::validation(format!("cannot read {}: {error}", dir.display()))
        })?;
        names.push(entry.file_name().to_string_lossy().to_string());
    }
    names.sort();
    for name in names {
        if rel.is_empty() && is_state_entry(&name) {
            continue;
        }
        let path = dir.join(&name);
        let child_rel = if rel.is_empty() {
            name.clone()
        } else {
            format!("{rel}/{name}")
        };
        let Ok(meta) = std::fs::metadata(&path) else {
            continue; // a dangling symlink is not a file
        };
        if meta.is_dir() {
            // a symlink that points back at the root would loop; the depth cap stops it
            let canonical = std::fs::canonicalize(&path).ok();
            let base_canonical = std::fs::canonicalize(base).ok();
            if canonical.is_some() && canonical == base_canonical {
                continue;
            }
            walk(base, &path, &child_rel, depth + 1, out)?;
        } else if meta.is_file() {
            out.push(child_rel);
        }
    }
    Ok(())
}

/// Every model artefact file under a root, sorted by path, with its size and sha256.
pub fn artefact_files(root: &Path) -> Result<Vec<FileRow>, ModelError> {
    if !root.is_dir() {
        return Err(ModelError::unavailable(format!(
            "the models root `{}` is not a directory",
            root.display()
        )));
    }
    let mut rels: Vec<String> = Vec::new();
    walk(root, root, "", 0, &mut rels)?;
    rels.sort();
    let mut rows = Vec::with_capacity(rels.len());
    for rel in rels {
        let path = root.join(&rel);
        let bytes = std::fs::metadata(&path)
            .map(|meta| meta.len())
            .map_err(|error| {
                ModelError::validation(format!("cannot stat {}: {error}", path.display()))
            })?;
        let sha256 = sha256_file(&path).map_err(ModelError::validation)?;
        rows.push(FileRow {
            path: rel,
            bytes,
            sha256,
        });
    }
    Ok(rows)
}

// ---------------------------------------------------------------- copy + verify

/// What a [`copy_verified`] run did.
#[derive(Debug, Clone, Default)]
pub struct CopyReport {
    /// Every artefact file (source and destination verified equal), sorted by path.
    pub files: Vec<FileRow>,
    /// The total bytes across the files.
    pub bytes: u64,
    /// Files already present at the destination with an identical hash (not copied again).
    pub skipped: Vec<String>,
}

/// Copy every model artefact of `from` to `to` and verify each file by sha256 (the destination is
/// re-hashed and compared with the source). A mismatch rolls the copies back and is
/// `E_MODEL_VERIFY`; the manifest of `to` is written only when every file verified. A target file
/// that exists with a different content is refused (never overwritten).
pub fn copy_verified(from: &Path, to: &Path) -> Result<CopyReport, ModelError> {
    let files = artefact_files(from)?;
    if files.is_empty() {
        return Err(ModelError::unavailable(format!(
            "no model artefacts under `{}` (nothing to relocate)",
            from.display()
        )));
    }
    std::fs::create_dir_all(to).map_err(|error| {
        ModelError::validation(format!("cannot create {}: {error}", to.display()))
    })?;
    let mut report = CopyReport::default();
    let mut created: Vec<PathBuf> = Vec::new();
    for row in &files {
        let dest = to.join(&row.path);
        if dest.exists() {
            let existing = sha256_file(&dest).map_err(ModelError::validation)?;
            if existing != row.sha256 {
                rollback(&created);
                return Err(ModelError::validation(format!(
                    "the target already holds a different `{}` (refusing to overwrite; hash {} ≠ {})",
                    dest.display(),
                    existing,
                    row.sha256
                )));
            }
            report.skipped.push(row.path.clone());
            continue;
        }
        if let Some(parent) = dest.parent()
            && let Err(error) = std::fs::create_dir_all(parent)
        {
            rollback(&created);
            return Err(ModelError::validation(format!(
                "cannot create {}: {error}",
                parent.display()
            )));
        }
        if let Err(error) = std::fs::copy(from.join(&row.path), &dest) {
            rollback(&created);
            return Err(ModelError::validation(format!(
                "cannot copy {} → {}: {error}",
                from.join(&row.path).display(),
                dest.display()
            )));
        }
        created.push(dest.clone());
        let copied = sha256_file(&dest).map_err(ModelError::validation)?;
        if copied != row.sha256 {
            rollback(&created);
            return Err(ModelError::verify(format!(
                "sha256 mismatch after copying `{}`: source {}, copy {} — the copies were removed and the config was not changed",
                row.path, row.sha256, copied
            )));
        }
        report.bytes += row.bytes;
    }
    report.files = files;
    write_manifest(to, report.files.clone())?;
    Ok(report)
}

fn rollback(created: &[PathBuf]) {
    for path in created.iter().rev() {
        let _ = std::fs::remove_file(path);
    }
}

// ---------------------------------------------------------------- verify

/// The result of verifying a root against its manifest.
#[derive(Debug, Clone, Default)]
pub struct VerifyReport {
    /// The root that was verified.
    pub root: PathBuf,
    /// Whether a manifest was present and readable.
    pub manifest: bool,
    /// Whether every manifest file is present with a matching hash.
    pub ok: bool,
    /// Manifest rows with no file on disk.
    pub missing: Vec<String>,
    /// Files present whose hash differs from the manifest.
    pub changed: Vec<String>,
    /// Files on disk that the manifest does not list.
    pub extra: Vec<String>,
    /// The manifest's file count.
    pub files: usize,
    /// The manifest's total bytes.
    pub bytes: u64,
    /// A one-line reason when the check could not run (no manifest, unreadable root).
    pub error: Option<String>,
}

/// Verify the files of a root against its manifest.
pub fn verify_root(root: &Path) -> VerifyReport {
    let mut report = VerifyReport {
        root: root.to_path_buf(),
        ..VerifyReport::default()
    };
    if !root.is_dir() {
        report.error = Some(format!(
            "the models root `{}` is not a directory",
            root.display()
        ));
        return report;
    }
    let Some(manifest) = load_manifest(root) else {
        report.error = Some(format!(
            "no manifest at `{}` (write one with `codex models relocate`)",
            root.join(MANIFEST_NAME).display()
        ));
        return report;
    };
    report.manifest = true;
    report.files = manifest.files.len();
    report.bytes = manifest.files.iter().map(|row| row.bytes).sum();
    for row in &manifest.files {
        let path = root.join(&row.path);
        match sha256_file(&path) {
            Err(_) => report.missing.push(row.path.clone()),
            Ok(actual) if actual != row.sha256 => report.changed.push(row.path.clone()),
            Ok(_) => {}
        }
    }
    let listed: Vec<&str> = manifest.files.iter().map(|row| row.path.as_str()).collect();
    if let Ok(rows) = artefact_files(root) {
        for row in rows {
            if !listed.contains(&row.path.as_str()) {
                report.extra.push(row.path);
            }
        }
    }
    report.ok = report.missing.is_empty() && report.changed.is_empty();
    report
}

// ---------------------------------------------------------------- prune

/// What a prune removed.
#[derive(Debug, Clone, Default)]
pub struct PruneReport {
    /// The root files were removed from.
    pub root: PathBuf,
    /// Removed files (relative paths).
    pub removed: Vec<String>,
    /// The bytes freed.
    pub bytes: u64,
    /// Manifest files left in place, with the reason.
    pub kept: Vec<(String, String)>,
    /// Whether the root's own manifest was removed (nothing was kept, so it describes nothing).
    pub manifest_removed: bool,
}

/// Remove from `root` every file the manifest lists whose hash still matches (a stale copy of a
/// verified set). Files that differ, or are absent, are kept and named; state files are never in
/// the manifest and never touched.
pub fn prune_root(root: &Path, manifest: &Manifest) -> PruneReport {
    let mut report = PruneReport {
        root: root.to_path_buf(),
        ..PruneReport::default()
    };
    for row in &manifest.files {
        let path = root.join(&row.path);
        match sha256_file(&path) {
            Err(_) => report.kept.push((row.path.clone(), "absent".to_string())),
            Ok(actual) if actual != row.sha256 => report.kept.push((
                row.path.clone(),
                "hash differs from the manifest".to_string(),
            )),
            Ok(_) => match std::fs::remove_file(&path) {
                Ok(()) => {
                    report.removed.push(row.path.clone());
                    report.bytes += row.bytes;
                }
                Err(error) => report.kept.push((row.path.clone(), format!("{error}"))),
            },
        }
    }
    if report.kept.is_empty() && root.join(MANIFEST_NAME).is_file() {
        report.manifest_removed = std::fs::remove_file(root.join(MANIFEST_NAME)).is_ok();
    }
    remove_empty_dirs(root, 0);
    report
}

fn remove_empty_dirs(dir: &Path, depth: usize) {
    if depth > MAX_DEPTH {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() && !path.is_symlink() {
            remove_empty_dirs(&path, depth + 1);
            let _ = std::fs::remove_dir(&path); // only succeeds when empty
        }
    }
}

// ---------------------------------------------------------------- fetch

/// Does an artefact path match a model id or name? Both are normalised to lowercase ASCII
/// alphanumerics (`qwen3.5-2b` → `qwen352b`), and the path matches when it contains the key.
pub fn matches_id(path: &str, key: &str) -> bool {
    let norm = |text: &str| -> String {
        text.chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .map(|c| c.to_ascii_lowercase())
            .collect()
    };
    let key = norm(key);
    !key.is_empty() && norm(path).contains(&key)
}

/// What a fetch restored.
#[derive(Debug, Clone, Default)]
pub struct FetchReport {
    /// The root written to.
    pub root: PathBuf,
    /// The source root the files came from.
    pub from: PathBuf,
    /// The restored files.
    pub files: Vec<FileRow>,
    /// The bytes restored.
    pub bytes: u64,
    /// Artefacts in the source that match the key (the first line of `have`).
    pub matched: Vec<String>,
}

/// Restore the artefacts matching `key` (a model id or a file/directory name) into `root` from
/// `from`, verifying every file by sha256 and updating the manifest of `root`.
pub fn fetch_into(root: &Path, from: &Path, key: &str) -> Result<FetchReport, ModelError> {
    if !from.is_dir() {
        return Err(ModelError::unavailable(format!(
            "the source root `{}` is not a directory",
            from.display()
        )));
    }
    let source = artefact_files(from)?;
    let matched: Vec<FileRow> = source
        .iter()
        .filter(|row| matches_id(&row.path, key))
        .cloned()
        .collect();
    if matched.is_empty() {
        let names: Vec<String> = source.iter().map(|row| row.path.clone()).take(12).collect();
        return Err(ModelError::unavailable(format!(
            "no artefact under `{}` matches `{key}` (have: {})",
            from.display(),
            if names.is_empty() {
                "nothing".to_string()
            } else {
                names.join(", ")
            }
        )));
    }
    std::fs::create_dir_all(root).map_err(|error| {
        ModelError::validation(format!("cannot create {}: {error}", root.display()))
    })?;
    let mut report = FetchReport {
        root: root.to_path_buf(),
        from: from.to_path_buf(),
        matched: matched.iter().map(|row| row.path.clone()).collect(),
        ..FetchReport::default()
    };
    let mut manifest = load_manifest(root).unwrap_or(Manifest {
        version: MANIFEST_VERSION,
        root: root.display().to_string(),
        created: 0,
        files: Vec::new(),
    });
    for row in &matched {
        let dest = root.join(&row.path);
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent).map_err(|error| {
                ModelError::validation(format!("cannot create {}: {error}", parent.display()))
            })?;
        }
        std::fs::copy(from.join(&row.path), &dest).map_err(|error| {
            ModelError::validation(format!("cannot copy {}: {error}", dest.display()))
        })?;
        let copied = sha256_file(&dest).map_err(ModelError::validation)?;
        if copied != row.sha256 {
            let _ = std::fs::remove_file(&dest);
            return Err(ModelError::verify(format!(
                "sha256 mismatch after fetching `{}`: source {}, copy {}",
                row.path, row.sha256, copied
            )));
        }
        manifest.files.retain(|existing| existing.path != row.path);
        manifest.files.push(row.clone());
        report.files.push(row.clone());
        report.bytes += row.bytes;
    }
    write_manifest(root, manifest.files)?;
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(root: &Path) {
        std::fs::create_dir_all(root.join("bge-small-en-v1.5")).expect("mkdir");
        std::fs::write(root.join("bge-small-en-v1.5/model.onnx"), b"onnx-bytes").expect("write");
        std::fs::write(root.join("bge-small-en-v1.5/tokenizer.json"), b"{}").expect("write");
        std::fs::write(root.join("Qwen3.5-2B-Q4_K_M.gguf"), b"gguf-2b").expect("write");
        std::fs::write(root.join("enlisted.json"), b"{}").expect("state");
    }

    #[test]
    fn artefacts_skip_state_and_dot_entries() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path().join("models");
        tree(&root);
        std::fs::write(root.join(".codex-models.json"), b"{}").expect("write");
        let rows = artefact_files(&root).expect("rows");
        let paths: Vec<&str> = rows.iter().map(|row| row.path.as_str()).collect();
        assert_eq!(
            paths,
            vec![
                "Qwen3.5-2B-Q4_K_M.gguf",
                "bge-small-en-v1.5/model.onnx",
                "bge-small-en-v1.5/tokenizer.json",
            ]
        );
    }

    #[test]
    fn copy_verified_writes_the_manifest_and_verify_detects_changes() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let from = tmp.path().join("from");
        let to = tmp.path().join("to");
        tree(&from);
        let report = copy_verified(&from, &to).expect("copy");
        assert_eq!(report.files.len(), 3);
        assert!(report.skipped.is_empty());
        let manifest = load_manifest(&to).expect("manifest");
        assert_eq!(manifest.files.len(), 3);
        let ok = verify_root(&to);
        assert!(ok.ok && ok.manifest, "{ok:?}");
        // a changed byte is detected
        std::fs::write(to.join("Qwen3.5-2B-Q4_K_M.gguf"), b"tampered").expect("write");
        let bad = verify_root(&to);
        assert!(!bad.ok);
        assert_eq!(bad.changed, vec!["Qwen3.5-2B-Q4_K_M.gguf".to_string()]);
        // a missing file is detected
        std::fs::remove_file(to.join("bge-small-en-v1.5/tokenizer.json")).expect("rm");
        let bad = verify_root(&to);
        assert_eq!(
            bad.missing,
            vec!["bge-small-en-v1.5/tokenizer.json".to_string()]
        );
        // a second copy run does not overwrite a different file
        let error = copy_verified(&from, &to).expect_err("refuses");
        assert!(error.code == "E_VALIDATION", "{error}");
    }

    #[test]
    fn a_manifestless_root_does_not_verify() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path().join("root");
        tree(&root);
        let report = verify_root(&root);
        assert!(!report.ok);
        assert!(report.error.unwrap().contains("no manifest"));
    }

    #[test]
    fn prune_removes_only_hash_matching_files() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let from = tmp.path().join("from");
        let to = tmp.path().join("to");
        tree(&from);
        copy_verified(&from, &to).expect("copy");
        let manifest = load_manifest(&to).expect("manifest");
        // corrupt one file in the stale copy: it must be kept
        std::fs::write(from.join("Qwen3.5-2B-Q4_K_M.gguf"), b"differs").expect("write");
        let report = prune_root(&from, &manifest);
        assert_eq!(report.removed.len(), 2);
        assert!(
            report
                .removed
                .contains(&"bge-small-en-v1.5/model.onnx".to_string())
        );
        assert_eq!(report.kept.len(), 1);
        assert_eq!(report.kept[0].0, "Qwen3.5-2B-Q4_K_M.gguf");
        // the state file is untouched
        assert!(from.join("enlisted.json").is_file());
    }

    #[test]
    fn fetch_matches_ids_loosely_and_updates_the_manifest() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let from = tmp.path().join("from");
        tree(&from);
        std::fs::create_dir_all(from.join("qwen4-35b")).expect("mkdir");
        std::fs::write(from.join("qwen4-35b/model.gguf"), b"big").expect("write");
        let to = tmp.path().join("to");
        std::fs::create_dir_all(&to).expect("mkdir");
        let report = fetch_into(&to, &from, "qwen3.5-2b").expect("fetch");
        assert_eq!(report.files.len(), 1);
        assert_eq!(report.files[0].path, "Qwen3.5-2B-Q4_K_M.gguf");
        let manifest = load_manifest(&to).expect("manifest");
        assert_eq!(manifest.files.len(), 1);
        let second = fetch_into(&to, &from, "qwen4-35b").expect("fetch 2");
        assert_eq!(second.files[0].path, "qwen4-35b/model.gguf");
        let manifest = load_manifest(&to).expect("manifest");
        assert_eq!(manifest.files.len(), 2);
        assert!(matches_id("Qwen3.5-2B-Q4_K_M.gguf", "qwen3.5-2b"));
        assert!(matches_id("adapters/foo.safetensors", "adapters"));
        assert!(!matches_id("Qwen3.5-4B-Q4_K_M.gguf", "qwen3.5-2b"));
    }
}
