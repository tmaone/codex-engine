//! T140 session resume tests (temp HOME/state/socket, spawned daemons; no real manager, no
//! network, no secret-shaped strings): open/append, SIGTERM + respawn across a restart, resume
//! gap replay with no loss or duplicates, seq continuity, list shape, validation, and the
//! direct journal CLI with the daemon stopped.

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

    fn stop_daemon(&self, mut child: Child) {
        let pid = child.id();
        let _ = Command::new("/bin/kill")
            .arg("-TERM")
            .arg(pid.to_string())
            .stderr(Stdio::null())
            .status();
        let _ = child.wait();
        wait_until(Duration::from_secs(5), || {
            !self.socket.exists() && !self.state.join("daemon.lock").exists()
        });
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

fn request(socket: &Path, value: &Value) -> Option<Value> {
    let line = value.to_string();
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
    let value = request(socket, &json!({"op": "ping"}))?;
    if value.get("ok").and_then(Value::as_bool) == Some(true) {
        Some(value)
    } else {
        None
    }
}

fn append(socket: &Path, id: &str, kind: &str, text: &str) -> u64 {
    let reply = request(
        socket,
        &json!({"op": "session.append", "id": id, "kind": kind, "text": text}),
    )
    .expect("session.append reply");
    assert_eq!(reply["ok"], true, "{reply}");
    reply["seq"].as_u64().expect("append seq")
}

fn records_seqs(records: &[Value]) -> Vec<u64> {
    records
        .iter()
        .filter_map(|record| record.get("seq").and_then(Value::as_u64))
        .collect()
}

fn stdout_of(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).expect("stdout")
}

fn stderr_of(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).expect("stderr")
}

#[test]
fn session_survives_restart_and_journal_cli_reads_offline() {
    let fixture = Fixture::new();
    let first_daemon = fixture.start_daemon();

    let opened = request(&fixture.socket, &json!({"op": "session.open"})).expect("open");
    assert_eq!(opened["ok"], true);
    let id = opened["id"].as_str().expect("session id").to_string();
    assert!(
        id.starts_with(&format!("sess-{}-", first_daemon.id())),
        "{id}"
    );
    assert_eq!(opened["seq"], 0);

    assert_eq!(append(&fixture.socket, &id, "step", "first"), 1);
    assert_eq!(append(&fixture.socket, &id, "output", "second"), 2);
    assert_eq!(append(&fixture.socket, &id, "note", "third"), 3);
    let reopened =
        request(&fixture.socket, &json!({"op": "session.open", "id": id})).expect("reopen");
    assert_eq!(reopened["ok"], true);
    assert_eq!(reopened["id"], id.as_str());
    assert_eq!(reopened["seq"], 3);

    let listed = request(&fixture.socket, &json!({"op": "session.list"})).expect("list");
    let array = listed.as_array().expect("session.list is a JSON array");
    let entry = array
        .iter()
        .find(|entry| entry["id"] == id.as_str())
        .expect("listed session");
    assert_eq!(entry["seq"], 3);
    assert!(entry["last_ts"].is_string());

    // SIGTERM the daemon and start a new generation over the same state dir/socket.
    fixture.stop_daemon(first_daemon);
    assert!(!fixture.socket.exists());
    let second_daemon = fixture.start_daemon();

    // Reopening the existing id reads the last seq from disk and continues it.
    let reopened_after = request(&fixture.socket, &json!({"op": "session.open", "id": id}))
        .expect("reopen after restart");
    assert_eq!(reopened_after["seq"], 3);
    let resume_same = request(
        &fixture.socket,
        &json!({"op": "session.resume", "id": id, "since": 3}),
    )
    .expect("resume at cursor");
    assert_eq!(resume_same["ok"], true);
    assert_eq!(resume_same["id"], id.as_str());
    assert_eq!(resume_same["since"], 3);
    assert_eq!(resume_same["seq"], 3);
    assert_eq!(resume_same["gap"], 0);
    assert_eq!(resume_same["records"].as_array().expect("records").len(), 0);

    assert_eq!(append(&fixture.socket, &id, "step", "fourth"), 4);
    assert_eq!(append(&fixture.socket, &id, "output", "fifth"), 5);

    // A fresh client holds since=1 and replays exactly 2..5 with no gap or duplicate.
    let fresh = request(
        &fixture.socket,
        &json!({"op": "session.resume", "id": id, "since": 1}),
    )
    .expect("fresh resume");
    assert_eq!(fresh["ok"], true);
    assert_eq!(fresh["since"], 1);
    assert_eq!(fresh["seq"], 5);
    assert_eq!(fresh["gap"], 4);
    let records = fresh["records"].as_array().expect("replay records");
    assert_eq!(records_seqs(records), vec![2, 3, 4, 5]);
    assert_eq!(records[0]["kind"], "output");
    assert_eq!(records[0]["text"], "second");
    assert!(records.iter().all(|record| record["ts"].is_string()));

    let beyond = request(
        &fixture.socket,
        &json!({"op": "session.resume", "id": id, "since": 6}),
    )
    .expect("beyond reply");
    assert_eq!(beyond["ok"], false);
    assert_eq!(beyond["code"], "E_VALIDATION");
    assert_eq!(beyond["error"], "E_VALIDATION");

    let journal_path = fixture
        .state
        .join("journal")
        .join(format!("session-{id}.jsonl"));
    assert_eq!(
        fs::metadata(&journal_path)
            .expect("journal metadata")
            .permissions()
            .mode()
            & 0o777,
        0o600
    );
    let journal_text = fs::read_to_string(&journal_path).expect("journal file");
    let on_disk: Vec<Value> = journal_text
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).expect("journal line JSON"))
        .collect();
    assert_eq!(on_disk.len(), 5);
    assert_eq!(records_seqs(&on_disk), vec![1, 2, 3, 4, 5]);
    assert!(on_disk.iter().all(|record| {
        record.get("seq").is_some()
            && record.get("ts").is_some()
            && record.get("kind").is_some()
            && record.get("text").is_some()
    }));

    // CLI reads the journal and session list directly while the daemon is down.
    fixture.stop_daemon(second_daemon);
    assert!(!fixture.socket.exists());

    let cli_json = fixture.run(&["daemon", "journal", &id, "--since", "2", "--json"]);
    assert!(
        cli_json.status.success(),
        "status {:?}, stderr: {}",
        cli_json.status.code(),
        stderr_of(&cli_json)
    );
    let cli_records: Value = serde_json::from_str(stdout_of(&cli_json).trim()).expect("CLI JSON");
    let cli_seqs = records_seqs(cli_records.as_array().expect("CLI records array"));
    assert_eq!(cli_seqs, vec![3, 4, 5]);

    let cli_text = fixture.run(&["daemon", "journal", &id, "--since", "2"]);
    assert!(
        cli_text.status.success(),
        "status {:?}, stderr: {}",
        cli_text.status.code(),
        stderr_of(&cli_text)
    );
    let text_seqs: Vec<u64> = stdout_of(&cli_text)
        .lines()
        .map(|line| {
            let record: Value = serde_json::from_str(line).expect("text record JSON");
            record["seq"].as_u64().expect("text seq")
        })
        .collect();
    assert_eq!(text_seqs, vec![3, 4, 5]);

    let sessions_cli = fixture.run(&["daemon", "sessions", "--json"]);
    assert!(
        sessions_cli.status.success(),
        "status {:?}, stderr: {}",
        sessions_cli.status.code(),
        stderr_of(&sessions_cli)
    );
    let sessions_value: Value =
        serde_json::from_str(stdout_of(&sessions_cli).trim()).expect("sessions CLI JSON");
    let sessions_array = sessions_value.as_array().expect("sessions array");
    let session_entry = sessions_array
        .iter()
        .find(|entry| entry["id"] == id.as_str())
        .expect("CLI listed session");
    assert_eq!(session_entry["seq"], 5);
    assert!(session_entry["last_ts"].is_string());
}
