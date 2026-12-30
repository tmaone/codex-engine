//! Index layout, `meta.json`, schema-version refusal and cache-root resolution (T122, §25.4,
//! M2-DoR D7).
//!
//! Cache-root resolution: `CODEX_CACHE_DIR` → `$XDG_CACHE_HOME/codex` → `~/.cache/codex`; the
//! index lives in the `index/` subdirectory (`meta.json`, `tantivy/`, `paths.dict`). Blue-green
//! builds use siblings `index.build-<pid>` and `index.old-<pid>` under the same cache root.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use codex_proto::{CodexError, ErrorCode, ErrorPayload};
use serde::{Deserialize, Serialize};

use crate::schema::{CHUNKER_VERSION, SCHEMA_VERSION};

/// Environment override for the codex cache root.
pub const CODEX_CACHE_DIR_ENV: &str = "CODEX_CACHE_DIR";

/// Environment variable holding the XDG cache home.
pub const XDG_CACHE_HOME_ENV: &str = "XDG_CACHE_HOME";

/// The index directory name under the cache root.
pub const INDEX_DIR_NAME: &str = "index";

/// The layout metadata file (`<index>/meta.json`).
pub const META_FILE_NAME: &str = "meta.json";

/// The tantivy index directory (`<index>/tantivy/`).
pub const TANTIVY_DIR_NAME: &str = "tantivy";

/// The sorted cell-path dictionary (`<index>/paths.dict`).
pub const DICT_FILE_NAME: &str = "paths.dict";

/// The M2 chunker version written to `meta.json` (same value as `schema::CHUNKER_VERSION`).
pub const M2_CHUNKER_VERSION: u32 = CHUNKER_VERSION;

/// The metadata written to `<index>/meta.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IndexMeta {
    /// The lexical schema version (`schema::SCHEMA_VERSION`).
    pub schema_version: u32,
    /// The chunker version (M2: `1`).
    pub chunker_version: u32,
    /// The semantic model descriptor; `null` in M2.
    pub embed_model: Option<EmbedModel>,
    /// Build time as UTC RFC 3339 (`YYYY-MM-DDTHH:MM:SSZ`).
    pub built_at: String,
    /// Counts recorded by the build.
    pub counts: IndexCounts,
    /// The tantivy crate version that wrote the index (`0.27.0`).
    pub tantivy_version: String,
}

/// A semantic embedding model descriptor (M3; `embed_model` is `null` in M2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EmbedModel {
    /// Model identifier.
    pub id: String,
    /// Embedding dimension.
    pub dim: usize,
    /// Quantisation name.
    pub quant: String,
}

/// The counts written in `meta.json` and returned by a build.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct IndexCounts {
    /// Number of indexed nodes/documents.
    pub nodes: usize,
    /// Number of secret nodes (their `value_text` is never indexed).
    pub secret_nodes: usize,
    /// Number of distinct domains (the first cell-path segment).
    pub domains: usize,
    /// Number of paths in `paths.dict`.
    pub dict_len: usize,
}

/// A resolved index layout: the codex cache root and its `index/` directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexLayout {
    cache_root: PathBuf,
    index_root: PathBuf,
}

impl IndexLayout {
    /// A layout whose cache root is `cache_root` (index at `<cache_root>/index`).
    pub fn at_cache_root<P: Into<PathBuf>>(cache_root: P) -> Self {
        let cache_root = cache_root.into();
        let index_root = cache_root.join(INDEX_DIR_NAME);
        Self {
            cache_root,
            index_root,
        }
    }

    /// Alias for [`IndexLayout::at_cache_root`].
    pub fn new<P: Into<PathBuf>>(cache_root: P) -> Self {
        Self::at_cache_root(cache_root)
    }

    /// A layout addressed by its `index/` directory; the cache root is its parent.
    pub fn at_index_root<P: Into<PathBuf>>(index_root: P) -> Self {
        let index_root = index_root.into();
        let cache_root = index_root
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."));
        Self {
            cache_root,
            index_root,
        }
    }

    /// Resolve the layout from the environment: `CODEX_CACHE_DIR` → `$XDG_CACHE_HOME/codex` →
    /// `~/.cache/codex`; `None` when none of them is set.
    pub fn from_env() -> Option<Self> {
        if let Some(value) = non_empty_env(CODEX_CACHE_DIR_ENV) {
            return Some(Self::at_cache_root(PathBuf::from(value)));
        }
        if let Some(value) = non_empty_env(XDG_CACHE_HOME_ENV) {
            return Some(Self::at_cache_root(PathBuf::from(value).join("codex")));
        }
        if let Some(home) = non_empty_env("HOME") {
            return Some(Self::at_cache_root(
                PathBuf::from(home).join(".cache").join("codex"),
            ));
        }
        None
    }

    /// Like [`IndexLayout::from_env`], but a missing environment is an error.
    pub fn require_from_env() -> Result<Self, CodexError> {
        Self::from_env().ok_or_else(|| {
            CodexError::Coded(ErrorPayload::new(
                ErrorCode::Validation,
                "cannot locate the codex cache directory (CODEX_CACHE_DIR, XDG_CACHE_HOME or HOME)",
            ))
        })
    }

    /// The codex cache root (`~/.cache/codex`, or the `CODEX_CACHE_DIR` override).
    pub fn cache_root(&self) -> &Path {
        &self.cache_root
    }

    /// The index directory (`<cache_root>/index`).
    pub fn index_root(&self) -> &Path {
        &self.index_root
    }

    /// Alias for [`IndexLayout::index_root`].
    pub fn root(&self) -> &Path {
        &self.index_root
    }

    /// `<index>/meta.json`.
    pub fn meta_path(&self) -> PathBuf {
        self.index_root.join(META_FILE_NAME)
    }

    /// `<index>/tantivy/`.
    pub fn tantivy_dir(&self) -> PathBuf {
        self.index_root.join(TANTIVY_DIR_NAME)
    }

    /// `<index>/paths.dict`.
    pub fn dict_path(&self) -> PathBuf {
        self.index_root.join(DICT_FILE_NAME)
    }

    /// The sibling build directory for `pid`: `<cache_root>/index.build-<pid>`.
    pub fn build_dir(&self, pid: u32) -> PathBuf {
        self.cache_root.join(format!("index.build-{pid}"))
    }

    /// The sibling old directory for `pid`: `<cache_root>/index.old-<pid>`.
    pub fn old_dir(&self, pid: u32) -> PathBuf {
        self.cache_root.join(format!("index.old-{pid}"))
    }

    /// Read `<index>/meta.json`. A missing index returns `E_NOT_FOUND` with a rebuild hint; a
    /// malformed file returns `E_VALIDATION`.
    pub fn read_meta(&self) -> Result<IndexMeta, CodexError> {
        let path = self.meta_path();
        if !path.is_file() {
            return Err(self.not_found());
        }
        let bytes = fs::read(&path)
            .map_err(|error| io_error("cannot read the index metadata", &path, &error))?;
        serde_json::from_slice::<IndexMeta>(&bytes).map_err(|error| {
            CodexError::Coded(
                ErrorPayload::new(
                    ErrorCode::Validation,
                    format!(
                        "cannot parse the index metadata `{}`: {error}",
                        path.display()
                    ),
                )
                .with_path(path.display().to_string()),
            )
        })
    }

    /// Check the schema version in `meta`: a mismatch is `E_INDEX_VERSION` naming both versions.
    pub fn check_schema(&self, meta: &IndexMeta) -> Result<(), CodexError> {
        if meta.schema_version == SCHEMA_VERSION {
            return Ok(());
        }
        Err(CodexError::Coded(
            ErrorPayload::new(
                ErrorCode::IndexVersion,
                format!(
                    "index schema version {} does not match this binary's schema version {}; \
                     rebuild the index",
                    meta.schema_version, SCHEMA_VERSION
                ),
            )
            .with_path(self.meta_path().display().to_string())
            .with_hint("run `codex index rebuild`"),
        ))
    }

    /// Read and schema-check `meta.json` in one step.
    pub fn load_meta_checked(&self) -> Result<IndexMeta, CodexError> {
        let meta = self.read_meta()?;
        self.check_schema(&meta)?;
        Ok(meta)
    }

    /// The `E_NOT_FOUND` error for an absent index, carrying the rebuild hint.
    pub fn not_found(&self) -> CodexError {
        CodexError::Coded(
            ErrorPayload::new(
                ErrorCode::NotFound,
                format!(
                    "no index at `{}`; run `codex index rebuild`",
                    self.index_root.display()
                ),
            )
            .with_path(self.index_root.display().to_string())
            .with_hint("run `codex index rebuild`"),
        )
    }
}

fn non_empty_env(name: &str) -> Option<std::ffi::OsString> {
    std::env::var_os(name).filter(|value| !value.is_empty())
}

/// Build an `E_UNAVAILABLE` error for an I/O failure at `path`.
pub(crate) fn io_error(action: &str, path: &Path, error: &std::io::Error) -> CodexError {
    CodexError::Coded(
        ErrorPayload::new(
            ErrorCode::Unavailable,
            format!("{action} `{}`: {error}", path.display()),
        )
        .with_path(path.display().to_string()),
    )
}

/// Create `path` and any missing ancestors with mode 0700 (Unix), preserving existing entries.
pub(crate) fn ensure_private_dir(path: &Path) -> std::io::Result<()> {
    let mut missing: Vec<PathBuf> = Vec::new();
    let mut current = Some(path);
    while let Some(dir) = current {
        if dir.as_os_str().is_empty() || dir.exists() {
            break;
        }
        missing.push(dir.to_path_buf());
        current = dir.parent();
    }
    missing.reverse();
    for dir in missing {
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            let mut builder = fs::DirBuilder::new();
            builder.mode(0o700).recursive(false);
            match builder.create(&dir) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error),
            }
        }
        #[cfg(not(unix))]
        {
            fs::create_dir(&dir)?;
        }
    }
    // Newly created directories get 0700; an existing writable directory is tightened to 0700,
    // while a read-only cache root is left alone so a build fails instead of silently relaxing it.
    #[cfg(unix)]
    if path.exists() {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(metadata) = fs::metadata(path) {
            let mode = metadata.permissions().mode();
            if mode & 0o200 != 0 && mode & 0o777 != 0o700 {
                let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o700));
            }
        }
    }
    Ok(())
}

/// Write `bytes` to `path` atomically (sibling temp file 0600, fsync, rename, parent sync).
pub(crate) fn write_private_file(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    ensure_private_dir(parent)?;
    let file_name = path
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| "file".to_string());
    let temp = parent.join(format!(".{file_name}.tmp-{}", std::process::id()));
    let write_result = (|| -> std::io::Result<()> {
        let mut options = fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&temp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        Ok(())
    })();
    if let Err(error) = write_result {
        let _ = fs::remove_file(&temp);
        return Err(error);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&temp, fs::Permissions::from_mode(0o600));
    }
    if let Err(error) = fs::rename(&temp, path) {
        let _ = fs::remove_file(&temp);
        return Err(error);
    }
    if let Some(parent) = path.parent()
        && let Ok(dir) = fs::File::open(parent)
    {
        let _ = dir.sync_all();
    }
    Ok(())
}

/// The current UTC timestamp in RFC 3339 form (`YYYY-MM-DDTHH:MM:SSZ`).
pub fn built_at_now() -> String {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0);
    format_utc_rfc3339(seconds)
}

fn format_utc_rfc3339(seconds: i64) -> String {
    let days = seconds.div_euclid(86_400);
    let secs_of_day = seconds.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let hour = secs_of_day / 3600;
    let minute = (secs_of_day % 3600) / 60;
    let second = secs_of_day % 60;
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

/// Howard Hinnant's civil-from-days conversion (proleptic Gregorian, days since 1970-01-01).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    (year, m as u32, d as u32)
}

/// The tantivy version string recorded in `meta.json` (`0.27.0`).
pub fn tantivy_version() -> String {
    let raw = tantivy::version_string();
    if let Some(rest) = raw.strip_prefix("tantivy v")
        && let Some(version) = rest.split(',').next()
    {
        let version = version.trim();
        if !version.is_empty() {
            return version.to_string();
        }
    }
    raw.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rfc3339_conversion_matches_known_times() {
        assert_eq!(format_utc_rfc3339(0), "1970-01-01T00:00:00Z");
        assert_eq!(format_utc_rfc3339(1_700_000_000), "2023-11-14T22:13:20Z");
        let now = built_at_now();
        assert!(now.ends_with('Z'));
        assert_eq!(now.len(), 20);
    }

    #[test]
    fn layout_paths_and_env_resolution() {
        let layout = IndexLayout::at_cache_root("/tmp/codex-cache");
        assert_eq!(layout.index_root(), Path::new("/tmp/codex-cache/index"));
        assert_eq!(
            layout.meta_path(),
            Path::new("/tmp/codex-cache/index/meta.json")
        );
        assert_eq!(
            layout.tantivy_dir(),
            Path::new("/tmp/codex-cache/index/tantivy")
        );
        assert_eq!(
            layout.dict_path(),
            Path::new("/tmp/codex-cache/index/paths.dict")
        );
        assert_eq!(
            layout.build_dir(42),
            Path::new("/tmp/codex-cache/index.build-42")
        );
        assert_eq!(
            layout.old_dir(42),
            Path::new("/tmp/codex-cache/index.old-42")
        );
        assert_eq!(
            layout.read_meta().err().map(|e| e.code()),
            Some(ErrorCode::NotFound)
        );
        assert_eq!(tantivy_version(), "0.27.0");
    }
}
