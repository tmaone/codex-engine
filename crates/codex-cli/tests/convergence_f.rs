//! T191 (ORD-187) convergence F — the platform seams through the CLI:
//! the lease renewal heartbeat (`daemon lease`), the system-scope upgrade handoff
//! (`service upgrade --system`), and the `codex-elevated` helper installation
//! (`elevated install|status|remove`).

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tempfile::TempDir;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_codex")
}

struct Fixture {
    _dir: TempDir,
    home: PathBuf,
    state: PathBuf,
    config: PathBuf,
    socket: PathBuf,
    daemon: Option<Child>,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let home = dir.path().to_path_buf();
        let state = home.join("state");
        let config = home.join("config");
        let socket = home.join("daemon.sock");
        for path in [&home, &state, &config, &config.join("codex")] {
            fs::create_dir_all(path).expect("fixture dir");
        }
        Self {
            _dir: dir,
            home,
            state,
            config,
            socket,
            daemon: None,
        }
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(bin());
        command
            .args(args)
            .current_dir(&self.home)
            .env_clear()
            .env(
                "PATH",
                "/bin:/usr/bin:/usr/sbin:/opt/homebrew/bin:/usr/local/bin",
            )
            .env("HOME", &self.home)
            .env("PWD", &self.home)
            .env("XDG_CONFIG_HOME", &self.config)
            .env("XDG_STATE_HOME", &self.state)
            .env("CODEX_CONFIG_HOME", self.config.join("codex"))
            .env("CODEX_STATE_DIR", &self.state)
            .env("CODEX_SOCKET", &self.socket)
            // the credential store stays on the file seam: nothing in these tests touches a keychain
            .env("CODEX_KEYCHAIN_FILE", self.home.join("keychain.json"));
        command
    }

    fn run(&self, args: &[&str]) -> Output {
        self.command(args).output().expect("run codex")
    }

    fn start_daemon(&mut self) {
        let child = self
            .command(&["daemon", "run"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn daemon");
        self.daemon = Some(child);
        assert!(
            wait_until(Duration::from_secs(30), || {
                self.state.join("daemon.json").is_file() && self.socket.exists()
            }),
            "daemon did not write state/socket within 30s"
        );
        assert!(
            wait_until(Duration::from_secs(30), || ping(&self.socket).is_some()),
            "daemon did not answer ping within 30s"
        );
    }

    /// The live arbiter leases from the socket (`status` carries `leases`).
    fn leases(&self) -> Vec<Value> {
        let reply = request(&self.socket, &json!({"op": "status"}).to_string()).expect("status");
        reply
            .get("leases")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        // stop whatever daemon answers right now (after a handoff that is not our child)
        if let Ok(reply) = fs::read_to_string(self.state.join("daemon.json"))
            && let Ok(value) = serde_json::from_str::<Value>(&reply)
            && let Some(pid) = value.get("pid").and_then(Value::as_u64)
        {
            let _ = Command::new("kill").arg(pid.to_string()).status();
        }
        // reap the child we spawned, so no zombie is left behind
        if let Some(mut child) = self.daemon.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

fn wait_until(timeout: Duration, mut check: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if check() {
            return true;
        }
        thread::sleep(Duration::from_millis(50));
    }
    false
}

fn request(socket: &Path, line: &str) -> Option<Value> {
    let mut stream = UnixStream::connect(socket).ok()?;
    stream.write_all(line.as_bytes()).ok()?;
    stream.write_all(b"\n").ok()?;
    let mut reader = BufReader::new(stream);
    let mut reply = String::new();
    reader.read_line(&mut reply).ok()?;
    serde_json::from_str(reply.trim()).ok()
}

fn ping(socket: &Path) -> Option<Value> {
    request(socket, &json!({"op": "ping"}).to_string())
}

fn stdout_of(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).to_string()
}

fn stderr_of(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).to_string()
}

fn json(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or_else(|error| panic!("bad json: {error}\n{text}"))
}

/// Whether a `status`/`lease.list` lease row covers `key`.
fn lease_matches(lease: &Value, key: &str) -> bool {
    lease["keys"]
        .as_array()
        .is_some_and(|keys| keys.iter().any(|k| k == key))
}

// ---- 1. the lease renewal heartbeat ----

#[test]
fn lease_heartbeat_keeps_a_short_lease_past_its_ttl_and_an_unrenewed_one_expires() {
    let mut fixture = Fixture::new();
    fixture.start_daemon();
    let key = "write:/tmp/codex-lease-heartbeat";

    // (a) renewed: ttl 4 s, heartbeat every ~1.3 s, the command runs 8 s — a run longer than the TTL
    let mut holder = fixture
        .command(&[
            "daemon", "lease", "--key", key, "--ttl", "4", "--json", "--", "sleep", "8",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn lease holder");
    assert!(
        wait_until(Duration::from_secs(20), || {
            fixture
                .leases()
                .iter()
                .any(|lease| lease_matches(lease, key))
        }),
        "the holder did not acquire `{key}`"
    );
    // the heartbeat renews the lease: its `expires_at` moves past the first observed expiry
    let initial_expires = fixture
        .leases()
        .into_iter()
        .find(|lease| lease_matches(lease, key))
        .and_then(|lease| lease["expires_at"].as_u64())
        .expect("a held lease has an expires_at");
    assert!(
        wait_until(Duration::from_secs(30), || {
            fixture.leases().iter().any(|lease| {
                lease_matches(lease, key)
                    && lease["expires_at"].as_u64().unwrap_or(0) > initial_expires
            })
        }),
        "the heartbeat did not renew the lease (expires_at stayed at {initial_expires})"
    );
    // a second caller, arriving while the run continues past its TTL, is still blocked by the holder
    let blocked = fixture.run(&[
        "daemon", "lease", "--key", key, "--ttl", "4", "--json", "--", "true",
    ]);
    assert!(
        !blocked.status.success(),
        "a renewed lease must keep the next caller blocked past the TTL: {}",
        stdout_of(&blocked)
    );
    let refused = format!("{}{}", stderr_of(&blocked), stdout_of(&blocked));
    assert!(
        refused.contains("blocked_by") || refused.contains("E_BUSY"),
        "the refusal should name the holder: {refused}"
    );
    let held = holder.wait().expect("wait holder");
    let mut held_out = String::new();
    {
        use std::io::Read;
        holder
            .stdout
            .take()
            .expect("holder stdout")
            .read_to_string(&mut held_out)
            .expect("read holder stdout");
    }
    assert!(held.success(), "holder exit {held:?}: {held_out}");
    let record = json(&held_out);
    assert_eq!(record["exit"].as_i64(), Some(0));
    assert_eq!(record["heartbeat"].as_bool(), Some(true));
    assert!(
        record["renewals"].as_u64().unwrap_or(0) >= 2,
        "the heartbeat should have renewed at least twice in 5 s at ttl 2: {record}"
    );
    assert_eq!(record["released"].as_bool(), Some(true));
    // released: the next caller is granted immediately
    let after = fixture.run(&[
        "daemon", "lease", "--key", key, "--ttl", "2", "--json", "--", "true",
    ]);
    assert!(
        after.status.success(),
        "after release: {}",
        stderr_of(&after)
    );

    // (b) control: the same holder without the heartbeat loses the lease at its TTL
    let control_key = "write:/tmp/codex-lease-control";
    let mut stale = fixture
        .command(&[
            "daemon",
            "lease",
            "--key",
            control_key,
            "--ttl",
            "2",
            "--no-renew",
            "--json",
            "--",
            "sleep",
            "6",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn control holder");
    assert!(
        wait_until(Duration::from_secs(20), || {
            fixture
                .leases()
                .iter()
                .any(|lease| lease_matches(lease, control_key))
        }),
        "the control holder did not acquire `{control_key}`"
    );
    // the lease expires at its TTL (no renewal): wait until the arbiter no longer holds it
    assert!(
        wait_until(Duration::from_secs(20), || {
            !fixture
                .leases()
                .iter()
                .any(|lease| lease_matches(lease, control_key))
        }),
        "an unrenewed lease is still listed after its TTL"
    );
    // the next caller is granted it while `sleep 6` still runs
    let granted = fixture.run(&[
        "daemon",
        "lease",
        "--key",
        control_key,
        "--ttl",
        "5",
        "--json",
        "--",
        "true",
    ]);
    assert!(
        granted.status.success(),
        "an expired (unrenewed) lease must be granted to the next caller: {}",
        stderr_of(&granted)
    );
    let mut control_out = String::new();
    {
        use std::io::Read;
        stale
            .stdout
            .take()
            .expect("control stdout")
            .read_to_string(&mut control_out)
            .expect("read control stdout");
    }
    let _ = stale.wait();
    let control = json(&control_out);
    assert_eq!(control["heartbeat"].as_bool(), Some(false));
    assert_eq!(control["renewals"].as_u64(), Some(0));
}

#[test]
fn lease_without_a_daemon_starts_the_engine_or_is_daemon_down() {
    // ORD-197 (auto-spawn, §6.2): the first client that finds no engine starts one instead of
    // failing; only a host with no engine binary at all is the typed `E_DAEMON_DOWN`.
    let fixture = Fixture::new();
    let out = fixture.run(&[
        "daemon",
        "lease",
        "--key",
        "write:/tmp/x",
        "--ttl",
        "2",
        "--json",
        "--",
        "true",
    ]);
    assert!(
        out.status.success(),
        "the lease should auto-spawn the engine: {}",
        stderr_of(&out)
    );
    assert!(fixture.socket.exists(), "no engine socket after auto-spawn");
    assert_eq!(json(&stdout_of(&out))["exit"], 0);

    // with no engine binary to spawn, the client is the typed E_DAEMON_DOWN
    let missing = Command::new(bin())
        .args([
            "daemon",
            "lease",
            "--key",
            "write:/tmp/x",
            "--ttl",
            "2",
            "--",
            "true",
        ])
        .env("HOME", fixture.home.display().to_string())
        .env("CODEX_STATE_DIR", fixture.state.display().to_string())
        .env(
            "CODEX_SOCKET",
            fixture.home.join("other.sock").display().to_string(),
        )
        .env("CODEXD", "/nonexistent/codexd-missing")
        .output()
        .expect("run codex");
    assert!(!missing.status.success());
    let err = stderr_of(&missing);
    assert!(err.contains("E_DAEMON_DOWN"), "{err}");
}

// ---- 2. the system-scope upgrade ----

#[test]
fn service_upgrade_system_scope_runs_the_handoff_and_reports_the_system_unit() {
    let mut fixture = Fixture::new();
    fixture.start_daemon();
    let unit_expected = if cfg!(target_os = "macos") {
        "LaunchDaemons"
    } else {
        "systemd/system"
    };

    // --print names the scope and the system unit, and touches nothing
    let printed = fixture.run(&[
        "service",
        "upgrade",
        "--system",
        "--to",
        bin(),
        "--print",
        "--json",
    ]);
    assert!(printed.status.success(), "print: {}", stderr_of(&printed));
    let plan = json(&stdout_of(&printed));
    assert_eq!(plan["scope"].as_str(), Some("system"));
    let unit = plan["unit"].as_str().unwrap_or("");
    assert!(
        unit.contains(unit_expected),
        "unit `{unit}` should be the system unit"
    );
    assert!(
        !fixture.state.join("upgrade.json").exists(),
        "--print writes nothing"
    );

    // the handoff itself: same drain → spawn → verify → commit, in the system scope
    let upgraded = fixture.run(&["service", "upgrade", "--system", "--to", bin(), "--json"]);
    assert!(
        upgraded.status.success(),
        "system upgrade failed: {}{}",
        stderr_of(&upgraded),
        stdout_of(&upgraded)
    );
    let record = json(&stdout_of(&upgraded));
    assert_eq!(record["ok"].as_bool(), Some(true));
    assert_eq!(record["scope"].as_str(), Some("system"));
    assert_eq!(record["generation"].as_u64(), Some(1));
    let unit = record["unit"].as_str().unwrap_or("");
    assert!(unit.contains(unit_expected), "unit `{unit}`");
    assert!(!fixture.state.join("handoff.json").exists());

    let state = json(&fs::read_to_string(fixture.state.join("daemon.json")).expect("daemon.json"));
    let new_pid = state["pid"].as_u64().expect("pid");
    let _ = Command::new("kill").arg(new_pid.to_string()).status();
}

// ---- 3. the codex-elevated installation ----

#[test]
fn elevated_install_status_remove_is_consented_idempotent_and_typed_when_absent() {
    let fixture = Fixture::new();
    let root = fixture.home.join("elevroot");
    let helper = fixture.home.join("codex-elevated-fixture");
    fs::write(&helper, b"#!/bin/sh\necho codex-elevated fixture helper\n").expect("helper fixture");
    let run = |args: &[&str]| {
        fixture
            .command(args)
            .env("CODEX_ELEVATED_ROOT", &root)
            .env("CODEX_ELEVATED_HELPER", &helper)
            .output()
            .expect("run codex")
    };

    // status before anything: installed false, never an error
    let status = run(&["elevated", "status", "--json"]);
    assert!(status.status.success(), "{}", stderr_of(&status));
    let value = json(&stdout_of(&status));
    assert_eq!(value["installed"].as_bool(), Some(false));
    assert_eq!(value["helper"]["present"].as_bool(), Some(false));
    assert_eq!(value["mode"], Value::Null);

    // install without consent: refused, nothing written
    let refused = run(&["elevated", "install"]);
    assert!(!refused.status.success());
    assert!(
        stderr_of(&refused).contains("--yes"),
        "{}",
        stderr_of(&refused)
    );
    assert!(!root.join("libexec/codex-elevated").exists());

    // install with consent
    let installed = run(&["elevated", "install", "--yes", "--json"]);
    assert!(installed.status.success(), "{}", stderr_of(&installed));
    let record = json(&stdout_of(&installed));
    assert_eq!(record["installed"].as_bool(), Some(true));
    assert_eq!(record["changed"], json!(["helper", "sudoers"]));
    assert_eq!(record["helper"]["mode"].as_str(), Some("0755"));
    assert_eq!(record["sudoers"]["mode"].as_str(), Some("0440"));
    let helper_path = root.join("libexec/codex-elevated");
    let rule_path = root.join("etc/sudoers.d/codex-elevated");
    assert!(helper_path.is_file() && rule_path.is_file());
    let rule = fs::read_to_string(&rule_path).expect("sudoers rule");
    assert!(
        rule.contains(&format!(
            "ALL ALL=(root) NOPASSWD: {}",
            helper_path.display()
        )),
        "rule: {rule}"
    );
    let mode = fs::metadata(&helper_path)
        .expect("meta")
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(mode, 0o755);

    // idempotent: a second install changes nothing
    let again = run(&["elevated", "install", "--yes", "--json"]);
    assert!(again.status.success(), "{}", stderr_of(&again));
    let record = json(&stdout_of(&again));
    assert_eq!(record["up_to_date"].as_bool(), Some(true));
    assert_eq!(record["changed"], json!([]));
    assert_eq!(record["commands"], json!([]));

    // status now: installed, mode and rule reported
    let status = run(&["elevated", "status", "--json"]);
    let value = json(&stdout_of(&status));
    assert_eq!(value["installed"].as_bool(), Some(true));
    assert_eq!(value["mode"].as_str(), Some("0755"));
    assert_eq!(value["helper"]["matches_source"].as_bool(), Some(true));
    assert_eq!(value["sudoers"]["content_matches"].as_bool(), Some(true));

    // remove needs consent, removes both files, and is typed when absent
    let refused = run(&["elevated", "remove"]);
    assert!(!refused.status.success());
    assert!(
        stderr_of(&refused).contains("--yes"),
        "{}",
        stderr_of(&refused)
    );
    let removed = run(&["elevated", "remove", "--yes", "--json"]);
    assert!(removed.status.success(), "{}", stderr_of(&removed));
    assert_eq!(
        json(&stdout_of(&removed))["removed"],
        json!(["helper", "sudoers"])
    );
    assert!(!helper_path.exists() && !rule_path.exists());
    let absent = run(&["elevated", "remove", "--yes"]);
    assert!(!absent.status.success());
    let err = stderr_of(&absent);
    assert!(err.contains("E_NOT_FOUND"), "{err}");
    assert!(err.contains("no elevated installation"), "{err}");
}
