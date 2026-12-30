//! `paths.dict`: the plain sorted `Vec<String>` path dictionary (§25.2, D4).
//!
//! The dictionary is newline-delimited, sorted, deduplicated, with a trailing newline; writes are
//! atomic (0600 temp file in the same directory + rename). `read` validates the sorted invariant
//! strictly and returns [`UNSORTED_ERROR_CODE`] (`E_VALIDATION`) instead of silently sorting a
//! corrupt or hand-edited file.

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use codex_proto::{CodexError, ErrorCode, ErrorPayload};

use crate::fuzzy::{FuzzyIndex, FuzzyIndexStats, build_fuzzy_index};

/// The error code returned by [`PathDictionary::read`] when the file is not strictly sorted
/// (`E_VALIDATION`; duplicates and blank lines are refused for the same reason).
pub const UNSORTED_ERROR_CODE: ErrorCode = ErrorCode::Validation;

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// A sorted, deduplicated dictionary of all known cell paths.
///
/// The optional fuzzy prefilter is built lazily on the first non-path-like `fuzzy_match` call
/// (or by [`PathDictionary::prepare_fuzzy`]) and is shared by clones of the dictionary. Equality
/// compares the sorted paths only; mutating the dictionary discards any built prefilter.
#[derive(Debug, Clone, Default)]
pub struct PathDictionary {
    paths: Vec<String>,
    fuzzy: OnceLock<Arc<FuzzyIndex>>,
}

impl PartialEq for PathDictionary {
    fn eq(&self, other: &Self) -> bool {
        self.paths == other.paths
    }
}

impl Eq for PathDictionary {}

impl PathDictionary {
    /// Build from any path iterable: sort and dedupe (the only place sorting happens; `read`
    /// never sorts).
    pub fn from_paths<I, S>(paths: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut paths: Vec<String> = paths
            .into_iter()
            .map(|path| path.as_ref().to_string())
            .collect();
        paths.sort();
        paths.dedup();
        Self {
            paths,
            fuzzy: OnceLock::new(),
        }
    }

    /// Insert one path in sorted position; returns `true` when it was new.
    pub fn insert(&mut self, path: &str) -> bool {
        match self
            .paths
            .binary_search_by(|probe| probe.as_str().cmp(path))
        {
            Ok(_) => false,
            Err(index) => {
                self.paths.insert(index, path.to_string());
                self.fuzzy = OnceLock::new();
                true
            }
        }
    }

    /// Remove one path; returns `true` when it was present.
    pub fn remove(&mut self, path: &str) -> bool {
        match self
            .paths
            .binary_search_by(|probe| probe.as_str().cmp(path))
        {
            Ok(index) => {
                self.paths.remove(index);
                self.fuzzy = OnceLock::new();
                true
            }
            Err(_) => false,
        }
    }

    /// Build (or return the already-built) fuzzy prefilter and its statistics.
    ///
    /// The prefilter is a lazy sidecar derived from the sorted paths: lowercased/separator-
    /// folded character masks, 64 compact character postings, and the last two non-quoted
    /// segments per path grouped by normalized segment length for the bounded edit-distance pass.
    pub fn prepare_fuzzy(&self) -> FuzzyIndexStats {
        self.fuzzy_index().stats()
    }

    /// The lazily built fuzzy prefilter sidecar.
    pub(crate) fn fuzzy_index(&self) -> &FuzzyIndex {
        self.fuzzy
            .get_or_init(|| Arc::new(build_fuzzy_index(&self.paths)))
            .as_ref()
    }

    /// Number of paths.
    pub fn len(&self) -> usize {
        self.paths.len()
    }

    /// Whether the dictionary is empty.
    pub fn is_empty(&self) -> bool {
        self.paths.is_empty()
    }

    /// Whether `path` is in the dictionary (binary search).
    pub fn contains(&self, path: &str) -> bool {
        self.paths
            .binary_search_by(|probe| probe.as_str().cmp(path))
            .is_ok()
    }

    /// All paths starting with `prefix`, as a contiguous slice found by binary search.
    pub fn prefix(&self, prefix: &str) -> &[String] {
        let (start, end) = self.prefix_range(prefix);
        &self.paths[start..end]
    }

    /// The half-open index range of entries starting with `prefix` (sorted binary search).
    pub(crate) fn prefix_range(&self, prefix: &str) -> (usize, usize) {
        let start = self.paths.partition_point(|path| path.as_str() < prefix);
        if start == self.paths.len() || !self.paths[start].starts_with(prefix) {
            return (start, start);
        }
        let tail = &self.paths[start..];
        let count = tail.partition_point(|path| path.starts_with(prefix));
        (start, start + count)
    }

    /// The sorted paths as a slice.
    pub fn as_slice(&self) -> &[String] {
        &self.paths
    }

    /// Write the dictionary to `path`: newline-delimited, sorted, trailing newline, atomic
    /// temp-file-then-rename, temp file mode 0600 (Unix).
    pub fn write(&self, path: &Path) -> Result<(), CodexError> {
        if self
            .paths
            .iter()
            .any(|entry| entry.contains('\n') || entry.contains('\r'))
        {
            return Err(error(
                ErrorCode::Validation,
                "path dictionary entries cannot contain newlines",
            ));
        }
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent).map_err(|err| {
                error(
                    ErrorCode::DirNotWritable,
                    format!("cannot create `{}`: {err}", parent.display()),
                )
            })?;
        }
        let temp = temp_path_for(path);
        let open = open_temp(&temp);
        let mut file = match open {
            Ok(file) => file,
            Err(err) => {
                return Err(error(
                    ErrorCode::NotWritable,
                    format!(
                        "cannot create the temporary dictionary `{}`: {err}",
                        temp.display()
                    ),
                ));
            }
        };
        let written = (|| -> std::io::Result<()> {
            for entry in &self.paths {
                file.write_all(entry.as_bytes())?;
                file.write_all(b"\n")?;
            }
            file.sync_all()
        })();
        if let Err(err) = written {
            let _ = fs::remove_file(&temp);
            return Err(error(
                ErrorCode::NotWritable,
                format!(
                    "cannot write the temporary dictionary `{}`: {err}",
                    temp.display()
                ),
            ));
        }
        drop(file);
        if let Err(err) = fs::rename(&temp, path) {
            let _ = fs::remove_file(&temp);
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

    /// Read a dictionary file written by [`PathDictionary::write`]. The file must be strictly
    /// sorted (no duplicates, no blank lines); an unsorted file is an error carrying
    /// [`UNSORTED_ERROR_CODE`], never silently sorted.
    pub fn read(path: &Path) -> Result<Self, CodexError> {
        let text = fs::read_to_string(path).map_err(|err| match err.kind() {
            std::io::ErrorKind::NotFound => CodexError::NotFound {
                path: path.display().to_string(),
                candidates: Vec::new(),
            },
            _ => error(
                ErrorCode::Unavailable,
                format!("cannot read path dictionary `{}`: {err}", path.display()),
            ),
        })?;
        let mut paths = Vec::new();
        let mut previous: Option<&str> = None;
        for (index, line) in text.lines().enumerate() {
            if line.is_empty() {
                return Err(error(
                    UNSORTED_ERROR_CODE,
                    format!(
                        "path dictionary `{}` has a blank line at line {}",
                        path.display(),
                        index + 1
                    ),
                ));
            }
            if let Some(previous) = previous
                && previous >= line
            {
                return Err(error(
                    UNSORTED_ERROR_CODE,
                    format!(
                        "path dictionary `{}` is not strictly sorted at line {}: `{}` follows `{}`",
                        path.display(),
                        index + 1,
                        line,
                        previous
                    ),
                ));
            }
            paths.push(line.to_string());
            previous = Some(line);
        }
        Ok(Self {
            paths,
            fuzzy: OnceLock::new(),
        })
    }
}

fn error(code: ErrorCode, message: impl Into<String>) -> CodexError {
    CodexError::Coded(ErrorPayload::new(code, message))
}

fn open_temp(path: &Path) -> std::io::Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)
}

fn temp_path_for(path: &Path) -> PathBuf {
    let name = match path.file_name() {
        Some(name) => name.to_string_lossy().into_owned(),
        None => "paths.dict".to_string(),
    };
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos());
    let count = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    path.with_file_name(format!(
        ".{name}.tmp.{}.{nanos}.{count}",
        std::process::id()
    ))
}
