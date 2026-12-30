//! Small graph-demo node sources (T121): environment variables, binaries and a shallow
//! filesystem root. These stand in for the M2 graph plumbing; the real mounted graph domains
//! replace them later without changing the index node shape.

use std::fs;
use std::path::{Path, PathBuf};

use codex_proto::DataValue;
use codex_redact::{REDACTED, SecretScrubber};

use crate::config_source::format_segment;
use crate::node::{
    IndexNode, NodeSource, SECRET_PREVIEW, SOURCE_BIN, SOURCE_ENV, SOURCE_FS, cap_preview,
};
use crate::value_util::{infer_value_type, ownership_tier, render_value, text_for, value_hash};

/// The maximum number of immediate children `FsRootSource` returns (depth 1, demo source).
pub const FS_ROOT_MAX_ENTRIES: usize = 200;

/// The environment source: `env.<KEY>` nodes, tier 2, kind `env`, ops `["set"]`.
#[derive(Debug, Clone, Default)]
pub struct EnvSource {
    entries: Vec<(String, String)>,
}

impl EnvSource {
    /// Build from explicit `(KEY, VALUE)` pairs (sorted by cell path in `nodes`).
    pub fn from_map(pairs: &[(String, String)]) -> Self {
        Self {
            entries: pairs.to_vec(),
        }
    }

    /// Build from the current process environment (sorted by key).
    pub fn from_current_env() -> Self {
        let entries: Vec<(String, String)> = std::env::vars()
            .filter(|(key, _)| !codex_proto::is_runtime_env_key(key))
            .collect();
        Self { entries }
    }
}

impl NodeSource for EnvSource {
    fn nodes(&self) -> Vec<IndexNode> {
        let scrubber = SecretScrubber::default();
        let mut nodes: Vec<IndexNode> = self
            .entries
            .iter()
            .map(|(key, value)| env_node(&scrubber, key, value))
            .collect();
        nodes.sort_by(|a, b| a.cell_path.cmp(&b.cell_path));
        nodes
    }
}

fn env_node(scrubber: &SecretScrubber, key: &str, value: &str) -> IndexNode {
    let path_like = crate::value_util::key_is_path_like(key);
    let data_value = if path_like {
        let items: Vec<DataValue> = value
            .split(':')
            .filter(|part| !part.is_empty())
            .map(|part| DataValue::Str(part.to_string()))
            .collect();
        DataValue::List(items)
    } else {
        DataValue::Str(value.to_string())
    };
    let value_type = infer_value_type(key, &data_value);
    let raw = render_value(&data_value);
    let scrub_outcome = scrubber.scrub(&raw);
    let whole_secret = scrub_outcome.found && scrub_outcome.text.trim() == REDACTED;
    let secret = scrubber.is_secret_key(key) || whole_secret;
    let preview = if secret {
        SECRET_PREVIEW.to_string()
    } else {
        cap_preview(&scrub_outcome.text)
    };
    let value_text = text_for(&scrub_outcome.text, secret, false, false);
    let desc = match &data_value {
        DataValue::List(items) => format!(
            "environment variable {key}; {} {}",
            items.len(),
            if path_like { "paths" } else { "entries" }
        ),
        _ => format!("environment variable {key}"),
    };
    IndexNode::generated(
        format!("env.{}", format_segment(key)),
        2,
        "env",
        preview,
        value_type,
        SOURCE_ENV.to_string(),
        value_hash(&data_value),
        desc,
        vec!["set".to_string()],
        secret,
        value_text,
    )
}

/// The binary source: `bin.<name>` nodes, tier 0, kind `binary`, ops `[]`.
#[derive(Debug, Clone, Default)]
pub struct BinSource {
    entries: Vec<(String, Option<String>)>,
}

impl BinSource {
    /// Build from binary names; no version is known (`value_preview` is empty).
    pub fn new<I, S>(names: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        Self {
            entries: names
                .into_iter()
                .map(|name| (name.as_ref().to_string(), None))
                .collect(),
        }
    }

    /// Alias for [`BinSource::new`].
    pub fn from_names<I, S>(names: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        Self::new(names)
    }

    /// Build with known version strings (`value_preview` = the version when present).
    pub fn with_versions<I, S>(entries: I) -> Self
    where
        I: IntoIterator<Item = (S, Option<String>)>,
        S: AsRef<str>,
    {
        Self {
            entries: entries
                .into_iter()
                .map(|(name, version)| (name.as_ref().to_string(), version))
                .collect(),
        }
    }

    /// Alias for [`BinSource::with_versions`].
    pub fn from_versions<I, S>(entries: I) -> Self
    where
        I: IntoIterator<Item = (S, Option<String>)>,
        S: AsRef<str>,
    {
        Self::with_versions(entries)
    }
}

impl NodeSource for BinSource {
    fn nodes(&self) -> Vec<IndexNode> {
        let scrubber = SecretScrubber::default();
        let mut nodes: Vec<IndexNode> = self
            .entries
            .iter()
            .map(|(name, version)| bin_node(&scrubber, name, version.as_deref()))
            .collect();
        nodes.sort_by(|a, b| a.cell_path.cmp(&b.cell_path));
        nodes
    }
}

fn bin_node(scrubber: &SecretScrubber, name: &str, version: Option<&str>) -> IndexNode {
    let version_text = version.unwrap_or("").trim();
    let raw_preview = if version_text.is_empty() {
        String::new()
    } else {
        scrubber.scrub(version_text).text
    };
    let value_text_raw = scrubber.scrub(name).text;
    let secret = scrubber.contains_secret(&value_text_raw);
    let preview = if secret {
        SECRET_PREVIEW.to_string()
    } else {
        cap_preview(&raw_preview)
    };
    let value_text = text_for(&value_text_raw, secret, false, false);
    let desc = if version_text.is_empty() {
        format!("binary {name}")
    } else {
        format!("binary {name}; version {version_text}")
    };
    IndexNode::generated(
        format!("bin.{}", format_segment(name)),
        0,
        "binary",
        preview,
        "Path".to_string(),
        SOURCE_BIN.to_string(),
        value_hash(&DataValue::Str(name.to_string())),
        desc,
        Vec::new(),
        secret,
        value_text,
    )
}

/// A bounded, shallow filesystem source: immediate children of one root directory only
/// (depth 1, at most [`FS_ROOT_MAX_ENTRIES`] entries, sorted by path). A demo source for M2.
#[derive(Debug, Clone)]
pub struct FsRootSource {
    root: PathBuf,
}

impl FsRootSource {
    /// Build a source rooted at `root`; scanning happens when `nodes` is called.
    pub fn new<P: Into<PathBuf>>(root: P) -> Self {
        Self { root: root.into() }
    }

    /// Alias for [`FsRootSource::new`].
    pub fn from_root<P: Into<PathBuf>>(root: P) -> Self {
        Self::new(root)
    }

    /// The root directory.
    pub fn root(&self) -> &Path {
        &self.root
    }
}

impl NodeSource for FsRootSource {
    fn nodes(&self) -> Vec<IndexNode> {
        let scrubber = SecretScrubber::default();
        let entries = match fs::read_dir(&self.root) {
            Ok(entries) => entries,
            Err(_) => return Vec::new(),
        };
        let mut paths: Vec<PathBuf> = entries
            .filter_map(|entry| entry.ok().map(|e| e.path()))
            .collect();
        paths.sort();
        paths.truncate(FS_ROOT_MAX_ENTRIES);
        let mut nodes = Vec::new();
        for path in paths {
            let metadata = match fs::metadata(&path) {
                Ok(metadata) => metadata,
                Err(_) => continue,
            };
            let is_dir = metadata.is_dir();
            let name = path
                .file_name()
                .map(|name| name.to_string_lossy().to_string())
                .unwrap_or_default();
            let size = metadata.len();
            let kind = if is_dir { "directory" } else { "file" };
            let value_type = if is_dir { "Directory" } else { "File" }.to_string();
            let raw_preview = if is_dir {
                format!("{name}; directory")
            } else {
                format!("{name}; file; {size} B")
            };
            let raw_text = format!("{name} {kind} {size}");
            let secret = scrubber.is_secret_path(&path).is_some();
            let preview = if secret {
                SECRET_PREVIEW.to_string()
            } else {
                cap_preview(&scrubber.scrub(&raw_preview).text)
            };
            let value_text = text_for(&scrubber.scrub(&raw_text).text, secret, false, false);
            let desc = if is_dir {
                format!("directory entry {name}; directory")
            } else {
                format!("directory entry {name}; file; {size} bytes")
            };
            let child_text = path.to_string_lossy().to_string();
            let cell_path = format!(
                "fs.\"{}\"",
                child_text.replace('\\', "\\\\").replace('"', "\\\"")
            );
            let value_bytes = format!("{kind}:{size}");
            nodes.push(IndexNode::generated(
                cell_path,
                ownership_tier(&path),
                kind,
                preview,
                value_type,
                SOURCE_FS.to_string(),
                value_hash(&DataValue::Str(value_bytes)),
                desc,
                Vec::new(),
                secret,
                value_text,
            ));
        }
        nodes.sort_by(|a, b| a.cell_path.cmp(&b.cell_path));
        nodes
    }
}
