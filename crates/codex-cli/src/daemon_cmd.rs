//! `codex daemon` — the supervised foreground daemon (`daemon run`) and the pure daemon-segment
//! renderer entry (`daemon segment`) (M7.0-DoR D4; §18.4, §18.6, §21.7.2, §21.19; ORD-138).
//!
//! `daemon run` takes the single-instance lock `<state>/daemon.lock` (0600, plain pid), binds the
//! Unix socket (0600), writes `<state>/daemon.json` (0600, atomic), appends to
//! `<state>/logs/daemon.log` (0600) and serves a line-delimited JSON endpoint:
//! `{"op":"ping"}` → `{"ok":true,"pid":N}`; `{"op":"status"}` → the daemon state object with
//! `uptime_s` recomputed; anything else → `{"ok":false,"error":"E_NOT_FOUND"}`; a malformed JSON
//! line → `{"ok":false,"error":"E_PARSE"}` and the loop stays alive. SIGTERM/SIGINT log the
//! signal, remove the socket, rewrite `daemon.json` with `running:false`, release the lock and
//! exit 0 (launchd `KeepAlive.SuccessfulExit=false` parks it); SIGHUP re-reads `config.toml`
//! (recorded path/bytes), bumps `reloads`, rewrites `daemon.json` and logs. Idle is a 50 ms
//! `recv_timeout` plus nonblocking `accept` (no busy-spin); nothing redraws while idle.
//!
//! Default socket: `CODEX_SOCKET`, else the §18.3 rule — Linux `$XDG_RUNTIME_DIR/codex/daemon.sock`
//! (fallback `<state>/run/daemon.sock`, then `/tmp/codex-<uid>/daemon.sock` over `sun_path`);
//! macOS `~/Library/Runtime/codex/daemon.sock` (never `$TMPDIR`, fallback over 103 bytes). The
//! socket path is rejected with `E_UNSAFE_PATH` when it exceeds the `sun_path` limit.
//! Log rotation is not in this task.

use std::env;
use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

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

/// The daemon's own state document (`daemon.json` and the socket `status` reply).
#[derive(Debug, Clone)]
struct DaemonState {
    pid: u32,
    version: String,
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
}

impl DaemonState {
    fn uptime_s(&self) -> u64 {
        now_epoch().saturating_sub(self.started_epoch)
    }

    fn to_json(&self) -> Value {
        json!({
            "pid": self.pid,
            "version": self.version,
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
}

/// Entry point from `main` for `codex daemon`.
pub(crate) fn run_command(command: DaemonCommand) -> Result<String, CodexError> {
    match command {
        DaemonCommand::Run { socket, state_dir } => {
            run_daemon(socket.as_deref(), state_dir.as_deref())
        }
        DaemonCommand::Segment {
            json,
            cols,
            motion,
            state,
        } => run_segment(json, cols, motion, state.as_deref()),
    }
}

/// The daemon run entry: foreground loop; returns `Ok("")` after a graceful SIGTERM/SIGINT.
pub(crate) fn run_daemon(
    socket_arg: Option<&str>,
    state_dir_arg: Option<&str>,
) -> Result<String, CodexError> {
    let root = resolve_state_root(state_dir_arg)?;
    let state = StateDir::at(&root)?;
    let state_root = state.root().to_path_buf();
    let socket_path = resolve_socket_path(socket_arg, &state_root)?;
    validate_socket_len(&socket_path)?;
    ensure_socket_parent(&socket_path)?;

    let lock = DaemonLock::acquire(&state_root)?;
    let mut log = DaemonLog::open(&state_root)?;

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

    let started_epoch = now_epoch();
    let mut data = DaemonState {
        pid: std::process::id(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        started_at: rfc3339_utc(started_epoch),
        started_epoch,
        state_dir: state_root.clone(),
        socket: socket_path.clone(),
        epoch: state.read_epoch().unwrap_or(0),
        workers: 0,
        queue_depth: 0,
        last_restart: None,
        running: true,
        reloads: 0,
        mode: "foreground",
    };
    if let Err(error) = write_state_file(&state_root, &data) {
        drop(listener);
        let _ = fs::remove_file(&socket_path);
        return Err(error);
    }
    log.write(
        "start",
        &format!(
            "pid={} version={} socket={}",
            data.pid,
            data.version,
            socket_path.display()
        ),
    );

    loop {
        loop {
            match listener.accept() {
                Ok((stream, _)) => handle_client(stream, &data),
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => break,
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(_) => break,
            }
        }
        match signal_rx.recv_timeout(IDLE_WAIT) {
            Ok(signal) if signal == SIGTERM || signal == SIGINT => {
                let name = if signal == SIGTERM {
                    "SIGTERM"
                } else {
                    "SIGINT"
                };
                log.write("signal", &format!("signal={name}"));
                break;
            }
            Ok(signal) if signal == SIGHUP => {
                let reloaded = reload_config();
                data.reloads = data.reloads.saturating_add(1);
                write_state_file(&state_root, &data)?;
                log.write(
                    "reload",
                    &format!(
                        "reloads={} config={} found={} bytes={}",
                        data.reloads,
                        reloaded.path.display(),
                        reloaded.found,
                        reloaded.bytes
                    ),
                );
            }
            Ok(_) => {}
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }

    // Graceful shutdown: close the listener, clean the socket, mark the state stopped, log,
    // then drop the lock guard (which removes `daemon.lock`). Exit status is 0 by design.
    drop(listener);
    let _ = fs::remove_file(&socket_path);
    data.running = false;
    let _ = write_state_file(&state_root, &data);
    log.write("shutdown", &format!("pid={} status=0", data.pid));
    drop(lock);
    Ok(String::new())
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

fn kill_program() -> &'static str {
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
        let line = format!("{} {event} {detail}\n", rfc3339_utc(now_epoch()));
        let _ = self.file.write_all(line.as_bytes());
        let _ = self.file.flush();
    }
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
    if let Ok(metadata) = fs::symlink_metadata(&path)
        && metadata.file_type().is_symlink()
    {
        return Err(coded(
            ErrorCode::UnsafePath,
            format!(
                "daemon state file `{}` is a symlink; refusing to write",
                path.display()
            ),
        ));
    }
    let mut text = serde_json::to_string_pretty(&data.to_json())
        .map_err(|error| validation(format!("cannot encode daemon state: {error}")))?;
    text.push('\n');
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let temp = state_root.join(format!(".daemon.json.{}.{nanos}.tmp", std::process::id()));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temp)
        .map_err(|error| {
            validation(format!(
                "cannot create daemon state temp file `{}`: {error}",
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
            "cannot write daemon state `{}`: {error}",
            path.display()
        )));
    }
    if let Err(error) = fs::rename(&temp, &path) {
        let _ = fs::remove_file(&temp);
        return Err(validation(format!(
            "cannot install daemon state `{}`: {error}",
            path.display()
        )));
    }
    let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
    Ok(())
}

fn handle_client(stream: UnixStream, data: &DaemonState) {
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
                let reply = respond(line.trim(), data);
                if writer.write_all(format!("{}\n", reply).as_bytes()).is_err() {
                    break;
                }
                let _ = writer.flush();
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

fn respond(line: &str, data: &DaemonState) -> String {
    let value: Value = match serde_json::from_str(line) {
        Ok(value) => value,
        Err(_) => return json!({"ok": false, "error": "E_PARSE"}).to_string(),
    };
    let Some(object) = value.as_object() else {
        return json!({"ok": false, "error": "E_NOT_FOUND"}).to_string();
    };
    match object.get("op").and_then(Value::as_str) {
        Some("ping") => json!({"ok": true, "pid": data.pid}).to_string(),
        Some("status") => data.to_json().to_string(),
        Some(_) => json!({"ok": false, "error": "E_NOT_FOUND"}).to_string(),
        None => json!({"ok": false, "error": "E_NOT_FOUND"}).to_string(),
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timestamps_are_rfc3339_utc() {
        assert_eq!(rfc3339_utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(rfc3339_utc(1_700_000_000), "2023-11-14T22:13:20Z");
    }

    #[test]
    fn socket_reply_shapes_are_stable() {
        let data = DaemonState {
            pid: 7,
            version: "0.0.1".to_string(),
            started_at: "2026-12-30T00:00:00Z".to_string(),
            started_epoch: now_epoch(),
            state_dir: PathBuf::from("/tmp/state"),
            socket: PathBuf::from("/tmp/daemon.sock"),
            epoch: 0,
            workers: 0,
            queue_depth: 0,
            last_restart: None,
            running: true,
            reloads: 0,
            mode: "foreground",
        };
        let ping: Value = serde_json::from_str(&respond("{\"op\":\"ping\"}", &data)).expect("ping");
        assert_eq!(ping["ok"], true);
        assert_eq!(ping["pid"], 7);
        let status: Value =
            serde_json::from_str(&respond("{\"op\":\"status\"}", &data)).expect("status");
        assert_eq!(status["pid"], 7);
        assert!(status["uptime_s"].as_u64().is_some());
        let missing: Value =
            serde_json::from_str(&respond("{\"op\":\"nope\"}", &data)).expect("no");
        assert_eq!(missing["ok"], false);
        assert_eq!(missing["error"], "E_NOT_FOUND");
        let parse: Value = serde_json::from_str(&respond("{not json", &data)).expect("parse");
        assert_eq!(parse["ok"], false);
        assert_eq!(parse["error"], "E_PARSE");
    }
}
