//! T139 upgrade handoff CLI tests (temp HOME/state/socket, spawned daemons, wrapper scripts; no
//! real manager, no network, no secret-shaped strings): clean drain, checkpoint at the drain
//! budget, rollback on a failing target, `--print`, handoff cleanup, and two successive upgrades.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::Value;
use tempfile::TempDir;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_codex")
}

/// The engine binary beside `codex` (`codexd`): after ORD-195 the daemon's recorded binary is the
/// engine, not the `codex` front (`codex daemon run` execs it).
fn engine_bin() -> String {
    PathBuf::from(bin())
        .with_file_name("codexd")
        .display()
        .to_string()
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

    fn start_daemon(&self) -> Child {
        let child = self
            .command(&["daemon", "run"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn daemon");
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
        child
    }

    fn state_json(&self) -> Value {
        let text = fs::read_to_string(self.state.join("daemon.json")).expect("daemon.json");
        serde_json::from_str(&text).expect("state JSON")
    }

    fn upgrade_json(&self) -> Value {
        let text = fs::read_to_string(self.state.join("upgrade.json")).expect("upgrade.json");
        serde_json::from_str(&text).expect("upgrade JSON")
    }

    fn wrapper(&self, name: &str, body: &str) -> PathBuf {
        let path = self.home.join(name);
        fs::write(&path, body).expect("write wrapper");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("chmod wrapper");
        path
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
    let _ = stream.set_read_timeout(Some(Duration::from_millis(1500)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(1500)));
    stream.write_all(line.as_bytes()).ok()?;
    stream.write_all(b"\n").ok()?;
    let mut reader = BufReader::new(stream);
    let mut response = String::new();
    reader.read_line(&mut response).ok()?;
    serde_json::from_str(response.trim()).ok()
}

fn ping(socket: &Path) -> Option<Value> {
    let value = request(socket, "{\"op\":\"ping\"}")?;
    if value.get("ok").and_then(Value::as_bool) == Some(true) {
        Some(value)
    } else {
        None
    }
}

fn job_lines(socket: &Path, job_id: &str, since: u64) -> Vec<u64> {
    let line = serde_json::json!({"op": "job_output", "job": job_id, "since": since}).to_string();
    let Some(value) = request(socket, &line) else {
        return Vec::new();
    };
    value
        .get("lines")
        .and_then(Value::as_array)
        .map(|lines| {
            lines
                .iter()
                .filter_map(|line| line.get("seq").and_then(Value::as_u64))
                .collect()
        })
        .unwrap_or_default()
}

fn cleanup_pid(pid: u32) {
    let _ = Command::new("/bin/kill")
        .arg("-TERM")
        .arg(pid.to_string())
        .stderr(Stdio::null())
        .status();
    // Give the daemon time to shut down cleanly; it is adopted by launchd after the upgrade
    // command exits, so only fall back to SIGKILL if it is still alive.
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline {
        let alive = Command::new("/bin/kill")
            .arg("-0")
            .arg(pid.to_string())
            .stderr(Stdio::null())
            .status()
            .map(|status| status.success())
            .unwrap_or(false);
        if !alive {
            return;
        }
        thread::sleep(Duration::from_millis(25));
    }
    let _ = Command::new("/bin/kill")
        .arg("-KILL")
        .arg(pid.to_string())
        .stderr(Stdio::null())
        .status();
}

fn stdout_of(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).expect("stdout")
}

fn stderr_of(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).expect("stderr")
}

fn parse_json(text: &str) -> Value {
    serde_json::from_str(text.trim()).expect("json")
}

#[test]
fn clean_drain_upgrades_generation_and_preserves_output() {
    let fixture = Fixture::new();
    let mut old_child = fixture.start_daemon();
    let old_pid = old_child.id();
    let work = request(
        &fixture.socket,
        "{\"op\":\"work\",\"steps\":3,\"step_ms\":100}",
    )
    .expect("work reply");
    assert_eq!(work["ok"], true);
    let job_id = work["job_id"].as_str().expect("job id").to_string();

    let out = fixture.run(&[
        "service",
        "upgrade",
        "--to",
        bin(),
        "--drain-timeout",
        "5",
        "--json",
    ]);
    assert!(
        out.status.success(),
        "status {:?}, stderr: {}",
        out.status.code(),
        stderr_of(&out)
    );
    let result = parse_json(&stdout_of(&out));
    assert_eq!(result["ok"], true);
    assert_eq!(result["from_pid"], old_pid);
    let to_pid = result["to_pid"].as_u64().expect("to_pid") as u32;
    assert_ne!(to_pid, old_pid);
    assert_eq!(result["generation"], 1);
    assert_eq!(result["drained"], "clean");
    assert_eq!(result["rolled_back"], false);
    assert!(result["duration_ms"].is_u64());

    wait_until(Duration::from_secs(5), || {
        let state = fixture.state_json();
        state["pid"] == to_pid && state["generation"] == 1 && !state["last_restart"].is_null()
    });
    let state = fixture.state_json();
    assert_eq!(state["pid"], to_pid);
    assert!(state["last_restart"].is_string());
    assert_eq!(
        ping(&fixture.socket).and_then(|value| value["pid"].as_u64()),
        Some(u64::from(to_pid))
    );

    let status = request(
        &fixture.socket,
        &serde_json::json!({"op": "work_status", "job": job_id}).to_string(),
    )
    .expect("work_status");
    assert_eq!(status["state"], "done");
    let lines = job_lines(&fixture.socket, &job_id, 0);
    assert_eq!(lines, vec![1, 2, 3]);

    let journal = fs::read_to_string(
        fixture
            .state
            .join("journal")
            .join(format!("{job_id}.jsonl")),
    )
    .expect("journal");
    let seqs: Vec<u64> = journal
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|value| value.get("checkpoint").is_none())
        .filter_map(|value| value["seq"].as_u64())
        .collect();
    assert_eq!(seqs, vec![1, 2, 3]);
    assert!(!fixture.state.join("handoff.json").exists());
    assert_eq!(fixture.upgrade_json()["generation"], 1);

    let _ = old_child.wait();
    cleanup_pid(to_pid);
}

#[test]
fn checkpoint_at_drain_budget_resumes_every_line_exactly_once() {
    let fixture = Fixture::new();
    let mut old_child = fixture.start_daemon();
    let old_pid = old_child.id();
    let work = request(
        &fixture.socket,
        "{\"op\":\"work\",\"steps\":60,\"step_ms\":50}",
    )
    .expect("work reply");
    let job_id = work["job_id"].as_str().expect("job id").to_string();

    let out = fixture.run(&[
        "service",
        "upgrade",
        "--to",
        bin(),
        "--drain-timeout",
        "0",
        "--json",
    ]);
    assert!(
        out.status.success(),
        "status {:?}, stderr: {}",
        out.status.code(),
        stderr_of(&out)
    );
    let result = parse_json(&stdout_of(&out));
    assert_eq!(result["ok"], true);
    assert_eq!(result["from_pid"], old_pid);
    let to_pid = result["to_pid"].as_u64().expect("to_pid") as u32;
    assert_eq!(result["generation"], 1);
    assert_eq!(result["drained"], "checkpointed");
    let adopted: Vec<&str> = result["adopted"]
        .as_array()
        .expect("adopted array")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert!(adopted.contains(&job_id.as_str()));

    let settled = wait_until(Duration::from_secs(60), || {
        job_lines(&fixture.socket, &job_id, 0).len() == 60
            && request(
                &fixture.socket,
                &serde_json::json!({"op": "work_status", "job": job_id}).to_string(),
            )
            .and_then(|value| value["state"].as_str().map(str::to_string))
                == Some("done".to_string())
    });
    let lines = job_lines(&fixture.socket, &job_id, 0);
    assert!(
        settled,
        "job did not reach 60 lines + done within 60s: {} lines",
        lines.len()
    );
    assert_eq!(lines, (1..=60).collect::<Vec<u64>>());
    let after_20 = job_lines(&fixture.socket, &job_id, 20);
    assert_eq!(after_20, (21..=60).collect::<Vec<u64>>());
    let journal_text = fs::read_to_string(
        fixture
            .state
            .join("journal")
            .join(format!("{job_id}.jsonl")),
    )
    .expect("journal");
    assert!(journal_text.lines().any(|line| {
        serde_json::from_str::<Value>(line)
            .ok()
            .and_then(|value| value.get("checkpoint").and_then(Value::as_bool))
            == Some(true)
    }));

    let state = fixture.state_json();
    assert_eq!(state["pid"], to_pid);
    assert_eq!(state["generation"], 1);
    assert!(!fixture.state.join("handoff.json").exists());
    let _ = old_child.wait();
    cleanup_pid(to_pid);
}

#[test]
fn failing_target_check_rolls_back_without_touching_state() {
    let fixture = Fixture::new();
    let mut old_child = fixture.start_daemon();
    let old_pid = old_child.id();
    let work = request(
        &fixture.socket,
        "{\"op\":\"work\",\"steps\":5,\"step_ms\":100}",
    )
    .expect("work reply");
    let job_id = work["job_id"].as_str().expect("job id").to_string();
    let wrapper = fixture.wrapper("fail-check.sh", "#!/bin/sh\nexit 1\n");

    let out = fixture.run(&[
        "service",
        "upgrade",
        "--to",
        wrapper.to_str().expect("wrapper path"),
        "--drain-timeout",
        "5",
        "--json",
    ]);
    assert_eq!(out.status.code(), Some(1));
    let stderr = stderr_of(&out);
    assert!(stderr.contains("E_UPGRADE_CHECK"), "{stderr}");
    assert!(!fixture.state.join("upgrade.json").exists());
    assert!(!fixture.state.join("handoff.json").exists());
    assert_eq!(fixture.state_json()["pid"], old_pid);

    wait_until(Duration::from_secs(5), || {
        job_lines(&fixture.socket, &job_id, 0).len() == 5
            && request(
                &fixture.socket,
                &serde_json::json!({"op": "work_status", "job": job_id}).to_string(),
            )
            .and_then(|value| value["state"].as_str().map(str::to_string))
                == Some("done".to_string())
    });
    assert_eq!(job_lines(&fixture.socket, &job_id, 0), vec![1, 2, 3, 4, 5]);

    let _ = Command::new("/bin/kill")
        .arg("-TERM")
        .arg(old_pid.to_string())
        .status();
    let _ = old_child.wait();
}

#[test]
fn failing_new_daemon_health_rolls_back_and_resumes_job() {
    let fixture = Fixture::new();
    let mut old_child = fixture.start_daemon();
    let old_pid = old_child.id();
    let work = request(
        &fixture.socket,
        "{\"op\":\"work\",\"steps\":20,\"step_ms\":50}",
    )
    .expect("work reply");
    let job_id = work["job_id"].as_str().expect("job id").to_string();
    let wrapper = fixture.wrapper(
        "fail-health.sh",
        "#!/bin/sh\nif [ \"$1\" = \"daemon\" ] && [ \"$2\" = \"check\" ]; then\n  printf '{\"ok\":true,\"version\":\"0.0.1\",\"schema_epoch\":0}\\n'\n  exit 0\nfi\nexit 1\n",
    );

    let out = fixture.run(&[
        "service",
        "upgrade",
        "--to",
        wrapper.to_str().expect("wrapper path"),
        "--drain-timeout",
        "0",
        "--json",
    ]);
    assert_eq!(out.status.code(), Some(1));
    let stderr = stderr_of(&out);
    assert!(stderr.contains("E_UPGRADE_ROLLED_BACK"), "{stderr}");
    let result = parse_json(&stdout_of(&out));
    assert_eq!(result["rolled_back"], true);
    assert_eq!(result["ok"], false);
    assert_eq!(result["from_pid"], old_pid);

    let upgrade = fixture.upgrade_json();
    assert_eq!(upgrade["rolled_back"], true);
    let state = fixture.state_json();
    assert_eq!(state["rolled_back"], true);
    assert_eq!(state["generation"], 0);
    assert_ne!(state["pid"], old_pid);

    let settled = wait_until(Duration::from_secs(60), || {
        job_lines(&fixture.socket, &job_id, 0).len() == 20
            && request(
                &fixture.socket,
                &serde_json::json!({"op": "work_status", "job": job_id}).to_string(),
            )
            .and_then(|value| value["state"].as_str().map(str::to_string))
                == Some("done".to_string())
    });
    assert!(settled, "job did not reach 20 lines + done within 60s");
    assert_eq!(
        job_lines(&fixture.socket, &job_id, 0),
        (1..=20).collect::<Vec<u64>>()
    );
    assert!(ping(&fixture.socket).is_some());

    let _ = old_child.wait();
    let final_pid = fixture.state_json()["pid"].as_u64().expect("final pid") as u32;
    cleanup_pid(final_pid);
}

#[test]
fn print_touches_nothing() {
    let fixture = Fixture::new();
    let mut child = fixture.start_daemon();
    let pid = child.id();
    let before_state = fs::read_to_string(fixture.state.join("daemon.json")).expect("state");
    let out = fixture.run(&["service", "upgrade", "--to", bin(), "--print", "--json"]);
    assert!(
        out.status.success(),
        "status {:?}, stderr: {}",
        out.status.code(),
        stderr_of(&out)
    );
    let plan = parse_json(&stdout_of(&out));
    assert_eq!(plan["print"], true);
    assert_eq!(plan["dry_run"], true);
    assert_eq!(plan["op"], "upgrade");
    assert!(
        plan["steps"]
            .as_array()
            .is_some_and(|steps| steps.len() >= 6)
    );
    assert!(!fixture.state.join("upgrade.json").exists());
    assert!(!fixture.state.join("handoff.json").exists());
    assert_eq!(
        fs::read_to_string(fixture.state.join("daemon.json")).expect("state after"),
        before_state
    );
    assert_eq!(fixture.state_json()["pid"], pid);

    let _ = Command::new("/bin/kill")
        .arg("-TERM")
        .arg(pid.to_string())
        .status();
    let _ = child.wait();
}

#[test]
fn two_successive_upgrades_bump_generation_twice() {
    let fixture = Fixture::new();
    let mut old_child = fixture.start_daemon();
    let first = fixture.run(&[
        "service",
        "upgrade",
        "--to",
        bin(),
        "--drain-timeout",
        "5",
        "--json",
    ]);
    assert!(
        first.status.success(),
        "status {:?}, stderr: {}",
        first.status.code(),
        stderr_of(&first)
    );
    let first_result = parse_json(&stdout_of(&first));
    let first_pid = first_result["to_pid"].as_u64().expect("first to_pid") as u32;
    assert_eq!(first_result["generation"], 1);
    wait_until(Duration::from_secs(5), || {
        fixture.state_json()["pid"] == first_pid && fixture.state_json()["generation"] == 1
    });
    let _ = old_child.wait();

    let second = fixture.run(&[
        "service",
        "upgrade",
        "--to",
        bin(),
        "--drain-timeout",
        "5",
        "--json",
    ]);
    assert!(
        second.status.success(),
        "status {:?}, stderr: {}",
        second.status.code(),
        stderr_of(&second)
    );
    let second_result = parse_json(&stdout_of(&second));
    let second_pid = second_result["to_pid"].as_u64().expect("second to_pid") as u32;
    assert_ne!(second_pid, first_pid);
    assert_eq!(second_result["generation"], 2);
    assert_eq!(second_result["from_pid"], first_pid);
    wait_until(Duration::from_secs(5), || {
        fixture.state_json()["pid"] == second_pid && fixture.state_json()["generation"] == 2
    });
    let state = fixture.state_json();
    assert_eq!(state["pid"], second_pid);
    assert_eq!(state["generation"], 2);
    let upgrade = fixture.upgrade_json();
    assert_eq!(upgrade["generation"], 2);
    assert_eq!(upgrade["rolled_back"], false);
    assert_eq!(
        upgrade["generations"]
            .as_array()
            .expect("generations")
            .len(),
        2
    );
    assert_eq!(upgrade["prev_binary"], engine_bin());
    assert!(!fixture.state.join("handoff.json").exists());
    cleanup_pid(second_pid);
}
