//! Bundles (§37.5, §37.6): a dataset/tree that reaches a remote node and runs there.
//!
//! A bundle is a small file tree (text files) with an entry script. `BUNDLE_PUT` stores it under
//! `<state>/net/bundles/<id>/`; `bundle <id> <entry>` in a dispatch runs the entry with `sh` inside
//! the bundle directory and returns the exit code and the captured output. The bundle travels to
//! the remote's CPU; nothing runs on the sender.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Value as JsonValue, json};

use crate::error::{NetError, Result};

/// A bundle: files (relative path → text) and an entry script.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bundle {
    /// The bundle id.
    pub id: String,
    /// The entry script name.
    pub entry: String,
    /// The files (relative path → text content).
    pub files: BTreeMap<String, String>,
}

impl Bundle {
    /// Read a directory into a bundle (UTF-8 text files only; ignored: binary files).
    pub fn from_dir(id: &str, dir: &Path, entry: &str) -> Result<Self> {
        let mut files = BTreeMap::new();
        let mut stack = vec![dir.to_path_buf()];
        while let Some(current) = stack.pop() {
            let reader =
                std::fs::read_dir(&current).map_err(|error| NetError::State(error.to_string()))?;
            for item in reader.flatten() {
                let path = item.path();
                let relative = path
                    .strip_prefix(dir)
                    .map(|p| p.to_string_lossy().replace('\\', "/"))
                    .unwrap_or_default();
                if relative.is_empty() {
                    continue;
                }
                if path.is_dir() {
                    stack.push(path);
                    continue;
                }
                if let Ok(text) = std::fs::read_to_string(&path) {
                    files.insert(relative, text);
                }
            }
        }
        if !files.contains_key(entry) {
            return Err(NetError::State(format!(
                "the bundle has no entry script `{entry}`"
            )));
        }
        Ok(Self {
            id: id.to_string(),
            entry: entry.to_string(),
            files,
        })
    }

    /// The DRISL value / JSON shape.
    pub fn to_json(&self) -> JsonValue {
        json!({"id": self.id, "entry": self.entry, "files": self.files})
    }

    /// Parse from JSON.
    pub fn from_json(value: &JsonValue) -> Result<Self> {
        let mut files = BTreeMap::new();
        if let Some(map) = value["files"].as_object() {
            for (path, content) in map {
                files.insert(path.clone(), content.as_str().unwrap_or("").to_string());
            }
        }
        Ok(Self {
            id: value["id"].as_str().unwrap_or("").to_string(),
            entry: value["entry"].as_str().unwrap_or("").to_string(),
            files,
        })
    }
}

/// The bundles directory.
pub fn bundles_dir(state_dir: &Path) -> PathBuf {
    state_dir.join("net").join("bundles")
}

/// Store a bundle on disk.
pub fn store(state_dir: &Path, bundle: &Bundle) -> Result<PathBuf> {
    if bundle.id.is_empty()
        || bundle
            .id
            .chars()
            .any(|c| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))
    {
        return Err(NetError::Validation(format!(
            "bundle id `{}` is not alphanumeric with - _",
            bundle.id
        )));
    }
    let dir = bundles_dir(state_dir).join(&bundle.id);
    std::fs::create_dir_all(&dir).map_err(|error| NetError::State(error.to_string()))?;
    for (path, content) in &bundle.files {
        let relative = Path::new(path);
        if relative.is_absolute() || path.contains("..") {
            return Err(NetError::Validation(format!(
                "bundle path `{path}` escapes the bundle"
            )));
        }
        let target = dir.join(relative);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(|error| NetError::State(error.to_string()))?;
        }
        std::fs::write(&target, content).map_err(|error| NetError::State(error.to_string()))?;
    }
    std::fs::write(dir.join(".bundle.json"), bundle.to_json().to_string())
        .map_err(|error| NetError::State(error.to_string()))?;
    Ok(dir)
}

/// Load a bundle from disk.
pub fn load(state_dir: &Path, id: &str) -> Result<Option<Bundle>> {
    let dir = bundles_dir(state_dir).join(id);
    let meta = dir.join(".bundle.json");
    if !meta.is_file() {
        return Ok(None);
    }
    let text =
        std::fs::read_to_string(&meta).map_err(|error| NetError::State(error.to_string()))?;
    let value: JsonValue =
        serde_json::from_str(&text).map_err(|error| NetError::State(error.to_string()))?;
    Bundle::from_json(&value).map(Some)
}

/// Run a bundle's entry script with `sh` inside the bundle directory: the output and exit code.
pub fn run(state_dir: &Path, id: &str, entry: &str) -> Result<JsonValue> {
    let dir = bundles_dir(state_dir).join(id);
    if !dir.is_dir() {
        return Err(NetError::NotFound(format!("no bundle `{id}`")));
    }
    let script = dir.join(entry);
    if !script.is_file() {
        return Err(NetError::NotFound(format!(
            "bundle `{id}` has no entry `{entry}`"
        )));
    }
    let output = std::process::Command::new("sh")
        .arg(entry)
        .current_dir(&dir)
        .output()
        .map_err(|error| NetError::Transport(format!("sh did not run: {error}")))?;
    Ok(json!({
        "bundle": id,
        "entry": entry,
        "exit": output.status.code().unwrap_or(-1),
        "stdout": String::from_utf8_lossy(&output.stdout).trim().to_string(),
        "stderr": String::from_utf8_lossy(&output.stderr).trim().to_string(),
    }))
}
