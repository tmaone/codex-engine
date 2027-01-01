//! `codex daemon` — the engine's *client* side after ORD-195 (T199): `daemon run` execs the
//! `codexd` engine binary with the same arguments (`--detach`, `--adopt`, `--socket`,
//! `--state-dir`); the lease, sessions, journal and check verbs talk to the engine over its
//! socket (through `codex-client`, with the protocol handshake) or read the state files directly.
//! The engine itself (the control RPC, the arbiter, the scheduler, the vault slot) lives in
//! `crates/codex-daemon`.

use std::env;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::Duration;

use codex_client::state::{
    list_sessions, read_session_since, resolve_socket_path, resolve_state_root,
};
use codex_proto::{CodexError, ErrorCode, ErrorPayload};
use serde_json::{Value, json};

use crate::cli::{DaemonCommand, DaemonMotionArg};
use crate::segment::{self, SegmentInput, SegmentMotion, SegmentOwn};

// the shared state-file helpers service_cmd and the upgrade seam still reach through this module
pub(crate) use codex_client::state::{append_log_line, now_iso, write_json_atomic};

fn coded(code: ErrorCode, message: impl Into<String>) -> CodexError {
    CodexError::Coded(ErrorPayload::new(code, message))
}

fn validation(message: impl Into<String>) -> CodexError {
    coded(ErrorCode::Validation, message)
}

/// `codex daemon run ...` — the engine moved to `codexd` (ORD-195): replace this process with the
/// engine binary, same arguments (`--socket`, `--state-dir`, `--adopt`, `--detach`), so the pid,
/// the signals and the exit status are the engine's own.
fn exec_codexd(
    socket: Option<&str>,
    state_dir: Option<&str>,
    adopt: bool,
    detach: bool,
) -> Result<String, CodexError> {
    use std::os::unix::process::CommandExt;
    let binary = codexd_path();
    if !binary.is_file() {
        return Err(CodexError::Coded(
            ErrorPayload::new(
                ErrorCode::Validation,
                format!(
                    "E_DAEMON_DOWN: the codex engine binary `codexd` was not found at {}",
                    binary.display()
                ),
            )
            .with_hint(
                "build the engine: `cargo build -p codex-daemon` (it is installed beside `codex`)"
                    .to_string(),
            ),
        ));
    }
    let mut command = Command::new(&binary);
    command.arg("run");
    if let Some(socket) = socket {
        command.arg("--socket").arg(socket);
    }
    if let Some(state_dir) = state_dir {
        command.arg("--state-dir").arg(state_dir);
    }
    if adopt {
        command.arg("--adopt");
    }
    if detach {
        command.arg("--detach");
    }
    let error = command.exec();
    Err(validation(format!(
        "cannot exec the codex engine `{}`: {error}",
        binary.display()
    )))
}

/// Where `codexd` lives: `$CODEXD` overrides; the default is the engine binary beside `codex`.
pub(crate) fn codexd_path() -> PathBuf {
    if let Some(explicit) = env::var_os("CODEXD")
        && !explicit.is_empty()
    {
        return PathBuf::from(explicit);
    }
    match env::current_exe() {
        Ok(exe) => exe.with_file_name("codexd"),
        Err(_) => PathBuf::from("codexd"),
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
    /// The keystore facts from the engine (`{"state": "absent"|"locked"|"unlocked", …}` — 2-R101 §8.1)
    pub keystore: Option<Value>,
    /// The engine's roles (ORD-197): node, models, mounts, scheduler, arbiter, index, idle.
    pub roles: Option<Value>,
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
        } => exec_codexd(socket.as_deref(), state_dir.as_deref(), adopt, detach),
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
    let reply = socket_try(&acquire.to_string())?.ok_or_else(|| {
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
pub(crate) fn kill_program() -> &'static str {
    for candidate in ["/bin/kill", "/usr/bin/kill"] {
        if Path::new(candidate).is_file() {
            return candidate;
        }
    }
    "kill"
}
/// Send one JSON line to the running daemon's socket (resolved from `CODEX_SOCKET` / the state
/// root) and return the parsed reply; `None` when the daemon is not running.
pub(crate) fn socket_call(request: &str) -> Option<Value> {
    socket_try(request).ok().flatten()
}

/// Auto-spawn (ORD-197; §6.2): the first client that finds no engine starts one — `codexd run
/// --detach` with the socket and state dir this client resolved — and waits for it to answer
/// `ping` with backoff (30 ms doubling to 400 ms, ≤ 2.5 s). Returns the engine pid.
fn autospawn_engine(state_root: &Path, socket: &Path) -> Result<u32, CodexError> {
    let binary = codexd_path();
    if !binary.is_file() {
        return Err(CodexError::Coded(
            ErrorPayload::new(
                ErrorCode::Validation,
                format!(
                    "E_DAEMON_DOWN: no engine is answering and there is no `codexd` at {} to start one",
                    binary.display()
                ),
            )
            .with_hint(
                "build the engine: `cargo build -p codex-daemon` (or set CODEXD)".to_string(),
            ),
        ));
    }
    // `--detach` returns at once with the pid line; the socket comes up a moment later.
    Command::new(&binary)
        .arg("run")
        .arg("--detach")
        .arg("--socket")
        .arg(socket)
        .arg("--state-dir")
        .arg(state_root)
        .output()
        .map_err(|error| {
            validation(format!(
                "cannot start the engine `{}`: {error}",
                binary.display()
            ))
        })?;
    let mut delay = Duration::from_millis(30);
    let deadline = std::time::Instant::now() + Duration::from_millis(2500);
    loop {
        if let Ok(mut client) = codex_client::Client::connect(socket)
            && let Ok(reply) = client.call_line("{\"op\":\"ping\"}")
            && let Some(pid) = reply.get("pid").and_then(Value::as_u64)
        {
            return Ok(pid as u32);
        }
        if std::time::Instant::now() >= deadline {
            return Err(CodexError::Coded(
                ErrorPayload::new(
                    ErrorCode::Validation,
                    format!(
                        "E_DAEMON_DOWN: the engine was started but did not answer on {}",
                        socket.display()
                    ),
                )
                .with_hint("check the engine log: `codex daemon log`".to_string()),
            ));
        }
        std::thread::sleep(delay);
        delay = (delay * 2).min(Duration::from_millis(400));
    }
}

/// Like [`socket_call`], but an engine that answers the handshake with a protocol the client does
/// not speak is the typed `E_PROTOCOL_MISMATCH` error instead of "no engine". With no engine
/// answering, the first client starts one (auto-spawn, ORD-197) and retries; a missing engine
/// binary is the typed `E_DAEMON_DOWN`.
pub(crate) fn socket_try(request: &str) -> Result<Option<Value>, CodexError> {
    let Ok(state_root) = resolve_state_root(None) else {
        return Ok(None);
    };
    let Ok(path) = resolve_socket_path(None, &state_root) else {
        return Ok(None);
    };
    let mut spawned = false;
    loop {
        match codex_client::Client::connect(&path) {
            Ok(mut client) => {
                return client
                    .call_line(request)
                    .map(Some)
                    .map_err(|error| error.to_codex_error());
            }
            Err(error @ codex_client::ClientError::Protocol { .. }) => {
                return Err(error.to_codex_error());
            }
            Err(_) if !spawned => {
                autospawn_engine(&state_root, &path)?;
                spawned = true;
            }
            Err(_) => return Ok(None),
        }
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
    if let Some(vault) = value.get("vault") {
        info.vault = Some(vault.clone());
    }
    if let Some(keystore) = value.get("keystore") {
        info.keystore = Some(keystore.clone());
    }
    if let Some(roles) = value.get("roles") {
        info.roles = Some(roles.clone());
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
