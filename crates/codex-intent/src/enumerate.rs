//! Enumeration (§15.3): the nouns become a query over the filesystem — metadata only, never
//! file contents — with the count, bytes, a sample and the provenance signals that matched.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::model::{ObjectType, ObjectsQuery, date_of, expand};

/// One enumerated file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnumeratedItem {
    /// Absolute path.
    pub path: String,
    /// File name.
    pub name: String,
    /// Size in bytes.
    pub size: u64,
    /// Modification time (unix seconds).
    pub mtime: u64,
    /// The date of record for grouping (`YYYY-MM-DD`, UTC from mtime).
    pub date: String,
    /// The provenance signals that matched (`downloads-dir`, `mtime-window`, `type-image`).
    pub signals: Vec<String>,
}

/// One enumerated item set: what the plan rests on and what the dry-run names.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemSet {
    /// The selector as printed (`recent(7d)+downloaded+image`).
    pub selector: String,
    /// The root that was walked.
    pub root: String,
    /// The matched items.
    pub items: Vec<EnumeratedItem>,
    /// The count.
    pub count: usize,
    /// Total bytes.
    pub bytes: u64,
    /// A sample (first five paths).
    pub sample: Vec<String>,
    /// The provenance signals observed across the set.
    pub provenance: Vec<String>,
}

impl ItemSet {
    /// The one-line evidence summary the dry-run and the agent surface print.
    pub fn summary(&self) -> String {
        format!(
            "{} ({}) in {} — newest {}",
            plural(self.count, "file"),
            human_bytes(self.bytes),
            self.root,
            self.items
                .iter()
                .map(|item| item.mtime)
                .max()
                .map(date_of)
                .unwrap_or_else(|| "none".to_string())
        )
    }
}

/// `n item(s)`.
pub fn plural(count: usize, noun: &str) -> String {
    if count == 1 {
        format!("1 {noun}")
    } else {
        format!("{count} {noun}s")
    }
}

/// Human bytes (`3.2 GB`, `512 B`).
pub fn human_bytes(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

/// Now, in unix seconds.
pub fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// The provenance of an item: which weak signal matched (§15.3).
fn provenance_of(path: &Path, downloads: &[PathBuf], query: &ObjectsQuery) -> Vec<String> {
    let mut signals = Vec::new();
    if query.downloaded {
        let parent = path.parent().unwrap_or_else(|| Path::new(""));
        if downloads
            .iter()
            .any(|dir| parent == dir || path.starts_with(dir))
        {
            signals.push("downloads-dir".to_string());
        }
    }
    if query.recent_days.is_some() {
        signals.push("mtime-window".to_string());
    }
    if query.object_type != ObjectType::Any {
        signals.push(format!("type-{}", query.object_type.name()));
    }
    signals
}

/// Enumerate the objects an `ObjectsQuery` names.
///
/// The walk is bounded (depth 4, 5000 entries) and reads metadata only.
pub fn enumerate(query: &ObjectsQuery, home: &Path, now: u64) -> ItemSet {
    let root = match &query.root {
        Some(root) => PathBuf::from(expand(root, home)),
        None if query.downloaded => home.join("Downloads"),
        None => home.to_path_buf(),
    };
    let downloads = vec![home.join("Downloads")];
    let window = query
        .recent_days
        .map(|days| now.saturating_sub(u64::from(days) * 86_400));
    let mut items = Vec::new();
    let mut visited = 0usize;
    walk(&root, 4, &mut visited, &mut |path| {
        let Ok(metadata) = std::fs::metadata(path) else {
            return;
        };
        if !metadata.is_file() {
            return;
        }
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        if !query.object_type.matches(&name) {
            return;
        }
        let mtime = metadata
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        if let Some(window) = window
            && mtime < window
        {
            return;
        }
        let signals = provenance_of(path, &downloads, query);
        if query.downloaded && !signals.iter().any(|s| s == "downloads-dir") {
            return;
        }
        items.push(EnumeratedItem {
            path: path.to_string_lossy().to_string(),
            name,
            size: metadata.len(),
            mtime,
            date: date_of(mtime),
            signals,
        });
    });
    items.sort_by(|a, b| a.path.cmp(&b.path));
    let bytes = items.iter().map(|item| item.size).sum();
    let sample: Vec<String> = items.iter().take(5).map(|item| item.path.clone()).collect();
    let mut provenance: Vec<String> = Vec::new();
    for item in &items {
        for signal in &item.signals {
            if !provenance.contains(signal) {
                provenance.push(signal.clone());
            }
        }
    }
    provenance.sort();
    let selector = selector_label(query);
    ItemSet {
        selector,
        root: root.to_string_lossy().to_string(),
        count: items.len(),
        bytes,
        sample,
        provenance,
        items,
    }
}

/// The selector label as printed (`recent(7d)+downloaded+image`).
pub fn selector_label(query: &ObjectsQuery) -> String {
    let mut parts = Vec::new();
    if let Some(days) = query.recent_days {
        parts.push(format!("recent({days}d)"));
    }
    if query.downloaded {
        parts.push("downloaded".to_string());
    }
    if query.object_type != ObjectType::Any {
        parts.push(query.object_type.name().to_string());
    }
    if parts.is_empty() {
        "any".to_string()
    } else {
        parts.join("+")
    }
}

/// A bounded recursive walk (depth `max_depth`, at most 5000 entries visited).
fn walk(dir: &Path, max_depth: usize, visited: &mut usize, on_file: &mut impl FnMut(&Path)) {
    if max_depth == 0 || *visited >= 5000 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = Vec::new();
    for entry in entries.flatten() {
        *visited += 1;
        paths.push(entry.path());
        if *visited >= 5000 {
            break;
        }
    }
    paths.sort();
    for path in paths {
        if path.is_dir() {
            walk(&path, max_depth - 1, visited, on_file);
        } else {
            on_file(&path);
        }
    }
}

/// Count the files directly under `dir` (the engine's own diff baseline).
pub fn count_files(dir: &Path) -> i64 {
    std::fs::read_dir(dir)
        .map(|entries| entries.flatten().filter(|e| e.path().is_file()).count() as i64)
        .unwrap_or(0)
}
