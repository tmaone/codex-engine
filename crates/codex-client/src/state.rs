//! The daemon state-file contract shared by the engine and its clients: the state root and
//! socket rules (§18.3), `daemon.json`'s shape, the job/handoff files, the session journal
//! readers, the daemon log and the small filesystem helpers they use. Moved here from
//! `codex-cli`'s `daemon_cmd` by ORD-195 (T199) so both sides of the split speak one set of types.

use std::env;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::thread::JoinHandle;
use std::time::{SystemTime, UNIX_EPOCH};

use codex_proto::{CodexError, ErrorCode, ErrorPayload};
use codex_write::StateDir;
use serde_json::{Value, json};

/// A coded error.
pub fn coded(code: ErrorCode, message: impl Into<String>) -> CodexError {
    CodexError::Coded(ErrorPayload::new(code, message))
}

/// A validation error.
pub fn validation(message: impl Into<String>) -> CodexError {
    coded(ErrorCode::Validation, message)
}

pub fn env_nonempty(name: &str) -> Option<String> {
    env::var_os(name)
        .and_then(|value| value.into_string().ok())
        .filter(|value| !value.is_empty())
}

pub fn home_dir() -> PathBuf {
    env::var_os("HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/"))
}

/// The config root of the front binaries (§10.1): `CODEX_CONFIG_HOME` → `XDG_CONFIG_HOME/codex`
/// → `~/.config/codex`. One rule, shared by the CLI's `config.toml` palette and the workspace's
/// `workspace.toml` (ORD-196). `None` when `HOME` is unset and no override is given.
pub fn config_root() -> Option<PathBuf> {
    if let Some(root) = env_nonempty("CODEX_CONFIG_HOME") {
        return Some(PathBuf::from(root));
    }
    if let Some(xdg) = env_nonempty("XDG_CONFIG_HOME") {
        return Some(PathBuf::from(xdg).join("codex"));
    }
    env_nonempty("HOME").map(|home| PathBuf::from(home).join(".config").join("codex"))
}

pub fn current_uid(home: &Path) -> String {
    if let Some(uid) = env_nonempty("UID") {
        return uid;
    }
    if let Ok(metadata) = fs::metadata(home) {
        return metadata.uid().to_string();
    }
    "501".to_string()
}
/// The daemon's own state document (`daemon.json` and the socket `status` reply).
#[derive(Debug, Clone)]
pub struct DaemonState {
    pub pid: u32,
    pub version: String,
    pub binary: String,
    pub generation: u64,
    pub started_at: String,
    pub started_epoch: u64,
    pub state_dir: PathBuf,
    pub socket: PathBuf,
    pub epoch: u64,
    pub workers: u64,
    pub queue_depth: u64,
    pub last_restart: Option<String>,
    pub running: bool,
    pub reloads: u64,
    pub mode: &'static str,
    pub rolled_back: bool,
}

impl DaemonState {
    pub fn uptime_s(&self) -> u64 {
        now_epoch().saturating_sub(self.started_epoch)
    }

    pub fn to_json(&self) -> Value {
        json!({
            "pid": self.pid,
            "version": self.version,
            "binary": self.binary,
            "generation": self.generation,
            "started_at": self.started_at,
            "uptime_s": self.uptime_s(),
            "state_dir": self.state_dir.display().to_string(),
            "socket": self.socket.display().to_string(),
            "epoch": self.epoch,
            "workers": self.workers,
            "queue_depth": self.queue_depth,
            "last_restart": self.last_restart,
            "mode": self.mode,
            "running": self.running,
            "reloads": self.reloads,
            "rolled_back": self.rolled_back,
        })
    }
}
pub fn resolve_state_root(arg: Option<&str>) -> Result<PathBuf, CodexError> {
    if let Some(path) = arg
        && !path.is_empty()
    {
        return Ok(PathBuf::from(path));
    }
    let env_state = env_nonempty("CODEX_STATE_DIR");
    let xdg_state = env_nonempty("XDG_STATE_HOME");
    let home = home_dir();
    StateDir::resolve(env_state.as_deref(), xdg_state.as_deref(), Some(&home)).ok_or_else(|| {
        validation(
            "cannot locate the codex state directory: set CODEX_STATE_DIR, --state-dir or HOME",
        )
    })
}

/// Resolve the socket path: explicit flag, then `CODEX_SOCKET`, then the §18.3 rule.
pub fn resolve_socket_path(arg: Option<&str>, state_root: &Path) -> Result<PathBuf, CodexError> {
    if let Some(path) = arg
        && !path.is_empty()
    {
        return Ok(PathBuf::from(path));
    }
    if let Some(path) = env_nonempty("CODEX_SOCKET") {
        return Ok(PathBuf::from(path));
    }
    let home = home_dir();
    let uid = current_uid(&home);
    #[cfg(target_os = "macos")]
    {
        let _ = state_root;
        let candidate = home.join("Library/Runtime/codex/daemon.sock");
        if candidate.as_os_str().as_encoded_bytes().len() <= 103 {
            return Ok(candidate);
        }
        Ok(PathBuf::from(format!("/tmp/codex-{uid}/daemon.sock")))
    }
    #[cfg(not(target_os = "macos"))]
    {
        if let Some(runtime) = env_nonempty("XDG_RUNTIME_DIR") {
            let candidate = Path::new(&runtime).join("codex/daemon.sock");
            if candidate.as_os_str().as_encoded_bytes().len() <= 107 {
                return Ok(candidate);
            }
        }
        let candidate = state_root.join("run/daemon.sock");
        if candidate.as_os_str().as_encoded_bytes().len() <= 107 {
            return Ok(candidate);
        }
        Ok(PathBuf::from(format!("/tmp/codex-{uid}/daemon.sock")))
    }
}

pub fn sun_path_limit() -> usize {
    if cfg!(target_os = "macos") { 103 } else { 107 }
}
pub fn validate_socket_len(path: &Path) -> Result<(), CodexError> {
    let len = path.as_os_str().as_encoded_bytes().len();
    let limit = sun_path_limit();
    if len > limit {
        return Err(coded(
            ErrorCode::UnsafePath,
            format!(
                "daemon socket path `{}` is {len} bytes, over the sun_path limit ({limit} usable bytes)",
                path.display()
            ),
        ));
    }
    Ok(())
}

pub fn ensure_socket_parent(path: &Path) -> Result<(), CodexError> {
    let Some(parent) = path.parent() else {
        return Err(validation(format!(
            "daemon socket path `{}` has no parent directory",
            path.display()
        )));
    };
    fs::create_dir_all(parent).map_err(|error| {
        validation(format!(
            "cannot create daemon runtime directory `{}`: {error}",
            parent.display()
        ))
    })?;
    let _ = fs::set_permissions(parent, fs::Permissions::from_mode(0o700));
    Ok(())
}
/// The daemon log `<state>/logs/daemon.log` (0600, append). Rotation is out of scope.
#[derive(Debug)]
pub struct DaemonLog {
    pub file: File,
}

impl DaemonLog {
    pub fn open(state_root: &Path) -> Result<Self, CodexError> {
        let logs = state_root.join("logs");
        fs::create_dir_all(&logs).map_err(|error| {
            validation(format!(
                "cannot create daemon log directory `{}`: {error}",
                logs.display()
            ))
        })?;
        let _ = fs::set_permissions(&logs, fs::Permissions::from_mode(0o700));
        let path = logs.join("daemon.log");
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .mode(0o600)
            .open(&path)
            .map_err(|error| {
                validation(format!(
                    "cannot open daemon log `{}`: {error}",
                    path.display()
                ))
            })?;
        let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
        Ok(Self { file })
    }

    pub fn write(&mut self, event: &str, detail: &str) {
        let line = format!("{} {event} {detail}\n", now_iso());
        let _ = self.file.write_all(line.as_bytes());
        let _ = self.file.flush();
    }
}
/// Append a timestamped line to `<state>/logs/daemon.log` from another command (service upgrade
/// sequence logging). Creates the logs directory 0700 and the file 0600 on first use.
pub fn append_log_line(state_root: &Path, event: &str, detail: &str) -> Result<(), CodexError> {
    let mut log = DaemonLog::open(state_root)?;
    log.write(event, detail);
    Ok(())
}

pub fn now_iso() -> String {
    rfc3339_utc(now_epoch())
}

pub fn write_json_atomic(path: &Path, value: &Value, mode: u32) -> Result<(), CodexError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| {
            validation(format!(
                "cannot create directory `{}`: {error}",
                parent.display()
            ))
        })?;
    }
    if let Ok(metadata) = fs::symlink_metadata(path)
        && metadata.file_type().is_symlink()
    {
        return Err(coded(
            ErrorCode::UnsafePath,
            format!("`{}` is a symlink; refusing to write", path.display()),
        ));
    }
    let mut text = serde_json::to_string_pretty(value)
        .map_err(|error| validation(format!("cannot encode `{}`: {error}", path.display())))?;
    text.push('\n');
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let temp = path.with_file_name(format!(
        ".{}.{}.{nanos}.tmp",
        path.file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("json"),
        std::process::id()
    ));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(mode)
        .open(&temp)
        .map_err(|error| {
            validation(format!(
                "cannot create temp file `{}`: {error}",
                temp.display()
            ))
        })?;
    let result = (|| -> std::io::Result<()> {
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        Ok(())
    })();
    drop(file);
    if let Err(error) = result {
        let _ = fs::remove_file(&temp);
        return Err(validation(format!(
            "cannot write `{}`: {error}",
            path.display()
        )));
    }
    if let Err(error) = fs::rename(&temp, path) {
        let _ = fs::remove_file(&temp);
        return Err(validation(format!(
            "cannot install `{}`: {error}",
            path.display()
        )));
    }
    let _ = fs::set_permissions(path, fs::Permissions::from_mode(mode));
    Ok(())
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobState {
    Running,
    Done,
    Checkpointed,
    Adopted,
}

impl JobState {
    pub fn name(self) -> &'static str {
        match self {
            JobState::Running => "running",
            JobState::Done => "done",
            JobState::Checkpointed => "checkpointed",
            JobState::Adopted => "adopted",
        }
    }
}

#[derive(Debug)]
pub struct JobEntry {
    pub job_id: String,
    pub steps: u64,
    pub step_ms: u64,
    pub state: JobState,
    pub seq: u64,
    pub journal_path: PathBuf,
    pub meta_path: PathBuf,
    pub stop: Arc<AtomicBool>,
    pub handle: Option<JoinHandle<()>>,
}

#[derive(Debug, Clone)]
pub struct JobMeta {
    pub job_id: String,
    pub steps: u64,
    pub step_ms: u64,
    pub state: JobState,
    pub seq: u64,
}

impl JobMeta {
    pub fn to_json(&self) -> Value {
        json!({
            "job_id": self.job_id,
            "steps": self.steps,
            "step_ms": self.step_ms,
            "state": self.state.name(),
            "seq": self.seq,
        })
    }
}

pub fn parse_job_state(text: &str) -> JobState {
    match text {
        "done" => JobState::Done,
        "checkpointed" => JobState::Checkpointed,
        "adopted" => JobState::Adopted,
        _ => JobState::Running,
    }
}

pub fn read_job_meta(path: &Path) -> Option<JobMeta> {
    let text = fs::read_to_string(path).ok()?;
    let value: Value = serde_json::from_str(&text).ok()?;
    Some(JobMeta {
        job_id: value.get("job_id")?.as_str()?.to_string(),
        steps: value.get("steps")?.as_u64()?,
        step_ms: value.get("step_ms").and_then(Value::as_u64).unwrap_or(0),
        state: parse_job_state(
            value
                .get("state")
                .and_then(Value::as_str)
                .unwrap_or("running"),
        ),
        seq: value.get("seq").and_then(Value::as_u64).unwrap_or(0),
    })
}

/// Read a job's metadata by id from `<state>/journal/<id>.meta.json` (clean-drain done jobs and
/// checkpointed jobs remain queryable after their process is gone). Job ids are restricted to a
/// filename-safe alphabet so a socket request cannot traverse out of the journal directory.
pub fn read_job_meta_by_id(state_root: &Path, job_id: &str) -> Option<JobMeta> {
    if job_id.is_empty()
        || !job_id
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
    {
        return None;
    }
    read_job_meta(&journal_dir(state_root).join(format!("{job_id}.meta.json")))
}

pub fn write_job_meta(entry: &JobEntry) -> Result<(), CodexError> {
    let meta = JobMeta {
        job_id: entry.job_id.clone(),
        steps: entry.steps,
        step_ms: entry.step_ms,
        state: entry.state,
        seq: entry.seq,
    };
    write_json_atomic(&entry.meta_path, &meta.to_json(), 0o600)
}

#[derive(Debug, Clone)]
pub struct HandoffJob {
    pub job_id: String,
    pub seq: u64,
}

#[derive(Debug, Clone)]
pub struct Handoff {
    pub generation: u64,
    pub from_pid: Option<u32>,
    pub to_binary: String,
    pub started_at: String,
    pub jobs: Vec<HandoffJob>,
    pub journal_flush_seq: u64,
    pub rolled_back: bool,
}

pub fn read_handoff(state_root: &Path) -> Result<Option<Handoff>, CodexError> {
    let path = state_root.join("handoff.json");
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(validation(format!(
                "cannot read handoff `{}`: {error}",
                path.display()
            )));
        }
    };
    let value: Value = serde_json::from_str(&text).map_err(|error| {
        validation(format!(
            "handoff `{}` is not valid JSON: {error}",
            path.display()
        ))
    })?;
    let jobs = value
        .get("jobs")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    Some(HandoffJob {
                        job_id: item.get("job_id")?.as_str()?.to_string(),
                        seq: item.get("seq")?.as_u64()?,
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(Some(Handoff {
        generation: value.get("generation").and_then(Value::as_u64).unwrap_or(0),
        from_pid: value
            .get("from_pid")
            .and_then(Value::as_u64)
            .map(|pid| pid as u32),
        to_binary: value
            .get("to_binary")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        started_at: value
            .get("started_at")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        jobs,
        journal_flush_seq: value
            .get("journal_flush_seq")
            .and_then(Value::as_u64)
            .unwrap_or(0),
        rolled_back: value
            .get("rolled_back")
            .and_then(Value::as_bool)
            .unwrap_or(false),
    }))
}
pub fn journal_dir(state_root: &Path) -> PathBuf {
    state_root.join("journal")
}
pub const SESSION_KINDS: [&str; 3] = ["step", "output", "note"];

pub fn valid_session_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
}

pub fn session_path(state_root: &Path, id: &str) -> Option<PathBuf> {
    if !valid_session_id(id) {
        return None;
    }
    Some(journal_dir(state_root).join(format!("session-{id}.jsonl")))
}

pub fn read_session_records(path: &Path) -> Vec<Value> {
    let Ok(text) = fs::read_to_string(path) else {
        return Vec::new();
    };
    text.lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|value| value.get("seq").and_then(Value::as_u64).is_some())
        .collect()
}

pub fn session_last(path: &Path) -> (u64, Option<String>) {
    let mut last_seq = 0u64;
    let mut last_ts = None;
    for record in read_session_records(path) {
        let Some(seq) = record.get("seq").and_then(Value::as_u64) else {
            continue;
        };
        if seq >= last_seq {
            last_seq = seq;
            last_ts = record.get("ts").and_then(Value::as_str).map(str::to_string);
        }
    }
    (last_seq, last_ts)
}
/// List journaled sessions from disk (`session-<id>.jsonl`), sorted by id.
pub fn list_sessions(state_root: &Path) -> Result<Vec<Value>, CodexError> {
    let dir = journal_dir(state_root);
    let entries = match fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => {
            return Err(validation(format!(
                "cannot read journal directory `{}`: {error}",
                dir.display()
            )));
        }
    };
    let mut sessions = Vec::new();
    for entry in entries.flatten() {
        let file_name = entry.file_name();
        let Some(name) = file_name.to_str() else {
            continue;
        };
        let Some(rest) = name.strip_prefix("session-") else {
            continue;
        };
        let Some(id) = rest.strip_suffix(".jsonl") else {
            continue;
        };
        if !valid_session_id(id) {
            continue;
        }
        let (seq, last_ts) = session_last(&entry.path());
        sessions.push(json!({"id": id, "seq": seq, "last_ts": last_ts}));
    }
    sessions.sort_by(|left, right| {
        left.get("id")
            .and_then(Value::as_str)
            .cmp(&right.get("id").and_then(Value::as_str))
    });
    Ok(sessions)
}

/// Read records after `since` directly from the on-disk session journal (CLI; daemon may be
/// down). Unknown sessions are `E_NOT_FOUND`; unsafe ids are `E_VALIDATION`.
pub fn read_session_since(
    state_root: &Path,
    id: &str,
    since: u64,
) -> Result<Vec<Value>, CodexError> {
    let Some(path) = session_path(state_root, id) else {
        return Err(validation("invalid session id"));
    };
    if !path.is_file() {
        return Err(coded(
            ErrorCode::NotFound,
            format!("session `{id}` not found at `{}`", path.display()),
        ));
    }
    Ok(read_session_records(&path)
        .into_iter()
        .filter(|record| {
            record
                .get("seq")
                .and_then(Value::as_u64)
                .is_some_and(|seq| seq > since)
        })
        .collect())
}
pub fn now_epoch() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

pub fn rfc3339_utc(epoch: u64) -> String {
    let days = (epoch / 86_400) as i64;
    let secs = epoch % 86_400;
    let (year, month, day) = civil_from_days(days);
    let hour = secs / 3_600;
    let minute = (secs % 3_600) / 60;
    let second = secs % 60;
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

pub fn civil_from_days(days_since_epoch: i64) -> (i64, u32, u32) {
    let z = days_since_epoch + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let mut year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    year += i64::from(month <= 2);
    (year, month as u32, day as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timestamps_are_rfc3339_utc() {
        assert_eq!(rfc3339_utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(rfc3339_utc(1_700_000_000), "2023-11-14T22:13:20Z");
    }

    #[test]
    fn job_meta_and_handoff_parse() {
        let meta = JobMeta {
            job_id: "job-1".to_string(),
            steps: 3,
            step_ms: 50,
            state: JobState::Running,
            seq: 1,
        };
        let parsed = meta.to_json();
        assert_eq!(parsed["state"], "running");
        assert_eq!(parse_job_state("checkpointed"), JobState::Checkpointed);
        assert_eq!(parse_job_state("adopted"), JobState::Adopted);
        assert_eq!(parse_job_state("weird"), JobState::Running);
    }
}
