//! `codex daemon` — supervision (`daemon run`), the upgrade scaffolding seam (`work` /
//! `work_status` / `job_output`, `drain`, `handoff_exit`), `daemon check`, and the pure
//! daemon-segment renderer (M7.0-DoR D4/D5; §18.4–§18.6, §21.7.2, §21.19; ORD-138, ORD-139).
//!
//! The `work` journal seam is explicit scaffolding for T139's upgrade test: M6 replaces the real
//! job ledger. A job writes lines `{"seq":n,"text":"…"}` to `<state>/journal/<job_id>.jsonl`
//! (0600, fsync per line) with metadata in `<state>/journal/<job_id>.meta.json` (0600); a
//! checkpoint flushes the journal and appends `{"checkpoint":true,"seq":S}`, and the new
//! generation resumes at S+1. Job output is read from the journal, never a pipe.

use std::collections::HashMap;
use std::env;
use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, mpsc};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use codex_proto::{CodexError, ErrorCode, ErrorPayload};
use codex_write::StateDir;
use serde_json::{Value, json};
use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
use signal_hook::iterator::Signals;

use crate::cli::{DaemonCommand, DaemonMotionArg};
use crate::segment::{self, SegmentInput, SegmentMotion, SegmentOwn};

/// Idle wait between nonblocking accepts (no busy-spin; §18.4).
const IDLE_WAIT: Duration = Duration::from_millis(50);
/// Per-connection read/write timeout (short; a stuck client cannot stall the loop).
const CLIENT_TIMEOUT: Duration = Duration::from_millis(300);
/// Maximum request line accepted over the socket.
const MAX_LINE: usize = 64 * 1024;

fn coded(code: ErrorCode, message: impl Into<String>) -> CodexError {
    CodexError::Coded(ErrorPayload::new(code, message))
}

fn validation(message: impl Into<String>) -> CodexError {
    coded(ErrorCode::Validation, message)
}

fn env_nonempty(name: &str) -> Option<String> {
    env::var_os(name)
        .and_then(|value| value.into_string().ok())
        .filter(|value| !value.is_empty())
}

fn home_dir() -> PathBuf {
    env::var_os("HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/"))
}

fn current_uid(home: &Path) -> String {
    if let Some(uid) = env_nonempty("UID") {
        return uid;
    }
    if let Ok(metadata) = fs::metadata(home) {
        return metadata.uid().to_string();
    }
    "501".to_string()
}

fn resolve_binary() -> String {
    if let Ok(exe) = env::current_exe()
        && !exe.as_os_str().is_empty()
    {
        return exe.display().to_string();
    }
    if let Some(arg0) = env::args_os().next()
        && !arg0.is_empty()
    {
        return PathBuf::from(arg0).display().to_string();
    }
    "codex".to_string()
}

/// The daemon's own state document (`daemon.json` and the socket `status` reply).
#[derive(Debug, Clone)]
struct DaemonState {
    pid: u32,
    version: String,
    binary: String,
    generation: u64,
    started_at: String,
    started_epoch: u64,
    state_dir: PathBuf,
    socket: PathBuf,
    epoch: u64,
    workers: u64,
    queue_depth: u64,
    last_restart: Option<String>,
    running: bool,
    reloads: u64,
    mode: &'static str,
    rolled_back: bool,
}

impl DaemonState {
    fn uptime_s(&self) -> u64 {
        now_epoch().saturating_sub(self.started_epoch)
    }

    fn to_json(&self) -> Value {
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

/// The daemon facts merged into `codex service status`.
#[derive(Debug, Clone, Default)]
pub(crate) struct DaemonStatus {
    pub live: bool,
    pub running: bool,
    pub pid: Option<u32>,
    pub uptime_s: Option<u64>,
    pub version: Option<String>,
    pub socket: String,
    pub workers: Option<u64>,
    pub queue_depth: Option<u64>,
    pub last_restart: Option<Value>,
    pub reloads: Option<u64>,
    /// `{"state": "unlocked"|"locked", "entries": […]}` from the live socket
    pub vault: Option<Value>,
    /// The live leases the daemon arbiter holds (`T180`): keys, holder, pid, age — no secret.
    pub leases: Vec<Value>,
}

/// Entry point from `main` for `codex daemon`.
pub(crate) fn run_command(command: DaemonCommand) -> Result<String, CodexError> {
    match command {
        DaemonCommand::Run {
            socket,
            state_dir,
            adopt,
            detach,
        } => {
            if detach {
                spawn_detached(socket.as_deref(), state_dir.as_deref(), adopt)
            } else {
                run_daemon(socket.as_deref(), state_dir.as_deref(), adopt)
            }
        }
        DaemonCommand::Segment {
            json,
            cols,
            motion,
            state,
        } => run_segment(json, cols, motion, state.as_deref()),
        DaemonCommand::Check { json: _ } => run_check(),
        DaemonCommand::Lease {
            keys,
            ttl,
            no_renew,
            json,
            command,
        } => run_lease(&keys, ttl, !no_renew, json, &command),
        DaemonCommand::Sessions { json } => run_sessions(json),
        DaemonCommand::Journal {
            session,
            since,
            follow,
            json,
        } => run_journal(&session, since, follow, json),
    }
}

/// `codex daemon lease --key <k> [--key <k>] [--ttl <s>] [--no-renew] [--json] -- <command…>`:
/// hold daemon-arbiter leases for the length of a run (T191, convergence F — the renewal
/// heartbeat the T180 arbiter carried).
///
/// The lease is acquired on the daemon socket (`lease.acquire`); a background thread renews it
/// (`lease.renew`) every `ttl / 3` seconds while the command runs, so a run that outlives the TTL
/// keeps its keys and a second caller stays blocked (`E_BUSY`, `blocked_by` naming the holder).
/// The lease is released when the command exits. `--no-renew` is the control: nothing renews, the
/// lease expires at its TTL, and the next caller past the TTL is granted it. No daemon → the
/// typed validation error (the arbiter lives in the daemon; there is no local fallback here, a
/// lease nobody else can see would not arbitrate).
fn run_lease(
    keys: &[String],
    ttl: u64,
    heartbeat: bool,
    json_output: bool,
    command: &[String],
) -> Result<String, CodexError> {
    let ttl = ttl.max(1);
    let holder = format!("lease:{}", std::process::id());
    let acquire = json!({
        "op": "lease.acquire",
        "keys": keys,
        "holder": holder,
        "ttl_secs": ttl,
        "pid": std::process::id(),
    });
    let reply = socket_call(&acquire.to_string()).ok_or_else(|| {
        validation(
            "the daemon is not running: start it with `codex daemon run` (the lease arbiter is in the daemon)"
                .to_string(),
        )
    })?;
    if reply.get("ok").and_then(Value::as_bool) != Some(true) {
        if let Some(blocked) = reply.get("blocked") {
            let holder = blocked.get("holder").and_then(Value::as_str).unwrap_or("?");
            let token = blocked.get("token").and_then(Value::as_u64).unwrap_or(0);
            let keys = blocked
                .get("keys")
                .and_then(Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(Value::as_str)
                        .collect::<Vec<_>>()
                        .join(", ")
                })
                .unwrap_or_default();
            return Err(CodexError::Coded(ErrorPayload::new(
                ErrorCode::Busy,
                format!(
                    "lease blocked_by `{holder}` (token {token}) holding {keys}; expires at {}",
                    blocked
                        .get("expires_at")
                        .and_then(Value::as_u64)
                        .unwrap_or(0)
                ),
            )));
        }
        return Err(validation(format!("lease.acquire refused: {reply}")));
    }
    let lease = reply.get("lease").cloned().unwrap_or(Value::Null);
    let token = lease.get("token").and_then(Value::as_u64).unwrap_or(0);

    // the heartbeat: renew every ttl/3 while the child runs, wake at once on stop
    let stop = Arc::new(AtomicBool::new(false));
    let renewals = Arc::new(std::sync::atomic::AtomicU64::new(0));
    let (stop_tx, stop_rx) = mpsc::channel::<()>();
    let beat = if heartbeat {
        let stop = Arc::clone(&stop);
        let renewals = Arc::clone(&renewals);
        let interval = Duration::from_secs((ttl / 3).max(1));
        Some(thread::spawn(move || {
            while !stop.load(Ordering::SeqCst) {
                if stop_rx.recv_timeout(interval).is_ok() {
                    break;
                }
                if stop.load(Ordering::SeqCst) {
                    break;
                }
                let call = json!({"op": "lease.renew", "token": token, "ttl_secs": ttl});
                let renewed = socket_call(&call.to_string())
                    .and_then(|reply| reply.get("ok").and_then(Value::as_bool))
                    .unwrap_or(false);
                if renewed {
                    renewals.fetch_add(1, Ordering::SeqCst);
                } else {
                    // the lease is gone (expired or released elsewhere): nothing left to keep
                    break;
                }
            }
        }))
    } else {
        None
    };

    let status = Command::new(&command[0]).args(&command[1..]).status();
    stop.store(true, Ordering::SeqCst);
    let _ = stop_tx.send(());
    if let Some(handle) = beat {
        let _ = handle.join();
    }
    let _ = socket_call(&json!({"op": "lease.release", "token": token}).to_string());
    let exit = match status {
        Ok(status) => status.code().unwrap_or(-1),
        Err(error) => {
            return Err(validation(format!(
                "lease: cannot run `{}`: {error}",
                command[0]
            )));
        }
    };
    let result = json!({
        "lease": lease,
        "holder": holder,
        "ttl_secs": ttl,
        "heartbeat": heartbeat,
        "renewals": renewals.load(Ordering::SeqCst),
        "exit": exit,
        "released": true,
    });
    if json_output {
        let mut text = serde_json::to_string(&result)
            .map_err(|error| validation(format!("cannot encode lease JSON: {error}")))?;
        text.push('\n');
        Ok(text)
    } else {
        Ok(format!(
            "held token {token} on {} for {}s ({} renewal{}), command exit {exit}, released\n",
            keys.join(", "),
            ttl,
            result["renewals"].as_u64().unwrap_or(0),
            if result["renewals"].as_u64().unwrap_or(0) == 1 {
                ""
            } else {
                "s"
            }
        ))
    }
}

/// `codex daemon sessions [--json]`: list journaled sessions directly from disk.
fn run_sessions(json_output: bool) -> Result<String, CodexError> {
    let root = resolve_state_root(None)?;
    let sessions = list_sessions(&root)?;
    if json_output {
        let mut text = serde_json::to_string(&Value::Array(sessions))
            .map_err(|error| validation(format!("cannot encode sessions JSON: {error}")))?;
        text.push('\n');
        Ok(text)
    } else {
        let mut text = String::new();
        for session in sessions {
            let id = session.get("id").and_then(Value::as_str).unwrap_or("");
            let seq = session.get("seq").and_then(Value::as_u64).unwrap_or(0);
            let last_ts = session
                .get("last_ts")
                .and_then(Value::as_str)
                .unwrap_or("-");
            text.push_str(&format!("{id} seq={seq} last_ts={last_ts}\n"));
        }
        Ok(text)
    }
}

/// `codex daemon journal <session> [--since N] [--follow] [--json]`: read the session journal
/// directly from disk (works with the daemon down).
fn run_journal(
    session: &str,
    since: u64,
    follow: bool,
    json_output: bool,
) -> Result<String, CodexError> {
    let _ = follow;
    let root = resolve_state_root(None)?;
    let records = read_session_since(&root, session, since)?;
    if json_output {
        let mut text = serde_json::to_string(&Value::Array(records))
            .map_err(|error| validation(format!("cannot encode journal JSON: {error}")))?;
        text.push('\n');
        Ok(text)
    } else {
        let mut text = String::new();
        for record in records {
            text.push_str(&record.to_string());
            text.push('\n');
        }
        Ok(text)
    }
}

/// `codex daemon check`: a one-shot read-only store check reporting the schema epoch and version
/// as JSON; exits 0 or errors naming what is wrong (ORD-139/§18.5 prepare and verify).
fn run_check() -> Result<String, CodexError> {
    let root = resolve_state_root(None)?;
    let epoch = match fs::symlink_metadata(&root) {
        Ok(metadata) => {
            if metadata.file_type().is_symlink() {
                return Err(coded(
                    ErrorCode::UnsafePath,
                    format!(
                        "state directory `{}` is a symlink; refusing to open the store",
                        root.display()
                    ),
                ));
            }
            if !metadata.is_dir() {
                return Err(validation(format!(
                    "state path `{}` is not a directory",
                    root.display()
                )));
            }
            let epoch_path = root.join("epoch");
            match fs::read_to_string(&epoch_path) {
                Ok(text) => text.trim().parse::<u64>().map_err(|_| {
                    validation(format!(
                        "state epoch `{}` is not an unsigned integer",
                        epoch_path.display()
                    ))
                })?,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => 0,
                Err(error) => {
                    return Err(validation(format!(
                        "cannot read state epoch `{}`: {error}",
                        epoch_path.display()
                    )));
                }
            }
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => 0,
        Err(error) => {
            return Err(validation(format!(
                "cannot inspect state directory `{}`: {error}",
                root.display()
            )));
        }
    };
    let value = json!({
        "ok": true,
        "version": env!("CARGO_PKG_VERSION"),
        "schema_epoch": epoch,
        "epoch": epoch,
        "state_dir": root.display().to_string(),
    });
    let mut text = serde_json::to_string(&value)
        .map_err(|error| validation(format!("cannot encode daemon check JSON: {error}")))?;
    text.push('\n');
    Ok(text)
}

fn resolve_state_root(arg: Option<&str>) -> Result<PathBuf, CodexError> {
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
fn resolve_socket_path(arg: Option<&str>, state_root: &Path) -> Result<PathBuf, CodexError> {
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

fn sun_path_limit() -> usize {
    if cfg!(target_os = "macos") { 103 } else { 107 }
}

fn validate_socket_len(path: &Path) -> Result<(), CodexError> {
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

fn ensure_socket_parent(path: &Path) -> Result<(), CodexError> {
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

/// The single-instance lock: create_new `<state>/daemon.lock` (0600) with the pid; an existing
/// lock whose pid is alive is `E_CONFLICT` naming the pid and lock path; a dead pid is stale and
/// replaced. Drop removes the lock file.
struct DaemonLock {
    path: PathBuf,
}

impl DaemonLock {
    fn acquire(state_root: &Path) -> Result<Self, CodexError> {
        let path = state_root.join("daemon.lock");
        for _ in 0..3 {
            match OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&path)
            {
                Ok(mut file) => {
                    let pid = std::process::id();
                    file.write_all(format!("{pid}\n").as_bytes())
                        .map_err(|error| {
                            validation(format!(
                                "cannot write daemon lock `{}`: {error}",
                                path.display()
                            ))
                        })?;
                    let _ = file.sync_all();
                    drop(file);
                    let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
                    return Ok(Self { path });
                }
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                    let existing = fs::read_to_string(&path).unwrap_or_default();
                    let pid = existing
                        .split_whitespace()
                        .next()
                        .and_then(|text| text.parse::<u32>().ok());
                    if let Some(pid) = pid
                        && pid_alive(pid)
                    {
                        return Err(coded(
                            ErrorCode::Conflict,
                            format!(
                                "daemon already running (pid {pid}, lock {})",
                                path.display()
                            ),
                        ));
                    }
                    let _ = fs::remove_file(&path);
                }
                Err(error) => {
                    return Err(validation(format!(
                        "cannot create daemon lock `{}`: {error}",
                        path.display()
                    )));
                }
            }
        }
        Err(coded(
            ErrorCode::Conflict,
            format!("cannot acquire daemon lock `{}`", path.display()),
        ))
    }
}

impl Drop for DaemonLock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

fn pid_alive(pid: u32) -> bool {
    Command::new(kill_program())
        .arg("-0")
        .arg(pid.to_string())
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

pub(crate) fn kill_program() -> &'static str {
    for candidate in ["/bin/kill", "/usr/bin/kill"] {
        if Path::new(candidate).is_file() {
            return candidate;
        }
    }
    "kill"
}

/// Remove a stale socket only when no live daemon answers a ping; a live answer is `E_CONFLICT`.
fn prepare_socket(path: &Path) -> Result<(), CodexError> {
    let Ok(metadata) = fs::symlink_metadata(path) else {
        return Ok(());
    };
    if metadata.file_type().is_dir() {
        return Err(coded(
            ErrorCode::UnsafePath,
            format!(
                "daemon socket path `{}` is a directory; refusing to replace",
                path.display()
            ),
        ));
    }
    if metadata.file_type().is_symlink() {
        return Err(coded(
            ErrorCode::UnsafePath,
            format!(
                "daemon socket path `{}` is a symlink; refusing to replace",
                path.display()
            ),
        ));
    }
    if let Some(pid) = ping_socket(path) {
        return Err(coded(
            ErrorCode::Conflict,
            format!(
                "daemon already running (pid {pid}, socket {})",
                path.display()
            ),
        ));
    }
    fs::remove_file(path).map_err(|error| {
        validation(format!(
            "cannot remove stale daemon socket `{}`: {error}",
            path.display()
        ))
    })
}

fn ping_socket(path: &Path) -> Option<u32> {
    let mut stream = UnixStream::connect(path).ok()?;
    let _ = stream.set_read_timeout(Some(Duration::from_millis(200)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(200)));
    stream.write_all(b"{\"op\":\"ping\"}\n").ok()?;
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    let value: Value = serde_json::from_str(line.trim()).ok()?;
    if value.get("ok").and_then(Value::as_bool) == Some(true) {
        value
            .get("pid")
            .and_then(Value::as_u64)
            .map(|pid| pid as u32)
    } else {
        None
    }
}

/// The daemon log `<state>/logs/daemon.log` (0600, append). Rotation is out of scope.
struct DaemonLog {
    file: File,
}

impl DaemonLog {
    fn open(state_root: &Path) -> Result<Self, CodexError> {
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

    fn write(&mut self, event: &str, detail: &str) {
        let line = format!("{} {event} {detail}\n", now_iso());
        let _ = self.file.write_all(line.as_bytes());
        let _ = self.file.flush();
    }
}

/// Append a timestamped line to `<state>/logs/daemon.log` from another command (service upgrade
/// sequence logging). Creates the logs directory 0700 and the file 0600 on first use.
pub(crate) fn append_log_line(
    state_root: &Path,
    event: &str,
    detail: &str,
) -> Result<(), CodexError> {
    let mut log = DaemonLog::open(state_root)?;
    log.write(event, detail);
    Ok(())
}

pub(crate) fn now_iso() -> String {
    rfc3339_utc(now_epoch())
}

pub(crate) fn write_json_atomic(path: &Path, value: &Value, mode: u32) -> Result<(), CodexError> {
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

struct ReloadedConfig {
    path: PathBuf,
    found: bool,
    bytes: usize,
}

/// SIGHUP reload: re-read `config.toml` (path recorded) and the setting files; the daemon's
/// mutable settings are `reloads` and the config read itself.
fn reload_config() -> ReloadedConfig {
    let home = home_dir();
    let config_root = if let Some(root) = env_nonempty("CODEX_CONFIG_HOME") {
        PathBuf::from(root)
    } else if let Some(xdg) = env_nonempty("XDG_CONFIG_HOME") {
        PathBuf::from(xdg).join("codex")
    } else {
        home.join(".config/codex")
    };
    let path = config_root.join("config.toml");
    match fs::read(&path) {
        Ok(bytes) => ReloadedConfig {
            path,
            found: true,
            bytes: bytes.len(),
        },
        Err(_) => ReloadedConfig {
            path,
            found: false,
            bytes: 0,
        },
    }
}

fn write_state_file(state_root: &Path, data: &DaemonState) -> Result<(), CodexError> {
    let path = state_root.join("daemon.json");
    write_json_atomic(&path, &data.to_json(), 0o600)
}

// ---------------------------------------------------------------------------------------------
// Jobs / journal seam (scaffolding superseded by M6's real job ledger)
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum JobState {
    Running,
    Done,
    Checkpointed,
    Adopted,
}

impl JobState {
    fn name(self) -> &'static str {
        match self {
            JobState::Running => "running",
            JobState::Done => "done",
            JobState::Checkpointed => "checkpointed",
            JobState::Adopted => "adopted",
        }
    }
}

#[derive(Debug)]
struct JobEntry {
    job_id: String,
    steps: u64,
    step_ms: u64,
    state: JobState,
    seq: u64,
    journal_path: PathBuf,
    meta_path: PathBuf,
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

#[derive(Debug, Clone)]
struct JobMeta {
    job_id: String,
    steps: u64,
    step_ms: u64,
    state: JobState,
    seq: u64,
}

impl JobMeta {
    fn to_json(&self) -> Value {
        json!({
            "job_id": self.job_id,
            "steps": self.steps,
            "step_ms": self.step_ms,
            "state": self.state.name(),
            "seq": self.seq,
        })
    }
}

fn parse_job_state(text: &str) -> JobState {
    match text {
        "done" => JobState::Done,
        "checkpointed" => JobState::Checkpointed,
        "adopted" => JobState::Adopted,
        _ => JobState::Running,
    }
}

fn read_job_meta(path: &Path) -> Option<JobMeta> {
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
fn read_job_meta_by_id(state_root: &Path, job_id: &str) -> Option<JobMeta> {
    if job_id.is_empty()
        || !job_id
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
    {
        return None;
    }
    read_job_meta(&journal_dir(state_root).join(format!("{job_id}.meta.json")))
}

fn write_job_meta(entry: &JobEntry) -> Result<(), CodexError> {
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
struct HandoffJob {
    job_id: String,
    seq: u64,
}

#[derive(Debug, Clone)]
struct Handoff {
    generation: u64,
    from_pid: Option<u32>,
    to_binary: String,
    started_at: String,
    jobs: Vec<HandoffJob>,
    journal_flush_seq: u64,
    rolled_back: bool,
}

fn read_handoff(state_root: &Path) -> Result<Option<Handoff>, CodexError> {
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

struct DaemonCore {
    state: DaemonState,
    jobs: HashMap<String, JobEntry>,
    draining: bool,
    next_job: u64,
}

/// The daemon-held DEK: unlocked at start for the daemon's lifetime, zeroized on stop.
struct VaultSlot {
    unlocked: Option<codex_secrets::Unlocked>,
    entries: Vec<String>,
}

fn vault_slot_init() -> VaultSlot {
    let locked = VaultSlot {
        unlocked: None,
        entries: Vec::new(),
    };
    let path = codex_secrets::vault::default_path(&home_dir());
    if !path.is_file() {
        return locked;
    }
    let Ok(vault) = codex_secrets::Vault::open(&path) else {
        return locked;
    };
    // fallback chain: OS credential store → tty prompt → CODEX_SECRET_PASSWORD → locked
    let from_store = codex_secrets::keychain::get(
        codex_secrets::keychain::VAULT_SERVICE,
        codex_secrets::keychain::VAULT_ACCOUNT,
    )
    .ok()
    .flatten()
    .and_then(|text| codex_secrets::kdf::unb64(&text).ok())
    .and_then(|bytes| <[u8; 32]>::try_from(bytes.as_slice()).ok())
    .and_then(|key| vault.unlock_auto(&key).ok());
    let unlocked = if let Some(unlocked) = from_store {
        Some(unlocked)
    } else if let Some(password) = crate::secret_cmd::prompt_password("Vault password: ") {
        vault.unlock(&password).ok()
    } else if let Some(password) = env_nonempty("CODEX_SECRET_PASSWORD") {
        vault.unlock(&password).ok()
    } else {
        None
    };
    let entries = if unlocked.is_some() {
        vault.list().into_iter().map(|meta| meta.name).collect()
    } else {
        Vec::new()
    };
    VaultSlot { unlocked, entries }
}

fn vault_status_json(shared: &Shared) -> Value {
    let slot = shared
        .vault
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if slot.unlocked.is_some() {
        json!({"state": "unlocked", "entries": slot.entries})
    } else {
        json!({"state": "locked"})
    }
}

struct Shared {
    core: Mutex<DaemonCore>,
    vault: Mutex<VaultSlot>,
    state_root: PathBuf,
    log: Mutex<DaemonLog>,
    shutdown: AtomicBool,
    shutdown_reason: Mutex<Option<String>>,
    /// Serializes session-file reads/appends so `seq` is monotonic per session file.
    session_lock: Mutex<()>,
    /// The cross-process lease arbiter (T180): leases + the monotonic fencing token, persisted
    /// to `leases.json` under the state root so restarts never reuse a token.
    arbiter: Mutex<ArbiterSlot>,
}

/// The daemon's lease table and the host label stamped on every lease it grants.
struct ArbiterSlot {
    table: codex_intent::LeaseTable,
    host: String,
}

const LEASES_FILE: &str = "leases.json";

fn arbiter_host() -> String {
    if let Ok(output) = std::process::Command::new("hostname").output()
        && output.status.success()
    {
        let name = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if !name.is_empty() {
            return name;
        }
    }
    env_nonempty("HOSTNAME")
        .or_else(|| env_nonempty("HOST"))
        .unwrap_or_else(|| "localhost".to_string())
}

/// Load the arbiter table from `leases.json` (missing/corrupt → empty), prune expired leases and
/// keep the fencing token ahead of every token on disk, so a restart never reuses one.
fn arbiter_load(state_root: &Path) -> ArbiterSlot {
    let now = now_epoch();
    let mut table = fs::read_to_string(state_root.join(LEASES_FILE))
        .ok()
        .and_then(|text| serde_json::from_str::<codex_intent::LeaseTable>(&text).ok())
        .unwrap_or_default();
    table.leases.retain(|lease| lease.is_live(now));
    let highest = table
        .leases
        .iter()
        .map(|lease| lease.token)
        .max()
        .unwrap_or(0);
    if table.next_token <= highest {
        table.next_token = highest + 1;
    }
    ArbiterSlot {
        table,
        host: arbiter_host(),
    }
}

/// Persist the arbiter table (atomic replace: temp file then rename).
fn arbiter_persist(state_root: &Path, table: &codex_intent::LeaseTable) {
    let Ok(text) = serde_json::to_string_pretty(table) else {
        return;
    };
    let path = state_root.join(LEASES_FILE);
    let temp = state_root.join(format!(".{LEASES_FILE}.tmp"));
    if fs::write(&temp, text).is_ok() {
        let _ = fs::rename(&temp, &path);
    }
}

/// The live leases as JSON (the `lease.list` / `status` payload).
fn arbiter_live_json(shared: &Shared) -> Vec<Value> {
    let now = now_epoch();
    let mut slot = shared
        .arbiter
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let live = slot.table.live(now);
    live.iter()
        .map(|lease| {
            json!({
                "token": lease.token,
                "holder": lease.holder,
                "keys": lease.keys,
                "ttl_secs": lease.ttl_secs,
                "acquired_at": lease.acquired_at,
                "expires_at": lease.expires_at,
                "age_s": now.saturating_sub(lease.acquired_at),
                "pid": lease.pid,
                "host": lease.host,
            })
        })
        .collect()
}

impl Shared {
    fn core(&self) -> MutexGuard<'_, DaemonCore> {
        self.core
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn log_write(&self, event: &str, detail: &str) {
        let mut log = self
            .log
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        log.write(event, detail);
    }

    fn request_shutdown(&self, reason: &str) {
        let mut reason_guard = self
            .shutdown_reason
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if reason_guard.is_none() {
            *reason_guard = Some(reason.to_string());
        }
        drop(reason_guard);
        self.shutdown.store(true, Ordering::SeqCst);
    }

    fn shutdown_reason(&self) -> Option<String> {
        self.shutdown_reason
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
}

fn refresh_counts(core: &mut DaemonCore) {
    let mut workers = 0u64;
    let mut queue_depth = 0u64;
    for job in core.jobs.values() {
        if matches!(job.state, JobState::Running | JobState::Adopted) {
            workers += 1;
        }
        if job.state != JobState::Done {
            queue_depth += 1;
        }
    }
    core.state.workers = workers;
    core.state.queue_depth = queue_depth;
}

fn persist_state(shared: &Shared, core: &DaemonCore) {
    let _ = write_state_file(&shared.state_root, &core.state);
}

fn journal_dir(state_root: &Path) -> PathBuf {
    state_root.join("journal")
}

fn prepare_journal_dir(state_root: &Path) -> Result<(), CodexError> {
    let dir = journal_dir(state_root);
    fs::create_dir_all(&dir).map_err(|error| {
        validation(format!(
            "cannot create journal directory `{}`: {error}",
            dir.display()
        ))
    })?;
    let _ = fs::set_permissions(&dir, fs::Permissions::from_mode(0o700));
    Ok(())
}

fn open_journal(path: &Path) -> std::io::Result<File> {
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .open(path)?;
    let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
    Ok(file)
}

fn write_journal_line(file: &mut File, line: &str) -> std::io::Result<()> {
    file.write_all(line.as_bytes())?;
    file.flush()?;
    // fsync per line: small K in the scaffolding seam keeps restart durable with no batching.
    file.sync_data()
}

fn append_checkpoint_record(path: &Path, seq: u64) -> Result<(), CodexError> {
    let mut file = open_journal(path).map_err(|error| {
        validation(format!("cannot open journal `{}`: {error}", path.display()))
    })?;
    let line = format!("{}\n", json!({"checkpoint": true, "seq": seq}));
    write_journal_line(&mut file, &line).map_err(|error| {
        validation(format!(
            "cannot append checkpoint to journal `{}`: {error}",
            path.display()
        ))
    })?;
    Ok(())
}

fn spawn_job_thread(shared: Arc<Shared>, job_id: String, start_seq: u64) {
    let (journal_path, stop) = {
        let core = shared.core();
        let Some(job) = core.jobs.get(&job_id) else {
            return;
        };
        (job.journal_path.clone(), job.stop.clone())
    };
    let thread_shared = shared.clone();
    let thread_id = job_id.clone();
    let handle = thread::spawn(move || {
        let mut file = match open_journal(&journal_path) {
            Ok(file) => file,
            Err(_) => {
                let mut core = thread_shared.core();
                finish_job_locked(&mut core, &thread_id, 0);
                refresh_counts(&mut core);
                persist_state(&thread_shared, &core);
                return;
            }
        };
        let mut seq = start_seq;
        loop {
            if stop.load(Ordering::SeqCst) {
                break;
            }
            let (steps, step_ms, current_state) = {
                let core = thread_shared.core();
                match core.jobs.get(&thread_id) {
                    Some(job) => (job.steps, job.step_ms, job.state),
                    None => break,
                }
            };
            if !matches!(current_state, JobState::Running | JobState::Adopted) {
                break;
            }
            if seq >= steps {
                finish_job(&thread_shared, &thread_id, seq);
                break;
            }
            let next = seq.saturating_add(1);
            let line = format!("{}\n", json!({"seq": next, "text": format!("line {next}")}));
            if write_journal_line(&mut file, &line).is_err() {
                break;
            }
            seq = next;
            {
                let mut core = thread_shared.core();
                if let Some(job) = core.jobs.get_mut(&thread_id) {
                    job.seq = seq;
                }
                if seq >= steps {
                    finish_job_locked(&mut core, &thread_id, seq);
                    refresh_counts(&mut core);
                    persist_state(&thread_shared, &core);
                    break;
                }
            }
            if step_ms > 0 {
                thread::sleep(Duration::from_millis(step_ms));
            }
        }
    });
    let mut core = shared.core();
    if let Some(job) = core.jobs.get_mut(&job_id) {
        job.handle = Some(handle);
    }
}

fn finish_job(shared: &Shared, job_id: &str, seq: u64) {
    let mut core = shared.core();
    finish_job_locked(&mut core, job_id, seq);
    refresh_counts(&mut core);
    persist_state(shared, &core);
}

fn finish_job_locked(core: &mut DaemonCore, job_id: &str, seq: u64) {
    if let Some(job) = core.jobs.get_mut(job_id)
        && matches!(job.state, JobState::Running | JobState::Adopted)
    {
        job.seq = seq;
        job.state = JobState::Done;
        let meta = JobMeta {
            job_id: job.job_id.clone(),
            steps: job.steps,
            step_ms: job.step_ms,
            state: job.state,
            seq: job.seq,
        };
        let _ = write_json_atomic(&job.meta_path, &meta.to_json(), 0o600);
    }
}

fn start_work(shared: &Arc<Shared>, steps: u64, step_ms: u64) -> Result<String, CodexError> {
    prepare_journal_dir(&shared.state_root)?;
    let job_id = {
        let mut core = shared.core();
        core.next_job = core.next_job.saturating_add(1);
        format!("job-{}-{}", std::process::id(), core.next_job)
    };
    let journal_path = journal_dir(&shared.state_root).join(format!("{job_id}.jsonl"));
    let meta_path = journal_dir(&shared.state_root).join(format!("{job_id}.meta.json"));
    let stop = Arc::new(AtomicBool::new(false));
    // Create the journal file up front so the response never points at a missing journal.
    let _ = open_journal(&journal_path).map_err(|error| {
        validation(format!(
            "cannot create journal `{}`: {error}",
            journal_path.display()
        ))
    })?;
    let entry = JobEntry {
        job_id: job_id.clone(),
        steps,
        step_ms,
        state: JobState::Running,
        seq: 0,
        journal_path,
        meta_path,
        stop,
        handle: None,
    };
    write_job_meta(&entry)?;
    {
        let mut core = shared.core();
        core.jobs.insert(job_id.clone(), entry);
        refresh_counts(&mut core);
        persist_state(shared, &core);
    }
    spawn_job_thread(shared.clone(), job_id.clone(), 0);
    Ok(job_id)
}

fn active_job_count(core: &DaemonCore) -> u64 {
    core.jobs
        .values()
        .filter(|job| matches!(job.state, JobState::Running | JobState::Adopted))
        .count() as u64
}

/// Stop running/adopted job threads and append a checkpoint record at each job's last seq.
fn checkpoint_running_jobs(shared: &Shared) -> Vec<HandoffJob> {
    let mut threads: Vec<JoinHandle<()>> = Vec::new();
    {
        let mut core = shared.core();
        for job in core.jobs.values_mut() {
            if matches!(job.state, JobState::Running | JobState::Adopted) {
                job.stop.store(true, Ordering::SeqCst);
                if let Some(handle) = job.handle.take() {
                    threads.push(handle);
                }
            }
        }
    }
    for handle in threads {
        let _ = handle.join();
    }
    let mut adopted = Vec::new();
    {
        let mut core = shared.core();
        let ids: Vec<String> = core
            .jobs
            .iter()
            .filter(|(_, job)| matches!(job.state, JobState::Running | JobState::Adopted))
            .map(|(id, _)| id.clone())
            .collect();
        for id in ids {
            let Some(job) = core.jobs.get_mut(&id) else {
                continue;
            };
            if append_checkpoint_record(&job.journal_path, job.seq).is_ok() {
                job.state = JobState::Checkpointed;
                let meta = JobMeta {
                    job_id: job.job_id.clone(),
                    steps: job.steps,
                    step_ms: job.step_ms,
                    state: job.state,
                    seq: job.seq,
                };
                let _ = write_json_atomic(&job.meta_path, &meta.to_json(), 0o600);
                adopted.push(HandoffJob {
                    job_id: job.job_id.clone(),
                    seq: job.seq,
                });
            }
        }
        refresh_counts(&mut core);
        persist_state(shared, &core);
    }
    adopted
}

fn handle_drain(shared: &Arc<Shared>, timeout_s: u64) -> String {
    {
        let mut core = shared.core();
        core.draining = true;
    }
    shared.log_write("drain", &format!("timeout_s={timeout_s}"));
    let deadline = Instant::now() + Duration::from_secs(timeout_s);
    loop {
        let idle = {
            let core = shared.core();
            active_job_count(&core) == 0
        };
        if idle {
            break;
        }
        if Instant::now() >= deadline {
            let checkpointed = checkpoint_running_jobs(shared);
            shared.log_write(
                "checkpoint",
                &format!(
                    "jobs={}",
                    checkpointed
                        .iter()
                        .map(|job| format!("{}:{}", job.job_id, job.seq))
                        .collect::<Vec<_>>()
                        .join(",")
                ),
            );
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    let core = shared.core();
    let jobs: Vec<Value> = core
        .jobs
        .values()
        .filter(|job| job.state == JobState::Checkpointed)
        .map(|job| json!({"job_id": job.job_id, "seq": job.seq}))
        .collect();
    let journal_flush_seq = core.jobs.values().map(|job| job.seq).max().unwrap_or(0);
    let drained = if jobs.is_empty() {
        "clean"
    } else {
        "checkpointed"
    };
    json!({
        "ok": true,
        "drained": drained,
        "jobs": jobs,
        "journal_flush_seq": journal_flush_seq,
        "from_pid": core.state.pid,
        "generation": core.state.generation,
    })
    .to_string()
}

struct Reply {
    text: String,
    handoff_exit: bool,
}

// ---------------------------------------------------------------------------------------------
// Session journal stream (M7.0 scaffolding; M6 replaces storage, not protocol) — ORD-140
// ---------------------------------------------------------------------------------------------

const SESSION_KINDS: [&str; 3] = ["step", "output", "note"];

fn valid_session_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
}

fn session_path(state_root: &Path, id: &str) -> Option<PathBuf> {
    if !valid_session_id(id) {
        return None;
    }
    Some(journal_dir(state_root).join(format!("session-{id}.jsonl")))
}

fn read_session_records(path: &Path) -> Vec<Value> {
    let Ok(text) = fs::read_to_string(path) else {
        return Vec::new();
    };
    text.lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|value| value.get("seq").and_then(Value::as_u64).is_some())
        .collect()
}

fn session_last(path: &Path) -> (u64, Option<String>) {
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

fn ensure_session_file(path: &Path) -> Result<(), CodexError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| {
            validation(format!(
                "cannot create session journal directory `{}`: {error}",
                parent.display()
            ))
        })?;
        let _ = fs::set_permissions(parent, fs::Permissions::from_mode(0o700));
    }
    open_journal(path)
        .map(|_| ())
        .map_err(|error| validation(format!("cannot open `{}`: {error}", path.display())))
}

fn session_error(code: &str, message: &str) -> String {
    json!({"ok": false, "code": code, "error": code, "message": message}).to_string()
}

fn session_open(shared: &Arc<Shared>, object: &serde_json::Map<String, Value>) -> String {
    let requested = match object.get("id") {
        None | Some(Value::Null) => None,
        Some(Value::String(id)) => Some(id.clone()),
        Some(_) => return session_error("E_VALIDATION", "`id` must be a string"),
    };
    if let Some(id) = &requested
        && !valid_session_id(id)
    {
        return session_error("E_VALIDATION", "invalid session id");
    }
    let _guard = shared
        .session_lock
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let id = if let Some(id) = requested {
        id
    } else {
        let pid = std::process::id();
        let mut n = 1u64;
        loop {
            let candidate = format!("sess-{pid}-{n}");
            let path = session_path(&shared.state_root, &candidate)
                .unwrap_or_else(|| journal_dir(&shared.state_root).join("invalid"));
            if !path.exists() {
                break candidate;
            }
            n = n.saturating_add(1);
        }
    };
    let Some(path) = session_path(&shared.state_root, &id) else {
        return session_error("E_VALIDATION", "invalid session id");
    };
    if let Err(error) = ensure_session_file(&path) {
        return session_error(
            "E_VALIDATION",
            &format!("cannot open session file: {}", error.to_payload().message),
        );
    }
    let (seq, _) = session_last(&path);
    json!({"ok": true, "id": id, "seq": seq}).to_string()
}

fn session_append(shared: &Arc<Shared>, object: &serde_json::Map<String, Value>) -> String {
    let Some(id) = object.get("id").and_then(Value::as_str) else {
        return session_error("E_VALIDATION", "`id` is required");
    };
    if !valid_session_id(id) {
        return session_error("E_VALIDATION", "invalid session id");
    }
    let Some(kind) = object.get("kind").and_then(Value::as_str) else {
        return session_error("E_VALIDATION", "`kind` is required");
    };
    if !SESSION_KINDS.contains(&kind) {
        return session_error("E_VALIDATION", "`kind` must be step, output or note");
    }
    let text = match object.get("text") {
        None | Some(Value::Null) => None,
        Some(Value::String(text)) => Some(text.clone()),
        Some(_) => return session_error("E_VALIDATION", "`text` must be a string"),
    };
    let Some(path) = session_path(&shared.state_root, id) else {
        return session_error("E_VALIDATION", "invalid session id");
    };
    let _guard = shared
        .session_lock
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if !path.is_file() {
        return session_error("E_NOT_FOUND", "session not found");
    }
    let (last_seq, _) = session_last(&path);
    let seq = last_seq.saturating_add(1);
    let mut record = serde_json::Map::new();
    record.insert("seq".to_string(), json!(seq));
    record.insert("ts".to_string(), Value::String(now_iso()));
    record.insert("kind".to_string(), Value::String(kind.to_string()));
    if let Some(text) = text {
        record.insert("text".to_string(), Value::String(text));
    }
    let mut line = Value::Object(record).to_string();
    line.push('\n');
    let result = (|| -> std::io::Result<()> {
        let mut file = open_journal(&path)?;
        file.write_all(line.as_bytes())?;
        file.flush()?;
        // The session record is the durability unit: fsync every appended line.
        file.sync_data()
    })();
    match result {
        Ok(()) => json!({"ok": true, "seq": seq}).to_string(),
        Err(error) => session_error(
            "E_VALIDATION",
            &format!("cannot append session record: {error}"),
        ),
    }
}

fn session_resume(shared: &Arc<Shared>, object: &serde_json::Map<String, Value>) -> String {
    let Some(id) = object.get("id").and_then(Value::as_str) else {
        return session_error("E_VALIDATION", "`id` is required");
    };
    if !valid_session_id(id) {
        return session_error("E_VALIDATION", "invalid session id");
    }
    let since = match object.get("since") {
        None => 0,
        Some(value) => match value.as_u64() {
            Some(since) => since,
            None => return session_error("E_VALIDATION", "`since` must be an unsigned integer"),
        },
    };
    let Some(path) = session_path(&shared.state_root, id) else {
        return session_error("E_VALIDATION", "invalid session id");
    };
    let _guard = shared
        .session_lock
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if !path.is_file() {
        return session_error("E_NOT_FOUND", "session not found");
    }
    let records = read_session_records(&path);
    let last_seq = records
        .iter()
        .filter_map(|record| record.get("seq").and_then(Value::as_u64))
        .max()
        .unwrap_or(0);
    if since > last_seq {
        return session_error(
            "E_VALIDATION",
            &format!("since {since} is beyond last seq {last_seq}"),
        );
    }
    let replay: Vec<Value> = records
        .into_iter()
        .filter(|record| {
            record
                .get("seq")
                .and_then(Value::as_u64)
                .is_some_and(|seq| seq > since)
        })
        .collect();
    json!({
        "ok": true,
        "id": id,
        "since": since,
        "seq": last_seq,
        "records": replay,
        "gap": last_seq.saturating_sub(since),
    })
    .to_string()
}

/// List journaled sessions from disk (`session-<id>.jsonl`), sorted by id.
pub(crate) fn list_sessions(state_root: &Path) -> Result<Vec<Value>, CodexError> {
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
pub(crate) fn read_session_since(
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

fn respond(line: &str, shared: &Arc<Shared>) -> Reply {
    let value: Value = match serde_json::from_str(line) {
        Ok(value) => value,
        Err(_) => {
            return Reply {
                text: json!({"ok": false, "error": "E_PARSE"}).to_string(),
                handoff_exit: false,
            };
        }
    };
    let Some(object) = value.as_object() else {
        return Reply {
            text: json!({"ok": false, "error": "E_NOT_FOUND"}).to_string(),
            handoff_exit: false,
        };
    };
    let reply = match object.get("op").and_then(Value::as_str) {
        Some("ping") => {
            let core = shared.core();
            json!({"ok": true, "pid": core.state.pid}).to_string()
        }
        Some("status") => {
            let mut state = {
                let core = shared.core();
                core.state.to_json()
            };
            state["vault"] = vault_status_json(shared);
            state["leases"] = json!(arbiter_live_json(shared));
            state.to_string()
        }
        Some("lease.acquire") => {
            let keys: Vec<String> = object
                .get("keys")
                .and_then(Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(Value::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default();
            let holder = object
                .get("holder")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            if keys.is_empty() || holder.is_empty() {
                json!({"ok": false, "error": "E_VALIDATION"}).to_string()
            } else {
                let ttl = object
                    .get("ttl_secs")
                    .and_then(Value::as_u64)
                    .unwrap_or(codex_intent::LEASE_TTL_SECS)
                    .max(1);
                let pid = object
                    .get("pid")
                    .and_then(Value::as_u64)
                    .map(|pid| pid as u32);
                let now = now_epoch();
                {
                    let mut slot = shared
                        .arbiter
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    let host = slot.host.clone();
                    match slot
                        .table
                        .acquire(&keys, &holder, ttl, pid, Some(host), now)
                    {
                        Ok(lease) => {
                            arbiter_persist(&shared.state_root, &slot.table);
                            shared.log_write(
                                "lease",
                                &format!(
                                    "acquire token={} holder={} pid={} ttl={} keys={}",
                                    lease.token,
                                    lease.holder,
                                    lease
                                        .pid
                                        .map(|pid| pid.to_string())
                                        .unwrap_or_else(|| "-".to_string()),
                                    lease.ttl_secs,
                                    lease.keys.join(",")
                                ),
                            );
                            json!({"ok": true, "lease": lease}).to_string()
                        }
                        Err(block) => {
                            shared.log_write(
                                "lease",
                                &format!(
                                    "blocked holder={} token={} keys={}",
                                    block.holder,
                                    block.token,
                                    block.keys.join(",")
                                ),
                            );
                            json!({"ok": false, "error": "E_BUSY", "blocked": block}).to_string()
                        }
                    }
                }
            }
        }
        Some("lease.renew") => {
            let token = object.get("token").and_then(Value::as_u64).unwrap_or(0);
            let ttl = object
                .get("ttl_secs")
                .and_then(Value::as_u64)
                .map(|ttl| ttl.max(1));
            let now = now_epoch();
            let renewed = {
                let mut slot = shared
                    .arbiter
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                let renewed = slot.table.renew(token, ttl, now);
                if renewed {
                    arbiter_persist(&shared.state_root, &slot.table);
                }
                renewed
            };
            if renewed {
                shared.log_write("lease", &format!("renew token={token}"));
                json!({"ok": true, "token": token}).to_string()
            } else {
                json!({"ok": false, "error": "E_NOT_FOUND", "token": token}).to_string()
            }
        }
        Some("lease.release") => {
            let token = object.get("token").and_then(Value::as_u64).unwrap_or(0);
            let released = {
                let mut slot = shared
                    .arbiter
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                let released = slot.table.release(token).is_some();
                if released {
                    arbiter_persist(&shared.state_root, &slot.table);
                }
                released
            };
            if released {
                shared.log_write("lease", &format!("release token={token}"));
            }
            json!({"ok": true, "token": token, "released": released}).to_string()
        }
        Some("lease.list") => json!({"ok": true, "leases": arbiter_live_json(shared)}).to_string(),
        Some("vault.status") => {
            let mut value = vault_status_json(shared);
            value["ok"] = json!(true);
            value.to_string()
        }
        Some("vault.get") => {
            let key = object
                .get("key")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let unlocked = shared
                .vault
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .unlocked
                .clone();
            match unlocked {
                None => json!({
                    "ok": false,
                    "error": "E_VAULT_LOCKED",
                    "message": "vault locked — run `codex secret unlock`"
                })
                .to_string(),
                Some(unlocked) => {
                    let path = codex_secrets::vault::default_path(&home_dir());
                    match codex_secrets::Vault::open(&path) {
                        Ok(vault) => match vault.get(&unlocked, &key) {
                            Ok(value) => {
                                json!({"ok": true, "key": key, "value": value}).to_string()
                            }
                            Err(error) => json!({
                                "ok": false,
                                "error": "E_NOT_FOUND",
                                "message": error.to_string()
                            })
                            .to_string(),
                        },
                        Err(error) => json!({
                            "ok": false,
                            "error": "E_FORMAT",
                            "message": error.to_string()
                        })
                        .to_string(),
                    }
                }
            }
        }
        Some("work") => {
            let draining = {
                let core = shared.core();
                core.draining
            };
            if draining {
                json!({"ok": false, "code": "E_RETRY", "retry_after_s": 1}).to_string()
            } else {
                let steps = object.get("steps").and_then(Value::as_u64).unwrap_or(0);
                let step_ms = object.get("step_ms").and_then(Value::as_u64).unwrap_or(0);
                match start_work(shared, steps, step_ms) {
                    Ok(job_id) => {
                        let pid = {
                            let core = shared.core();
                            core.state.pid
                        };
                        json!({"ok": true, "job_id": job_id, "pid": pid}).to_string()
                    }
                    Err(error) => {
                        json!({"ok": false, "error": format!("{}", error.to_payload().code)})
                            .to_string()
                    }
                }
            }
        }
        Some("work_status") => {
            let job_id = object.get("job").and_then(Value::as_str);
            let core = shared.core();
            if let Some(job) = job_id.and_then(|id| core.jobs.get(id)) {
                json!({"state": job.state.name(), "seq": job.seq}).to_string()
            } else if let Some(meta) =
                job_id.and_then(|id| read_job_meta_by_id(&shared.state_root, id))
            {
                json!({"state": meta.state.name(), "seq": meta.seq}).to_string()
            } else {
                json!({"ok": false, "error": "E_NOT_FOUND"}).to_string()
            }
        }
        Some("job_output") => {
            let job_id = object.get("job").and_then(Value::as_str);
            let since = object.get("since").and_then(Value::as_u64).unwrap_or(0);
            let (entry_path, state, last_seq) = {
                let core = shared.core();
                match job_id.and_then(|id| core.jobs.get(id)) {
                    Some(job) => (
                        Some(job.journal_path.clone()),
                        Some(job.state.name()),
                        Some(job.seq),
                    ),
                    None => match job_id.and_then(|id| read_job_meta_by_id(&shared.state_root, id))
                    {
                        Some(meta) => (
                            Some(
                                journal_dir(&shared.state_root)
                                    .join(format!("{}.jsonl", meta.job_id)),
                            ),
                            Some(meta.state.name()),
                            Some(meta.seq),
                        ),
                        None => (None, None, None),
                    },
                }
            };
            match entry_path {
                Some(path) => {
                    let lines = read_job_lines(&path, since);
                    json!({
                        "ok": true,
                        "job": job_id,
                        "state": state,
                        "seq": last_seq,
                        "lines": lines,
                    })
                    .to_string()
                }
                None => json!({"ok": false, "error": "E_NOT_FOUND"}).to_string(),
            }
        }
        Some("drain") => {
            let timeout_s = object
                .get("drain_timeout_s")
                .and_then(Value::as_u64)
                .unwrap_or(60);
            handle_drain(shared, timeout_s)
        }
        Some("handoff_exit") => {
            return Reply {
                text: json!({"ok": true}).to_string(),
                handoff_exit: true,
            };
        }
        Some("session.open") => session_open(shared, object),
        Some("session.append") => session_append(shared, object),
        Some("session.resume") => session_resume(shared, object),
        Some("session.list") => {
            let guard = shared
                .session_lock
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let result = list_sessions(&shared.state_root)
                .map(Value::Array)
                .unwrap_or_else(|error| {
                    json!({"ok": false, "code": "E_VALIDATION", "error": format!("{}", error.to_payload().code)})
                });
            drop(guard);
            result.to_string()
        }
        Some(_) | None => json!({"ok": false, "error": "E_NOT_FOUND"}).to_string(),
    };
    Reply {
        text: reply,
        handoff_exit: false,
    }
}

fn read_job_lines(path: &Path, since: u64) -> Vec<Value> {
    let Ok(text) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let mut lines = Vec::new();
    for line in text.lines() {
        let Ok(value) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        if value.get("checkpoint").and_then(Value::as_bool) == Some(true) {
            continue;
        }
        let Some(seq) = value.get("seq").and_then(Value::as_u64) else {
            continue;
        };
        if seq > since && value.get("text").is_some() {
            lines.push(value);
        }
    }
    lines
}

fn handle_client(stream: UnixStream, shared: Arc<Shared>) {
    let _ = stream.set_read_timeout(Some(CLIENT_TIMEOUT));
    let _ = stream.set_write_timeout(Some(CLIENT_TIMEOUT));
    let Ok(read_stream) = stream.try_clone() else {
        return;
    };
    let mut writer = stream;
    let mut reader = BufReader::new(read_stream);
    let mut line = String::new();
    loop {
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) => break,
            Ok(_) => {
                if line.len() > MAX_LINE {
                    let reply = json!({"ok": false, "error": "E_TOO_LARGE"}).to_string();
                    let _ = writer.write_all(format!("{reply}\n").as_bytes());
                    let _ = writer.flush();
                    break;
                }
                let reply = respond(line.trim(), &shared);
                if writer
                    .write_all(format!("{}\n", reply.text).as_bytes())
                    .is_err()
                {
                    break;
                }
                let _ = writer.flush();
                if reply.handoff_exit {
                    shared.request_shutdown("handoff");
                    break;
                }
            }
            Err(error)
                if error.kind() == std::io::ErrorKind::WouldBlock
                    || error.kind() == std::io::ErrorKind::TimedOut
                    || error.kind() == std::io::ErrorKind::Interrupted =>
            {
                break;
            }
            Err(_) => break,
        }
    }
}

/// The daemon run entry: foreground loop; returns `Ok("")` after a graceful SIGTERM/SIGINT or a
/// handoff exit.
/// `codex daemon run --detach`: spawn the same loop in the background (stdio detached) and print
/// its pid; the child is the plain foreground loop.
fn spawn_detached(
    socket: Option<&str>,
    state_dir: Option<&str>,
    adopt: bool,
) -> Result<String, CodexError> {
    let exe = std::env::current_exe().map_err(|error| {
        CodexError::Coded(codex_proto::ErrorPayload::new(
            codex_proto::ErrorCode::Validation,
            format!("cannot resolve the codex binary for --detach: {error}"),
        ))
    })?;
    let mut command = std::process::Command::new(exe);
    command.arg("daemon").arg("run");
    if let Some(socket) = socket {
        command.arg("--socket").arg(socket);
    }
    if let Some(state_dir) = state_dir {
        command.arg("--state-dir").arg(state_dir);
    }
    if adopt {
        command.arg("--adopt");
    }
    command
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    let child = command.spawn().map_err(|error| {
        CodexError::Coded(codex_proto::ErrorPayload::new(
            codex_proto::ErrorCode::Validation,
            format!("cannot start the detached daemon: {error}"),
        ))
    })?;
    Ok(format!("daemon: detached (pid {})\n", child.id()))
}

pub(crate) fn run_daemon(
    socket_arg: Option<&str>,
    state_dir_arg: Option<&str>,
    adopt: bool,
) -> Result<String, CodexError> {
    let root = resolve_state_root(state_dir_arg)?;
    let state = StateDir::at(&root)?;
    let state_root = state.root().to_path_buf();
    let socket_path = resolve_socket_path(socket_arg, &state_root)?;
    validate_socket_len(&socket_path)?;
    ensure_socket_parent(&socket_path)?;

    let lock = DaemonLock::acquire(&state_root)?;
    let log = DaemonLog::open(&state_root)?;

    // T171: the optional first-start system probe — PATH tools only, once per state root, recorded
    // as the `system-probe` job run (and in the audit log). A failure here never stops the daemon.
    first_start_probe(&state_root);

    // Install the signal handlers before the state file or socket becomes visible, so a signal
    // sent as soon as `daemon.json` appears is handled rather than killing the default action.
    let mut signals = Signals::new([SIGTERM, SIGINT, SIGHUP])
        .map_err(|error| validation(format!("cannot install signal handlers: {error}")))?;
    let (signal_tx, signal_rx) = mpsc::channel();
    let _signal_thread = thread::spawn(move || {
        for signal in signals.forever() {
            if signal_tx.send(signal).is_err() {
                break;
            }
        }
    });

    prepare_socket(&socket_path)?;
    let listener = UnixListener::bind(&socket_path).map_err(|error| {
        validation(format!(
            "cannot bind daemon socket `{}`: {error}",
            socket_path.display()
        ))
    })?;
    {
        let _ = fs::set_permissions(&socket_path, fs::Permissions::from_mode(0o600));
    }
    listener.set_nonblocking(true).map_err(|error| {
        validation(format!(
            "cannot make the daemon socket nonblocking: {error}"
        ))
    })?;

    let handoff = if adopt {
        let Some(handoff) = read_handoff(&state_root)? else {
            drop(listener);
            let _ = fs::remove_file(&socket_path);
            return Err(validation(format!(
                "cannot adopt: handoff `{}` is missing",
                state_root.join("handoff.json").display()
            )));
        };
        Some(handoff)
    } else {
        None
    };

    let started_epoch = now_epoch();
    let generation = match &handoff {
        Some(handoff) if handoff.rolled_back => handoff.generation,
        Some(handoff) => handoff.generation.saturating_add(1),
        None => 0,
    };
    let last_restart = handoff.as_ref().map(|_| rfc3339_utc(started_epoch));
    let rolled_back = handoff.as_ref().is_some_and(|handoff| handoff.rolled_back);
    let data = DaemonState {
        pid: std::process::id(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        binary: resolve_binary(),
        generation,
        started_at: rfc3339_utc(started_epoch),
        started_epoch,
        state_dir: state_root.clone(),
        socket: socket_path.clone(),
        epoch: state.read_epoch().unwrap_or(0),
        workers: 0,
        queue_depth: 0,
        last_restart,
        running: true,
        reloads: 0,
        mode: "foreground",
        rolled_back,
    };

    let mut jobs = HashMap::new();
    if let Some(handoff) = &handoff {
        for job in &handoff.jobs {
            let journal_path = journal_dir(&state_root).join(format!("{}.jsonl", job.job_id));
            let meta_path = journal_dir(&state_root).join(format!("{}.meta.json", job.job_id));
            let meta = read_job_meta(&meta_path).unwrap_or(JobMeta {
                job_id: job.job_id.clone(),
                steps: job.seq,
                step_ms: 0,
                state: JobState::Adopted,
                seq: job.seq,
            });
            let state = if job.seq >= meta.steps {
                JobState::Done
            } else {
                JobState::Adopted
            };
            let entry = JobEntry {
                job_id: job.job_id.clone(),
                steps: meta.steps,
                step_ms: meta.step_ms,
                state,
                seq: job.seq,
                journal_path,
                meta_path,
                stop: Arc::new(AtomicBool::new(false)),
                handle: None,
            };
            let _ = write_job_meta(&entry);
            jobs.insert(job.job_id.clone(), entry);
        }
    }

    if let Err(error) = write_state_file(&state_root, &data) {
        drop(listener);
        let _ = fs::remove_file(&socket_path);
        return Err(error);
    }

    let core = DaemonCore {
        state: data,
        jobs,
        draining: false,
        next_job: 0,
    };
    let arbiter = arbiter_load(&state_root);
    arbiter_persist(&state_root, &arbiter.table);
    let shared = Arc::new(Shared {
        core: Mutex::new(core),
        vault: Mutex::new(vault_slot_init()),
        state_root: state_root.clone(),
        log: Mutex::new(log),
        shutdown: AtomicBool::new(false),
        shutdown_reason: Mutex::new(None),
        session_lock: Mutex::new(()),
        arbiter: Mutex::new(arbiter),
    });
    {
        let vault_state = if shared
            .vault
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .unlocked
            .is_some()
        {
            "state=unlocked"
        } else {
            "state=locked"
        };
        shared.log_write("vault", vault_state);
    }
    {
        let mut core = shared.core();
        refresh_counts(&mut core);
        persist_state(&shared, &core);
        if let Some(handoff) = &handoff {
            shared.log_write(
                "adopt",
                &format!(
                    "from_pid={} to_binary={} generation={} started_at={} jobs={} journal_flush_seq={} rolled_back={}",
                    handoff
                        .from_pid
                        .map(|pid| pid.to_string())
                        .unwrap_or_else(|| "?".to_string()),
                    handoff.to_binary,
                    handoff.generation,
                    handoff.started_at,
                    handoff.jobs.len(),
                    handoff.journal_flush_seq,
                    handoff.rolled_back
                ),
            );
        }
    }
    shared.log_write(
        "start",
        &format!(
            "pid={} version={} socket={}",
            std::process::id(),
            env!("CARGO_PKG_VERSION"),
            socket_path.display()
        ),
    );

    // Start resume threads for adopted jobs after the state file and socket are live.
    let resume_ids: Vec<(String, u64)> = {
        let core = shared.core();
        core.jobs
            .iter()
            .filter(|(_, job)| job.state == JobState::Adopted)
            .map(|(id, job)| (id.clone(), job.seq))
            .collect()
    };
    for (job_id, seq) in resume_ids {
        spawn_job_thread(shared.clone(), job_id, seq);
    }

    // The cron scheduler runs inside the daemon (not a separate process): a background thread
    // with its own current-thread runtime; scheduler-driven runs go to the audit log.
    let cron_stop = Arc::new(AtomicBool::new(false));
    let cron_handle = {
        let stop = cron_stop.clone();
        thread::spawn(move || {
            let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            else {
                return;
            };
            rt.block_on(async move {
                let hook: codex_cron::RunHook = Arc::new(|name: &str, run: &codex_jobs::JobRun| {
                    if let Ok(root) = crate::audit_cmd::state_root() {
                        let (result, code) = if run.status == "success" {
                            ("ok", None)
                        } else {
                            ("error", Some(run.status.clone()))
                        };
                        let _ = codex_mcp::append_call(
                            &root,
                            "cron",
                            "job.run",
                            Some(format!("job.{name}")),
                            result,
                            code,
                            run.duration_ms,
                            Vec::new(),
                        );
                    }
                });
                let scheduler = codex_cron::CronScheduler::new(codex_jobs::JobStore::new(
                    codex_jobs::config_home(),
                ))
                .with_run_hook(hook);
                if scheduler.start().await.is_err() {
                    return;
                }
                while !stop.load(Ordering::SeqCst) {
                    tokio::time::sleep(Duration::from_millis(250)).await;
                }
                scheduler.stop().await;
            });
        })
    };

    loop {
        loop {
            match listener.accept() {
                Ok((stream, _)) => {
                    let shared = shared.clone();
                    thread::spawn(move || handle_client(stream, shared));
                }
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => break,
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(_) => break,
            }
        }
        if shared.shutdown.load(Ordering::SeqCst) {
            break;
        }
        match signal_rx.recv_timeout(IDLE_WAIT) {
            Ok(signal) if signal == SIGTERM || signal == SIGINT => {
                let name = if signal == SIGTERM {
                    "SIGTERM"
                } else {
                    "SIGINT"
                };
                shared.log_write("signal", &format!("signal={name}"));
                shared.request_shutdown("signal");
                break;
            }
            Ok(signal) if signal == SIGHUP => {
                let reloaded = reload_config();
                {
                    let mut core = shared.core();
                    core.state.reloads = core.state.reloads.saturating_add(1);
                    let reloads = core.state.reloads;
                    persist_state(&shared, &core);
                    shared.log_write(
                        "reload",
                        &format!(
                            "reloads={} config={} found={} bytes={}",
                            reloads,
                            reloaded.path.display(),
                            reloaded.found,
                            reloaded.bytes
                        ),
                    );
                }
            }
            Ok(_) => {}
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }

    // Graceful shutdown: stop/join job threads and the cron scheduler, close the listener, clean
    // the socket, mark the state stopped, log, then drop the lock guard (which removes
    // `daemon.lock`). Exit status 0.
    cron_stop.store(true, Ordering::SeqCst);
    let _ = cron_handle.join();
    let handles: Vec<JoinHandle<()>> = {
        let mut core = shared.core();
        for job in core.jobs.values_mut() {
            job.stop.store(true, Ordering::SeqCst);
        }
        core.jobs
            .values_mut()
            .filter_map(|job| job.handle.take())
            .collect()
    };
    for handle in handles {
        let _ = handle.join();
    }
    drop(listener);
    {
        let mut slot = shared
            .vault
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if slot.unlocked.take().is_some() {
            slot.entries.clear();
            shared.log_write("vault", "state=zeroized");
        }
    }
    let _ = fs::remove_file(&socket_path);
    {
        let mut core = shared.core();
        core.state.running = false;
        persist_state(&shared, &core);
    }
    let reason = shared
        .shutdown_reason()
        .unwrap_or_else(|| "signal".to_string());
    if reason == "handoff" {
        shared.log_write("handoff", "exit=0");
    }
    shared.log_write("shutdown", &format!("pid={} status=0", std::process::id()));
    drop(lock);
    Ok(String::new())
}

/// Send one JSON line to the running daemon's socket (resolved from `CODEX_SOCKET` / the state
/// root) and return the parsed reply; `None` when the daemon is not running.
pub(crate) fn socket_call(request: &str) -> Option<Value> {
    let state_root = resolve_state_root(None).ok()?;
    let path = resolve_socket_path(None, &state_root).ok()?;
    let mut stream = UnixStream::connect(path).ok()?;
    let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(500)));
    stream.write_all(request.as_bytes()).ok()?;
    stream.write_all(b"\n").ok()?;
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    serde_json::from_str(line.trim()).ok()
}

/// Query the socket `status` endpoint with short timeouts.
fn query_socket_status(path: &Path) -> Option<Value> {
    let mut stream = UnixStream::connect(path).ok()?;
    let _ = stream.set_read_timeout(Some(Duration::from_millis(300)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(300)));
    stream.write_all(b"{\"op\":\"status\"}\n").ok()?;
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    let value: Value = serde_json::from_str(line.trim()).ok()?;
    if value.is_object() { Some(value) } else { None }
}

/// Probe the daemon for `codex service status`: read `daemon.json`, then query the live socket
/// (using the socket recorded in `daemon.json` when it differs from the default) with short
/// timeouts. Missing facts stay `None`/false — no failure without a daemon.
pub(crate) fn probe_daemon(state_dir: &Path, default_socket: &Path) -> DaemonStatus {
    let state_path = state_dir.join("daemon.json");
    let file_state = fs::read_to_string(&state_path)
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok());

    let mut info = DaemonStatus {
        socket: default_socket.display().to_string(),
        ..DaemonStatus::default()
    };
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(socket) = file_state
        .as_ref()
        .and_then(|value| value.get("socket"))
        .and_then(Value::as_str)
    {
        candidates.push(PathBuf::from(socket));
    }
    if !candidates
        .iter()
        .any(|candidate| candidate == default_socket)
    {
        candidates.push(default_socket.to_path_buf());
    }
    for candidate in candidates {
        if let Some(status) = query_socket_status(&candidate) {
            info.live = true;
            info.socket = candidate.display().to_string();
            apply_daemon_value(&mut info, &status, true);
            break;
        }
    }
    if !info.live
        && let Some(state) = &file_state
    {
        let running = state
            .get("running")
            .and_then(Value::as_bool)
            .unwrap_or(true);
        if running {
            if let Some(socket) = state.get("socket").and_then(Value::as_str) {
                info.socket = socket.to_string();
            }
            apply_daemon_value(&mut info, state, false);
            info.running = true;
        }
    }
    info
}

fn apply_daemon_value(info: &mut DaemonStatus, value: &Value, live: bool) {
    if let Some(vault) = value.get("vault") {
        info.vault = Some(vault.clone());
    }
    if let Some(leases) = value.get("leases").and_then(Value::as_array) {
        info.leases = leases.clone();
    }
    if let Some(pid) = value
        .get("pid")
        .and_then(Value::as_u64)
        .map(|pid| pid as u32)
    {
        info.pid = Some(pid);
    }
    info.running = value
        .get("running")
        .and_then(Value::as_bool)
        .unwrap_or(live);
    if let Some(uptime) = value.get("uptime_s").and_then(Value::as_u64) {
        info.uptime_s = Some(uptime);
    }
    if let Some(version) = value.get("version").and_then(Value::as_str) {
        info.version = Some(version.to_string());
    }
    if let Some(socket) = value.get("socket").and_then(Value::as_str) {
        info.socket = socket.to_string();
    }
    if info.live || live {
        info.workers = Some(value.get("workers").and_then(Value::as_u64).unwrap_or(0));
        info.queue_depth = Some(
            value
                .get("queue_depth")
                .and_then(Value::as_u64)
                .unwrap_or(0),
        );
        info.reloads = Some(value.get("reloads").and_then(Value::as_u64).unwrap_or(0));
        info.uptime_s = Some(value.get("uptime_s").and_then(Value::as_u64).unwrap_or(0));
    } else {
        info.workers = value.get("workers").and_then(Value::as_u64);
        info.queue_depth = value.get("queue_depth").and_then(Value::as_u64);
        info.reloads = value.get("reloads").and_then(Value::as_u64);
    }
    if let Some(last) = value.get("last_restart")
        && !last.is_null()
    {
        info.last_restart = Some(last.clone());
    }
}

/// `codex daemon segment [--json] [--cols N] [--motion …] [--state <json>]`.
fn run_segment(
    json_output: bool,
    cols: Option<u16>,
    motion: Option<DaemonMotionArg>,
    state_arg: Option<&str>,
) -> Result<String, CodexError> {
    let mut input = if let Some(state_arg) = state_arg {
        let text = if state_arg.trim_start().starts_with('{') {
            state_arg.to_string()
        } else {
            fs::read_to_string(state_arg).map_err(|error| {
                validation(format!("cannot read segment state `{state_arg}`: {error}"))
            })?
        };
        let value: Value = serde_json::from_str(&text)
            .map_err(|error| validation(format!("cannot parse segment state JSON: {error}")))?;
        segment::parse_input(&value)?
    } else {
        SegmentInput {
            own: SegmentOwn::Idle,
            cols: 120,
            motion: SegmentMotion::Full,
        }
    };
    if let Some(cols) = cols {
        input.cols = cols;
    }
    if let Some(motion) = motion {
        input.motion = match motion {
            DaemonMotionArg::Full => SegmentMotion::Full,
            DaemonMotionArg::Minimal => SegmentMotion::Minimal,
            DaemonMotionArg::Reduced => SegmentMotion::Reduced,
        };
    }
    let output = segment::render(&input);
    if json_output {
        let mut text = serde_json::to_string(&output.to_json())
            .map_err(|error| validation(format!("cannot render segment JSON: {error}")))?;
        text.push('\n');
        Ok(text)
    } else {
        Ok(format!("{}\n", output.display()))
    }
}

fn now_epoch() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

fn rfc3339_utc(epoch: u64) -> String {
    let days = (epoch / 86_400) as i64;
    let secs = epoch % 86_400;
    let (year, month, day) = civil_from_days(days);
    let hour = secs / 3_600;
    let minute = (secs % 3_600) / 60;
    let second = secs % 60;
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

fn civil_from_days(days_since_epoch: i64) -> (i64, u32, u32) {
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

/// The optional first-start system probe (T171): on a state root that has never been probed, list
/// the well-known tools found on PATH, record it as the `system-probe` job run and write the
/// marker. Never spawns a tool and never fails the daemon.
fn first_start_probe(state_root: &std::path::Path) {
    let marker = state_root.join("first-start-probe.json");
    if marker.exists() {
        return;
    }
    let path = std::env::var("PATH").unwrap_or_default();
    let probe = codex_toolchain::probe_system(&path);
    let Ok(json) = serde_json::to_string(&probe) else {
        return;
    };
    let _ = std::fs::write(&marker, &json);
    if let Ok(run) = codex_jobs::record_probe_run("system-probe", json) {
        crate::job_cmd::record_job_audit("daemon", "system-probe", &run);
    }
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
