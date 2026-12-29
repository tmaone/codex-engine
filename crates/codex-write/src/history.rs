//! Per-cell history and `@prev` (§24.6): the per-file history log T105 writes, the snapshots and
//! the adapter, plus the in-memory ring (depth 8) the facet displays.
//!
//! `history(file, cell)` reads the whole log from disk (no fixed limit) newest first; every entry
//! carries the cell's value in the old snapshot (`prev`) and in the new snapshot (`value`), read by
//! parsing the snapshots with the file's adapter (`None` when the cell is absent or the snapshot
//! does not parse). Only entries that **touched** the cell (changed its value or created/removed
//! it) are returned. The ring cache keeps the newest [`RING_DEPTH`] entries per `(file, cell)`.

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};

use codex_proto::{CellPath, CodexError, DataValue, ErrorCode};

use crate::commit::{CommitOptions, lock_path};
use crate::gate::selector_for;
use crate::select::adapter_for;
use crate::{bytes_hex, error};

/// The in-memory ring depth for `@history` (spec §24.6).
pub const RING_DEPTH: usize = 8;

/// One commit that touched the cell: its log identity plus the cell's value before and after.
#[derive(Debug, Clone, PartialEq)]
pub struct HistoryEntry {
    /// The global epoch of the commit.
    pub epoch: u64,
    /// `blake3` of the bytes before the commit.
    pub old_hash: [u8; 32],
    /// `blake3` of the bytes after the commit.
    pub new_hash: [u8; 32],
    /// The op (`"set"`, `"append"`, `"remove"`, `"rollback"`).
    pub op: String,
    /// The agent that wrote the commit.
    pub agent: String,
    /// The commit timestamp (ms).
    pub ts: u64,
    /// The cell's value in the post-commit snapshot (`None` when absent or unparseable).
    pub value: Option<DataValue>,
    /// The cell's value in the pre-commit snapshot (`None` when absent or unparseable).
    pub prev: Option<DataValue>,
}

/// A raw commit-log line for a file (`state/history/<key>.jsonl`), without cell values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitLogEntry {
    /// The global epoch of the commit.
    pub epoch: u64,
    /// `blake3` of the bytes before the commit.
    pub old_hash: [u8; 32],
    /// `blake3` of the bytes after the commit.
    pub new_hash: [u8; 32],
    /// The op string written by the commit.
    pub op: String,
    /// The agent that wrote the commit.
    pub agent: String,
    /// The commit timestamp (ms).
    pub ts: u64,
}

type RingKey = (PathBuf, String);

static RING: LazyLock<Mutex<HashMap<RingKey, VecDeque<HistoryEntry>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// The commits recorded for `file` from the history log, newest first (empty when the file has no
/// history yet).
pub fn commits_for(file: &Path, opts: &CommitOptions) -> Result<Vec<CommitLogEntry>, CodexError> {
    let lock = lock_path(&opts.state, file)?;
    let key = lock
        .file_stem()
        .and_then(|stem| stem.to_str())
        .ok_or_else(|| error(ErrorCode::Validation, "cannot derive the history key"))?;
    let path = opts.state.history().join(format!("{key}.jsonl"));
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(err) => {
            return Err(error(
                ErrorCode::Validation,
                format!("cannot read the history log `{}`: {err}", path.display()),
            ));
        }
    };
    let mut entries = Vec::new();
    for (index, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        entries.push(parse_log_line(line).map_err(|reason| {
            error(
                ErrorCode::Validation,
                format!(
                    "corrupt history line {} in `{}`: {reason}",
                    index + 1,
                    path.display()
                ),
            )
        })?);
    }
    entries.reverse();
    Ok(entries)
}

fn parse_log_line(line: &str) -> Result<CommitLogEntry, String> {
    let value: serde_json::Value = serde_json::from_str(line).map_err(|err| err.to_string())?;
    let epoch = value
        .get("epoch")
        .and_then(|v| v.as_u64())
        .ok_or_else(|| "missing `epoch`".to_string())?;
    let old_hash = parse_hash_field(&value, "old_hash")?;
    let new_hash = parse_hash_field(&value, "new_hash")?;
    let op = value
        .get("op")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "missing `op`".to_string())?
        .to_string();
    let agent = value
        .get("agent")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "missing `agent`".to_string())?
        .to_string();
    let ts = value
        .get("ts")
        .and_then(|v| v.as_u64())
        .ok_or_else(|| "missing `ts`".to_string())?;
    Ok(CommitLogEntry {
        epoch,
        old_hash,
        new_hash,
        op,
        agent,
        ts,
    })
}

fn parse_hash_field(value: &serde_json::Value, field: &str) -> Result<[u8; 32], String> {
    let text = value
        .get(field)
        .and_then(|v| v.as_str())
        .ok_or_else(|| format!("missing `{field}`"))?;
    let bytes = hex_to_hash(text).ok_or_else(|| format!("`{field}` is not 64 hex digits"))?;
    Ok(bytes)
}

/// Decode 64 hex digits into a 32-byte hash.
pub(crate) fn hex_to_hash(text: &str) -> Option<[u8; 32]> {
    if text.len() != 64 {
        return None;
    }
    let mut out = [0u8; 32];
    let bytes = text.as_bytes();
    for index in 0..32 {
        let hi = hex_digit(bytes[index * 2])?;
        let lo = hex_digit(bytes[index * 2 + 1])?;
        out[index] = (hi << 4) | lo;
    }
    Some(out)
}

fn hex_digit(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

/// The commits that touched `cell` in `file`, newest first: every entry carries the cell's value
/// in the old (`prev`) and new (`value`) snapshot; entries that did not change the cell are
/// omitted. The newest [`RING_DEPTH`] entries are mirrored into the in-memory ring.
pub fn history(
    file: &Path,
    cell: &CellPath,
    opts: &CommitOptions,
) -> Result<Vec<HistoryEntry>, CodexError> {
    let log = commits_for(file, opts)?;
    if log.is_empty() {
        return Ok(Vec::new());
    }
    // The adapter: the extension decides; sniffing needs bytes (use the newest snapshot or disk).
    let probe = opts
        .state
        .snapshot(&bytes_hex(&log[0].new_hash))
        .or_else(|| std::fs::read(file).ok())
        .unwrap_or_default();
    let adapter = adapter_for(file, &probe)?;
    let selector = selector_for(cell)?;
    let mut entries = Vec::new();
    for entry in log {
        let prev = read_cell_value(&opts.state, &entry.old_hash, adapter, &selector);
        let value = read_cell_value(&opts.state, &entry.new_hash, adapter, &selector);
        if prev == value {
            continue;
        }
        entries.push(HistoryEntry {
            epoch: entry.epoch,
            old_hash: entry.old_hash,
            new_hash: entry.new_hash,
            op: entry.op,
            agent: entry.agent,
            ts: entry.ts,
            value,
            prev,
        });
    }
    remember_in_ring(file, cell, &entries);
    Ok(entries)
}

fn read_cell_value(
    state: &crate::StateDir,
    hash: &[u8; 32],
    adapter: &dyn codex_formats::Adapter,
    selector: &str,
) -> Option<DataValue> {
    let bytes = state.snapshot(&bytes_hex(hash))?;
    let doc = adapter.parse(&bytes).ok()?;
    doc.value_at_selector(selector).ok().cloned()
}

fn ring_key(file: &Path, cell: &CellPath) -> RingKey {
    let canonical = std::fs::canonicalize(file).unwrap_or_else(|_| file.to_path_buf());
    (canonical, cell.to_string())
}

fn remember_in_ring(file: &Path, cell: &CellPath, entries: &[HistoryEntry]) {
    let key = ring_key(file, cell);
    let mut ring = RING.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let slot = ring.entry(key).or_default();
    // Newest entries first: rebuild from the fresh read (the newest RING_DEPTH only).
    let fresh: VecDeque<HistoryEntry> = entries.iter().take(RING_DEPTH).cloned().collect();
    *slot = fresh;
}

/// The in-memory ring for `(file, cell)`: at most [`RING_DEPTH`] newest entries, newest first.
/// Empty until [`history`] has been read for that cell in this process.
pub fn ring_history(file: &Path, cell: &CellPath) -> Vec<HistoryEntry> {
    let key = ring_key(file, cell);
    let ring = RING.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    ring.get(&key)
        .map(|entries| entries.iter().cloned().collect())
        .unwrap_or_default()
}

/// `@prev`: the value the cell had `steps` commits back (steps ≥ 1; `steps = 1` is the value
/// before the most recent commit that touched it). `Ok(None)` when there is no such history.
pub fn prev(
    file: &Path,
    cell: &CellPath,
    steps: u32,
    opts: &CommitOptions,
) -> Result<Option<DataValue>, CodexError> {
    let entries = history(file, cell, opts)?;
    let steps = steps.max(1) as usize;
    Ok(entries.get(steps - 1).and_then(|entry| entry.prev.clone()))
}

/// The snapshots (hashes) present for a file's history, newest first, formatted for an error
/// hint: `epoch N: old <16> new <16>` lines.
pub(crate) fn snapshot_listing(file: &Path, opts: &CommitOptions) -> Result<String, CodexError> {
    let log = commits_for(file, opts)?;
    if log.is_empty() {
        return Ok(format!("no history for `{}`", file.display()));
    }
    let mut lines = Vec::new();
    for entry in log.iter().take(8) {
        lines.push(format!(
            "epoch {}: old {} new {}",
            entry.epoch,
            &bytes_hex(&entry.old_hash)[..16],
            &bytes_hex(&entry.new_hash)[..16]
        ));
    }
    Ok(format!(
        "snapshots in the history of `{}`: {}",
        file.display(),
        lines.join("; ")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_round_trip() {
        let hash = [0xab_u8; 32];
        assert_eq!(hex_to_hash(&bytes_hex(&hash)), Some(hash));
        assert_eq!(hex_to_hash("abc"), None);
        assert_eq!(hex_to_hash(&"z".repeat(64)), None);
    }
}
