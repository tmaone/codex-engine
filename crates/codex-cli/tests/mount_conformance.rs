//! The conformance suite (2-R100 §13.1; ORD-191 / T195) against the real sources and adapters on
//! this host:
//!
//! 1. the `share` source over `codex-mountd` → the RPC endpoint (`RemoteVolume`) — the same suite
//!    the in-memory transport passes in `codex-vfs`, plus the gate refusal leg (revoke the write
//!    grants on the peer; `create` / `flush` answer `E_GRANT_DENIED`; the audit line records the
//!    deny; reads keep working);
//! 2. the `home` source (a workspace set, confined to its declared home paths) over the same
//!    endpoint;
//! 3. the FUSE-T adapter: `codex mount` a share and run the same suite through the mounted
//!    filesystem (a `PosixVolume` wraps the mountpoint), where the adapter's declared capabilities
//!    decide the `E_UNSUPPORTED` checks (xattr, directory rename).
//!
//! Tests 1–2 need no FUSE-T (CI); test 3 returns early where FUSE-T is not installed.

use std::os::unix::fs::FileExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

use codex_vfs::caps::Capabilities;
use codex_vfs::conformance;
use codex_vfs::control::{ControlRequest, Source, control_call};
use codex_vfs::remote::RemoteVolume;
use codex_vfs::{Attr, DirEntry, Kind, StatFs, VfsError, Volume};
use serde_json::Value;
use tempfile::TempDir;

fn codex_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_codex"))
}

fn fuse_t_present() -> bool {
    cfg!(target_os = "macos")
        && [
            "/usr/local/lib/libfuse-t.dylib",
            "/opt/homebrew/lib/libfuse-t.dylib",
        ]
        .iter()
        .any(|path| Path::new(path).exists())
}

/// The path of a codex helper binary next to `codex`.
fn helper_path(name: &str) -> PathBuf {
    codex_bin().with_file_name(name)
}

/// Whether a macOS adapter is present on this host (ORD-193): the transport installed and the
/// helper built.
fn adapter_present(driver: &str) -> bool {
    match driver {
        "fuse-t" => fuse_t_present(),
        "fuse-t-fskit" => fuse_t_present() && Path::new("/Applications/fuse-t.app").exists(),
        "macfuse" => {
            let plist = std::path::PathBuf::from(std::env::var("HOME").expect("home")).join(
                "Library/Group Containers/group.com.apple.fskit.settings/enabledModules.plist",
            );
            Path::new("/Library/Filesystems/macfuse.fs").exists()
                && helper_path("codexd").exists()
                && Command::new("/usr/bin/plutil")
                    .args(["-convert", "xml1", "-o", "-"])
                    .arg(&plist)
                    .output()
                    .map(|output| {
                        String::from_utf8_lossy(&output.stdout)
                            .contains("io.macfuse.app.fsmodule.macfuse")
                    })
                    .unwrap_or(false)
        }
        "nfs" => cfg!(target_os = "macos") && helper_path("codexd").exists(),
        _ => false,
    }
}

/// The macOS adapters in the order the bake-off measured (`benches/M9.md`).
const ADAPTERS: [&str; 4] = ["nfs", "macfuse", "fuse-t-fskit", "fuse-t"];

struct Node {
    home: PathBuf,
    state: PathBuf,
}

impl Node {
    fn new(root: &Path, name: &str) -> Self {
        let home = root.join(name).join("home");
        let state = root.join(name).join("state");
        std::fs::create_dir_all(&home).expect("home");
        std::fs::create_dir_all(&state).expect("state");
        Self { home, state }
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(codex_bin());
        command
            .args(args)
            .env_clear()
            .env(
                "PATH",
                "/usr/local/bin:/opt/homebrew/bin:/usr/bin:/bin:/usr/sbin:/sbin",
            )
            .env("HOME", &self.home)
            .env("CODEX_STATE_DIR", &self.state)
            .env("CODEX_KEYCHAIN_FILE", self.state.join("keychain.json"))
            .env("USER", "tester")
            .env("TMPDIR", &self.home)
            .current_dir(&self.home);
        command
    }

    fn run(&self, args: &[&str]) -> Output {
        self.command(args).output().unwrap_or_else(|error| {
            panic!(
                "run codex {args:?}: {error} (bin {})",
                codex_bin().display()
            )
        })
    }

    fn json(&self, args: &[&str]) -> Value {
        let output = self.run(args);
        assert!(
            output.status.success(),
            "codex {args:?} failed: {}\n{}",
            String::from_utf8_lossy(&output.stderr),
            String::from_utf8_lossy(&output.stdout)
        );
        serde_json::from_slice(&output.stdout).expect("json stdout")
    }

    fn spawn_daemon(&self, port_file: &Path) -> Child {
        self.command(&[
            "net",
            "serve",
            "--addr",
            "127.0.0.1:0",
            "--port-file",
            port_file.to_str().unwrap_or(""),
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn daemon")
    }
}

fn wait_addr(port_file: &Path) -> String {
    for _ in 0..200 {
        if let Ok(text) = std::fs::read_to_string(port_file) {
            let trimmed = text.trim().to_string();
            if !trimmed.is_empty() {
                return trimmed;
            }
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!(
        "daemon did not write its address to {}",
        port_file.display()
    );
}

fn wait_for(what: &str, timeout: Duration, mut check: impl FnMut() -> bool) {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if check() {
            return;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    panic!("timed out waiting for {what}");
}

fn is_mounted(mountpoint: &str) -> bool {
    let Ok(output) = Command::new("/sbin/mount").output() else {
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

/// Stop the mount daemon of one state directory.
fn stop_mountd(state: &Path) {
    use codex_vfs::control::{control_socket, runtime_dir};
    let pid = control_call(state, &ControlRequest::List)
        .ok()
        .and_then(|value| value["daemon"]["pid"].as_u64());
    let _ = control_call(state, &ControlRequest::Stop);
    for _ in 0..40 {
        if !control_socket(state).exists() {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    if let Some(pid) = pid {
        let _ = Command::new("/bin/kill")
            .args(["-TERM", &pid.to_string()])
            .stderr(Stdio::null())
            .status();
    }
    // a daemon that does not answer the control socket is still findable by its state dir
    let state_text = state.display().to_string();
    if let Ok(output) = Command::new("/usr/bin/pgrep")
        .args([
            "-f",
            &format!("codex-mountd serve --state-dir {state_text}"),
        ])
        .output()
    {
        for line in String::from_utf8_lossy(&output.stdout).lines() {
            let _ = Command::new("/bin/kill")
                .args(["-TERM", line.trim()])
                .stderr(Stdio::null())
                .status();
        }
    }
    let dir = runtime_dir(state);
    for _ in 0..10 {
        if !dir.exists() {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Clean up whatever an assertion panic leaves: mount, helper, nodes, mount daemon.
struct Cleanup {
    children: Vec<Child>,
    helper: Option<(u32, String)>,
    states: Vec<PathBuf>,
}

impl Drop for Cleanup {
    fn drop(&mut self) {
        if let Some((pid, mountpoint)) = self.helper.take() {
            let _ = Command::new("/bin/kill")
                .args(["-TERM", &pid.to_string()])
                .stderr(Stdio::null())
                .status();
            for _ in 0..30 {
                if !is_mounted(&mountpoint) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            let _ = Command::new("/bin/kill")
                .args(["-KILL", &pid.to_string()])
                .stderr(Stdio::null())
                .status();
            for _ in 0..10 {
                if !is_mounted(&mountpoint) {
                    break;
                }
                let _ = Command::new("/sbin/umount")
                    .args(["-f", &mountpoint])
                    .stderr(Stdio::null())
                    .status();
                std::thread::sleep(Duration::from_millis(200));
            }
        }
        for state in &self.states {
            stop_mountd(state);
        }
        for child in &mut self.children {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

/// Two loopback nodes with alice holding the share `proj` (a file share) and bob joined to it,
/// plus (when `workspace` is true) the workspace set `work` with the declared roots
/// `.config/fish` and `notes`.
struct Fixture {
    /// Kept alive so the temp tree outlives the fixture (dropped after the cleanup guard).
    _temp: TempDir,
    root: PathBuf,
    alice: Node,
    bob: Node,
    alice_id: String,
    bob_id: String,
    a_proj: PathBuf,
    a_work: PathBuf,
}

/// Start the mount daemon for `state` (the binary next to `codex`) when it is not running.
fn ensure_mountd(state: &Path) {
    use codex_vfs::control::daemon_running;
    if daemon_running(state) {
        return;
    }
    let binary = codex_bin().with_file_name("codex-mountd");
    let log_dir = state.join("mounts");
    std::fs::create_dir_all(&log_dir).expect("mounts dir");
    let log_file = std::fs::File::create(log_dir.join("mountd.log")).expect("mountd log");
    let log_err = log_file.try_clone().expect("clone");
    let home = state
        .parent()
        .map(|parent| parent.join("home"))
        .unwrap_or_else(|| state.to_path_buf());
    let child = Command::new(&binary)
        .args(["serve", "--state-dir", &state.to_string_lossy()])
        .env("HOME", &home)
        .env("CODEX_STATE_DIR", state)
        .env("CODEX_KEYCHAIN_FILE", state.join("keychain.json"))
        .stdin(Stdio::null())
        .stdout(Stdio::from(log_file))
        .stderr(Stdio::from(log_err))
        .spawn()
        .expect("spawn codex-mountd");
    std::mem::forget(child);
    wait_for("codex-mountd to answer", Duration::from_secs(5), || {
        daemon_running(state)
    });
}

fn setup(workspace: bool) -> (Fixture, Cleanup) {
    let temp = TempDir::new().expect("tempdir");
    let root = temp.path().to_path_buf();
    let alice = Node::new(&root, "alice");
    let bob = Node::new(&root, "bob");
    let init = alice.json(&["net", "init", "netc", "--node", "alice", "--json"]);
    let alice_id = init["node"].as_str().expect("alice id").to_string();
    let daemon_a = alice.spawn_daemon(&root.join("a.port"));
    let mut cleanup = Cleanup {
        children: vec![daemon_a],
        helper: None,
        states: vec![alice.state.clone(), bob.state.clone()],
    };
    let addr_a = wait_addr(&root.join("a.port"));
    let invite = alice.json(&["net", "invite", "--roles", "member", "--json"]);
    let code = invite["code"].as_str().expect("code").to_string();
    let joined = bob.json(&[
        "net", "join", &code, "--peer", &addr_a, "--alias", "a", "--name", "bob", "--json",
    ]);
    let bob_id = joined["node"].as_str().expect("bob id").to_string();
    let daemon_b = bob.spawn_daemon(&root.join("b.port"));
    cleanup.children.push(daemon_b);
    let addr_b = wait_addr(&root.join("b.port"));
    alice.json(&[
        "net", "peer", "bind", "--alias", "bob", "--node", &bob_id, "--addr", &addr_b, "--json",
    ]);

    let a_proj = root.join("a-proj");
    std::fs::create_dir_all(&a_proj).expect("share dir");
    std::fs::write(a_proj.join("notes.txt"), "v1 notes\n").expect("notes");
    alice.json(&[
        "net",
        "share",
        "create",
        "proj",
        "--path",
        &a_proj.to_string_lossy(),
        "--mode",
        "sync",
        "--visibility",
        "private",
        "--json",
    ]);
    assert!(
        alice
            .run(&["net", "share", "add-member", "proj", &bob_id])
            .status
            .success()
    );

    let a_work = root.join("a-work");
    if workspace {
        std::fs::create_dir_all(a_work.join(".config").join("fish")).expect("fish dir");
        std::fs::create_dir_all(a_work.join("notes")).expect("notes dir");
        std::fs::write(
            a_work.join(".config/fish/config.fish"),
            "set -gx EDITOR nvim\n",
        )
        .expect("fish");
        std::fs::write(a_work.join("notes/todo.md"), "- ship the suite\n").expect("todo");
        std::fs::write(a_work.join("outside.txt"), "not part of the set\n").expect("outside");
        let created = alice.json(&[
            "net",
            "share",
            "create",
            "work",
            "--kind",
            "workspace",
            "--path",
            &a_work.to_string_lossy(),
            "--home-path",
            ".config/fish",
            "--home-path",
            "notes",
            "--visibility",
            "private",
            "--json",
        ]);
        assert_eq!(created["kind"], "workspace", "{created}");
        assert!(
            alice
                .run(&["net", "share", "add-member", "work", &bob_id])
                .status
                .success()
        );
    }

    alice.json(&["net", "grant", &bob_id, "--capability", "share.*", "--json"]);
    alice.json(&["net", "grant", &bob_id, "--capability", "blob.*", "--json"]);
    bob.json(&[
        "net",
        "grant",
        &alice_id,
        "--capability",
        "share.*",
        "--json",
    ]);
    bob.json(&[
        "net",
        "grant",
        &alice_id,
        "--capability",
        "blob.*",
        "--json",
    ]);
    let b_share = root.join("b-proj");
    bob.json(&[
        "net",
        "share",
        "join",
        "proj",
        "--from",
        "a",
        "--path",
        &b_share.to_string_lossy(),
        "--json",
    ]);
    (
        Fixture {
            _temp: temp,
            root,
            alice,
            bob,
            alice_id,
            bob_id,
            a_proj,
            a_work,
        },
        cleanup,
    )
}

/// Revoke bob's write grants on alice, keeping the read capabilities (the grant file is read per
/// request; there is no `net grant --revoke` verb yet).
fn revoke_writes(fixture: &Fixture) {
    let mut grants = codex_netnode::grants::load_peer_grants(&fixture.alice.state, &fixture.bob_id)
        .expect("grants");
    for grant in &mut grants.grants {
        grant.capability = match grant.capability.as_str() {
            "share.*" => "share.read".to_string(),
            "blob.*" => "blob.read".to_string(),
            other => other.to_string(),
        };
    }
    codex_netnode::grants::save_peer_grants(&fixture.alice.state, &fixture.bob_id, &grants)
        .expect("save grants");
}

#[test]
fn the_share_and_home_sources_pass_the_conformance_suite_over_mountd() {
    let (fixture, cleanup) = setup(true);
    let _ = (&fixture.alice_id, &cleanup);
    ensure_mountd(&fixture.bob.state);

    // ---- the share source ----
    let mounted = control_call(
        &fixture.bob.state,
        &ControlRequest::Mount {
            source: Source::Share {
                alias: "a".to_string(),
                share: "proj".to_string(),
                prefix: String::new(),
                read_only: false,
            },
        },
    )
    .expect("mount share");
    assert_eq!(mounted["kind"], "share", "{mounted}");
    assert_eq!(mounted["read_only"], false);
    let socket = mounted["socket"].as_str().expect("socket").to_string();
    let remote = RemoteVolume::connect(Path::new(&socket)).expect("connect");
    assert_eq!(remote.info().name, "proj");
    assert_eq!(remote.info().kind, "share");
    assert_eq!(remote.info().capabilities, Capabilities::share());
    assert_eq!(
        remote.read("/notes.txt", 0, 64).expect("seeded read"),
        b"v1 notes\n"
    );
    let report = conformance::run("mountd+rpc+share", &remote, remote.capabilities())
        .expect("share conformance");
    assert!(
        report
            .checks
            .iter()
            .any(|check| check == "xattr_unsupported"),
        "{:?}",
        report.checks
    );
    assert!(
        report
            .checks
            .iter()
            .any(|check| check == "rename_dir_unsupported")
    );

    // ---- the home source (before the grants are revoked) ----
    let home = control_call(
        &fixture.bob.state,
        &ControlRequest::Mount {
            source: Source::Home {
                alias: "a".to_string(),
                set: "work".to_string(),
            },
        },
    )
    .expect("mount home");
    assert_eq!(home["kind"], "home", "{home}");
    let home_socket = home["socket"].as_str().expect("socket").to_string();
    let home_volume = RemoteVolume::connect(Path::new(&home_socket)).expect("connect home");
    assert_eq!(home_volume.info().name, "work");
    assert_eq!(home_volume.info().kind, "home");

    // the set shows its declared roots and nothing else
    let listing: Vec<String> = home_volume
        .readdir("/")
        .expect("home root")
        .into_iter()
        .map(|entry| entry.name)
        .collect();
    assert!(listing.contains(&".config".to_string()), "{listing:?}");
    assert!(listing.contains(&"notes".to_string()), "{listing:?}");
    assert!(
        !listing.contains(&"outside.txt".to_string()),
        "not in the set: {listing:?}"
    );
    assert_eq!(
        home_volume
            .read("/.config/fish/config.fish", 0, 64)
            .expect("fish"),
        b"set -gx EDITOR nvim\n"
    );
    match home_volume.getattr("/outside.txt") {
        Err(VfsError::NotFound) => {}
        other => panic!("a path outside the declared roots is invisible, got {other:?}"),
    }
    match home_volume.create("/outside.txt", 0o644) {
        Err(VfsError::PermissionDenied(_)) => {}
        other => panic!("a write outside the declared roots is refused, got {other:?}"),
    }

    // the same suite inside a declared root
    let report = match conformance::run_in(
        "mountd+rpc+home",
        &home_volume,
        home_volume.capabilities(),
        "/notes",
    ) {
        Ok(report) => report,
        Err(message) => {
            let listing = std::fs::read_dir(fixture.a_work.join("notes"))
                .map(|entries| {
                    entries
                        .filter_map(|entry| entry.ok())
                        .map(|entry| entry.file_name().to_string_lossy().to_string())
                        .collect::<Vec<_>>()
                        .join(",")
                })
                .unwrap_or_else(|error| format!("read_dir: {error}"));
            panic!("{message}; alice's notes dir holds [{listing}]");
        }
    };
    assert!(
        report
            .checks
            .iter()
            .any(|check| check == "create_write_flush_read_lookup")
    );
    assert!(
        report
            .checks
            .iter()
            .any(|check| check == "xattr_unsupported")
    );
    assert!(
        report
            .checks
            .iter()
            .any(|check| check == "rename_dir_unsupported")
    );
    assert_eq!(
        home_volume.read("/notes/todo.md", 0, 64).expect("todo"),
        b"- ship the suite\n"
    );
    drop(home_volume);

    // the gate refusal leg over the share endpoint: a write without the grant is E_GRANT_DENIED,
    // nothing lands on alice, the audit records the deny, reads keep working
    revoke_writes(&fixture);
    conformance::expect_refusals("mountd+rpc+share", &remote, "/notes.txt").expect("refusals");
    let audit = std::fs::read_to_string(fixture.bob.state.join("net").join("audit-out.jsonl"))
        .expect("bob's outbound audit");
    assert!(
        audit.lines().any(|line| {
            line.contains("\"op\":\"SHARE_PUT\"") && line.contains("\"decision\":\"deny\"")
        }),
        "the grant-denied SHARE_PUT is in the outbound audit"
    );
    drop(remote);
    let _ = &fixture.a_work;
    let _ = &fixture.root;
    let _ = &fixture.a_proj;
    let _ = &cleanup;
}

// ---- the FUSE-T adapter: the same suite through the mounted filesystem ----

/// A [`Volume`] over a mounted filesystem (the FUSE-T adapter's POSIX side).
struct PosixVolume {
    mountpoint: PathBuf,
}

impl PosixVolume {
    fn full(&self, path: &str) -> Result<PathBuf, VfsError> {
        let normalised = codex_vfs::normalise(path)?;
        Ok(if normalised.is_empty() {
            self.mountpoint.clone()
        } else {
            self.mountpoint.join(&normalised)
        })
    }
}

fn io_error(error: std::io::Error) -> VfsError {
    match error.raw_os_error() {
        Some(2) => VfsError::NotFound,
        Some(13) => VfsError::PermissionDenied(error.to_string()),
        Some(17) => VfsError::Exists,
        Some(20) => VfsError::NotDir,
        Some(21) => VfsError::IsDir,
        Some(22) => VfsError::Invalid(error.to_string()),
        Some(30) => VfsError::ReadOnly,
        Some(45) => VfsError::Unsupported(error.to_string()),
        Some(66) => VfsError::NotEmpty,
        _ => VfsError::Io(error.to_string()),
    }
}

impl Volume for PosixVolume {
    fn getattr(&self, path: &str) -> Result<Attr, VfsError> {
        let full = self.full(path)?;
        let meta = std::fs::metadata(&full).map_err(io_error)?;
        let kind = if meta.is_dir() { Kind::Dir } else { Kind::File };
        let mtime = meta
            .modified()
            .ok()
            .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|duration| duration.as_secs())
            .unwrap_or(0);
        Ok(Attr {
            kind,
            size: meta.len(),
            mode: if kind == Kind::Dir {
                0o040755
            } else {
                0o100644
            },
            mtime,
            nlink: 1,
        })
    }

    fn readdir(&self, path: &str) -> Result<Vec<DirEntry>, VfsError> {
        let full = self.full(path)?;
        let mut out = Vec::new();
        for entry in std::fs::read_dir(&full).map_err(io_error)? {
            let entry = entry.map_err(io_error)?;
            let kind = if entry.path().is_dir() {
                Kind::Dir
            } else {
                Kind::File
            };
            out.push(DirEntry {
                name: entry.file_name().to_string_lossy().to_string(),
                kind,
            });
        }
        out.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(out)
    }

    fn read(&self, path: &str, offset: u64, size: u32) -> Result<Vec<u8>, VfsError> {
        let full = self.full(path)?;
        let file = std::fs::File::open(&full).map_err(io_error)?;
        let mut buffer = vec![0u8; size as usize];
        let read = file.read_at(&mut buffer, offset).map_err(io_error)?;
        buffer.truncate(read);
        Ok(buffer)
    }

    fn write(&self, path: &str, offset: u64, data: &[u8]) -> Result<u32, VfsError> {
        let full = self.full(path)?;
        let file = std::fs::OpenOptions::new()
            .write(true)
            .open(&full)
            .map_err(io_error)?;
        let written = file.write_at(data, offset).map_err(io_error)?;
        Ok(u32::try_from(written).unwrap_or(u32::MAX))
    }

    fn flush(&self, _path: &str) -> Result<(), VfsError> {
        Ok(())
    }

    fn create(&self, path: &str, _mode: u32) -> Result<(), VfsError> {
        let full = self.full(path)?;
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&full)
            .map_err(io_error)?;
        Ok(())
    }

    fn unlink(&self, path: &str) -> Result<(), VfsError> {
        std::fs::remove_file(self.full(path)?).map_err(io_error)
    }

    fn mkdir(&self, path: &str, _mode: u32) -> Result<(), VfsError> {
        std::fs::create_dir(self.full(path)?).map_err(io_error)
    }

    fn rmdir(&self, path: &str) -> Result<(), VfsError> {
        std::fs::remove_dir(self.full(path)?).map_err(io_error)
    }

    fn rename(&self, from: &str, to: &str) -> Result<(), VfsError> {
        std::fs::rename(self.full(from)?, self.full(to)?).map_err(io_error)
    }

    fn truncate(&self, path: &str, size: u64) -> Result<(), VfsError> {
        let full = self.full(path)?;
        let file = std::fs::OpenOptions::new()
            .write(true)
            .open(&full)
            .map_err(io_error)?;
        file.set_len(size).map_err(io_error)
    }

    fn statfs(&self) -> Result<StatFs, VfsError> {
        // `df -k` on the mountpoint: 1024-byte blocks and inode counts
        let output = Command::new("/bin/df")
            .args(["-k", &self.mountpoint.to_string_lossy()])
            .output()
            .map_err(|error| VfsError::Io(error.to_string()))?;
        let text = String::from_utf8_lossy(&output.stdout);
        let line = text.lines().nth(1).unwrap_or("");
        let fields: Vec<&str> = line.split_whitespace().collect();
        let number = |index: usize| -> u64 {
            fields
                .get(index)
                .and_then(|f| f.parse::<u64>().ok())
                .unwrap_or(0)
        };
        let blocks = number(1);
        let used = number(2);
        let files = number(6).saturating_add(number(7)).max(1);
        Ok(StatFs {
            files,
            used_bytes: used.saturating_mul(1024),
            block_size: 1024,
            total_bytes: blocks.saturating_mul(1024),
        })
    }

    fn read_only(&self) -> bool {
        false
    }

    fn capabilities(&self) -> Option<Capabilities> {
        Some(Capabilities::fuse_t())
    }

    fn getxattr(&self, path: &str, name: &str) -> Result<Option<Vec<u8>>, VfsError> {
        let full = self.full(path)?;
        let output = Command::new("/usr/bin/xattr")
            .args(["-p", name, &full.to_string_lossy()])
            .output()
            .map_err(|error| VfsError::Io(error.to_string()))?;
        if output.status.success() {
            return Ok(Some(output.stdout));
        }
        let err = String::from_utf8_lossy(&output.stderr).to_lowercase();
        if err.contains("not supported")
            || err.contains("no such")
            || err.contains("attribute not found")
            || err.contains("not implemented")
        {
            // the adapter declares no extended attributes: the syscall cannot deliver one
            return Err(VfsError::Unsupported(format!(
                "the FUSE-T adapter carries no xattr (xattr -p {name}: {})",
                err.trim()
            )));
        }
        Err(VfsError::Io(format!("xattr -p {name}: {}", err.trim())))
    }
}

/// The conformance suite through one adapter's mounted filesystem.
fn adapter_conformance(driver: &str) {
    let (fixture, cleanup) = setup(false);
    let mut cleanup = cleanup;
    let mountpoint = fixture.root.join("mp");
    std::fs::create_dir_all(&mountpoint).expect("mountpoint");
    let mp = mountpoint.to_string_lossy().to_string();
    let mounted = fixture.bob.json(&[
        "mount",
        "a",
        "--share",
        "proj",
        "--driver",
        driver,
        "--mountpoint",
        &mp,
        "--json",
    ]);
    assert_eq!(mounted["mounted"], true, "{driver}: {mounted}");
    let pid = u32::try_from(mounted["pid"].as_u64().expect("pid")).unwrap_or(0);
    cleanup.helper = Some((pid, mp.clone()));
    assert!(
        mounted["socket"]
            .as_str()
            .unwrap_or("")
            .contains("codex-mountd-"),
        "the adapter is an RPC client: {mounted}"
    );
    wait_for(
        "the mount to show the share's file",
        Duration::from_secs(10),
        || std::fs::read_to_string(mountpoint.join("notes.txt")).is_ok(),
    );

    // the adapter declares its capability set (the same one `codex mount status --json` reports)
    let status = fixture.bob.json(&["mount", "status", "--json"]);
    assert_eq!(status["capabilities"]["xattr"], false, "{status}");
    assert_eq!(status["capabilities"]["case_sensitive"], true);
    assert_eq!(status["capabilities"]["rename_dirs"], false);

    let posix = PosixVolume {
        mountpoint: mountpoint.clone(),
    };
    let report = conformance::run_with_style(
        &format!("{driver}+adapter+share"),
        &posix,
        &Capabilities::adapter(driver).expect("adapter capabilities"),
        "",
        conformance::UnsupportedStyle::Refused,
    )
    .expect("adapter conformance");
    for check in [
        "root_is_a_dir",
        "create_write_flush_read_lookup",
        "truncate_down_and_up",
        "rename_and_unlink",
        "rmdir_empty_and_not_empty",
        "error_taxonomy",
        "xattr_unsupported",
        "rename_dir_unsupported",
    ] {
        assert!(
            report.checks.iter().any(|name| name == check),
            "missing {check}: {:?}",
            report.checks
        );
    }
    assert!(
        !report
            .checks
            .iter()
            .any(|name| name == "rename_dir_carried")
    );
    assert!(!report.checks.iter().any(|name| name == "xattr_round_trip"));

    // a write without the grant leaves nothing (the NFS backend acknowledges before the flush)
    revoke_writes(&fixture);
    let denied = mountpoint.join("denied.txt");
    let outcome = std::fs::write(&denied, "should not land\n");
    eprintln!("the denied write through the mount returned {outcome:?}");
    std::thread::sleep(Duration::from_secs(2));
    assert!(
        !fixture.a_proj.join("denied.txt").exists(),
        "the denied write did not reach alice"
    );
    if denied.exists() {
        // measured (ORD-193): FUSE-T's FSKit backend leaves a refused create in the kernel's
        // cached view though the create itself answers ENOENT and the peer never receives it
        eprintln!(
            "adapter {driver}: the refused name stays visible in the mount's cached view (the create answered {outcome:?}); the peer never received it"
        );
        assert_eq!(
            driver, "fuse-t-fskit",
            "only the FSKit backend caches a refused create"
        );
    }
    let audit = std::fs::read_to_string(fixture.bob.state.join("net").join("audit-out.jsonl"))
        .expect("bob's outbound audit");
    assert!(
        audit.lines().any(|line| {
            line.contains("\"op\":\"SHARE_PUT\"") && line.contains("\"decision\":\"deny\"")
        }),
        "the grant-denied SHARE_PUT is in the outbound audit"
    );

    let unmounted = fixture.bob.json(&["unmount", &mp, "--json"]);
    assert_eq!(unmounted["still_mounted"], false, "{unmounted}");
    cleanup.helper = None;
    assert!(!is_mounted(&mp));
}

#[test]
fn the_nine_p_export_refuses_a_grant_denied_write_with_the_error_and_the_audit_line() {
    // ORD-194 (T198): a 9P2000.L export of the share volume; a write goes through the gate, then a
    // revoked grant is refused with the typed 9P error and the peer's audit carries the deny.
    let (fixture, cleanup) = setup(false);
    let _ = &cleanup;
    ensure_mountd(&fixture.bob.state);
    let mounted = control_call(
        &fixture.bob.state,
        &ControlRequest::Mount {
            source: Source::Share {
                alias: "a".to_string(),
                share: "proj".to_string(),
                prefix: String::new(),
                read_only: false,
            },
        },
    )
    .expect("mount share");
    let socket = mounted["socket"].as_str().expect("socket").to_string();
    let remote = RemoteVolume::connect(Path::new(&socket)).expect("connect");
    let path = fixture.root.join("9p.sock");
    let listener = std::os::unix::net::UnixListener::bind(&path).expect("bind 9p");
    let server = std::sync::Arc::new(codex_9p::Server::new(
        std::sync::Arc::new(remote),
        codex_9p::ServerOptions::default(),
    ));
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(stream) = stream else {
                continue;
            };
            let server = std::sync::Arc::clone(&server);
            std::thread::spawn(move || {
                let _ = server.serve_stream(stream);
            });
        }
    });
    let volume = codex_9p::P9Volume::connect(&path).expect("9p connect");

    // the export reaches the share: read the peer's file, write through the gate
    let notes = volume.read("/notes.txt", 0, 64).expect("read through 9p");
    assert_eq!(String::from_utf8_lossy(&notes), "v1 notes\n");
    volume
        .write("/notes.txt", 0, b"v2 notes\n")
        .expect("write through 9p");
    volume.flush("/notes.txt").expect("flush");
    wait_for("the write to reach alice", Duration::from_secs(15), || {
        std::fs::read_to_string(fixture.a_proj.join("notes.txt"))
            .map(|text| text == "v2 notes\n")
            .unwrap_or(false)
    });

    // revoke the write grants: the next write is the gate's refusal
    revoke_writes(&fixture);
    let denied = volume.write("/notes.txt", 0, b"should not land\n");
    assert!(
        matches!(denied, Err(VfsError::PermissionDenied(_))),
        "the grant-denied write through 9P: {denied:?}"
    );
    assert_eq!(
        std::fs::read_to_string(fixture.a_proj.join("notes.txt")).expect("peer file"),
        "v2 notes\n",
        "the refused write did not reach alice"
    );
    let audit = std::fs::read_to_string(fixture.bob.state.join("net").join("audit-out.jsonl"))
        .expect("bob's outbound audit");
    assert!(
        audit.lines().any(|line| {
            line.contains("\"op\":\"SHARE_PUT\"") && line.contains("\"decision\":\"deny\"")
        }),
        "the grant-denied write left its audit line"
    );
    drop(volume);

    // the shipped binary: `codex-9p --socket <rpc endpoint> --listen <unix socket>`
    let binary = codex_bin().with_file_name("codex-9p");
    if binary.exists() {
        let listen = fixture.root.join("9p-bin.sock");
        let mut child = Command::new(&binary)
            .args(["--socket", &socket, "--listen", &listen.to_string_lossy()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn codex-9p");
        wait_for("the codex-9p listener", Duration::from_secs(5), || {
            listen.exists()
        });
        let via_binary = codex_9p::P9Volume::connect(&listen).expect("connect via codex-9p");
        let text = via_binary
            .read("/notes.txt", 0, 64)
            .expect("read through the codex-9p binary");
        assert_eq!(String::from_utf8_lossy(&text), "v2 notes\n");
        drop(via_binary);
        let _ = child.kill();
        let _ = child.wait();
    } else {
        eprintln!("codex-9p binary not built: the binary leg is skipped");
    }

    let _ = control_call(
        &fixture.bob.state,
        &ControlRequest::Unmount {
            volume: mounted["volume"].as_str().unwrap_or("").to_string(),
        },
    );
}

#[test]
fn each_present_mac_os_adapter_passes_the_conformance_suite_through_the_mounted_filesystem() {
    let mut ran = 0;
    for driver in ADAPTERS {
        if !adapter_present(driver) {
            eprintln!("adapter {driver} is not present on this host: skipped");
            continue;
        }
        eprintln!("adapter {driver}: the conformance suite through the mount");
        adapter_conformance(driver);
        ran += 1;
    }
    if ran == 0 {
        eprintln!("no macOS adapter is installed on this host: the adapter conformance is skipped");
    }
}

// ---- the bake-off (ORD-193): the same fixture volume and the same suite on every adapter ----

/// Time one closure (seconds).
fn time<T>(work: impl FnOnce() -> T) -> (T, f64) {
    let started = Instant::now();
    let value = work();
    (value, started.elapsed().as_secs_f64())
}

/// The bench fixture under a mounted share (the peer's side): 200 small files in 10 dirs, one
/// 32 MiB file, a nested tree.
fn fill_bench_fixture(share: &Path) {
    for dir in 0..10 {
        let d = share.join(format!("d{dir:02}"));
        std::fs::create_dir_all(&d).expect("dir");
        for file in 0..20 {
            std::fs::write(
                d.join(format!("f{file:02}.txt")),
                vec![b'a' + (file % 26) as u8; 4096],
            )
            .expect("small file");
        }
    }
    std::fs::write(share.join("big.bin"), vec![7u8; 32 * 1024 * 1024]).expect("big file");
}

/// The bake-off through one adapter: traversal, small-file read, large-file read, write
/// create/append, metadata ops, `find` with the attribute cache, mount and unmount time.
fn adapter_bake_off(driver: &str) {
    let (fixture, cleanup) = setup(false);
    let mut cleanup = cleanup;
    fill_bench_fixture(&fixture.a_proj);
    fixture
        .alice
        .json(&["net", "share", "push", "proj", "--to", "bob", "--json"]);
    let mountpoint = fixture.root.join("mp");
    std::fs::create_dir_all(&mountpoint).expect("mountpoint");
    let mp = mountpoint.to_string_lossy().to_string();

    // mount time
    let started = Instant::now();
    let mounted = fixture.bob.json(&[
        "mount",
        "a",
        "--share",
        "proj",
        "--driver",
        driver,
        "--mountpoint",
        &mp,
        "--json",
    ]);
    let mount_s = started.elapsed().as_secs_f64();
    assert_eq!(mounted["mounted"], true, "{driver}: {mounted}");
    let pid = u32::try_from(mounted["pid"].as_u64().expect("pid")).unwrap_or(0);
    cleanup.helper = Some((pid, mp.clone()));
    wait_for(
        "the mount to show the share's files",
        Duration::from_secs(15),
        || mountpoint.join("d00/f00.txt").exists(),
    );

    // traversal: walk the 10 dirs (200 files)
    let ((), traversal_s) = time(|| {
        let mut count = 0;
        for dir in 0..10 {
            let d = mountpoint.join(format!("d{dir:02}"));
            for entry in std::fs::read_dir(&d).expect("ls") {
                let _ = entry.expect("entry").metadata().expect("stat");
                count += 1;
            }
        }
        assert_eq!(count, 200);
    });

    // small-file read: 200 × 4 KiB
    let (bytes, small_s) = time(|| {
        let mut bytes = 0usize;
        for dir in 0..10 {
            let d = mountpoint.join(format!("d{dir:02}"));
            for file in 0..20 {
                bytes += std::fs::read(d.join(format!("f{file:02}.txt")))
                    .expect("read")
                    .len();
            }
        }
        bytes
    });
    assert_eq!(bytes, 200 * 4096);

    // large-file read: 32 MiB in 1 MiB chunks
    let (read_bytes, big_s) = time(|| {
        use std::io::Read;
        let mut file = std::fs::File::open(mountpoint.join("big.bin")).expect("open big");
        let mut buffer = vec![0u8; 1024 * 1024];
        let mut total = 0usize;
        loop {
            let read = file.read(&mut buffer).expect("read big");
            if read == 0 {
                break;
            }
            total += read;
        }
        total
    });
    assert_eq!(read_bytes, 32 * 1024 * 1024);

    // write: create 50 files of 4 KiB, then append 4 KiB to each
    let ((), create_s) = time(|| {
        for file in 0..50 {
            std::fs::write(
                mountpoint.join(format!("new-{file:02}.txt")),
                vec![b'w'; 4096],
            )
            .expect("create");
        }
    });
    let ((), append_s) = time(|| {
        use std::io::Write;
        for file in 0..50 {
            let mut f = std::fs::OpenOptions::new()
                .append(true)
                .open(mountpoint.join(format!("new-{file:02}.txt")))
                .expect("open append");
            f.write_all(&[b'x'; 4096]).expect("append");
            f.flush().expect("flush");
        }
    });
    // wait for the peer to hold the writes (the share sync is asynchronous)
    wait_for(
        "the created files on the peer",
        Duration::from_secs(20),
        || {
            fixture.a_proj.join("new-49.txt").exists()
                && std::fs::metadata(fixture.a_proj.join("new-49.txt"))
                    .map(|meta| meta.len() == 8192)
                    .unwrap_or(false)
        },
    );

    // metadata ops: 200 stats, 25 renames, 25 unlinks
    let ((), stat_s) = time(|| {
        for dir in 0..10 {
            for file in 0..20 {
                let _ = std::fs::metadata(mountpoint.join(format!("d{dir:02}/f{file:02}.txt")))
                    .expect("stat");
            }
        }
    });
    let ((), rename_s) = time(|| {
        for file in 0..25 {
            std::fs::rename(
                mountpoint.join(format!("new-{file:02}.txt")),
                mountpoint.join(format!("ren-{file:02}.txt")),
            )
            .expect("rename");
        }
    });
    let ((), unlink_s) = time(|| {
        for file in 0..25 {
            std::fs::remove_file(mountpoint.join(format!("ren-{file:02}.txt"))).expect("unlink");
        }
    });

    // the attribute cache under `find`: two walks of the same tree
    let find = |label: &str| {
        let (output, s) = time(|| {
            Command::new("/usr/bin/find")
                .args([mp.as_str(), "-maxdepth", "2", "-type", "f"])
                .output()
                .expect("find")
        });
        let lines = String::from_utf8_lossy(&output.stdout).lines().count();
        eprintln!("    find {label}: {:.3} s ({lines} files)", s.max(0.0));
        lines
    };
    let first = find("cold");
    let second = find("warm");
    assert!(first >= 200 && second >= 200);

    // unmount time
    let ((), unmount_s) = time(|| {
        let unmounted = fixture.bob.json(&["unmount", &mp, "--json"]);
        assert_eq!(unmounted["still_mounted"], false, "{unmounted}");
    });
    cleanup.helper = None;

    let to_ms = |s: f64| s * 1000.0;
    eprintln!(
        "ADAPTER {driver}: mount {:.0} ms | traverse 200 {:.0} ms | small 200×4K {:.0} ms ({:.2} MB/s) | big 32M {:.0} ms ({:.1} MB/s) | create 50×4K {:.0} ms | append 50×4K {:.0} ms | stat 200 {:.0} ms | rename 25 {:.0} ms | unlink 25 {:.0} ms | unmount {:.0} ms",
        to_ms(mount_s),
        to_ms(traversal_s),
        to_ms(small_s),
        (200.0 * 4096.0 / 1e6) / small_s.max(1e-9),
        to_ms(big_s),
        (32.0 * 1024.0 * 1024.0 / 1e6) / big_s.max(1e-9),
        to_ms(create_s),
        to_ms(append_s),
        to_ms(stat_s),
        to_ms(rename_s),
        to_ms(unlink_s),
        to_ms(unmount_s),
    );
}

#[test]
#[ignore = "the ORD-193 bake-off: numbers for benches/M9.md (--ignored --nocapture)"]
fn adapters_bake_off() {
    for driver in ADAPTERS {
        if !adapter_present(driver) {
            eprintln!("adapter {driver}: not present on this host — not measured");
            continue;
        }
        adapter_bake_off(driver);
    }
}
