//! T180 (ORD-176) daemon arbiter — cross-process leases on the daemon socket: two `codex act run`
//! processes serialize on the same write set (`E_BUSY` + `blocked_by` naming the holder's pid),
//! fencing tokens are monotonic across processes and daemon restarts, expired leases are granted
//! to the next caller, `codex daemon status --json` lists the live leases, and an unreachable
//! daemon falls back to the process-local table recorded as `lease: "local"`.

use std::fs;
use std::io::{BufRead, BufReader, Write};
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
    fakebin: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let home = dir.path().to_path_buf();
        let state = home.join("state");
        let config = home.join(".config");
        let socket = home.join("daemon.sock");
        let fakebin = home.join("bin");
        for path in [&home, &state, &config, &fakebin] {
            fs::create_dir_all(path).expect("fixture dir");
        }
        Self {
            _dir: dir,
            home,
            state,
            config,
            socket,
            fakebin,
        }
    }

    fn path_env(&self) -> String {
        format!("{}:/usr/bin:/bin", self.fakebin.display())
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(bin());
        command
            .args(args)
            .current_dir(&self.home)
            .env_clear()
            .env("PATH", self.path_env())
            .env("HOME", &self.home)
            .env("PWD", &self.home)
            .env("XDG_CONFIG_HOME", &self.config)
            .env("CODEX_CONFIG_HOME", self.config.join("codex"))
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

    fn copy_fixture(&self) {
        fs::create_dir_all(self.home.join("src")).expect("src");
        fs::create_dir_all(self.home.join("dst")).expect("dst");
        fs::write(self.home.join("src/a.txt"), "hello\n").expect("src file");
    }

    /// A fake `cp` that records a start marker, sleeps so the lease stays held, then copies.
    fn slow_cp(&self, seconds: u32) {
        let path = self.fakebin.join("cp");
        let body = format!(
            "#!/bin/sh\n: > \"$HOME/cp-started\"\nsleep {seconds}\nexec /usr/bin/cp \"$@\"\n"
        );
        fs::write(&path, body).expect("write cp");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("chmod");
        }
    }
}

struct DaemonGuard {
    child: Option<Child>,
    socket: PathBuf,
}

impl DaemonGuard {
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

fn request(socket: &Path, line: &str) -> Option<Value> {
    let mut stream = UnixStream::connect(socket).ok()?;
    let _ = stream.set_read_timeout(Some(Duration::from_millis(2000)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(2000)));
    stream.write_all(line.as_bytes()).ok()?;
    stream.write_all(b"\n").ok()?;
    let mut reader = BufReader::new(stream);
    let mut response = String::new();
    reader.read_line(&mut response).ok()?;
    serde_json::from_str(response.trim()).ok()
}

fn call(socket: &Path, value: Value) -> Value {
    request(socket, &value.to_string()).expect("daemon reply")
}

fn ping(socket: &Path) -> Option<Value> {
    let value = request(socket, "{\"op\":\"ping\"}")?;
    if value.get("ok").and_then(Value::as_bool) == Some(true) {
        Some(value)
    } else {
        None
    }
}

fn parse_json(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or_else(|error| panic!("not JSON: {error}\n{text}"))
}

#[test]
fn two_processes_serialize_on_the_same_write_set_and_the_second_names_the_first_pid() {
    let fixture = Fixture::new();
    fixture.copy_fixture();
    fixture.slow_cp(3);
    let _daemon = fixture.start_daemon();

    // child 1: holds the lease while its fake `cp` sleeps
    let first = fixture
        .command(&["act", "run", "copy ~/src to ~/dst", "--yes", "--json"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn first");
    let first_pid = first.id();
    assert!(
        wait_until(Duration::from_secs(20), || {
            fixture.home.join("cp-started").exists()
        }),
        "the first process never reached its copy step"
    );

    // `daemon status --json` lists the live lease: keys, holder, pid, age — no secret
    let status = fixture.run(&["daemon", "status", "--json"]);
    assert!(
        status.status.success(),
        "{}",
        String::from_utf8_lossy(&status.stderr)
    );
    let status_json = parse_json(&String::from_utf8_lossy(&status.stdout));
    let leases = status_json
        .get("leases")
        .and_then(Value::as_array)
        .expect("status --json carries leases");
    assert_eq!(leases.len(), 1, "one live lease: {leases:?}");
    let lease = &leases[0];
    let holder = lease["holder"].as_str().expect("holder").to_string();
    assert!(!holder.is_empty(), "{lease:?}");
    assert_eq!(lease["pid"].as_u64(), Some(first_pid as u64), "{lease:?}");
    assert!(
        lease["keys"]
            .as_array()
            .expect("keys")
            .iter()
            .any(|key| key.as_str().is_some_and(|key| key.ends_with("/dst"))),
        "{lease:?}"
    );
    assert!(lease["age_s"].as_u64().is_some(), "{lease:?}");
    let allowed = [
        "token",
        "holder",
        "keys",
        "ttl_secs",
        "acquired_at",
        "expires_at",
        "age_s",
        "pid",
        "host",
    ];
    for key in lease.as_object().expect("lease object").keys() {
        assert!(
            allowed.contains(&key.as_str()),
            "unexpected lease field {key}"
        );
    }

    // child 2: same write set, while child 1 holds the lease → E_BUSY naming the first's pid
    let second = fixture.run(&["act", "run", "copy ~/src to ~/dst", "--yes", "--json"]);
    let combined = format!(
        "{}\n{}",
        String::from_utf8_lossy(&second.stdout),
        String::from_utf8_lossy(&second.stderr)
    );
    assert!(
        !second.status.success(),
        "second run is refused: {combined}"
    );
    assert!(combined.contains("E_BUSY"), "{combined}");
    assert!(
        combined.contains(&format!("pid {first_pid}")),
        "blocked_by names the first process's pid {first_pid}: {combined}"
    );
    assert!(combined.contains(&holder), "{combined}");

    // child 1 finishes and releases; child 3 proceeds
    let first_output = first.wait_with_output().expect("wait first");
    assert!(
        first_output.status.success(),
        "first run: {}",
        String::from_utf8_lossy(&first_output.stderr)
    );
    let first_record = parse_json(&String::from_utf8_lossy(&first_output.stdout));
    assert_eq!(
        first_record["lease_source"].as_str(),
        Some("daemon"),
        "{first_record}"
    );
    assert_eq!(
        first_record["lease"]["pid"].as_u64(),
        Some(first_pid as u64),
        "the granted lease carries the holder's pid: {first_record}"
    );
    let third = fixture.run(&["act", "run", "copy ~/src to ~/dst", "--yes", "--json"]);
    assert!(
        third.status.success(),
        "after release the next caller proceeds: {}\n{}",
        String::from_utf8_lossy(&third.stdout),
        String::from_utf8_lossy(&third.stderr)
    );
    let third_record = parse_json(&String::from_utf8_lossy(&third.stdout));
    assert!(
        third_record["lease"]["token"].as_u64().expect("token")
            > first_record["lease"]["token"].as_u64().expect("token"),
        "fencing tokens increase across processes"
    );
    assert_eq!(
        third_record["lease_source"].as_str(),
        Some("daemon"),
        "{third_record}"
    );
}

#[test]
fn fencing_tokens_are_monotonic_across_processes_and_a_restart_and_expired_leases_are_granted() {
    let fixture = Fixture::new();
    let mut daemon = fixture.start_daemon();
    let socket = fixture.socket.clone();

    // two separate socket clients (two processes) on the same key
    let acquired = call(
        &socket,
        json!({"op": "lease.acquire", "keys": ["write:/tmp/arbiter-x"], "holder": "client-a", "ttl_secs": 60, "pid": 4242}),
    );
    assert_eq!(acquired["ok"].as_bool(), Some(true), "{acquired}");
    let first = acquired["lease"].clone();
    let token_a = first["token"].as_u64().expect("token");
    assert_eq!(first["pid"].as_u64(), Some(4242), "{first}");
    assert!(
        first["host"].as_str().is_some_and(|host| !host.is_empty()),
        "{first}"
    );
    // renew extends the ttl, the list shows it
    let renewed = call(
        &socket,
        json!({"op": "lease.renew", "token": token_a, "ttl_secs": 90}),
    );
    assert_eq!(renewed["ok"].as_bool(), Some(true), "{renewed}");
    let listed = call(&socket, json!({"op": "lease.list"}));
    assert_eq!(
        listed["leases"][0]["ttl_secs"].as_u64(),
        Some(90),
        "{listed}"
    );
    // release, then a second acquire gets a strictly higher token
    let released = call(&socket, json!({"op": "lease.release", "token": token_a}));
    assert_eq!(released["released"].as_bool(), Some(true), "{released}");
    let again = call(
        &socket,
        json!({"op": "lease.acquire", "keys": ["write:/tmp/arbiter-x"], "holder": "client-b", "ttl_secs": 60, "pid": 5151}),
    );
    assert_eq!(again["ok"].as_bool(), Some(true), "{again}");
    let token_b = again["lease"]["token"].as_u64().expect("token");
    assert!(token_b > token_a, "monotonic: {token_b} > {token_a}");
    // a live lease blocks another holder, naming the holder and its pid
    let blocked = call(
        &socket,
        json!({"op": "lease.acquire", "keys": ["write:/tmp/arbiter-x"], "holder": "client-c", "ttl_secs": 60, "pid": 6161}),
    );
    assert_eq!(blocked["ok"].as_bool(), Some(false), "{blocked}");
    assert_eq!(
        blocked["blocked"]["holder"].as_str(),
        Some("client-b"),
        "{blocked}"
    );
    assert_eq!(blocked["blocked"]["pid"].as_u64(), Some(5151), "{blocked}");
    call(&socket, json!({"op": "lease.release", "token": token_b}));

    // restart the daemon on the same state root: the fencing token does not repeat
    let status = daemon.terminate_and_wait();
    assert!(status.success() || status.code().is_some(), "daemon stops");
    let _daemon2 = fixture.start_daemon();
    let after_restart = call(
        &socket,
        json!({"op": "lease.acquire", "keys": ["write:/tmp/arbiter-x"], "holder": "client-d", "ttl_secs": 60, "pid": 7171}),
    );
    assert_eq!(after_restart["ok"].as_bool(), Some(true), "{after_restart}");
    let token_c = after_restart["lease"]["token"].as_u64().expect("token");
    assert!(
        token_c > token_b,
        "tokens persist across a restart: {token_c} > {token_b}"
    );

    // an expired lease is granted to the next caller
    let short = call(
        &socket,
        json!({"op": "lease.acquire", "keys": ["write:/tmp/arbiter-y"], "holder": "short", "ttl_secs": 1, "pid": 8181}),
    );
    assert_eq!(short["ok"].as_bool(), Some(true), "{short}");
    thread::sleep(Duration::from_millis(1300));
    let after_expiry = call(
        &socket,
        json!({"op": "lease.acquire", "keys": ["write:/tmp/arbiter-y"], "holder": "next", "ttl_secs": 60, "pid": 9191}),
    );
    assert_eq!(after_expiry["ok"].as_bool(), Some(true), "{after_expiry}");
    let token_d = after_expiry["lease"]["token"].as_u64().expect("token");
    assert!(
        token_d > short["lease"]["token"].as_u64().expect("token"),
        "the expired lease was pruned and the token stays monotonic"
    );
    // renewing an expired token fails cleanly
    let stale = call(
        &socket,
        json!({"op": "lease.renew", "token": short["lease"]["token"], "ttl_secs": 60}),
    );
    assert_eq!(stale["ok"].as_bool(), Some(false), "{stale}");
}

#[test]
fn daemon_unreachable_falls_back_to_the_process_local_table_and_records_local() {
    let fixture = Fixture::new();
    fixture.copy_fixture();
    // no daemon: the socket path does not exist
    let run = fixture.run(&["act", "run", "copy ~/src to ~/dst", "--yes", "--json"]);
    assert!(
        run.status.success(),
        "run without a daemon: {}\n{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    let record = parse_json(&String::from_utf8_lossy(&run.stdout));
    assert_eq!(
        record["lease_source"].as_str(),
        Some("local"),
        "the fallback is recorded: {record}"
    );
    assert!(
        record["lease"]["token"].as_u64().is_some(),
        "the process-local lease is recorded: {record}"
    );
    assert!(
        record["lease"].get("pid").is_none(),
        "a local lease names no pid: {record}"
    );
    assert!(fixture.home.join("dst/a.txt").is_file(), "the copy ran");
    // the report carries `lease: "local"`
    let id = record["id"].as_str().expect("id");
    let report = fixture.run(&["act", "report", id, "--json"]);
    assert!(
        report.status.success(),
        "{}",
        String::from_utf8_lossy(&report.stderr)
    );
    let report_json = parse_json(&String::from_utf8_lossy(&report.stdout));
    assert_eq!(
        report_json["lease"].as_str(),
        Some("local"),
        "{report_json}"
    );
}
