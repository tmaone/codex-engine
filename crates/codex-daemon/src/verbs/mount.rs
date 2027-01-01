//! `codex mount` / `codex unmount` — serve a remote node's `node.<alias>.*` namespace as a
//! filesystem (ORD-159, T163; N10).
//!
//! Drivers: macOS **FSKit** primary (`codex-mount-fskit` helper), **FUSE-T** fallback (no kext);
//! Linux **fuse3**. When no driver is installed the command fails with a clear error and the
//! address layer (`node.<alias>.*` reads through the gate) still works — the mount is an
//! optimisation, never the only path. The **mount plan** (argv + options per platform) is a pure
//! function and unit-tested for every platform; a live mount only runs when the driver is present.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use codex_netnode::state::{default_state_dir, load_aliases};
use codex_proto::{CodexError, ErrorCode, ErrorPayload};
use codex_vfs::MountSpec;
use codex_vfs::caps::Capabilities;
use codex_vfs::control::{CONTROL_VERSION, ControlRequest, Source, control_call, daemon_running};
use serde_json::{Value as JsonValue, json};

fn validation(message: impl Into<String>) -> CodexError {
    CodexError::Coded(ErrorPayload::new(ErrorCode::Validation, message.into()))
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

/// The host platform string used in plans (`macos`, `linux`, …).
pub(crate) fn platform() -> &'static str {
    if cfg!(target_os = "macos") {
        "macos"
    } else if cfg!(target_os = "linux") {
        "linux"
    } else {
        "other"
    }
}

/// The drivers in preference order for a platform (T207, ORD-203).
///
/// The **kernel NFSv4.1 client** comes first on both OSes: `nfs` — the `fuser` NFS server (the
/// in-process NFSv4.1 server of `codex-mount-fuser-nfs`, on macOS mounted by `mount_nfs`, on
/// Linux by `mount -t nfs -o vers=4.1`) — because NFSv4.1 is the only cross-OS kernel-native
/// transport (2-R102 §3.1). Then **FSKit** on Darwin (`macfuse`: macFUSE 5.5's FSKit backend
/// when present, `fuse-t-fskit`: FUSE-T over its FSKit backend), then **FUSE-T** (Darwin:
/// `fuse-t`) / **fuse3** (Linux), then 9P2000.L (Linux — the `codex-9p` adapter; not wired as a
/// driver yet, carried). A host with only some installed picks the first present; `--driver`
/// overrides (`fuser-nfs` stays the historical alias of `nfs`).
pub(crate) fn candidates(platform: &str) -> &'static [&'static str] {
    match platform {
        "macos" => &["nfs", "macfuse", "fuse-t-fskit", "fuse-t"],
        "linux" => &["nfs", "fuse3"],
        _ => &[],
    }
}

/// The canonical name of a driver (the alias `fuser-nfs` is `nfs`).
pub(crate) fn canonical_driver(name: &str) -> &str {
    match name {
        "fuser-nfs" => "nfs",
        other => other,
    }
}

/// Whether a driver is installed on this host (`probe` is injected so plans are testable).
pub(crate) fn driver_for(platform: &str, probe: &dyn Fn(&str) -> bool) -> Option<&'static str> {
    candidates(platform)
        .iter()
        .copied()
        .find(|driver| probe(driver))
}

/// Probe the real host for a mount driver.
fn probe_host(driver: &str) -> bool {
    match driver {
        "macfuse" => {
            // `fuser` on macFUSE 5.5's FSKit backend: macFUSE installed, its FSKit file-system
            // extension enabled (a host with macFUSE installed but the extension off fails at
            // mount: "MFMount() failed: macFUSE's file system extension needs to be enabled…"),
            // and the helper built.
            Path::new("/Library/Filesystems/macfuse.fs").exists()
                && Path::new(&helper_binary("codexd")).exists()
                && macfuse_fskit_enabled()
        }
        "nfs" => {
            // The kernel NFSv4.1 path. macOS 27+ (`fuser`'s experimental-macos-nfs, mounted by
            // `mount_nfs`); on Linux the kernel leg is CI-only (the `mount -t nfs -o vers=4.1`
            // client against the same volume server) and no Linux listener is built yet, so the
            // probe stays false there (carried, T207).
            if cfg!(target_os = "macos") {
                Path::new(&helper_binary("codexd")).exists() && macos_major_version() >= 27
            } else {
                false
            }
        }
        "fuse-t-fskit" => probe_host("fuse-t") && Path::new("/Applications/fuse-t.app").exists(),
        "fuse-t" => {
            [
                "/usr/local/lib/libfuse-t.dylib",
                "/opt/homebrew/lib/libfuse-t.dylib",
            ]
            .iter()
            .any(|path| Path::new(path).exists())
                || std::env::var_os("HOME")
                    .map(|home| PathBuf::from(home).join(".local/share/fuse-t/libfuse-t.dylib"))
                    .is_some_and(|path| path.exists())
        }
        "fuse3" => which("fusermount3").is_some() || which("fusermount").is_some(),
        _ => false,
    }
}

/// The driver a platform mounts with: the named one when `--driver` gave one (it must be a
/// candidate for the platform), else the first present in the measured order.
fn resolve_driver(platform: &str, named: Option<&str>) -> Option<&'static str> {
    match named {
        Some(name) => {
            let canonical = canonical_driver(name);
            candidates(platform)
                .iter()
                .copied()
                .find(|d| *d == canonical)
        }
        None => driver_for(platform, &probe_host),
    }
}

/// The host's macOS major version (`sw_vers -productVersion`, e.g. 27 for 27.3.1), or 0 when not
/// on macOS.
fn macos_major_version() -> u32 {
    std::process::Command::new("/usr/bin/sw_vers")
        .arg("-productVersion")
        .output()
        .ok()
        .and_then(|output| {
            String::from_utf8_lossy(&output.stdout)
                .trim()
                .split('.')
                .next()
                .and_then(|major| major.parse().ok())
        })
        .unwrap_or(0)
}

/// Whether macFUSE's FSKit file-system extension is enabled. On macOS 27 `systemextensionsctl
/// list` no longer lists FSKit modules (only network extensions), so the state is read where
/// FSKit keeps it: `enabledModules.plist` in the `group.com.apple.fskit.settings` group
/// container (T205 measured; ORD-203).
fn macfuse_fskit_enabled() -> bool {
    let Some(home) = std::env::var_os("HOME") else {
        return false;
    };
    let plist = PathBuf::from(home)
        .join("Library/Group Containers/group.com.apple.fskit.settings/enabledModules.plist");
    std::process::Command::new("/usr/bin/plutil")
        .args(["-convert", "xml1", "-o", "-"])
        .arg(&plist)
        .output()
        .map(|output| {
            String::from_utf8_lossy(&output.stdout).contains("io.macfuse.app.fsmodule.macfuse")
        })
        .unwrap_or(false)
}

/// The driver installed on **this** host, in preference order (`fskit` → `fuse-t` on macOS,
/// `fuse3` on Linux), or `None` — the recorded capability gap.
pub(crate) fn host_driver() -> Option<&'static str> {
    driver_for(platform(), &probe_host)
}

/// The default mountpoint of a named view under `~/codex-mounts/<name>`.
pub(crate) fn default_mountpoint(name: &str) -> String {
    mount_root().join(name).to_string_lossy().to_string()
}

fn which(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|dir| dir.join(name))
        .find(|candidate| candidate.is_file())
}

/// A mount plan: what would run, for which driver, with which options.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MountPlan {
    pub alias: String,
    pub node: String,
    pub addr: String,
    pub prefix: String,
    pub mountpoint: String,
    pub platform: String,
    pub driver: String,
    /// The volume endpoint of `codex-mountd` the adapter connects to (`<runtime>/<volume>.sock`).
    pub socket: String,
    /// The local source the mount serves (`graph`, `sessions`, `seed`, `models`, `claims`), when
    /// it is not a remote share (`ORD-192`: the `fsname` carries the source, `codex:graph`).
    pub source: Option<String>,
    /// `fsname` of the mount (`codex:<source>` for a local source, `codex:<alias>` for a share).
    pub fsname: String,
    /// `volname` of the mount.
    pub volname: String,
    /// Whether the mount is read-only (`--ro`, a read-only source).
    pub read_only: bool,
    pub argv: Vec<String>,
    pub options: Vec<String>,
}

impl MountPlan {
    pub(crate) fn to_json(&self) -> JsonValue {
        let mut value = json!({
            "alias": self.alias,
            "node": self.node,
            "addr": self.addr,
            "prefix": self.prefix,
            "mountpoint": self.mountpoint,
            "platform": self.platform,
            "driver": self.driver,
            "socket": self.socket,
            "fsname": self.fsname,
            "volname": self.volname,
            "read_only": self.read_only,
            "candidates": candidates(&self.platform),
            "argv": self.argv,
            "options": self.options,
            "write": "grant-gated (writes obey the remote gate and audit)",
        });
        value["source"] = match &self.source {
            Some(source) => json!(source),
            None => JsonValue::Null,
        };
        if let Some(source) = &self.source {
            value["address_layer"] = json!(format!(
                "{source}.{}",
                if self.prefix.is_empty() {
                    "*"
                } else {
                    &self.prefix
                }
            ));
            value["write"] = json!(if self.options.iter().any(|option| option == "ro") {
                "read-only (the source is read-only)"
            } else {
                "gate-gated (a write is a `codex set` through the write gate and audit)"
            });
        } else {
            value["address_layer"] = json!(format!(
                "node.{}.{}",
                self.alias,
                if self.prefix.is_empty() {
                    "*"
                } else {
                    &self.prefix
                }
            ));
        }
        value
    }
}

/// One mount request: what to mount, from where, and the options.
#[derive(Debug, Clone)]
pub(crate) struct MountRequest<'a> {
    pub(crate) platform: &'a str,
    pub(crate) driver: &'a str,
    pub(crate) alias: &'a str,
    pub(crate) node: &'a str,
    pub(crate) addr: &'a str,
    pub(crate) share: &'a str,
    pub(crate) prefix: &'a str,
    pub(crate) mountpoint: &'a str,
    /// The volume endpoint of `codex-mountd` (the adapter's `--socket`).
    pub(crate) socket: &'a str,
    pub(crate) read_only: bool,
    /// The local source (`graph`, `sessions`, `seed`, `models`, `claims`): the plan carries no
    /// `--node`/`--addr` and its `fsname` is `codex:<source>`.
    pub(crate) source: Option<&'a str>,
}

/// The pure mount plan (argv + options) for a platform and driver.
pub(crate) fn plan_for(request: &MountRequest<'_>) -> MountPlan {
    let MountRequest {
        platform,
        driver,
        alias,
        node,
        addr,
        share,
        prefix,
        mountpoint,
        socket,
        read_only,
        source,
    } = *request;
    let mut server_args: Vec<String> = vec!["--alias".to_string(), alias.to_string()];
    match source {
        Some(name) => {
            server_args.extend([
                "--share".to_string(),
                name.to_string(),
                "--prefix".to_string(),
                prefix.to_string(),
            ]);
        }
        None => server_args.extend([
            "--node".to_string(),
            node.to_string(),
            "--addr".to_string(),
            addr.to_string(),
            "--share".to_string(),
            share.to_string(),
            "--prefix".to_string(),
            prefix.to_string(),
        ]),
    }
    server_args.extend([
        "--socket".to_string(),
        socket.to_string(),
        "--mountpoint".to_string(),
        mountpoint.to_string(),
    ]);
    if read_only {
        server_args.push("--ro".to_string());
    }
    let mut argv = Vec::new();
    let codexd = helper_binary("codexd");
    match driver {
        "fuse-t" | "fuse3" => {
            argv.push(codexd);
            argv.push("mount-fuse".to_string());
            argv.push("--driver".to_string());
            argv.push(driver.to_string());
            argv.extend(server_args.iter().cloned());
        }
        "fuse-t-fskit" => {
            argv.push(codexd);
            argv.push("mount-fuse".to_string());
            argv.push("--driver".to_string());
            argv.push(driver.to_string());
            argv.push("--backend".to_string());
            argv.push("fskit".to_string());
            argv.extend(server_args.iter().cloned());
        }
        "nfs" => {
            argv.push(codexd);
            argv.push("mount-fuser-nfs".to_string());
            argv.push("--driver".to_string());
            argv.push(driver.to_string());
            argv.extend(server_args.iter().cloned());
        }
        "macfuse" => {
            argv.push(codexd);
            argv.push("mount-fuser".to_string());
            argv.push("--driver".to_string());
            argv.push(driver.to_string());
            argv.extend(server_args.iter().cloned());
        }
        _ => {
            argv.push(helper_binary(&format!("codex-mount-{driver}")));
            argv.extend(server_args.iter().cloned());
        }
    }
    let (fsname, volname) = match source {
        Some(name) => (format!("codex:{name}"), format!("codex {name}")),
        None => (format!("codex:{alias}"), format!("codex {alias}")),
    };
    let mut options = vec![
        format!("fsname={fsname}"),
        format!("volname={volname}"),
        format!("subtype=codex-{driver}"),
        "default_permissions".to_string(),
    ];
    match source {
        Some(name) => {
            options.push(format!("source={name}"));
            if read_only {
                options.push("ro".to_string());
            } else {
                options.push("rw=codex-set".to_string());
            }
        }
        None => {
            options.push("rw=grant-gated".to_string());
            options.push(format!(
                "address=node.{alias}.{}",
                if prefix.is_empty() { "*" } else { prefix }
            ));
        }
    }
    MountPlan {
        alias: alias.to_string(),
        node: node.to_string(),
        addr: addr.to_string(),
        prefix: prefix.to_string(),
        mountpoint: mountpoint.to_string(),
        platform: platform.to_string(),
        driver: driver.to_string(),
        socket: socket.to_string(),
        source: source.map(str::to_string),
        fsname,
        volname,
        read_only,
        argv,
        options,
    }
}
fn mount_root() -> PathBuf {
    std::env::var_os("HOME")
        .filter(|value| !value.is_empty())
        .map(|home| PathBuf::from(home).join("codex-mounts"))
        .unwrap_or_else(|| PathBuf::from("codex-mounts"))
}

fn registry_path(state_dir: &Path) -> PathBuf {
    state_dir.join("mounts").join("index.json")
}

fn load_registry(state_dir: &Path) -> Vec<JsonValue> {
    std::fs::read_to_string(registry_path(state_dir))
        .ok()
        .and_then(|text| serde_json::from_str::<JsonValue>(&text).ok())
        .and_then(|value| value["mounts"].as_array().cloned())
        .unwrap_or_default()
}

fn save_registry(state_dir: &Path, mounts: &[JsonValue]) -> Result<(), CodexError> {
    let path = registry_path(state_dir);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| validation(error.to_string()))?;
    }
    std::fs::write(
        &path,
        serde_json::to_string_pretty(&json!({"mounts": mounts})).unwrap_or_default(),
    )
    .map_err(|error| validation(error.to_string()))
}

fn split_target(target: &str) -> (String, String) {
    match target.split_once(':') {
        Some((alias, prefix)) => (alias.to_string(), prefix.trim_matches('/').to_string()),
        None => (target.to_string(), String::new()),
    }
}

/// The helper binary: a sibling of this executable first (a cargo build puts `codexd` and the
/// other binaries in the same directory), else the name on PATH.
pub(crate) fn helper_binary(name: &str) -> String {
    if let Ok(current) = std::env::current_exe()
        && let Some(dir) = current.parent()
    {
        let sibling = dir.join(name);
        if sibling.is_file() {
            return sibling.to_string_lossy().to_string();
        }
    }
    name.to_string()
}

/// The tail of a log file (why a helper or the daemon failed).
fn log_tail(path: &Path) -> String {
    std::fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .rev()
        .take(6)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect::<Vec<_>>()
        .join(" | ")
}

/// Ensure `codex-mountd` serves `state_dir`: start it detached when its control socket does not
/// answer, and wait (bounded) for the ping (ORD-191 / T195).
pub(crate) fn ensure_mountd(state_dir: &Path) -> Result<(), String> {
    if daemon_running(state_dir) {
        return Ok(());
    }
    let log_dir = state_dir.join("mounts");
    std::fs::create_dir_all(&log_dir).map_err(|error| error.to_string())?;
    let log = log_dir.join("mountd.log");
    let log_file = std::fs::File::create(&log).map_err(|error| error.to_string())?;
    let log_err = log_file.try_clone().map_err(|error| error.to_string())?;
    let binary = helper_binary("codex-mountd");
    let child = std::process::Command::new(&binary)
        .args(["serve", "--state-dir", &state_dir.to_string_lossy()])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::from(log_file))
        .stderr(std::process::Stdio::from(log_err))
        .spawn()
        .map_err(|error| format!("codex-mountd `{binary}` could not be started ({error})"))?;
    // the daemon outlives this command (it owns the volume set)
    std::mem::forget(child);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while std::time::Instant::now() < deadline {
        if daemon_running(state_dir) {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    Err(format!(
        "codex-mountd did not answer within 5 s (control protocol {CONTROL_VERSION}); daemon log: {}",
        log_tail(&log)
    ))
}

/// Open a volume in `codex-mountd` (starting the daemon when needed) and return the daemon's
/// answer: `{volume, socket, name, kind, read_only, capabilities, state}`.
pub(crate) fn open_volume(state_dir: &Path, source: &Source) -> Result<JsonValue, String> {
    ensure_mountd(state_dir)?;
    control_call(
        state_dir,
        &ControlRequest::Mount {
            source: source.clone(),
        },
    )
}

/// Close a volume in `codex-mountd` (best effort: a daemon that is not running holds nothing).
pub(crate) fn close_volume(state_dir: &Path, volume: &str) {
    if volume.is_empty() || !daemon_running(state_dir) {
        return;
    }
    let _ = control_call(
        state_dir,
        &ControlRequest::Unmount {
            volume: volume.to_string(),
        },
    );
}

/// Whether `mountpoint` currently appears in the host's mount table (the table shows resolved
/// paths: on macOS `/var` is `/private/var`, so both forms are checked).
pub(crate) fn is_mounted(mountpoint: &str) -> bool {
    let binary = if Path::new("/sbin/mount").is_file() {
        "/sbin/mount"
    } else {
        "mount"
    };
    let Ok(output) = std::process::Command::new(binary).output() else {
        return false;
    };
    let text = String::from_utf8_lossy(&output.stdout);
    let resolved = std::fs::canonicalize(mountpoint)
        .map(|path| path.to_string_lossy().to_string())
        .unwrap_or_else(|_| mountpoint.to_string());
    text.lines().any(|line| {
        line.contains(&format!(" on {mountpoint} ")) || line.contains(&format!(" on {resolved} "))
    })
}

/// Why the last mount attempt failed: the tail of the helper's log, or the exit status.
fn helper_log_tail(state_dir: &Path, alias: &str) -> String {
    let path = state_dir.join("mounts").join(format!("{alias}.log"));
    std::fs::read_to_string(&path)
        .unwrap_or_default()
        .lines()
        .rev()
        .take(6)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect::<Vec<_>>()
        .join(" | ")
}

/// A live mount: the helper runs in the background (its death is the unmount), the mount table is
/// polled until the mountpoint appears, and the helper's pid is recorded so `codex unmount` can
/// end it.
pub(crate) struct LiveMount {
    pub pid: u32,
    pub log: PathBuf,
}

pub(crate) fn spawn_mount(
    plan: &MountPlan,
    state_dir: &Path,
    mountpoint: &str,
) -> Result<LiveMount, String> {
    if is_mounted(mountpoint) {
        return Err(format!("`{mountpoint}` is already mounted"));
    }
    let log_dir = state_dir.join("mounts");
    std::fs::create_dir_all(&log_dir).map_err(|error| error.to_string())?;
    let log = log_dir.join(format!("{}.log", plan.alias));
    let log_file = std::fs::File::create(&log).map_err(|error| error.to_string())?;
    let log_err = log_file.try_clone().map_err(|error| error.to_string())?;
    let mut helper = plan.argv.first().cloned().unwrap_or_default();
    if !Path::new(&helper).is_absolute() {
        helper = helper_binary(&helper);
    }
    let child = std::process::Command::new(&helper)
        .args(&plan.argv[1..])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::from(log_file))
        .stderr(std::process::Stdio::from(log_err))
        .spawn()
        .map_err(|error| {
            format!(
                "the {} helper `{helper}` could not be started ({error})",
                plan.driver
            )
        })?;
    let pid = child.id();
    // the child is detached: it must outlive this command (its death is the unmount)
    std::mem::forget(child);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
    while std::time::Instant::now() < deadline {
        if is_mounted(mountpoint) {
            return Ok(LiveMount { pid, log });
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    // the helper died or the mount never appeared: report its log tail
    Err(format!(
        "the {} helper did not mount `{mountpoint}` within 15 s (pid {pid}); helper log: {}",
        plan.driver,
        helper_log_tail(state_dir, &plan.alias)
    ))
}

/// End a live mount: the helper's death unmounts (FUSE-T unmounts when the process dies); if the
/// mount table still shows the mountpoint after the wait, `umount` is the fallback.
pub(crate) fn end_mount(state_dir: &Path, pid: Option<u32>, mountpoint: &str) {
    if let Some(pid) = pid {
        let kill = if Path::new("/bin/kill").is_file() {
            "/bin/kill"
        } else {
            "kill"
        };
        let _ = std::process::Command::new(kill)
            .args(["-TERM", &pid.to_string()])
            .status();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while std::time::Instant::now() < deadline && is_mounted(mountpoint) {
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        if is_mounted(mountpoint) {
            // a wedged helper is killed outright: FUSE-T unmounts when the process dies
            let _ = std::process::Command::new(kill)
                .args(["-KILL", &pid.to_string()])
                .status();
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
            while std::time::Instant::now() < deadline && is_mounted(mountpoint) {
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
        }
    }
    if is_mounted(mountpoint) {
        let _ = std::process::Command::new("umount")
            .arg(mountpoint)
            .status();
    }
    let _ = state_dir;
}

/// Mount a plan that is already made: create the mountpoint when needed, start the helper in the
/// background, wait for the mount table to show it, and record it in the mount registry. Returns
/// the record and the helper pid. Shared by `codex mount` and `codex home attach`.
pub(crate) fn mount_via_plan(
    plan: &MountPlan,
    state_dir: &Path,
    share: &str,
    mountpoint: &str,
    volume: &JsonValue,
) -> Result<(JsonValue, u32), String> {
    if !Path::new(mountpoint).is_dir() {
        std::fs::create_dir_all(mountpoint)
            .map_err(|error| format!("cannot create the mountpoint `{mountpoint}`: {error}"))?;
    }
    let live = match spawn_mount(plan, state_dir, mountpoint) {
        Ok(live) => live,
        Err(message) => {
            // the endpoint was opened for this mount: close it again so the volume set stays clean
            close_volume(state_dir, volume["volume"].as_str().unwrap_or(""));
            return Err(message);
        }
    };
    let mut mounts = load_registry(state_dir);
    mounts.retain(|mount| mount["mountpoint"].as_str() != Some(mountpoint));
    let mut record = plan.to_json();
    record["share"] = json!(share);
    record["mounted"] = json!(true);
    record["at"] = json!(now());
    record["pid"] = json!(live.pid);
    record["log"] = json!(live.log.to_string_lossy());
    record["volume"] = volume["volume"].clone();
    record["volume_name"] = volume["name"].clone();
    record["volume_kind"] = volume["kind"].clone();
    record["capabilities"] = volume["capabilities"].clone();
    mounts.push(record.clone());
    save_registry(state_dir, &mounts).map_err(|error| format!("{error:?}"))?;
    Ok((record, live.pid))
}

/// End the mount at `mountpoint` (helper TERM → KILL → `umount` fallback), close its volume in
/// `codex-mountd` and drop its row from the mount registry. Used by `codex unmount`,
/// `codex home detach` and by `codex home attach` when it replaces an earlier attachment. Returns
/// whether the mountpoint is still mounted.
pub(crate) fn unmount_mountpoint(state_dir: &Path, pid: Option<u32>, mountpoint: &str) -> bool {
    if pid.is_some() || is_mounted(mountpoint) {
        end_mount(state_dir, pid, mountpoint);
    }
    let mut mounts = load_registry(state_dir);
    let before = mounts.len();
    let volumes: Vec<String> = mounts
        .iter()
        .filter(|mount| mount["mountpoint"].as_str() == Some(mountpoint))
        .filter_map(|mount| mount["volume"].as_str().map(str::to_string))
        .collect();
    mounts.retain(|mount| mount["mountpoint"].as_str() != Some(mountpoint));
    if mounts.len() != before {
        let _ = save_registry(state_dir, &mounts);
    }
    for volume in volumes {
        close_volume(state_dir, &volume);
    }
    is_mounted(mountpoint)
}

fn status_json(state_dir: &Path) -> JsonValue {
    let platform = platform();
    let driver = host_driver();
    let capabilities = driver
        .and_then(Capabilities::adapter)
        .map(|caps| json!(caps))
        .unwrap_or(JsonValue::Null);
    let mounts: Vec<JsonValue> = load_registry(state_dir)
        .into_iter()
        .map(|mount| {
            let mountpoint = mount["mountpoint"].as_str().unwrap_or("").to_string();
            let live = is_mounted(&mountpoint);
            json!({
                "alias": mount["alias"],
                "mountpoint": mountpoint,
                "driver": mount["driver"],
                "share": mount["share"],
                "source": mount["source"],
                "prefix": mount["prefix"],
                "read_only": mount["read_only"],
                "pid": mount["pid"],
                "volume": mount["volume"],
                "capabilities": mount["capabilities"],
                "mounted_now": live,
            })
        })
        .collect();
    let mounted_now = mounts
        .iter()
        .any(|mount| mount["mounted_now"].as_bool().unwrap_or(false));
    let (daemon, volumes) = if daemon_running(state_dir) {
        match control_call(state_dir, &ControlRequest::List) {
            Ok(value) => (
                value["daemon"].clone(),
                value["volumes"].as_array().cloned().unwrap_or_default(),
            ),
            Err(_) => (json!({"running": true}), Vec::new()),
        }
    } else {
        (json!({"running": false}), Vec::new())
    };
    json!({
        "platform": platform,
        "driver": driver,
        "candidates": candidates(platform),
        "capabilities": capabilities,
        "mountd": {"pid": daemon["pid"], "running": daemon["pid"].is_number() || daemon["running"] == json!(true), "volumes": volumes},
        "mounted": mounted_now,
        "mounts": mounts,
    })
}

/// `codex mount <alias>[:<prefix>] [--mountpoint <dir>] [--share <name>] [--ro]` / `--list` /
/// `--plan` / `status`; and `codex mount --source <graph|sessions|seed|models|claims>` (ORD-192).
#[allow(clippy::too_many_arguments)]
pub(crate) fn run_mount(
    target: Option<String>,
    mountpoint: Option<String>,
    share: Option<String>,
    read_only: bool,
    list: bool,
    plan_only: bool,
    json_output: bool,
    source: Option<String>,
    domain: Option<String>,
    root: Option<String>,
    rw: bool,
    driver: Option<String>,
) -> Result<String, CodexError> {
    let state_dir = default_state_dir();
    if let Some(name) = source {
        return run_mount_source(
            &state_dir,
            &name,
            domain,
            root,
            rw,
            read_only,
            mountpoint,
            plan_only,
            json_output,
            driver,
        );
    }
    if list {
        let mounts = load_registry(&state_dir);
        if json_output {
            return Ok(format!(
                "{}\n",
                serde_json::to_string_pretty(&json!({"mounts": mounts})).unwrap_or_default()
            ));
        }
        if mounts.is_empty() {
            return Ok("no mounts\n".to_string());
        }
        let mut out = String::new();
        for mount in mounts {
            out.push_str(&format!(
                "{}  {}  alias={} node={} prefix={} driver={} mounted={} mounted_now={}\n",
                mount["mountpoint"].as_str().unwrap_or(""),
                mount["platform"].as_str().unwrap_or(""),
                mount["alias"].as_str().unwrap_or(""),
                mount["node"].as_str().unwrap_or(""),
                mount["prefix"].as_str().unwrap_or(""),
                mount["driver"].as_str().unwrap_or(""),
                mount["mounted"].as_bool().unwrap_or(false),
                is_mounted(mount["mountpoint"].as_str().unwrap_or("")),
            ));
        }
        return Ok(out);
    }
    if target.as_deref() == Some("status") && mountpoint.is_none() {
        let status = status_json(&state_dir);
        if json_output {
            return Ok(format!(
                "{}\n",
                serde_json::to_string_pretty(&status).unwrap_or_default()
            ));
        }
        let mut out = String::new();
        out.push_str(&format!(
            "platform: {}  driver: {}  candidates: {}\n",
            status["platform"].as_str().unwrap_or(""),
            status["driver"].as_str().unwrap_or("absent"),
            candidates(status["platform"].as_str().unwrap_or("")).join(", ")
        ));
        out.push_str(&format!(
            "mounted: {}\n",
            status["mounted"].as_bool().unwrap_or(false)
        ));
        if let Some(caps) = status["capabilities"].as_object() {
            let carried: Vec<String> = caps
                .iter()
                .filter(|(_, value)| value.as_bool() == Some(true))
                .map(|(name, _)| name.clone())
                .collect();
            out.push_str(&format!("capabilities: {}\n", carried.join(", ")));
        }
        if status["mountd"]["running"].as_bool() == Some(true) {
            out.push_str(&format!(
                "mountd: pid {}  volumes: {}\n",
                status["mountd"]["pid"],
                status["mountd"]["volumes"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|volume| format!(
                        "{} {} {} ({})",
                        volume["volume"].as_str().unwrap_or(""),
                        volume["kind"].as_str().unwrap_or(""),
                        volume["name"].as_str().unwrap_or(""),
                        volume["state"].as_str().unwrap_or("")
                    ))
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        for mount in status["mounts"].as_array().into_iter().flatten() {
            out.push_str(&format!(
                "  {}  alias={} driver={} share={} pid={} live={}\n",
                mount["mountpoint"].as_str().unwrap_or(""),
                mount["alias"].as_str().unwrap_or(""),
                mount["driver"].as_str().unwrap_or(""),
                mount["share"].as_str().unwrap_or(""),
                mount["pid"],
                mount["mounted_now"].as_bool().unwrap_or(false),
            ));
        }
        return Ok(out);
    }
    let target =
        target.ok_or_else(|| validation("`codex mount` needs <alias>[:<prefix>] or --list"))?;
    let (alias, prefix) = split_target(&target);
    let aliases = load_aliases(&state_dir).map_err(|error| validation(error.to_string()))?;
    let entry = aliases
        .iter()
        .find(|candidate| candidate.alias == alias || candidate.node == alias)
        .ok_or_else(|| {
            validation(format!(
                "no remote alias `{alias}` (bind one with `codex net peer`)"
            ))
        })?
        .clone();
    let platform = platform();
    let driver = resolve_driver(platform, driver.as_deref());
    let mountpoint = mountpoint.unwrap_or_else(|| {
        mount_root()
            .join(&entry.alias)
            .to_string_lossy()
            .to_string()
    });
    let share = share.unwrap_or_else(|| entry.alias.clone());
    let address_layer = format!(
        "node.{}.{}",
        entry.alias,
        if prefix.is_empty() { "*" } else { &prefix }
    );
    let Some(driver) = driver else {
        if plan_only {
            let value = json!({
                "alias": entry.alias,
                "node": entry.node,
                "addr": entry.addr,
                "share": share,
                "prefix": prefix,
                "mountpoint": mountpoint,
                "platform": platform,
                "driver": JsonValue::Null,
                "available": false,
                "candidates": candidates(platform),
                "address_layer": address_layer,
            });
            return Ok(format!(
                "{}\n",
                serde_json::to_string_pretty(&value).unwrap_or_default()
            ));
        }
        return Err(validation(format!(
            "E_MOUNT_NO_DRIVER: no mount driver is installed on this host ({platform}: candidates {} are absent): the mount is an optimisation — the address layer still works (`{address_layer}` reads through the gate); install FUSE-T or the FSKit helper to mount",
            candidates(platform).join(", ")
        )));
    };
    if plan_only {
        let mounted_plan = plan_for(&MountRequest {
            platform,
            driver,
            alias: &entry.alias,
            node: &entry.node,
            addr: &entry.addr,
            share: &share,
            prefix: &prefix,
            mountpoint: &mountpoint,
            socket: "<codex-mountd volume socket>",
            read_only,
            source: None,
        });
        return Ok(format!(
            "{}\n",
            serde_json::to_string_pretty(&mounted_plan.to_json()).unwrap_or_default()
        ));
    }
    // the volume set lives in `codex-mountd`: open the volume (the daemon starts when needed) and
    // hand the adapter the endpoint; the adapter is a thin RPC client of that endpoint
    let source = Source::Share {
        alias: entry.alias.clone(),
        share: share.clone(),
        prefix: prefix.clone(),
        read_only,
    };
    let volume = open_volume(&state_dir, &source).map_err(|message| {
        validation(format!(
            "{message}: the address layer still works (`{address_layer}`)"
        ))
    })?;
    let socket = volume["socket"].as_str().unwrap_or("").to_string();
    let mounted_plan = plan_for(&MountRequest {
        platform,
        driver,
        alias: &entry.alias,
        node: &entry.node,
        addr: &entry.addr,
        share: &share,
        prefix: &prefix,
        mountpoint: &mountpoint,
        socket: &socket,
        read_only,
        source: None,
    });
    let (record, pid) = mount_via_plan(&mounted_plan, &state_dir, &share, &mountpoint, &volume)
        .map_err(|message| {
            validation(format!(
                "{message}: the address layer still works (`{address_layer}`)"
            ))
        })?;
    if json_output {
        Ok(format!(
            "{}\n",
            serde_json::to_string_pretty(&record).unwrap_or_default()
        ))
    } else {
        Ok(format!(
            "mounted {} at {mountpoint} ({driver}, share {share}, pid {pid})\n",
            entry.alias
        ))
    }
}

/// `codex mount --source <graph|sessions|seed|models|claims> [--domain <d>] [--root <dir>]
/// [--rw] [--mountpoint <dir>] [--plan] [--json]` — a local source mounted through
/// `codex-mountd` (ORD-192 / T196). The volume name and the `fsname` carry the source
/// (`codex:graph`, `codex:sessions`, …); the spec is recorded in `<state>/mountd/specs.json`.
#[allow(clippy::too_many_arguments)]
fn run_mount_source(
    state_dir: &Path,
    name: &str,
    domain: Option<String>,
    root: Option<String>,
    rw: bool,
    ro_flag: bool,
    mountpoint: Option<String>,
    plan_only: bool,
    json_output: bool,
    driver: Option<String>,
) -> Result<String, CodexError> {
    if rw && ro_flag {
        return Err(validation(
            "`--rw` and `--ro` are exclusive: the graph source is read-only unless `--rw`",
        ));
    }
    let source = match name {
        "graph" => Source::Graph {
            domain: domain.clone(),
            read_only: !rw,
            audit_tag: "mount:graph".to_string(),
        },
        "sessions" => Source::Sessions { root: root.clone() },
        "seed" => Source::Seed,
        "models" => Source::Models { root: root.clone() },
        "claims" => Source::Claims { root: root.clone() },
        other => {
            return Err(validation(format!(
                "`{other}` is not a local source (sources: graph, sessions, seed, models, claims; a share mounts with `codex mount <alias>`)"
            )));
        }
    };
    let read_only = match &source {
        Source::Graph { read_only, .. } => *read_only,
        _ => true,
    };
    let mut spec = MountSpec::new(name, name);
    if !read_only {
        spec = spec.writable();
    }
    if ro_flag {
        spec.read_only = true;
        spec.grant = "read".to_string();
    }
    spec.prefix = domain.clone().unwrap_or_default();
    let mountpoint = mountpoint.unwrap_or_else(|| default_mountpoint(name));
    spec.mountpoint = Some(mountpoint.clone());
    spec.validate().map_err(validation)?;
    let platform = platform();
    let driver = resolve_driver(platform, driver.as_deref());
    if plan_only && driver.is_none() {
        let value = json!({
            "source": name,
            "alias": name,
            "prefix": spec.prefix,
            "read_only": spec.read_only,
            "mountpoint": mountpoint,
            "platform": platform,
            "driver": JsonValue::Null,
            "available": false,
            "candidates": candidates(platform),
            "fsname": spec.fsname(),
            "spec": spec.to_json(),
        });
        return Ok(format!(
            "{}\n",
            serde_json::to_string_pretty(&value).unwrap_or_default()
        ));
    }
    let Some(driver) = driver else {
        return Err(validation(format!(
            "E_MOUNT_NO_DRIVER: no mount driver is installed on this host ({platform}: candidates {} are absent): the address layer still works (`codex get <source>.<path>`); install FUSE-T or the FSKit helper to mount",
            candidates(platform).join(", ")
        )));
    };
    if plan_only {
        let plan = plan_for(&MountRequest {
            platform,
            driver,
            alias: name,
            node: "",
            addr: "",
            share: name,
            prefix: &spec.prefix,
            mountpoint: &mountpoint,
            socket: "<codex-mountd volume socket>",
            read_only: spec.read_only,
            source: Some(name),
        });
        let mut value = plan.to_json();
        value["spec"] = spec.to_json();
        return Ok(format!(
            "{}\n",
            serde_json::to_string_pretty(&value).unwrap_or_default()
        ));
    }
    let volume = open_volume(state_dir, &source).map_err(|message| {
        validation(format!(
            "E_MOUNT_SOURCE: {message}: the {name} source could not be opened"
        ))
    })?;
    let _ = codex_vfs::spec::save_spec(state_dir, &spec);
    let socket = volume["socket"].as_str().unwrap_or("").to_string();
    let mounted_plan = plan_for(&MountRequest {
        platform,
        driver,
        alias: name,
        node: "",
        addr: "",
        share: name,
        prefix: &spec.prefix,
        mountpoint: &mountpoint,
        socket: &socket,
        read_only: spec.read_only,
        source: Some(name),
    });
    let (mut record, pid) = mount_via_plan(&mounted_plan, state_dir, name, &mountpoint, &volume)
        .map_err(|message| validation(format!("E_MOUNT_HELPER: {message}")))?;
    record["spec"] = spec.to_json();
    if json_output {
        Ok(format!(
            "{}\n",
            serde_json::to_string_pretty(&record).unwrap_or_default()
        ))
    } else {
        Ok(format!(
            "mounted {name} at {mountpoint} ({driver}, source {name}, pid {pid})\n"
        ))
    }
}

/// `codex unmount <mountpoint|alias>`.
pub(crate) fn run_unmount(target: &str, json_output: bool) -> Result<String, CodexError> {
    let state_dir = default_state_dir();
    let mut mounts = load_registry(&state_dir);
    let Some(index) = mounts.iter().position(|mount| {
        mount["mountpoint"].as_str() == Some(target) || mount["alias"].as_str() == Some(target)
    }) else {
        return Err(validation(format!("no codex mount matches `{target}`")));
    };
    let record = mounts.remove(index);
    let mountpoint = record["mountpoint"].as_str().unwrap_or("").to_string();
    let was_mounted = record["mounted"].as_bool().unwrap_or(false);
    let pid = record["pid"]
        .as_u64()
        .and_then(|pid| u32::try_from(pid).ok());
    if was_mounted || is_mounted(&mountpoint) {
        end_mount(&state_dir, pid, &mountpoint);
    }
    close_volume(&state_dir, record["volume"].as_str().unwrap_or(""));
    save_registry(&state_dir, &mounts)?;
    let still_mounted = is_mounted(&mountpoint);
    if json_output {
        Ok(format!(
            "{}\n",
            json!({"unmounted": mountpoint, "was_mounted": was_mounted, "alias": record["alias"], "still_mounted": still_mounted})
        ))
    } else if still_mounted {
        Ok(format!(
            "unmounted {mountpoint} (still in the mount table)\n"
        ))
    } else {
        Ok(format!("unmounted {mountpoint}\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plans_name_the_platform_driver_argv_and_options() {
        let fskit = plan_for(&MountRequest {
            platform: "macos",
            driver: "fuse-t-fskit",
            alias: "titan",
            node: "node-abc",
            addr: "127.0.0.1:7000",
            share: "titan",
            prefix: "etc",
            mountpoint: "/Users/x/codex-mounts/titan",
            socket: "/tmp/codex-mountd-x/v1.sock",
            read_only: false,
            source: None,
        });
        assert_eq!(fskit.argv[0], "codexd");
        assert_eq!(fskit.argv[1], "mount-fuse");
        assert_eq!(
            &fskit.argv[2..6],
            ["--driver", "fuse-t-fskit", "--backend", "fskit"]
        );
        assert!(fskit.argv.contains(&"--prefix".to_string()));
        assert!(fskit.argv.contains(&"etc".to_string()));
        assert_eq!(
            fskit.argv[fskit
                .argv
                .iter()
                .position(|a| a == "--share")
                .expect("share")
                + 1],
            "titan"
        );
        assert!(!fskit.argv.contains(&"--ro".to_string()));
        assert_eq!(fskit.options[0], "fsname=codex:titan");
        assert!(fskit.options.contains(&"rw=grant-gated".to_string()));
        assert!(
            fskit
                .options
                .contains(&"address=node.titan.etc".to_string())
        );

        let fuset = plan_for(&MountRequest {
            platform: "macos",
            driver: "fuse-t",
            alias: "titan",
            node: "n",
            addr: "a:1",
            share: "titan",
            prefix: "",
            mountpoint: "/mnt",
            socket: "/tmp/codex-mountd-x/v1.sock",
            read_only: false,
            source: None,
        });
        assert_eq!(fuset.argv[0], "codexd");
        assert_eq!(fuset.argv[1], "mount-fuse");
        assert_eq!(&fuset.argv[2..4], ["--driver", "fuse-t"]);
        assert!(fuset.options.contains(&"subtype=codex-fuse-t".to_string()));
        assert!(fuset.options.contains(&"address=node.titan.*".to_string()));

        let read_only = plan_for(&MountRequest {
            platform: "macos",
            driver: "fuse-t",
            alias: "titan",
            node: "n",
            addr: "a:1",
            share: "proj",
            prefix: "etc",
            mountpoint: "/mnt",
            socket: "/tmp/codex-mountd-x/v1.sock",
            read_only: true,
            source: None,
        });
        assert!(read_only.argv.contains(&"--ro".to_string()));
        assert!(read_only.argv.contains(&"proj".to_string()));

        let fuse3 = plan_for(&MountRequest {
            platform: "linux",
            driver: "fuse3",
            alias: "titan",
            node: "n",
            addr: "a:1",
            share: "titan",
            prefix: "var",
            mountpoint: "/mnt",
            socket: "/tmp/codex-mountd-x/v1.sock",
            read_only: false,
            source: None,
        });
        assert_eq!(fuse3.argv[0], "codexd");
        assert_eq!(fuse3.argv[1], "mount-fuse");
        assert_eq!(&fuse3.argv[2..4], ["--driver", "fuse3"]);
        assert!(fuse3.options.contains(&"subtype=codex-fuse3".to_string()));

        let nfs = plan_for(&MountRequest {
            platform: "macos",
            driver: "nfs",
            alias: "titan",
            node: "n",
            addr: "a:1",
            share: "titan",
            prefix: "",
            mountpoint: "/mnt",
            socket: "/tmp/codex-mountd-x/v1.sock",
            read_only: false,
            source: None,
        });
        assert_eq!(nfs.argv[0], "codexd");
        assert_eq!(nfs.argv[1], "mount-fuser-nfs");
        assert_eq!(&nfs.argv[2..4], ["--driver", "nfs"]);
        assert!(nfs.options.contains(&"subtype=codex-nfs".to_string()));
    }

    #[test]
    fn driver_preference_puts_nfs_first_on_both_os_then_fskit_and_fuse() {
        assert_eq!(
            driver_for("macos", &|d| d == "fuse-t" || d == "nfs"),
            Some("nfs")
        );
        assert_eq!(driver_for("macos", &|d| d == "macfuse"), Some("macfuse"));
        assert_eq!(
            driver_for("macos", &|d| d == "fuse-t-fskit" || d == "fuse-t"),
            Some("fuse-t-fskit")
        );
        assert_eq!(driver_for("macos", &|d| d == "fuse-t"), Some("fuse-t"));
        assert_eq!(driver_for("macos", &|_| false), None);
        assert_eq!(
            driver_for("linux", &|d| d == "nfs" || d == "fuse3"),
            Some("nfs")
        );
        assert_eq!(driver_for("linux", &|d| d == "fuse3"), Some("fuse3"));
        assert_eq!(driver_for("linux", &|_| false), None);
        assert_eq!(driver_for("windows", &|_| true), None);
        assert_eq!(
            candidates("macos"),
            &["nfs", "macfuse", "fuse-t-fskit", "fuse-t"]
        );
        assert_eq!(candidates("linux"), &["nfs", "fuse3"]);
        assert_eq!(canonical_driver("fuser-nfs"), "nfs");
        assert_eq!(resolve_driver("macos", Some("fuser-nfs")), Some("nfs"));
        assert_eq!(resolve_driver("macos", Some("nfs")), Some("nfs"));
        assert_eq!(resolve_driver("linux", Some("fuser-nfs")), Some("nfs"));
        assert_eq!(resolve_driver("macos", Some("bogus")), None);
    }

    #[test]
    fn targets_split_into_alias_and_prefix() {
        assert_eq!(split_target("titan"), ("titan".to_string(), String::new()));
        assert_eq!(
            split_target("titan:/etc"),
            ("titan".to_string(), "etc".to_string())
        );
    }
}
