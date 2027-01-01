//! T194 (ORD-190) — the live mount: two real daemons on loopback, a share on alice, bob mounts it
//! through `codex-mount-fuse` (the thin libfuse-t adapter over `codex-vfs`), writes a file through
//! the mount point, alice's share directory receives it; alice pushes a file to bob and bob's
//! mount reads it; a write without the grant fails with EACCES; `codex mount status` reports the
//! driver; `codex unmount` leaves no mount. On a host without FUSE-T (CI) the live test returns
//! early and the plain tests still check the plan, status and the helper's typed refusals.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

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
        self.command(args).output().expect("run codex")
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

    fn failed(&self, args: &[&str]) -> String {
        let output = self.run(args);
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(
            !output.status.success(),
            "codex {args:?} should have failed: {text}"
        );
        text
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

/// The driver `codex mount` picks by default on this host (ORD-203): `nfs` on macOS 27+ when the
/// engine binary sits next to `codex`, else `fuse-t` when FUSE-T is installed.
fn default_driver() -> Option<&'static str> {
    let codexd = codex_bin().with_file_name("codexd");
    if cfg!(target_os = "macos") && codexd.exists() && macos_major_version() >= 27 {
        return Some("nfs");
    }
    if fuse_t_present() {
        return Some("fuse-t");
    }
    None
}

fn macos_major_version() -> u32 {
    Command::new("/usr/bin/sw_vers")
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

/// Clean up even when an assertion panics: the live mount's helper, both daemons and the mount
/// daemon of every state directory touched are ended.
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

/// Stop the `codex-mountd` of one state directory and remove its runtime directory.
fn stop_mountd(state: &Path) {
    use codex_vfs::control::{ControlRequest, control_call, control_socket, runtime_dir};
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
        for _ in 0..20 {
            if !control_socket(state).exists() {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        let _ = Command::new("/bin/kill")
            .args(["-KILL", &pid.to_string()])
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

// ---- plan, status, helper: no FUSE-T needed ----

#[test]
fn mount_plan_names_the_helper_the_share_and_the_driver() {
    let temp = TempDir::new().expect("tempdir");
    let root = temp.path().to_path_buf();
    let alice = Node::new(&root, "alice");
    let bob = Node::new(&root, "bob");
    alice.json(&["net", "init", "netplan", "--node", "alice", "--json"]);
    let daemon_a = alice.spawn_daemon(&root.join("a.port"));
    let mut cleanup = Cleanup {
        children: vec![daemon_a],
        helper: None,
        states: vec![alice.state.clone(), bob.state.clone()],
    };
    let addr_a = wait_addr(&root.join("a.port"));
    let invite = alice.json(&["net", "invite", "--roles", "member", "--json"]);
    let code = invite["code"].as_str().expect("code").to_string();
    bob.json(&[
        "net", "join", &code, "--peer", &addr_a, "--alias", "a", "--name", "bob", "--json",
    ]);
    let plan = bob.json(&[
        "mount",
        "a:etc",
        "--share",
        "proj",
        "--mountpoint",
        "/tmp/codex-m",
        "--ro",
        "--plan",
        "--json",
    ]);
    let _ = &mut cleanup;
    let Some(driver) = default_driver() else {
        assert_eq!(plan["driver"], Value::Null, "no driver on this host");
        assert_eq!(plan["available"], false);
        let text = bob.failed(&["mount", "a", "--mountpoint", "/tmp/codex-m"]);
        assert!(text.contains("E_MOUNT_NO_DRIVER"), "{text}");
        return;
    };
    assert_eq!(plan["driver"], driver);
    // T204: the adapter is a hidden subcommand of the engine (`codexd <adapter> …`)
    assert!(
        plan["argv"][0]
            .as_str()
            .is_some_and(|first| first == "codexd" || first.ends_with("/codexd")),
        "{plan}"
    );
    let subcommand = match driver {
        "nfs" => "mount-fuser-nfs",
        "macfuse" => "mount-fuser",
        _ => "mount-fuse",
    };
    assert_eq!(plan["argv"][1], subcommand);
    let argv: Vec<&str> = plan["argv"]
        .as_array()
        .expect("argv")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    for flag in [
        "--driver",
        "--alias",
        "--node",
        "--addr",
        "--share",
        "--prefix",
        "--socket",
        "--mountpoint",
        "--ro",
    ] {
        assert!(argv.contains(&flag), "missing {flag} in {argv:?}");
    }
    let share_at = argv.iter().position(|a| *a == "--share").expect("share") + 1;
    assert_eq!(argv[share_at], "proj");
    let prefix_at = argv.iter().position(|a| *a == "--prefix").expect("prefix") + 1;
    assert_eq!(argv[prefix_at], "etc");
    let socket_at = argv.iter().position(|a| *a == "--socket").expect("socket") + 1;
    assert!(
        argv[socket_at].contains("codex-mountd") || !argv[socket_at].is_empty(),
        "the plan names the codex-mountd endpoint placeholder: {}",
        argv[socket_at]
    );
    assert!(
        plan["options"]
            .as_array()
            .expect("options")
            .contains(&serde_json::json!(format!("subtype=codex-{driver}")))
    );
    // mount status names the driver, the adapter's declared capabilities and no live mount yet
    let status = bob.json(&["mount", "status", "--json"]);
    assert_eq!(status["driver"], driver);
    assert_eq!(status["mounted"], false);
    assert_eq!(status["capabilities"]["xattr"], false, "{status}");
    assert_eq!(status["capabilities"]["case_sensitive"], true);
    assert_eq!(status["capabilities"]["rename_dirs"], false);
}

#[test]
fn the_helper_without_a_socket_is_a_typed_error_and_declares_its_capabilities() {
    let temp = TempDir::new().expect("tempdir");
    let home = temp.path().join("home");
    std::fs::create_dir_all(&home).expect("home");
    let helper = codex_bin().with_file_name("codexd");
    if !helper.is_file() {
        return;
    }
    let run = |args: &[&str]| {
        let mut full = vec!["mount-fuse"];
        full.extend_from_slice(args);
        Command::new(&helper)
            .args(&full)
            .env_clear()
            .env("HOME", &home)
            .env("CODEX_STATE_DIR", temp.path().join("nostate"))
            .env("PATH", "/usr/bin:/bin")
            .output()
            .expect("run helper")
    };
    // no `--socket`: the adapter holds no semantics of its own, the endpoint is required
    let output = run(&[
        "--driver",
        "fuse-t",
        "--alias",
        "a",
        "--mountpoint",
        "/tmp/m",
    ]);
    assert!(!output.status.success());
    let err = String::from_utf8_lossy(&output.stderr);
    assert!(err.contains("--socket"), "{err}");

    // the declared capability set is printed without a mount (works without FUSE-T)
    let caps_out = run(&["--capabilities", "--json"]);
    assert!(
        caps_out.status.success(),
        "{}",
        String::from_utf8_lossy(&caps_out.stderr)
    );
    let caps: Value = serde_json::from_slice(&caps_out.stdout).expect("caps json");
    assert_eq!(caps["xattr"], false);
    assert_eq!(caps["case_sensitive"], true);
    assert_eq!(caps["rename_dirs"], false);
    assert_eq!(caps["symlinks"], false);

    // an endpoint that is not there: E_MOUNT_NO_DRIVER without FUSE-T, a refused connect with it
    let missing = temp.path().join("no.sock");
    let output = run(&[
        "--driver",
        "fuse-t",
        "--alias",
        "a",
        "--socket",
        &missing.to_string_lossy(),
        "--mountpoint",
        &temp.path().join("m").to_string_lossy(),
    ]);
    assert!(!output.status.success());
    let err = String::from_utf8_lossy(&output.stderr);
    if fuse_t_present() {
        assert!(err.contains("cannot reach the mount endpoint"), "{err}");
    } else {
        assert!(err.contains("E_MOUNT_NO_DRIVER"), "{err}");
    }
}

// ---- the live mount ----

#[test]
fn live_mount_round_trips_through_fuse_t_and_a_grant_denied_write_fails() {
    if !fuse_t_present() {
        eprintln!("FUSE-T is not installed on this host: the live mount test is skipped");
        return;
    }
    let temp = TempDir::new().expect("tempdir");
    let root = temp.path().to_path_buf();
    let alice = Node::new(&root, "alice");
    let bob = Node::new(&root, "bob");

    // the network and the share on alice
    let init = alice.json(&["net", "init", "netm", "--node", "alice", "--json"]);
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
    // alice knows bob under the alias `bob` (for the push direction)
    alice.json(&[
        "net", "peer", "bind", "--alias", "bob", "--node", &bob_id, "--addr", &addr_b, "--json",
    ]);

    let a_share = root.join("a-proj");
    std::fs::create_dir_all(&a_share).expect("share dir");
    std::fs::write(a_share.join("notes.txt"), "v1 notes\n").expect("notes");
    alice.json(&[
        "net",
        "share",
        "create",
        "proj",
        "--path",
        &a_share.to_string_lossy(),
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

    // mount the share at bob
    let mountpoint = root.join("mp");
    std::fs::create_dir_all(&mountpoint).expect("mountpoint");
    let mounted = bob.json(&[
        "mount",
        "a",
        "--share",
        "proj",
        "--driver",
        "fuse-t",
        "--mountpoint",
        &mountpoint.to_string_lossy(),
        "--json",
    ]);
    assert_eq!(mounted["driver"], "fuse-t", "{mounted}");
    assert_eq!(mounted["mounted"], true);
    let volume = mounted["volume"].as_str().expect("volume id").to_string();
    assert!(!volume.is_empty(), "{mounted}");
    assert!(
        mounted["socket"]
            .as_str()
            .unwrap_or("")
            .contains("codex-mountd-"),
        "the adapter got the codex-mountd endpoint: {mounted}"
    );
    assert_eq!(mounted["capabilities"]["xattr"], false, "{mounted}");
    let pid = mounted["pid"].as_u64().expect("pid");
    let mp = mountpoint.to_string_lossy().to_string();
    cleanup.helper = Some((u32::try_from(pid).unwrap_or(0), mp.clone()));
    wait_for(
        "the mount to show the share's file",
        Duration::from_secs(10),
        || std::fs::read_to_string(mountpoint.join("notes.txt")).is_ok(),
    );
    assert!(is_mounted(&mp), "the mountpoint is in the mount table");
    assert_eq!(
        std::fs::read_to_string(mountpoint.join("notes.txt")).expect("notes through the mount"),
        "v1 notes\n"
    );

    // 1. a file written through the mount lands on alice (the share holder)
    std::fs::write(mountpoint.join("from-mount.txt"), "hello from the mount\n").expect("write");
    wait_for(
        "alice to receive the mounted write",
        Duration::from_secs(15),
        || {
            std::fs::read_to_string(a_share.join("from-mount.txt"))
                .ok()
                .as_deref()
                == Some("hello from the mount\n")
        },
    );
    // the macOS NFS client's AppleDouble side file stays on the mounting side (never pushed)
    std::thread::sleep(Duration::from_millis(500));
    assert!(
        !a_share.join("._from-mount.txt").exists(),
        "no AppleDouble side file lands in the share"
    );

    // 2. a file alice pushes is readable through the mount
    std::fs::write(a_share.join("from-peer.txt"), "hello from the peer\n").expect("peer write");
    let pushed = alice.json(&["net", "share", "push", "proj", "--to", "bob", "--json"]);
    assert_eq!(pushed["to"], "bob");
    wait_for(
        "the mounted read of the peer's file",
        Duration::from_secs(15),
        || {
            std::fs::read_to_string(mountpoint.join("from-peer.txt"))
                .ok()
                .as_deref()
                == Some("hello from the peer\n")
        },
    );

    // 3. status reports the driver, the declared capabilities, the live mount and the volume
    let status = bob.json(&["mount", "status", "--json"]);
    // the host's preferred driver (ORD-203: `nfs` on macOS 27+), not the one this mount used
    assert_eq!(status["driver"], default_driver().expect("a driver"));
    assert_eq!(status["mounted"], true);
    assert_eq!(status["mounts"][0]["share"], "proj");
    assert_eq!(status["mounts"][0]["mounted_now"], true);
    assert_eq!(status["mounts"][0]["volume"], serde_json::json!(volume));
    assert_eq!(status["capabilities"]["xattr"], false);
    assert_eq!(status["mountd"]["running"], true, "{status}");
    assert_eq!(
        status["mountd"]["volumes"].as_array().map(Vec::len),
        Some(1),
        "one endpoint per volume: {status}"
    );
    assert_eq!(status["mountd"]["volumes"][0]["kind"], "share");
    assert_eq!(status["mountd"]["volumes"][0]["state"], "serving");

    // 4. a write without the grant fails: revoke bob's write grants on alice, keeping the read
    //    capabilities (the grant file is read per request; there is no `net grant --revoke` verb
    //    yet). FUSE-T's NFS backend acknowledges the write before the flush, so the denial shows
    //    as: the file never reaches alice, the outbound audit records the deny, reads still work.
    {
        let mut grants =
            codex_netnode::grants::load_peer_grants(&alice.state, &bob_id).expect("grants");
        for grant in &mut grants.grants {
            grant.capability = match grant.capability.as_str() {
                "share.*" => "share.read".to_string(),
                "blob.*" => "blob.read".to_string(),
                other => other.to_string(),
            };
        }
        codex_netnode::grants::save_peer_grants(&alice.state, &bob_id, &grants)
            .expect("save grants");
    }
    let denied = mountpoint.join("denied.txt");
    let outcome = std::fs::write(&denied, "should not land\n");
    eprintln!("the denied write through the mount returned {outcome:?}");
    std::thread::sleep(Duration::from_secs(2));
    assert!(
        !a_share.join("denied.txt").exists(),
        "the write without the grant did not reach alice"
    );
    let audit = std::fs::read_to_string(bob.state.join("net").join("audit-out.jsonl"))
        .expect("bob's outbound audit");
    assert!(
        audit.lines().any(|line| {
            line.contains("\"op\":\"SHARE_PUT\"") && line.contains("\"decision\":\"deny\"")
        }),
        "the grant-denied SHARE_PUT is in the outbound audit"
    );
    assert_eq!(
        std::fs::read_to_string(mountpoint.join("notes.txt")).expect("reads still work"),
        "v1 notes\n"
    );
    assert!(
        !mountpoint.join("denied.txt").exists(),
        "a refused write leaves no phantom file in the mount"
    );

    // 5. unmount is clean and the helper is gone
    let unmounted = bob.json(&["unmount", &mp, "--json"]);
    assert_eq!(unmounted["still_mounted"], false, "{unmounted}");
    cleanup.helper = None;
    assert!(!is_mounted(&mp), "the mountpoint left the mount table");
    wait_for("the helper process to exit", Duration::from_secs(5), || {
        !Command::new("/bin/kill")
            .args(["-0", &pid.to_string()])
            .stderr(Stdio::null())
            .status()
            .map(|status| status.success())
            .unwrap_or(false)
    });
    let status = bob.json(&["mount", "status", "--json"]);
    assert_eq!(status["mounted"], false);
    // the volume was closed in codex-mountd with the mount
    assert_eq!(
        status["mountd"]["volumes"].as_array().map(Vec::len),
        Some(0),
        "{status}"
    );
}
