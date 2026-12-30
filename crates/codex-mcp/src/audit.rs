//! Append-only, hash-chained audit log (§19.6): JSONL at `<state>/audit.jsonl`, rotation at
//! 16 MiB keeping five files, BLAKE3 chain over canonical JSON of each record without
//! `prev_hash`.

use std::fs;
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use codex_proto::{CodexError, ErrorCode, ErrorPayload};
use codex_write::StateDir;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// The active audit file name.
pub const AUDIT_FILE: &str = "audit.jsonl";
/// Sidecar holding the hash of the active file's last line (tamper anchor).
const AUDIT_HEAD_FILE: &str = "audit.head";
/// Rotate the active audit file when it reaches 16 MiB.
pub const AUDIT_ROTATE_BYTES: u64 = 16 * 1024 * 1024;
/// Number of rotated audit files kept (`audit.jsonl.1` … `.5`).
pub const AUDIT_KEEP: usize = 5;

/// Serializes appends within one bridge process so concurrent tool calls cannot interleave lines
/// or compute the same `prev_hash`.
static AUDIT_LOCK: Mutex<()> = Mutex::new(());

/// One audit record (one line in `audit.jsonl`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditRecord {
    /// RFC 3339 UTC timestamp (second precision).
    pub ts: String,
    /// Agent id or `"unknown"`.
    pub agent: String,
    /// Tool name.
    pub op: String,
    /// Target path argument, when applicable.
    pub path: Option<String>,
    /// Base hash before a mutation, when applicable.
    pub base_hash: Option<String>,
    /// New hash after a mutation, when applicable.
    pub new_hash: Option<String>,
    /// `ok`, `error` or `dry_run`.
    pub result: String,
    /// Error code when `result` is `error`.
    pub code: Option<String>,
    /// Duration in milliseconds.
    pub duration_ms: u64,
    /// Non-fatal warnings.
    pub warnings: Vec<String>,
    /// BLAKE3 hex of the previous line's canonical payload, or null for the first line.
    pub prev_hash: Option<String>,
}

/// One stored audit line with its origin.
#[derive(Debug, Clone)]
pub struct AuditLine {
    /// File name (without directory).
    pub file: String,
    /// 1-based line number within the file.
    pub line: usize,
    /// The raw JSON line as stored.
    pub raw: String,
    /// The parsed record.
    pub record: AuditRecord,
}

/// The first broken chain position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditBreak {
    /// File name.
    pub file: String,
    /// 1-based line number.
    pub line: usize,
    /// What failed.
    pub message: String,
}

/// Result of `--verify`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditVerify {
    /// True when every file's chain is intact.
    pub ok: bool,
    /// The first broken line, if any.
    pub broken: Option<AuditBreak>,
    /// Number of records checked.
    pub lines: usize,
}

/// The audit state directory (created lazily on write).
pub(crate) fn state_dir(state_root: &Path) -> Result<StateDir, CodexError> {
    StateDir::at(state_root).map_err(|error| {
        CodexError::Coded(ErrorPayload::new(
            ErrorCode::Unavailable,
            format!(
                "cannot open state directory `{}`: {error}",
                state_root.display()
            ),
        ))
    })
}

/// Canonical JSON: compact, object keys sorted recursively.
pub fn canonical_json(value: &Value) -> String {
    match value {
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            let mut out = String::from("{");
            for (index, key) in keys.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                out.push_str(&serde_json::to_string(key).unwrap_or_else(|_| "\"\"".to_string()));
                out.push(':');
                out.push_str(&canonical_json(&map[*key]));
            }
            out.push('}');
            out
        }
        Value::Array(items) => {
            let mut out = String::from("[");
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                out.push_str(&canonical_json(item));
            }
            out.push(']');
            out
        }
        other => serde_json::to_string(other).unwrap_or_else(|_| "null".to_string()),
    }
}

/// The payload hashed for the chain: the record without `prev_hash`.
pub(crate) fn record_payload(record: &AuditRecord) -> Value {
    let mut map = Map::new();
    map.insert("ts".to_string(), Value::String(record.ts.clone()));
    map.insert("agent".to_string(), Value::String(record.agent.clone()));
    map.insert("op".to_string(), Value::String(record.op.clone()));
    map.insert(
        "path".to_string(),
        record
            .path
            .clone()
            .map(Value::String)
            .unwrap_or(Value::Null),
    );
    map.insert(
        "base_hash".to_string(),
        record
            .base_hash
            .clone()
            .map(Value::String)
            .unwrap_or(Value::Null),
    );
    map.insert(
        "new_hash".to_string(),
        record
            .new_hash
            .clone()
            .map(Value::String)
            .unwrap_or(Value::Null),
    );
    map.insert("result".to_string(), Value::String(record.result.clone()));
    map.insert(
        "code".to_string(),
        record
            .code
            .clone()
            .map(Value::String)
            .unwrap_or(Value::Null),
    );
    map.insert("duration_ms".to_string(), Value::from(record.duration_ms));
    map.insert(
        "warnings".to_string(),
        Value::Array(record.warnings.iter().cloned().map(Value::String).collect()),
    );
    Value::Object(map)
}

/// The BLAKE3 hex hash of a record's canonical payload (without `prev_hash`).
pub fn record_hash(record: &AuditRecord) -> String {
    let payload = record_payload(record);
    let canonical = canonical_json(&payload);
    blake3::hash(canonical.as_bytes()).to_hex().to_string()
}

/// Append one record to `<state_root>/audit.jsonl`, computing `prev_hash` from the last line.
pub fn append_record(
    state_root: &Path,
    mut record: AuditRecord,
) -> Result<AuditRecord, CodexError> {
    let _guard = AUDIT_LOCK
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    let dir = state_dir(state_root)?;
    let root = dir.root();
    let active = root.join(AUDIT_FILE);
    ensure_file_mode(&active)?;
    rotate_if_needed(root, &active)?;
    record.prev_hash = previous_hash(&active)?;
    let line = serde_json::to_string(&record).map_err(|error| {
        CodexError::Coded(ErrorPayload::new(
            ErrorCode::Unavailable,
            format!("cannot serialize audit record: {error}"),
        ))
    })?;
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .open(&active)
        .map_err(|error| io_error(&active, &error))?;
    let mut bytes = line.into_bytes();
    bytes.push(b'\n');
    file.write_all(&bytes)
        .map_err(|error| io_error(&active, &error))?;
    let _ = fs::set_permissions(&active, fs::Permissions::from_mode(0o600));
    let head = root.join(AUDIT_HEAD_FILE);
    fs::write(&head, format!("{}\n", record_hash(&record)))
        .map_err(|error| io_error(&head, &error))?;
    let _ = fs::set_permissions(&head, fs::Permissions::from_mode(0o600));
    Ok(record)
}

/// Build and append a record with the current timestamp and null base/new hashes.
#[allow(clippy::too_many_arguments)]
pub fn append_call(
    state_root: &Path,
    agent: &str,
    op: &str,
    path: Option<String>,
    result: &str,
    code: Option<String>,
    duration_ms: u64,
    warnings: Vec<String>,
) -> Result<AuditRecord, CodexError> {
    append_call_full(
        state_root,
        agent,
        op,
        path,
        None,
        None,
        result,
        code,
        duration_ms,
        warnings,
    )
}

/// Build and append a record carrying base/new value hashes (for `mutate` and other writes).
#[allow(clippy::too_many_arguments)]
pub fn append_call_full(
    state_root: &Path,
    agent: &str,
    op: &str,
    path: Option<String>,
    base_hash: Option<String>,
    new_hash: Option<String>,
    result: &str,
    code: Option<String>,
    duration_ms: u64,
    warnings: Vec<String>,
) -> Result<AuditRecord, CodexError> {
    let record = AuditRecord {
        ts: format_rfc3339_utc(SystemTime::now()),
        agent: agent.to_string(),
        op: op.to_string(),
        path,
        base_hash,
        new_hash,
        result: result.to_string(),
        code,
        duration_ms,
        warnings,
        prev_hash: None,
    };
    append_record(state_root, record)
}

fn ensure_file_mode(path: &Path) -> Result<(), CodexError> {
    if let Ok(metadata) = fs::metadata(path) {
        let mode = metadata.permissions().mode() & 0o777;
        if mode != 0o600 {
            fs::set_permissions(path, fs::Permissions::from_mode(0o600))
                .map_err(|error| io_error(path, &error))?;
        }
    }
    Ok(())
}

fn rotate_if_needed(root: &Path, active: &Path) -> Result<(), CodexError> {
    let size = fs::metadata(active).map(|meta| meta.len()).unwrap_or(0);
    if size < AUDIT_ROTATE_BYTES {
        return Ok(());
    }
    let oldest = root.join(format!("{AUDIT_FILE}.{AUDIT_KEEP}"));
    if oldest.exists() {
        fs::remove_file(&oldest).map_err(|error| io_error(&oldest, &error))?;
    }
    for index in (1..AUDIT_KEEP).rev() {
        let from = root.join(format!("{AUDIT_FILE}.{index}"));
        let to = root.join(format!("{AUDIT_FILE}.{}", index + 1));
        if from.exists() {
            fs::rename(&from, &to).map_err(|error| io_error(&from, &error))?;
        }
    }
    let first = root.join(format!("{AUDIT_FILE}.1"));
    fs::rename(active, &first).map_err(|error| io_error(active, &error))?;
    let file = fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .mode(0o600)
        .open(active)
        .map_err(|error| io_error(active, &error))?;
    let _ = file.sync_all();
    Ok(())
}

fn previous_hash(active: &Path) -> Result<Option<String>, CodexError> {
    let Ok(text) = fs::read_to_string(active) else {
        return Ok(None);
    };
    let Some(last) = text.lines().rev().find(|line| !line.trim().is_empty()) else {
        return Ok(None);
    };
    let Ok(record) = serde_json::from_str::<AuditRecord>(last) else {
        return Ok(None);
    };
    Ok(Some(record_hash(&record)))
}

/// List the audit files oldest first: `.5` … `.1`, then active.
pub(crate) fn audit_files(root: &Path) -> Vec<(String, PathBuf)> {
    let mut files = Vec::new();
    for index in (1..=AUDIT_KEEP).rev() {
        let name = format!("{AUDIT_FILE}.{index}");
        let path = root.join(&name);
        if path.is_file() {
            files.push((name, path));
        }
    }
    let active = root.join(AUDIT_FILE);
    if active.is_file() {
        files.push((AUDIT_FILE.to_string(), active));
    }
    files
}

/// Read and parse every audit line, oldest file first. A missing state directory or audit file
/// is an empty list.
pub fn read_lines(state_root: &Path) -> Result<Vec<AuditLine>, CodexError> {
    if !state_root.exists() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for (name, path) in audit_files(state_root) {
        let text = fs::read_to_string(&path).map_err(|error| io_error(&path, &error))?;
        for (index, raw) in text.lines().enumerate() {
            if raw.trim().is_empty() {
                continue;
            }
            let record: AuditRecord = serde_json::from_str(raw).map_err(|error| {
                CodexError::Coded(
                    ErrorPayload::new(
                        ErrorCode::Validation,
                        format!("malformed audit line `{}`:{}: {error}", name, index + 1),
                    )
                    .with_path(path.display().to_string()),
                )
            })?;
            out.push(AuditLine {
                file: name.clone(),
                line: index + 1,
                raw: raw.to_string(),
                record,
            });
        }
    }
    Ok(out)
}

/// Verify the hash chain of each audit file independently, length by length.
pub fn verify_chain(state_root: &Path) -> Result<AuditVerify, CodexError> {
    if !state_root.exists() {
        return Ok(AuditVerify {
            ok: true,
            broken: None,
            lines: 0,
        });
    }
    let mut total = 0usize;
    let mut active_anchor: Option<(usize, String)> = None;
    for (name, path) in audit_files(state_root) {
        let text = fs::read_to_string(&path).map_err(|error| io_error(&path, &error))?;
        let mut expected_prev: Option<String> = None;
        let mut last_line = 0usize;
        for (index, raw) in text.lines().enumerate() {
            if raw.trim().is_empty() {
                continue;
            }
            let line_number = index + 1;
            let record: AuditRecord = match serde_json::from_str(raw) {
                Ok(record) => record,
                Err(error) => {
                    return Ok(AuditVerify {
                        ok: false,
                        broken: Some(AuditBreak {
                            file: name,
                            line: line_number,
                            message: format!("malformed JSON: {error}"),
                        }),
                        lines: total,
                    });
                }
            };
            if record.prev_hash != expected_prev {
                let message = match &expected_prev {
                    None => "first line must have prev_hash null".to_string(),
                    Some(expected) => format!(
                        "prev_hash mismatch at line {line_number} against line {}: one of these lines was modified (expected {expected}, found {:?})",
                        line_number.saturating_sub(1),
                        record.prev_hash
                    ),
                };
                return Ok(AuditVerify {
                    ok: false,
                    broken: Some(AuditBreak {
                        file: name,
                        line: line_number,
                        message,
                    }),
                    lines: total,
                });
            }
            expected_prev = Some(record_hash(&record));
            last_line = line_number;
            total += 1;
        }
        if name == AUDIT_FILE
            && let Some(hash) = expected_prev
        {
            active_anchor = Some((last_line, hash));
        }
    }
    let head_path = state_root.join(AUDIT_HEAD_FILE);
    if let Some((line, expected)) = active_anchor
        && let Ok(text) = fs::read_to_string(&head_path)
    {
        let found = text.trim();
        if found != expected {
            return Ok(AuditVerify {
                ok: false,
                broken: Some(AuditBreak {
                    file: AUDIT_FILE.to_string(),
                    line,
                    message: format!("head hash mismatch: expected {expected}, found {found}"),
                }),
                lines: total,
            });
        }
    }
    Ok(AuditVerify {
        ok: true,
        broken: None,
        lines: total,
    })
}

/// Current UTC time formatted as RFC 3339 (second precision).
pub(crate) fn format_rfc3339_utc(time: SystemTime) -> String {
    let seconds = time
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0);
    format_epoch_utc(seconds)
}

/// Format Unix seconds as RFC 3339 UTC.
pub(crate) fn format_epoch_utc(seconds: i64) -> String {
    let days = seconds.div_euclid(86_400);
    let rem = seconds.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let hour = rem / 3600;
    let minute = (rem % 3600) / 60;
    let second = rem % 60;
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    (year, m as u32, d as u32)
}

/// Parse an RFC 3339 UTC timestamp (the audit timestamp shape) to Unix seconds.
pub fn parse_rfc3339_utc(text: &str) -> Option<i64> {
    if text.len() < 20 || !text.ends_with('Z') {
        return None;
    }
    let date = &text[0..10];
    let time_part = &text[11..19];
    let year: i64 = date[0..4].parse().ok()?;
    let month: u32 = date[5..7].parse().ok()?;
    let day: u32 = date[8..10].parse().ok()?;
    let hour: i64 = time_part[0..2].parse().ok()?;
    let minute: i64 = time_part[3..5].parse().ok()?;
    let second: i64 = time_part[6..8].parse().ok()?;
    let days = days_from_civil(year, month, day);
    Some(days * 86_400 + hour * 3600 + minute * 60 + second)
}

fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let y = year - if month <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m = month as i64;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + day as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn io_error(path: &Path, error: &std::io::Error) -> CodexError {
    CodexError::Coded(
        ErrorPayload::new(
            ErrorCode::Unavailable,
            format!("audit I/O failed at `{}`: {error}", path.display()),
        )
        .with_path(path.display().to_string()),
    )
}
