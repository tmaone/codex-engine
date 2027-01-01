//! The engine: the per-user daemon runtime moved out of `codex-cli` (ORD-195 / T199). The
//! control socket server (`respond`, `handle_client`), the lease arbiter, the work/journal seam
//! and its threads, the session journal stream, the vault slot, the cron scheduler thread, the
//! single-instance lock and `run_daemon`. The binary is `codexd`.

use std::collections::HashMap;
use std::env;
use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, mpsc};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use codex_client::state::{
    DaemonLog, DaemonState, HandoffJob, JobEntry, JobMeta, JobState, SESSION_KINDS,
    ensure_socket_parent, env_nonempty, home_dir, journal_dir, list_sessions, now_epoch, now_iso,
    read_handoff, read_job_meta, read_job_meta_by_id, read_session_records, resolve_socket_path,
    resolve_state_root, rfc3339_utc, session_last, session_path, valid_session_id,
    validate_socket_len, write_job_meta, write_json_atomic,
};
use codex_proto::{CodexError, ErrorCode, ErrorPayload};
use codex_write::StateDir;
use serde_json::{Value, json};
use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
use signal_hook::iterator::Signals;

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
struct ReloadedConfig {
    path: PathBuf,
    found: bool,
    bytes: usize,
    settings: DaemonSettings,
}

/// The daemon's runtime settings, read from `config.toml`'s `[daemon]` table (ORD-197). SIGHUP
/// re-reads them; `daemon.mode` and the unit command stay the installer's business.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct DaemonSettings {
    /// `daemon.idle_stop_s`: exit 0 after this many seconds idle with no live lease and no
    /// running job (0 = never; the default).
    idle_stop_s: u64,
    /// `daemon.models_idle_unload_s`: unload the model scratchpad after this many idle seconds
    /// (round-14: 30 s). `codexd` does not host the models role yet (ORD-200), so the sweep is a
    /// logged no-op today — the number and the timer are the policy the models role inherits.
    models_idle_unload_s: u64,
}

/// Round-14 (§6.2): the model scratchpad is unloaded after 30 s idle.
const DEFAULT_MODELS_IDLE_UNLOAD_S: u64 = 30;

impl Default for DaemonSettings {
    fn default() -> Self {
        Self {
            idle_stop_s: 0,
            models_idle_unload_s: DEFAULT_MODELS_IDLE_UNLOAD_S,
        }
    }
}

/// The config root: `CODEX_CONFIG_HOME` → `XDG_CONFIG_HOME/codex` → `~/.config/codex`.
fn config_root() -> PathBuf {
    if let Some(root) = env_nonempty("CODEX_CONFIG_HOME") {
        PathBuf::from(root)
    } else if let Some(xdg) = env_nonempty("XDG_CONFIG_HOME") {
        PathBuf::from(xdg).join("codex")
    } else {
        home_dir().join(".config/codex")
    }
}

impl DaemonSettings {
    /// Read `[daemon]` from `config.toml` — a missing file or a bad value is the default, never
    /// a failed start (the daemon must come up on a broken config; `codex config` reports it).
    fn load(path: &Path) -> Self {
        let mut settings = Self::default();
        let Ok(text) = fs::read_to_string(path) else {
            return settings;
        };
        let Ok(table) = text.parse::<toml::Table>() else {
            return settings;
        };
        if let Some(daemon) = table.get("daemon").and_then(toml::Value::as_table) {
            if let Some(value) = daemon.get("idle_stop_s").and_then(toml::Value::as_integer) {
                settings.idle_stop_s = u64::try_from(value).unwrap_or(0);
            }
            if let Some(value) = daemon
                .get("models_idle_unload_s")
                .and_then(toml::Value::as_integer)
            {
                settings.models_idle_unload_s = u64::try_from(value).unwrap_or(0);
            }
        }
        settings
    }
}

/// SIGHUP reload: re-read `config.toml` (path recorded) and the setting files; the daemon's
/// mutable settings are `reloads`, the config read itself and the idle policy.
fn reload_config() -> ReloadedConfig {
    let path = config_root().join("config.toml");
    let settings = DaemonSettings::load(&path);
    match fs::read(&path) {
        Ok(bytes) => ReloadedConfig {
            path,
            found: true,
            bytes: bytes.len(),
            settings,
        },
        Err(_) => ReloadedConfig {
            path,
            found: false,
            bytes: 0,
            settings,
        },
    }
}

fn write_state_file(state_root: &Path, data: &DaemonState) -> Result<(), CodexError> {
    let path = state_root.join("daemon.json");
    write_json_atomic(&path, &data.to_json(), 0o600)
}
struct DaemonCore {
    state: DaemonState,
    jobs: HashMap<String, JobEntry>,
    draining: bool,
    next_job: u64,
}

/// The daemon-held DEK: unlocked for the daemon's lifetime, zeroized on stop. `codexd` starts
/// with the vault locked when the OS credential store cannot be read (a LaunchDaemon at boot
/// runs before login, the login keychain is locked — 2-R101 §8.1): the engine still starts and
/// reports `keystore: locked`, and the unlock is retried lazily on the first client call.
struct VaultSlot {
    unlocked: Option<codex_secrets::Unlocked>,
    entries: Vec<String>,
    /// How the DEK was unlocked (`keychain`, `prompt`, `env`, `lazy`), `None` while locked.
    via: Option<&'static str>,
    /// The vault file exists on disk.
    present: bool,
    /// The last lazy unlock attempt (throttles the retries to one a second).
    last_attempt: Option<Instant>,
}

fn vault_slot_init() -> VaultSlot {
    let mut slot = VaultSlot {
        unlocked: None,
        entries: Vec::new(),
        via: None,
        present: false,
        last_attempt: None,
    };
    let path = codex_secrets::vault::default_path(&home_dir());
    if !path.is_file() {
        return slot;
    }
    slot.present = true;
    let Ok(vault) = codex_secrets::Vault::open(&path) else {
        return slot;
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
    let (unlocked, via) = if let Some(unlocked) = from_store {
        (Some(unlocked), Some("keychain"))
    } else if let Some(password) = prompt_password("Vault password: ") {
        match vault.unlock(&password) {
            Ok(unlocked) => (Some(unlocked), Some("prompt")),
            Err(_) => (None, None),
        }
    } else if let Some(password) = env_nonempty("CODEX_SECRET_PASSWORD") {
        match vault.unlock(&password) {
            Ok(unlocked) => (Some(unlocked), Some("env")),
            Err(_) => (None, None),
        }
    } else {
        (None, None)
    };
    let entries = if unlocked.is_some() {
        vault.list().into_iter().map(|meta| meta.name).collect()
    } else {
        Vec::new()
    };
    slot.unlocked = unlocked;
    slot.via = via;
    slot.entries = entries;
    slot
}

/// The lazy unlock (2-R101 §8.1): when the DEK is locked and the vault file is there, retry the
/// OS credential store — the session may have come up since boot. Throttled to one attempt a
/// second; the tty prompt and the env fallback stay start-time only (a daemon has no tty, and the
/// environment does not change). Returns the keystore state after the attempt.
fn vault_lazy_unlock(shared: &Shared) -> &'static str {
    let mut slot = shared
        .vault
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if slot.unlocked.is_some() {
        return "unlocked";
    }
    if !slot.present {
        return "absent";
    }
    let now = Instant::now();
    let due = slot
        .last_attempt
        .is_none_or(|at| now.duration_since(at) >= Duration::from_secs(1));
    if due {
        slot.last_attempt = Some(now);
        let path = codex_secrets::vault::default_path(&home_dir());
        let opened = codex_secrets::Vault::open(&path).ok();
        let key = codex_secrets::keychain::get(
            codex_secrets::keychain::VAULT_SERVICE,
            codex_secrets::keychain::VAULT_ACCOUNT,
        )
        .ok()
        .flatten()
        .and_then(|text| codex_secrets::kdf::unb64(&text).ok())
        .and_then(|bytes| <[u8; 32]>::try_from(bytes.as_slice()).ok());
        if let (Some(vault), Some(key)) = (opened, key)
            && let Ok(unlocked) = vault.unlock_auto(&key)
        {
            slot.entries = vault.list().into_iter().map(|meta| meta.name).collect();
            slot.unlocked = Some(unlocked);
            slot.via = Some("lazy");
        }
    }
    if slot.unlocked.is_some() {
        drop(slot);
        shared.log_write("keystore", "state=unlocked via=lazy");
        "unlocked"
    } else {
        "locked"
    }
}

/// The keystore facts for `status` (2-R101 §8.1): `absent` (no vault file), `locked` (the file
/// is there, the DEK is not), `unlocked` (with how it was unlocked).
fn keystore_json(shared: &Shared, state: &str) -> Value {
    let slot = shared
        .vault
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    json!({
        "state": state,
        "present": slot.present,
        "via": slot.via,
        "entries": slot.entries.len(),
    })
}

fn vault_status_json(shared: &Shared) -> Value {
    let slot = shared
        .vault
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if slot.unlocked.is_some() {
        json!({"state": "unlocked", "entries": slot.entries, "via": slot.via})
    } else {
        json!({"state": "locked", "present": slot.present})
    }
}

/// A volume the engine tracks as attached (the mount role's bookkeeping; the adapter itself is
/// the mount daemon's — not hosted by `codexd` yet, ORD-200). Clean SIGTERM unmounts every one.
#[derive(Debug, Clone, PartialEq, Eq)]
struct MountEntry {
    volume: String,
    adapter: String,
}

/// The mount role's registry: what the engine has been asked to attach, unmounted on SIGTERM.
#[derive(Debug, Default)]
struct MountsRole {
    attached: Vec<MountEntry>,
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
    /// The last client request (epoch seconds): the idle policy measures from here.
    last_activity: std::sync::atomic::AtomicU64,
    /// The idle policy (ORD-197): `daemon.idle_stop_s`, `daemon.models_idle_unload_s`.
    settings: Mutex<DaemonSettings>,
    /// The model scratchpad sweep already logged for this idle window.
    idle_swept: AtomicBool,
    /// The cron scheduler thread is up (the scheduler role's own state).
    cron: Arc<AtomicBool>,
    /// The mounts role's registry (unmounted on a clean SIGTERM).
    mounts: Mutex<MountsRole>,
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

    /// Note a client request: the idle policy measures from here.
    fn touch(&self) {
        self.last_activity.store(now_epoch(), Ordering::SeqCst);
        self.idle_swept.store(false, Ordering::SeqCst);
    }

    /// Seconds since the last client request.
    fn idle_for(&self, now: u64) -> u64 {
        now.saturating_sub(self.last_activity.load(Ordering::SeqCst))
    }

    fn settings(&self) -> DaemonSettings {
        *self
            .settings
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn set_settings(&self, settings: DaemonSettings) {
        *self
            .settings
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = settings;
    }

    fn live_lease_count(&self, now: u64) -> usize {
        let mut slot = self
            .arbiter
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        slot.table.live(now).len()
    }
}

/// The roles the engine reports on `status` (ORD-197; 2-R101 §3.5): one engine view instead of
/// a status command per role. A role `codexd` does not host yet says so (`hosted: false` with the
/// reason) rather than pretending to be up; the scheduler and the arbiter are this binary's own.
fn roles_json(shared: &Shared) -> Value {
    let now = now_epoch();
    let settings = shared.settings();
    let (jobs_running, jobs_queued) = {
        let core = shared.core();
        (core.state.workers, core.state.queue_depth)
    };
    let attached: Vec<Value> = shared
        .mounts
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .attached
        .iter()
        .map(|entry| json!({"volume": entry.volume, "adapter": entry.adapter}))
        .collect();
    let (leases, next_token) = {
        let mut slot = shared
            .arbiter
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        (slot.table.live(now).len(), slot.table.next_token)
    };
    json!({
        "node": {
            "hosted": false,
            "up": false,
            "peers": 0,
            "detail": "the node role (iroh/libp2p serve) lands in codexd with ORD-200",
        },
        "models": {
            "hosted": false,
            "loaded": 0,
            "idle_unload_s": settings.models_idle_unload_s,
            "detail": "the models role (serve, scratchpad unload after 30 s idle) lands with ORD-200",
        },
        "mounts": {
            "hosted": false,
            "attached": attached,
            "adapter": Value::Null,
            "detail": "the mount daemon lands with ORD-200; this registry is the engine's own bookkeeping",
        },
        "scheduler": {
            "cron": if shared.cron.load(Ordering::SeqCst) { "running" } else { "stopped" },
            "jobs_running": jobs_running,
            "jobs_queued": jobs_queued,
        },
        "arbiter": {
            "leases": leases,
            "next_token": next_token,
        },
        "index": {
            "hosted": false,
            "ready": false,
            "detail": "the index role (tantivy) lands with ORD-200",
        },
        "idle": {
            "idle_s": shared.idle_for(now),
            "idle_stop_s": settings.idle_stop_s,
        },
    })
}

/// The idle policy sweep (ORD-197), called on every accept-loop wake: log the model-scratchpad
/// unload once per idle window at `daemon.models_idle_unload_s` (round-14: 30 s) and stop the
/// engine with exit 0 at `daemon.idle_stop_s` when no lease is live and no job is running.
/// Returns true when the daemon should stop.
fn idle_tick(shared: &Arc<Shared>) -> bool {
    let settings = shared.settings();
    let now = now_epoch();
    let idle = shared.idle_for(now);
    if settings.models_idle_unload_s > 0
        && idle >= settings.models_idle_unload_s
        && !shared.idle_swept.swap(true, Ordering::SeqCst)
    {
        shared.log_write(
            "idle",
            &format!(
                "models_loaded=0 scratchpad=unloaded idle_s={idle} threshold_s={}",
                settings.models_idle_unload_s
            ),
        );
    }
    if settings.idle_stop_s > 0 && idle >= settings.idle_stop_s {
        let leases = shared.live_lease_count(now);
        let jobs = {
            let core = shared.core();
            active_job_count(&core)
        };
        if leases == 0 && jobs == 0 {
            shared.log_write(
                "idle",
                &format!(
                    "stop idle_s={idle} stop_after_s={} leases=0 jobs=0",
                    settings.idle_stop_s
                ),
            );
            shared.request_shutdown("idle");
            return true;
        }
    }
    false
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
    // A valid request: the idle policy measures from the last one.
    shared.touch();
    let reply = match object.get("op").and_then(Value::as_str) {
        Some("ping") => {
            let core = shared.core();
            json!({"ok": true, "pid": core.state.pid}).to_string()
        }
        Some("hello") => {
            use codex_client::protocol::{PROTOCOL_MAX, PROTOCOL_MIN, PROTOCOL_VERSION};
            let client_protocol = object.get("protocol").and_then(Value::as_u64).unwrap_or(0);
            if (PROTOCOL_MIN..=PROTOCOL_MAX).contains(&client_protocol) {
                json!({
                    "ok": true,
                    "op": "hello",
                    "protocol": PROTOCOL_VERSION,
                    "engine": "codexd",
                    "min": PROTOCOL_MIN,
                    "max": PROTOCOL_MAX,
                    "version": env!("CARGO_PKG_VERSION"),
                })
                .to_string()
            } else {
                json!({
                    "ok": false,
                    "error": "E_PROTOCOL_MISMATCH",
                    "client": client_protocol,
                    "engine": PROTOCOL_VERSION,
                    "min": PROTOCOL_MIN,
                    "max": PROTOCOL_MAX,
                })
                .to_string()
            }
        }
        Some("status") => {
            let mut state = {
                let core = shared.core();
                core.state.to_json()
            };
            // Lazy unlock: the first client call after boot is where a locked keystore retries
            // (2-R101 §8.1) — the session is up by then.
            let keystore = vault_lazy_unlock(shared);
            state["keystore"] = keystore_json(shared, keystore);
            state["vault"] = vault_status_json(shared);
            state["roles"] = roles_json(shared);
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
        Some("mount.attach") => {
            let volume = object
                .get("volume")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let adapter = object
                .get("adapter")
                .and_then(Value::as_str)
                .unwrap_or("fuse")
                .to_string();
            if volume.is_empty() || !volume.starts_with('/') {
                json!({"ok": false, "error": "E_VALIDATION", "message": "volume must be an absolute path"})
                    .to_string()
            } else {
                let mut mounts = shared
                    .mounts
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                let entry = MountEntry { volume, adapter };
                let existing = mounts
                    .attached
                    .iter()
                    .position(|item| item.volume == entry.volume);
                if let Some(index) = existing {
                    mounts.attached[index] = entry.clone();
                } else {
                    mounts.attached.push(entry.clone());
                }
                let attached = mounts.attached.len();
                drop(mounts);
                shared.log_write(
                    "mount",
                    &format!(
                        "attach volume={} adapter={} attached={attached}",
                        entry.volume, entry.adapter
                    ),
                );
                json!({"ok": true, "volume": entry.volume, "adapter": entry.adapter, "attached": attached})
                    .to_string()
            }
        }
        Some("mount.detach") => {
            let volume = object
                .get("volume")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let mut mounts = shared
                .mounts
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let before = mounts.attached.len();
            mounts.attached.retain(|item| item.volume != volume);
            let detached = before != mounts.attached.len();
            let attached = mounts.attached.len();
            drop(mounts);
            if detached {
                shared.log_write("unmount", &format!("volume={volume} attached={attached}"));
            }
            json!({"ok": true, "volume": volume, "detached": detached, "attached": attached})
                .to_string()
        }
        Some("mount.list") => {
            let attached: Vec<Value> = shared
                .mounts
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .attached
                .iter()
                .map(|entry| json!({"volume": entry.volume, "adapter": entry.adapter}))
                .collect();
            json!({"ok": true, "attached": attached}).to_string()
        }
        Some("vault.status") => {
            vault_lazy_unlock(shared);
            let mut value = vault_status_json(shared);
            value["ok"] = json!(true);
            value.to_string()
        }
        Some("vault.get") => {
            vault_lazy_unlock(shared);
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
    // the listener is nonblocking and Rust's accept copies that flag onto the connection: put the
    // connection back in blocking mode so the read timeout (CLIENT_TIMEOUT) is what bounds an
    // idle client — otherwise the first read with nothing buffered returns WouldBlock at once and
    // the connection closes after a single request (found in T199, ORD-195: the handshake and the
    // request it precedes share one connection).
    let _ = stream.set_nonblocking(false);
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
pub fn spawn_detached(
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

pub fn run_daemon(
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
        last_activity: std::sync::atomic::AtomicU64::new(now_epoch()),
        settings: Mutex::new(DaemonSettings::load(&config_root().join("config.toml"))),
        idle_swept: AtomicBool::new(false),
        cron: Arc::new(AtomicBool::new(false)),
        mounts: Mutex::new(MountsRole::default()),
    });
    {
        let (unlocked, present) = {
            let slot = shared
                .vault
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            (slot.unlocked.is_some(), slot.present)
        };
        let vault_state = match (unlocked, present) {
            (true, _) => "state=unlocked",
            // A LaunchDaemon starts before login: the login keychain is locked, the vault file
            // is there, the DEK is not. The engine starts anyway and unlocks lazily (2-R101 §8.1).
            (false, true) => "state=locked at_start=true lazy=on",
            (false, false) => "state=absent",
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
        let cron_started = shared.cron.clone();
        thread::spawn(move || {
            let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            else {
                return;
            };
            rt.block_on(async move {
                let hook: codex_cron::RunHook = Arc::new(|name: &str, run: &codex_jobs::JobRun| {
                    if let Ok(root) = audit_state_root() {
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
                cron_started.store(true, Ordering::SeqCst);
                while !stop.load(Ordering::SeqCst) {
                    tokio::time::sleep(Duration::from_millis(250)).await;
                }
                scheduler.stop().await;
                cron_started.store(false, Ordering::SeqCst);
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
                shared.set_settings(reloaded.settings);
                {
                    let mut core = shared.core();
                    core.state.reloads = core.state.reloads.saturating_add(1);
                    let reloads = core.state.reloads;
                    persist_state(&shared, &core);
                    shared.log_write(
                        "reload",
                        &format!(
                            "reloads={} config={} found={} bytes={} idle_stop_s={} models_idle_unload_s={}",
                            reloads,
                            reloaded.path.display(),
                            reloaded.found,
                            reloaded.bytes,
                            reloaded.settings.idle_stop_s,
                            reloaded.settings.models_idle_unload_s
                        ),
                    );
                }
            }
            Ok(_) => {}
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
        if idle_tick(&shared) {
            break;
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
    // Clean stop (ORD-197): unmount the volumes the engine tracks, persist the lease table, then
    // zeroize the vault, remove the socket and mark the state stopped. Crash-only on top: every
    // file above is the same file a SIGKILL leaves behind, and the next start re-reads it.
    {
        let volumes: Vec<MountEntry> = {
            let mut mounts = shared
                .mounts
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            std::mem::take(&mut mounts.attached)
        };
        if volumes.is_empty() {
            shared.log_write("unmount", "volumes=0");
        } else {
            for entry in &volumes {
                shared.log_write(
                    "unmount",
                    &format!("volume={} adapter={}", entry.volume, entry.adapter),
                );
            }
        }
    }
    {
        let mut slot = shared
            .arbiter
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let live = slot.table.live(now_epoch()).len();
        arbiter_persist(&shared.state_root, &slot.table);
        shared.log_write(
            "leases",
            &format!(
                "persisted={} live={live} next_token={}",
                slot.table.leases.len(),
                slot.table.next_token
            ),
        );
    }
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
        record_job_audit("daemon", "system-probe", &run);
    }
}

// ---------------------------------------------------------------------------------------------
// Helpers that live in `codex-cli` today; copied here so the engine binary carries no CLI code.
// ---------------------------------------------------------------------------------------------

/// Holds a terminal prompt for a secret (the vault unlock fallback chain).
fn prompt_password(prompt: &str) -> Option<String> {
    use std::io::IsTerminal;
    if !std::io::stdin().is_terminal() {
        return None;
    }
    let tty_in = std::fs::File::open("/dev/tty").ok()?;
    let _ = std::process::Command::new("stty")
        .arg("-echo")
        .stdin(tty_in.try_clone().ok()?)
        .status();
    eprint!("{prompt}");
    let _ = std::io::stderr().flush();
    let mut reader = std::io::BufReader::new(tty_in);
    let mut line = String::new();
    let read = reader.read_line(&mut line);
    if let Ok(tty) = std::fs::File::open("/dev/tty") {
        let _ = std::process::Command::new("stty")
            .arg("echo")
            .stdin(tty)
            .status();
    }
    eprintln!();
    read.ok()?;
    Some(line.trim_end_matches(['\n', '\r']).to_string())
}

/// The state root (what `codex-cli`'s `audit_cmd::state_root` resolves).
fn audit_state_root() -> Result<PathBuf, CodexError> {
    StateDir::resolve(
        std::env::var_os("CODEX_STATE_DIR")
            .as_deref()
            .and_then(|value| value.to_str()),
        std::env::var_os("XDG_STATE_HOME")
            .as_deref()
            .and_then(|value| value.to_str()),
        Some(&codex_client::state::home_dir()),
    )
    .ok_or_else(|| validation("cannot locate the codex state directory"))
}

/// Record a scheduler-driven job run in the audit log.
fn record_job_audit(agent: &str, name: &str, run: &codex_jobs::JobRun) {
    if let Ok(root) = audit_state_root() {
        let (result, code) = if run.status == "success" {
            ("ok", None)
        } else {
            ("error", Some(run.status.clone()))
        };
        let _ = codex_mcp::append_call(
            &root,
            agent,
            "job.run",
            Some(format!("job.{name}")),
            result,
            code,
            run.duration_ms,
            Vec::new(),
        );
    }
}
