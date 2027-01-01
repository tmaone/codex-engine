//! `codex-mountd` — the per-user mount daemon (2-R100 §13.1; ORD-191 / T195).
//!
//! The daemon owns the **volume set**: it opens a volume per `mount` / `home attach` (the `share`
//! and `home` sources of `codex-vfs`, through the netnode client, the grant gate and the audit),
//! serves **one RPC endpoint per volume** (a Unix socket, length-delimited JSON frames, versioned),
//! closes a volume on `unmount` / `detach`, and restores the set on start from
//! `<state>/mountd/volumes.json`. The transports are thin clients of these endpoints: the FUSE-T
//! adapter is `codex-vfs`'s RPC client plus the libfuse translation and holds no semantics.
//!
//! Control protocol ([`codex_vfs::control`]): one request per connection on the control socket —
//! `ping`, `mount`, `unmount`, `list`, `stop`.

use std::collections::BTreeMap;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

use codex_vfs::Volume;
use codex_vfs::caps::Capabilities;
use codex_vfs::claims::ClaimsSource;
use codex_vfs::control::{
    CONTROL_VERSION, ControlRequest, ControlResponse, Source, control_socket, exchange,
    runtime_dir, state_file, volume_socket,
};
use codex_vfs::graph::{GraphOptions, GraphSource};
use codex_vfs::home::HomeSource;
use codex_vfs::models::ModelsSource;
use codex_vfs::rpc::{self, info_json};
use codex_vfs::seed::SeedSource;
use codex_vfs::sessions::SessionsSource;
use codex_vfs::share::{ShareOptions, ShareSource};
use serde_json::{Value, json};

/// A volume the daemon opened: the [`Volume`] plus what `Info` and `list` report.
pub struct Opened {
    /// The volume itself (the source: share, home, …).
    pub volume: Arc<dyn Volume>,
    /// The volume's name (the share or workspace set).
    pub name: String,
    /// `share` or `home`.
    pub kind: String,
    /// Whether the volume refuses writes.
    pub read_only: bool,
    /// The capabilities the source declares.
    pub capabilities: Capabilities,
}

/// How the daemon opens a source (injected so tests can mount an in-memory volume).
pub type Opener = Box<dyn Fn(&Source, &Path) -> Result<Opened, String> + Send + Sync>;

impl std::fmt::Debug for Opened {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Opened")
            .field("name", &self.name)
            .field("kind", &self.kind)
            .field("read_only", &self.read_only)
            .field("capabilities", &self.capabilities)
            .finish()
    }
}

/// The production opener: `share` → [`ShareSource`], `home` → [`HomeSource`], and the ORD-192
/// sources — `graph` → [`GraphSource`] (the control filesystem), `sessions` → [`SessionsSource`],
/// `seed` → [`SeedSource`], `models` → [`ModelsSource`], `claims` → [`ClaimsSource`].
pub fn open_source_default(source: &Source, state_dir: &Path) -> Result<Opened, String> {
    match source {
        Source::Share {
            alias,
            share,
            prefix,
            read_only,
        } => {
            let options = ShareOptions {
                name: share.clone(),
                prefix: prefix.clone(),
                state_dir: state_dir.to_path_buf(),
                read_only: *read_only,
                alias: alias.clone(),
            };
            let volume = ShareSource::open(&options).map_err(|error| error.to_string())?;
            let read_only = volume.read_only();
            let name = volume.name().to_string();
            Ok(Opened {
                volume: Arc::new(volume),
                name,
                kind: "share".to_string(),
                read_only,
                capabilities: Capabilities::share(),
            })
        }
        Source::Home { alias, set } => {
            let options = ShareOptions {
                name: set.clone(),
                prefix: String::new(),
                state_dir: state_dir.to_path_buf(),
                read_only: false,
                alias: alias.clone(),
            };
            let volume = HomeSource::open(&options).map_err(|error| error.to_string())?;
            let read_only = volume.read_only();
            let name = volume.set().to_string();
            Ok(Opened {
                volume: Arc::new(volume),
                name,
                kind: "home".to_string(),
                read_only,
                capabilities: Capabilities::share(),
            })
        }
        Source::Graph {
            domain,
            read_only,
            audit_tag,
        } => {
            let volume = GraphSource::open(GraphOptions {
                domain: domain.clone(),
                read_only: *read_only,
                state_dir: state_dir.to_path_buf(),
                audit_tag: audit_tag.clone(),
            })?;
            let name = volume.name();
            let read_only = volume.read_only();
            Ok(Opened {
                volume: Arc::new(volume),
                name,
                kind: "graph".to_string(),
                read_only,
                capabilities: Capabilities::source(),
            })
        }
        Source::Sessions { root } => {
            let root = root_or_env(root, "CODEX_SESSION_DIR")
                .unwrap_or_else(|| state_dir.join("sessions"));
            let volume = SessionsSource::open(&root)?;
            Ok(Opened {
                volume: Arc::new(volume),
                name: "sessions".to_string(),
                kind: "sessions".to_string(),
                read_only: true,
                capabilities: Capabilities::source(),
            })
        }
        Source::Seed => {
            let volume = SeedSource::open();
            Ok(Opened {
                volume: Arc::new(volume),
                name: "seed".to_string(),
                kind: "seed".to_string(),
                read_only: true,
                capabilities: Capabilities::source(),
            })
        }
        Source::Models { root } => {
            let root = root_or_env(root, "CODEX_MODEL_DIR").ok_or_else(|| {
                "the models source needs `--root <dir>` or CODEX_MODEL_DIR (the model store)"
                    .to_string()
            })?;
            let volume = ModelsSource::open(&root)?;
            Ok(Opened {
                volume: Arc::new(volume),
                name: "models".to_string(),
                kind: "models".to_string(),
                read_only: true,
                capabilities: Capabilities::source(),
            })
        }
        Source::Claims { root } => {
            let root = root_or_env(root, "CODEX_CLAIMS_DIR").ok_or_else(|| {
                "the claims source needs `--root <dir>` or CODEX_CLAIMS_DIR (the claim ledger)"
                    .to_string()
            })?;
            let volume = ClaimsSource::open(&root)?;
            Ok(Opened {
                volume: Arc::new(volume),
                name: "claims".to_string(),
                kind: "claims".to_string(),
                read_only: true,
                capabilities: Capabilities::source(),
            })
        }
    }
}

/// An explicit root, else the environment variable (when set and non-empty).
fn root_or_env(root: &Option<String>, variable: &str) -> Option<PathBuf> {
    root.as_ref()
        .filter(|root| !root.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var(variable)
                .ok()
                .filter(|value| !value.is_empty())
                .map(PathBuf::from)
        })
}

struct Entry {
    id: String,
    source: Source,
    name: String,
    kind: String,
    read_only: bool,
    capabilities: Capabilities,
    socket: PathBuf,
    volume: Option<Arc<dyn Volume>>,
    state: String,
    stop: Arc<AtomicBool>,
}

impl Entry {
    fn json(&self) -> Value {
        json!({
            "volume": self.id,
            "socket": self.socket.to_string_lossy(),
            "source": self.source,
            "name": self.name,
            "kind": self.kind,
            "read_only": self.read_only,
            "capabilities": self.capabilities,
            "state": self.state,
        })
    }
}

/// The daemon: the volume set, its control handling and its RPC endpoints.
pub struct Daemon {
    state_dir: PathBuf,
    opener: Opener,
    entries: Mutex<Vec<Entry>>,
    next: AtomicU64,
    stop: Arc<AtomicBool>,
}

impl std::fmt::Debug for Daemon {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Daemon")
            .field("state_dir", &self.state_dir)
            .field("volumes", &self.entries().len())
            .finish()
    }
}

impl Daemon {
    /// A daemon over `state_dir` with the production opener.
    pub fn new(state_dir: &Path) -> Self {
        Self::with_opener(state_dir, Box::new(open_source_default))
    }

    /// A daemon over `state_dir` with an injected opener (tests mount in-memory volumes).
    pub fn with_opener(state_dir: &Path, opener: Opener) -> Self {
        Self {
            state_dir: state_dir.to_path_buf(),
            opener,
            entries: Mutex::new(Vec::new()),
            next: AtomicU64::new(1),
            stop: Arc::new(AtomicBool::new(false)),
        }
    }

    /// The flag a `stop` sets; the control loop watches it.
    pub fn stop_flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.stop)
    }

    fn entries(&self) -> std::sync::MutexGuard<'_, Vec<Entry>> {
        self.entries
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn allocate_id(&self) -> String {
        let used: Vec<String> = self
            .entries()
            .iter()
            .map(|entry| entry.id.clone())
            .collect();
        loop {
            let n = self.next.fetch_add(1, Ordering::SeqCst);
            let id = format!("v{n}");
            if !used.contains(&id) {
                return id;
            }
        }
    }

    /// Ensure the private runtime directory exists (0700).
    pub fn ensure_runtime_dir(&self) -> Result<PathBuf, String> {
        let dir = runtime_dir(&self.state_dir);
        std::fs::create_dir_all(&dir).map_err(|error| format!("{}: {error}", dir.display()))?;
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700))
            .map_err(|error| format!("{}: {error}", dir.display()))?;
        Ok(dir)
    }

    /// Bind the control socket (removing a stale one) and return the listener.
    pub fn bind_control(&self) -> Result<UnixListener, String> {
        let dir = self.ensure_runtime_dir()?;
        let socket = control_socket(&self.state_dir);
        if socket.exists() {
            let _ = std::fs::remove_file(&socket);
        }
        let listener = UnixListener::bind(&socket)
            .map_err(|error| format!("{}: {error}", socket.display()))?;
        let _ = std::fs::set_permissions(&socket, std::fs::Permissions::from_mode(0o600));
        let _ = dir;
        Ok(listener)
    }

    /// Restore the persisted volume set (called once at start, before the control socket serves).
    pub fn restore(&self) {
        let path = state_file(&self.state_dir);
        let Ok(text) = std::fs::read_to_string(&path) else {
            return;
        };
        let Ok(value) = serde_json::from_str::<Value>(&text) else {
            return;
        };
        let Some(saved) = value["volumes"].as_array() else {
            return;
        };
        for saved in saved {
            let id = saved["volume"].as_str().unwrap_or("").to_string();
            let Some(source) = serde_json::from_value::<Source>(saved["source"].clone()).ok()
            else {
                continue;
            };
            if id.is_empty() {
                continue;
            }
            // keep the id: the volume socket path is stable across a daemon restart
            let number = id.trim_start_matches('v').parse::<u64>().unwrap_or(0);
            self.next.fetch_max(number + 1, Ordering::SeqCst);
            match self.start_volume(&id, &source) {
                Ok(entry) => self.entries().push(entry),
                Err(message) => self.entries().push(Entry {
                    id: id.clone(),
                    source,
                    name: String::new(),
                    kind: String::new(),
                    read_only: false,
                    capabilities: Capabilities::share(),
                    socket: volume_socket(&self.state_dir, &id),
                    volume: None,
                    state: format!("error: {message}"),
                    stop: Arc::new(AtomicBool::new(false)),
                }),
            }
        }
    }

    fn start_volume(&self, id: &str, source: &Source) -> Result<Entry, String> {
        let opened = (self.opener)(source, &self.state_dir)?;
        self.ensure_runtime_dir()?;
        let socket = volume_socket(&self.state_dir, id);
        if socket.exists() {
            let _ = std::fs::remove_file(&socket);
        }
        let listener = UnixListener::bind(&socket)
            .map_err(|error| format!("{}: {error}", socket.display()))?;
        let _ = std::fs::set_permissions(&socket, std::fs::Permissions::from_mode(0o600));
        let stop = Arc::new(AtomicBool::new(false));
        let info = info_json(
            &opened.name,
            &opened.kind,
            opened.read_only,
            &opened.capabilities,
        );
        let volume = Arc::clone(&opened.volume);
        let flag = Arc::clone(&stop);
        thread::spawn(move || serve_volume(listener, volume, info, flag));
        Ok(Entry {
            id: id.to_string(),
            source: source.clone(),
            name: opened.name,
            kind: opened.kind,
            read_only: opened.read_only,
            capabilities: opened.capabilities,
            socket,
            volume: Some(opened.volume),
            state: "serving".to_string(),
            stop,
        })
    }

    fn persist(&self) {
        let path = state_file(&self.state_dir);
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let volumes: Vec<Value> = self
            .entries()
            .iter()
            .map(|entry| json!({"volume": entry.id, "source": entry.source}))
            .collect();
        let text = serde_json::to_string_pretty(&json!({"volumes": volumes})).unwrap_or_default();
        let _ = std::fs::write(&path, text);
    }

    /// The volume set as `list` reports it.
    pub fn list_json(&self) -> Value {
        let volumes: Vec<Value> = self.entries().iter().map(Entry::json).collect();
        json!({
            "daemon": {"pid": std::process::id(), "version": CONTROL_VERSION},
            "volumes": volumes,
        })
    }

    /// Handle one control request.
    pub fn handle(&self, request: ControlRequest) -> ControlResponse {
        match request {
            ControlRequest::Ping { version } => {
                if version == CONTROL_VERSION {
                    ControlResponse::ok(json!({
                        "pong": true,
                        "pid": std::process::id(),
                        "version": CONTROL_VERSION,
                    }))
                } else {
                    ControlResponse::fail(
                        "E_UNSUPPORTED",
                        format!("control protocol {version} is not {CONTROL_VERSION}"),
                    )
                }
            }
            ControlRequest::Mount { source } => {
                {
                    let entries = self.entries();
                    if let Some(existing) = entries
                        .iter()
                        .find(|entry| entry.source == source && entry.volume.is_some())
                    {
                        return ControlResponse::ok(existing.json());
                    }
                }
                let id = self.allocate_id();
                match self.start_volume(&id, &source) {
                    Ok(entry) => {
                        let value = entry.json();
                        self.entries().push(entry);
                        self.persist();
                        ControlResponse::ok(value)
                    }
                    Err(message) => ControlResponse::fail("E_MOUNT_SOURCE", message),
                }
            }
            ControlRequest::Unmount { volume } => {
                let removed = {
                    let mut entries = self.entries();
                    entries
                        .iter()
                        .position(|entry| entry.id == volume || entry.name == volume)
                        .map(|index| entries.remove(index))
                };
                match removed {
                    Some(entry) => {
                        entry.stop.store(true, Ordering::SeqCst);
                        let _ = std::fs::remove_file(&entry.socket);
                        self.persist();
                        ControlResponse::ok(json!({"unmounted": entry.id, "name": entry.name}))
                    }
                    None => ControlResponse::fail("E_NOT_FOUND", format!("no volume `{volume}`")),
                }
            }
            ControlRequest::List => ControlResponse::ok(self.list_json()),
            ControlRequest::Stop => {
                self.stop.store(true, Ordering::SeqCst);
                ControlResponse::ok(json!({"stopping": true, "pid": std::process::id()}))
            }
        }
    }

    /// Remove the sockets and the runtime directory (called when the daemon stops).
    pub fn cleanup(&self) {
        for entry in self.entries().iter() {
            entry.stop.store(true, Ordering::SeqCst);
            let _ = std::fs::remove_file(&entry.socket);
        }
        let socket = control_socket(&self.state_dir);
        let _ = std::fs::remove_file(&socket);
        let _ = std::fs::remove_dir(runtime_dir(&self.state_dir));
    }

    /// Serve the control socket until `stop` (or a `stop` request). One request per connection.
    pub fn serve_control(&self, listener: UnixListener) {
        let _ = listener.set_nonblocking(true);
        while !self.stop.load(Ordering::SeqCst) {
            match listener.accept() {
                Ok((stream, _)) => {
                    let _ = stream.set_nonblocking(false);
                    self.answer_control(stream);
                }
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(std::time::Duration::from_millis(20));
                }
                Err(_) => break,
            }
        }
    }

    fn answer_control(&self, mut stream: UnixStream) {
        let Ok(Some(frame)) = rpc::read_frame(&mut stream) else {
            return;
        };
        let response = match serde_json::from_value::<ControlRequest>(frame) {
            Ok(request) => {
                let response = self.handle(request);
                let _ = rpc::write_frame(
                    &mut stream,
                    &serde_json::to_value(&response).unwrap_or_else(|_| json!({"ok": false})),
                );
                return;
            }
            Err(error) => {
                ControlResponse::fail("E_INVALID", format!("bad control request: {error}"))
            }
        };
        let _ = rpc::write_frame(
            &mut stream,
            &serde_json::to_value(&response).unwrap_or_else(|_| json!({"ok": false})),
        );
    }
}

/// Serve one volume endpoint: accept connections (each answered by [`rpc::serve_connection`]) until
/// the volume is closed.
fn serve_volume(
    listener: UnixListener,
    volume: Arc<dyn Volume>,
    info: Value,
    stop: Arc<AtomicBool>,
) {
    let _ = listener.set_nonblocking(true);
    while !stop.load(Ordering::SeqCst) {
        match listener.accept() {
            Ok((stream, _)) => {
                let _ = stream.set_nonblocking(false);
                let volume = Arc::clone(&volume);
                let info = info.clone();
                thread::spawn(move || {
                    let _ = rpc::serve_connection(stream, volume.as_ref(), &info);
                });
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                thread::sleep(std::time::Duration::from_millis(20));
            }
            Err(_) => break,
        }
    }
}

/// The control request/response types re-exported for the CLI.
pub use codex_vfs::control as protocol;

/// Send one control request to the daemon for `state_dir` (helper for the CLI and the tests).
pub fn control(state_dir: &Path, request: &ControlRequest) -> Result<Value, String> {
    codex_vfs::control::control_call(state_dir, request)
}

/// The map of the control envelope's `error` for a failed call (kept for tests).
pub fn control_error(state_dir: &Path, request: &ControlRequest) -> Option<String> {
    let socket = control_socket(state_dir);
    let stream = UnixStream::connect(socket).ok()?;
    let response = exchange(stream, request).ok()?;
    response
        .error
        .map(|error| format!("{}: {}", error.code, error.message))
}

/// The default state directory (`CODEX_STATE_DIR`, else `~/.codex`).
pub fn default_state_dir() -> PathBuf {
    codex_netnode::state::default_state_dir()
}

/// A map from volume id to its endpoint (for diagnostics).
pub fn endpoints(state_dir: &Path) -> BTreeMap<String, PathBuf> {
    let mut out = BTreeMap::new();
    if let Ok(value) = control(state_dir, &ControlRequest::List)
        && let Some(volumes) = value["volumes"].as_array()
    {
        for volume in volumes {
            let id = volume["volume"].as_str().unwrap_or("").to_string();
            let socket = volume["socket"].as_str().unwrap_or("").to_string();
            if !id.is_empty() {
                out.insert(id, PathBuf::from(socket));
            }
        }
    }
    out
}
