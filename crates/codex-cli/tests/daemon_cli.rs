//! T138 daemon CLI tests (temp HOME/state/socket; no real manager): daemon start/state/socket
//! ping+status, single-instance conflict, malformed request resilience, SIGHUP reloads, SIGTERM
//! graceful exit, `service status --json` merged fields.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::{Child, Command, Output, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::Value;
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
        }
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(bin());
        command
            .args(args)
            .current_dir(&self.home)
            .env_clear()
            .env("PATH", "/bin:/usr/bin:/usr/sbin")
            .env("HOME", &self.home)
            .env("PWD", &self.home)
            .env("XDG_CONFIG_HOME", &self.config)
            .env("XDG_STATE_HOME", &self.state)
            .env("CODEX_STATE_DIR", &self.state)
            .env("CODEX_SOCKET", &self.socket);
        command
    }

    fn run(&self, args: &[&str]) -> Output {
        self.command(args).output().expect("run codex")
    }

    fn start_daemon(&self) -> DaemonGuard {
        let child = self
            .command(&["daemon", "run"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn daemon");
        let guard = DaemonGuard {
            child: Some(child),
            socket: self.socket.clone(),
        };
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
        guard
    }

    fn state_json(&self) -> Value {
        let text = fs::read_to_string(self.state.join("daemon.json")).expect("daemon.json");
        serde_json::from_str(&text).expect("state JSON")
    }
}

struct DaemonGuard {
    child: Option<Child>,
    socket: PathBuf,
}

impl DaemonGuard {
    fn pid(&self) -> u32 {
        self.child.as_ref().expect("child").id()
    }

    fn terminate_and_wait(&mut self) -> std::process::ExitStatus {
        let Some(mut child) = self.child.take() else {
            panic!("daemon already stopped");
        };
        let _ = Command::new("kill")
            .arg("-TERM")
            .arg(child.id().to_string())
            .status();
        child.wait().expect("wait daemon")
    }
}

impl Drop for DaemonGuard {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = Command::new("kill")
                .arg("-TERM")
                .arg(child.id().to_string())
                .status();
            let _ = child.wait();
        }
        let _ = fs::remove_file(&self.socket);
    }
}

fn wait_until(timeout: Duration, mut check: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if check() {
            return true;
        }
        thread::sleep(Duration::from_millis(20));
    }
    check()
}

fn request(socket: &PathBuf, line: &str) -> Option<Value> {
    let mut stream = UnixStream::connect(socket).ok()?;
    let _ = stream.set_read_timeout(Some(Duration::from_millis(800)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(800)));
    stream.write_all(line.as_bytes()).ok()?;
    stream.write_all(b"\n").ok()?;
    let mut reader = BufReader::new(stream);
    let mut response = String::new();
    reader.read_line(&mut response).ok()?;
    serde_json::from_str(response.trim()).ok()
}

fn ping(socket: &PathBuf) -> Option<Value> {
    let value = request(socket, "{\"op\":\"ping\"}")?;
    if value.get("ok").and_then(Value::as_bool) == Some(true) {
        Some(value)
    } else {
        None
    }
}

fn send_signal(pid: u32, signal: &str) {
    let status = Command::new("kill")
        .arg(format!("-{signal}"))
        .arg(pid.to_string())
        .status()
        .expect("kill");
    assert!(status.success(), "kill -{signal} {pid}");
}

fn mode_of(path: &std::path::Path) -> u32 {
    fs::metadata(path).expect("metadata").permissions().mode() & 0o777
}

#[test]
fn daemon_state_socket_single_instance_and_service_status() {
    let fixture = Fixture::new();
    let guard = fixture.start_daemon();
    let pid = guard.pid();

    let state = fixture.state_json();
    assert_eq!(state["pid"], pid);
    assert_eq!(state["mode"], "foreground");
    assert_eq!(state["running"], true);
    assert_eq!(state["workers"], 0);
    assert_eq!(state["queue_depth"], 0);
    assert_eq!(state["epoch"], 0);
    assert_eq!(state["reloads"], 0);
    assert!(state["last_restart"].is_null());
    assert!(state["version"].as_str().is_some_and(|v| !v.is_empty()));
    assert!(
        state["started_at"]
            .as_str()
            .is_some_and(|s| s.ends_with('Z'))
    );
    assert_eq!(state["state_dir"], fixture.state.display().to_string());
    assert_eq!(state["socket"], fixture.socket.display().to_string());
    assert!(state["uptime_s"].as_u64().is_some());

    assert_eq!(mode_of(&fixture.state.join("daemon.json")), 0o600);
    assert_eq!(mode_of(&fixture.state.join("daemon.lock")), 0o600);
    assert_eq!(
        mode_of(&fixture.state.join("logs").join("daemon.log")),
        0o600
    );
    assert_eq!(
        fs::read_to_string(fixture.state.join("daemon.lock"))
            .expect("lock")
            .trim(),
        pid.to_string()
    );
    let log = fs::read_to_string(fixture.state.join("logs").join("daemon.log")).expect("log");
    assert!(log.contains(" start "), "{log}");
    assert!(log.contains(&format!("pid={pid}")), "{log}");

    let ping_reply = ping(&fixture.socket).expect("ping");
    assert_eq!(ping_reply["pid"], pid);
    let status: Value = request(&fixture.socket, "{\"op\":\"status\"}").expect("status");
    assert_eq!(status["pid"], pid);
    assert_eq!(status["running"], true);
    assert_eq!(status["workers"], 0);
    assert_eq!(status["queue_depth"], 0);
    assert_eq!(status["reloads"], 0);
    assert!(status["uptime_s"].as_u64().is_some());
    assert_eq!(status["socket"], fixture.socket.display().to_string());

    // A malformed line gets E_PARSE and the loop stays alive for the next request.
    let malformed = request(&fixture.socket, "{not json").expect("malformed reply");
    assert_eq!(malformed["ok"], false);
    assert_eq!(malformed["error"], "E_PARSE");
    let unknown = request(&fixture.socket, "{\"op\":\"nope\"}").expect("unknown reply");
    assert_eq!(unknown["ok"], false);
    assert_eq!(unknown["error"], "E_NOT_FOUND");
    assert!(
        ping(&fixture.socket).is_some(),
        "loop died after malformed request"
    );

    // Second instance: nonzero E_CONFLICT naming the running pid and lock path.
    let second = fixture.run(&["daemon", "run"]);
    assert_eq!(second.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&second.stderr);
    assert!(stderr.contains("E_CONFLICT"), "{stderr}");
    assert!(stderr.contains(&pid.to_string()), "{stderr}");
    assert!(stderr.contains("daemon.lock"), "{stderr}");
    assert!(
        ping(&fixture.socket).is_some(),
        "first daemon must stay alive"
    );

    // §18.6: service status merges manager fields with the daemon's own fields.
    let output = fixture.run(&["service", "status", "--json", "--manager", "launchd"]);
    assert!(
        output.status.success(),
        "service status failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let service_status: Value = serde_json::from_str(&String::from_utf8_lossy(&output.stdout))
        .expect("service status JSON");
    assert_eq!(service_status["running"], true);
    assert_eq!(service_status["live"], true);
    assert_eq!(service_status["pid"], pid);
    assert_eq!(service_status["version"], state["version"]);
    assert_eq!(
        service_status["socket"],
        fixture.socket.display().to_string()
    );
    assert_eq!(service_status["workers"], 0);
    assert_eq!(service_status["queue_depth"], 0);
    assert_eq!(service_status["reloads"], 0);
    assert!(service_status["last_restart"].is_null());
    assert!(service_status["uptime_s"].as_u64().is_some());
    assert_eq!(service_status["segment"], "●");
    assert_eq!(service_status["installed"], false);
    assert_eq!(service_status["loaded"], false);

    drop(guard);
}

#[test]
fn sighup_reloads_and_sigterm_shuts_down_cleanly() {
    let fixture = Fixture::new();
    fs::write(
        fixture.config.join("codex").join("config.toml"),
        "[settings]\nmotion = \"full\"\n",
    )
    .expect("config");
    let mut guard = fixture.start_daemon();
    let pid = guard.pid();

    send_signal(pid, "HUP");
    wait_until(Duration::from_secs(3), || {
        fixture.state_json()["reloads"] == 1
    });
    let state = fixture.state_json();
    assert_eq!(state["reloads"], 1);
    let status: Value = request(&fixture.socket, "{\"op\":\"status\"}").expect("status");
    assert_eq!(status["reloads"], 1);
    let log = fs::read_to_string(fixture.state.join("logs").join("daemon.log")).expect("log");
    assert!(log.contains(" reload "), "{log}");
    assert!(log.contains("reloads=1"), "{log}");
    assert!(log.contains("found=true"), "{log}");

    let exit = guard.terminate_and_wait();
    assert_eq!(
        exit.code(),
        Some(0),
        "SIGTERM must exit 0 (parks by design)"
    );
    assert!(!fixture.socket.exists(), "socket must be cleaned up");
    assert!(
        !fixture.state.join("daemon.lock").exists(),
        "lock must be released"
    );
    let stopped = fixture.state_json();
    assert_eq!(stopped["running"], false);
    let log = fs::read_to_string(fixture.state.join("logs").join("daemon.log")).expect("log");
    assert!(log.contains(" signal signal=SIGTERM"), "{log}");
    assert!(log.contains(" shutdown pid="), "{log}");
}
