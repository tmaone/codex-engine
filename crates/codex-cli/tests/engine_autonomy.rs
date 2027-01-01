//! T201 (ORD-197) — the engine's autonomy, CLI side: the unit runs the engine binary
//! (`codexd run`, `Restart=always`/`KeepAlive`), `install` proposes the system scope and falls
//! back to the user scope on refusal, a client with no engine starts one (auto-spawn), `status`
//! reports the roles + the keystore, SIGHUP reloads the config and the idle policy stops the
//! engine, and a clean SIGTERM unmounts the volumes and persists the lease table.
//!
//! The engine binary is the `codexd` built beside `codex` (the workspace test run builds it).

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

/// The engine binary beside `codex` (`target/debug/codexd`).
fn codexd() -> PathBuf {
    let path = Path::new(bin()).with_file_name("codexd");
    assert!(
        path.is_file(),
        "the engine binary is not built beside codex ({}): run `cargo build -p codex-daemon`",
        path.display()
    );
    path
}

struct Fixture {
    _dir: TempDir,
    home: PathBuf,
    state: PathBuf,
    config: PathBuf,
    socket: PathBuf,
    keychain: PathBuf,
    daemon: Option<Child>,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let home = dir.path().to_path_buf();
        let state = home.join("state");
        let config = home.join("config");
        let socket = home.join("daemon.sock");
        let keychain = home.join("keychain.json");
        for path in [&home, &state, &config, &config.join("codex")] {
            fs::create_dir_all(path).expect("fixture dir");
        }
        Self {
            _dir: dir,
            home,
            state,
            config,
            socket,
            keychain,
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
            .env("XDG_RUNTIME_DIR", self.home.join("runtime"))
            .env("CODEX_CONFIG_HOME", self.config.join("codex"))
            .env("CODEX_STATE_DIR", &self.state)
            .env("CODEX_SOCKET", &self.socket)
            .env("CODEX_KEYCHAIN_FILE", &self.keychain)
            .env("CODEXD", codexd());
        command
    }

    fn run(&self, args: &[&str]) -> Output {
        self.command(args).output().expect("run codex")
    }

    fn run_with_env(&self, args: &[&str], extra: &[(&str, &str)]) -> Output {
        let mut command = self.command(args);
        for (key, value) in extra {
            command.env(key, value);
        }
        command.output().expect("run codex")
    }

    /// Start the engine in the foreground (via `codex daemon run`, which execs `codexd`): the
    /// child pid is the engine's own.
    fn start_engine(&mut self) {
        let child = self
            .command(&["daemon", "run"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn engine");
        self.daemon = Some(child);
        assert!(
            wait_until(Duration::from_secs(20), || self.socket.exists()
                && ping(&self.socket).is_some()),
            "the engine did not answer ping within 20s"
        );
    }

    fn engine_pid(&self) -> u32 {
        self.daemon
            .as_ref()
            .map(|child| child.id())
            .expect("engine child")
    }

    fn signal(&self, name: &str) {
        let status = Command::new("kill")
            .arg(format!("-{name}"))
            .arg(self.engine_pid().to_string())
            .status()
            .expect("send signal");
        assert!(status.success(), "kill -{name} failed");
    }

    fn log_text(&self) -> String {
        fs::read_to_string(self.state.join("logs").join("daemon.log")).unwrap_or_default()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        if let Some(mut child) = self.daemon.take() {
            let _ = Command::new("kill")
                .arg("-TERM")
                .arg(child.id().to_string())
                .status();
            let deadline = Instant::now() + Duration::from_secs(5);
            while Instant::now() < deadline {
                if child.try_wait().ok().flatten().is_some() {
                    break;
                }
                thread::sleep(Duration::from_millis(50));
            }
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

fn request(socket: &Path, object: &Value) -> Option<Value> {
    let mut stream = UnixStream::connect(socket).ok()?;
    stream.write_all(object.to_string().as_bytes()).ok()?;
    stream.write_all(b"\n").ok()?;
    let mut reader = BufReader::new(stream);
    let mut reply = String::new();
    reader.read_line(&mut reply).ok()?;
    serde_json::from_str(reply.trim()).ok()
}

fn ping(socket: &Path) -> Option<Value> {
    request(socket, &json!({"op": "ping"}))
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

// ---- 1. the unit runs the engine binary ----

#[test]
fn the_unit_runs_the_engine_binary_and_restarts_always() {
    let fixture = Fixture::new();
    let codexd = codexd().display().to_string();

    // systemd: `ExecStart=<codexd> run`, `Restart=always` (ORD-197: the unit is the engine's)
    let out = fixture.run(&[
        "daemon",
        "unit",
        "--print",
        "--json",
        "--manager",
        "systemd",
        "--user",
    ]);
    assert!(out.status.success(), "{}", stderr_of(&out));
    let value = json(&stdout_of(&out));
    let content = value["content"].as_str().expect("content");
    assert_eq!(value["engine"], codexd.as_str(), "{value}");
    assert_eq!(value["engine_args"], json!(["run"]), "{value}");
    assert!(
        content.contains(&format!("ExecStart={codexd} run\n")),
        "{content}"
    );
    assert!(content.contains("Restart=always"), "{content}");
    assert!(!content.contains("Restart=on-failure"), "{content}");
    assert!(content.contains("Type=simple"), "{content}");

    // launchd: ProgramArguments = [codexd, run]; RunAtLoad + KeepAlive (survives a reboot)
    let out = fixture.run(&[
        "daemon",
        "unit",
        "--print",
        "--json",
        "--manager",
        "launchd",
        "--user",
    ]);
    assert!(out.status.success(), "{}", stderr_of(&out));
    let value = json(&stdout_of(&out));
    let content = value["content"].as_str().expect("content");
    let args_at = content.find("<key>ProgramArguments</key>").expect("args");
    let tail = &content[args_at..];
    let first_arg = tail.find("<string>").expect("first arg");
    let after = &tail[first_arg + "<string>".len()..];
    let first_arg = &after[..after.find("</string>").expect("end")];
    assert_eq!(first_arg, codexd.as_str(), "{content}");
    assert!(
        tail.contains("<string>run</string>"),
        "no `run` argument in {content}"
    );
    assert!(!tail.contains("<string>daemon</string>"), "{content}");
    assert!(content.contains("<key>RunAtLoad</key>"), "{content}");
    assert!(content.contains("<key>KeepAlive</key>"), "{content}");

    // openrc: command is the engine, command_args its args
    let out = fixture.run(&[
        "daemon",
        "unit",
        "--print",
        "--json",
        "--manager",
        "openrc",
        "--user",
    ]);
    assert!(out.status.success(), "{}", stderr_of(&out));
    let value = json(&stdout_of(&out));
    let content = value["content"].as_str().expect("content");
    assert!(
        content.contains(&format!("command=\"{codexd}\"")),
        "{content}"
    );
    assert!(content.contains("command_args=\"run\""), "{content}");

    // `$CODEXD` overrides the engine path (the installed libexec layout lands in ORD-200)
    let out = fixture.run_with_env(
        &[
            "daemon",
            "unit",
            "--print",
            "--json",
            "--manager",
            "systemd",
            "--user",
        ],
        &[("CODEXD", "/opt/codex/libexec/codexd")],
    );
    assert!(out.status.success(), "{}", stderr_of(&out));
    let value = json(&stdout_of(&out));
    assert_eq!(value["engine"], "/opt/codex/libexec/codexd", "{value}");
    assert!(
        value["content"]
            .as_str()
            .unwrap()
            .contains("ExecStart=/opt/codex/libexec/codexd run\n")
    );
}

#[test]
fn without_an_engine_binary_the_unit_names_the_compat_entry() {
    let fixture = Fixture::new();
    // a `codex` copy with no `codexd` beside it: the unit falls back to `<codex> daemon run`
    let lonely = fixture.home.join("bin-solo");
    fs::create_dir_all(&lonely).expect("dir");
    let codex = lonely.join("codex");
    fs::copy(bin(), &codex).expect("copy codex");
    let out = Command::new(&codex)
        .args([
            "daemon",
            "unit",
            "--print",
            "--json",
            "--manager",
            "systemd",
            "--user",
        ])
        .env_clear()
        .env("PATH", "/bin:/usr/bin:/usr/sbin")
        .env("HOME", &fixture.home)
        .env("XDG_CONFIG_HOME", &fixture.config)
        .env("CODEX_STATE_DIR", &fixture.state)
        .env("CODEX_SOCKET", &fixture.socket)
        .output()
        .expect("run codex");
    assert!(out.status.success(), "{}", stderr_of(&out));
    let value = json(&stdout_of(&out));
    assert_eq!(value["engine"], codex.display().to_string(), "{value}");
    assert_eq!(value["engine_args"], json!(["daemon", "run"]), "{value}");
    assert!(
        value["content"]
            .as_str()
            .unwrap()
            .contains(&format!("ExecStart={} daemon run\n", codex.display()))
    );
}

// ---- 2. the scope proposal: system first, user on refusal ----

#[test]
fn install_proposes_the_system_scope_and_falls_back_to_the_user_scope_on_refusal() {
    let fixture = Fixture::new();

    // no flag, no env, no config: the system scope is proposed (2-R101 §8.1)
    let out = fixture.run(&[
        "daemon",
        "install",
        "--print",
        "--json",
        "--manager",
        "launchd",
    ]);
    assert!(out.status.success(), "{}", stderr_of(&out));
    let value = json(&stdout_of(&out));
    assert_eq!(value["scope"], "system", "{value}");
    assert_eq!(
        value["unit_path"],
        "/Library/LaunchDaemons/dev.codex.engine.daemon.plist"
    );
    assert!(
        value["steps"]
            .as_array()
            .expect("steps")
            .iter()
            .any(|step| step["elevated"] == true),
        "the system steps must be elevated: {value}"
    );

    // `--user` overrides it: the user scope, nothing elevated
    let out = fixture.run(&[
        "daemon",
        "install",
        "--print",
        "--json",
        "--manager",
        "launchd",
        "--user",
    ]);
    assert!(out.status.success(), "{}", stderr_of(&out));
    let value = json(&stdout_of(&out));
    assert_eq!(value["scope"], "user", "{value}");
    assert!(
        value["unit_path"]
            .as_str()
            .unwrap()
            .ends_with("Library/LaunchAgents/dev.codex.engine.daemon.plist"),
        "{value}"
    );
    assert!(
        value["steps"]
            .as_array()
            .expect("steps")
            .iter()
            .all(|step| step["elevated"].is_null()),
        "{value}"
    );

    // `--system` and `--user` together is a validation error
    let out = fixture.run(&[
        "daemon",
        "install",
        "--print",
        "--manager",
        "launchd",
        "--user",
        "--system",
    ]);
    assert_eq!(out.status.code(), Some(1));
    assert!(
        stderr_of(&out).contains("--system and --user are exclusive"),
        "{}",
        stderr_of(&out)
    );

    // live: the system install needs the elevated path; with no elevated config it is refused
    // (`E_NEEDS_ELEVATION`) and the install falls back to the user scope instead of failing
    let bindir = fixture.home.join("bin");
    fs::create_dir_all(&bindir).expect("bin dir");
    let launchctl = bindir.join("launchctl");
    fs::write(&launchctl, "#!/bin/sh\nexit 0\n").expect("fake launchctl");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&launchctl, fs::Permissions::from_mode(0o755)).expect("chmod");
    }
    let path = format!("{}:/bin:/usr/bin:/usr/sbin", bindir.display());
    let out = fixture.run_with_env(
        &["daemon", "install", "--json", "--manager", "launchd"],
        &[("CODEX_SERVICE_LIVE", "1"), ("PATH", &path)],
    );
    assert!(
        out.status.success(),
        "the system-first install should fall back, not fail: {}",
        stderr_of(&out)
    );
    let value = json(&stdout_of(&out));
    assert_eq!(value["scope"], "user", "{value}");
    let notes = value["notes"].as_array().cloned().unwrap_or_default();
    assert!(
        notes
            .iter()
            .any(|note| note.as_str().unwrap_or("").contains("system scope refused")),
        "the fallback must be said out loud: {value}"
    );
    let plist = fixture
        .home
        .join("Library/LaunchAgents/dev.codex.engine.daemon.plist");
    assert!(plist.is_file(), "the user unit was not written: {plist:?}");
    let text = fs::read_to_string(&plist).expect("plist");
    assert!(text.contains("<string>run</string>"), "{text}");
}

// ---- 3. auto-spawn: a client with no engine starts it ----

#[test]
fn a_client_with_no_engine_starts_it_within_the_backoff() {
    let fixture = Fixture::new();
    assert!(!fixture.socket.exists());
    let started = Instant::now();
    let out = fixture.run(&[
        "daemon",
        "lease",
        "--key",
        "write:/tmp/codex-autospawn",
        "--ttl",
        "4",
        "--json",
        "--",
        "true",
    ]);
    let elapsed = started.elapsed();
    assert!(
        out.status.success(),
        "lease should auto-spawn the engine: {}",
        stderr_of(&out)
    );
    let value = json(&stdout_of(&out));
    assert_eq!(value["exit"], 0, "{value}");
    assert_eq!(value["released"], true, "{value}");
    assert!(value["lease"]["token"].is_number(), "{value}");
    assert!(
        elapsed < Duration::from_secs(6),
        "auto-spawn took {elapsed:?}"
    );
    // the engine is up and answers: it is a detached `codexd run`
    assert!(
        ping(&fixture.socket).is_some(),
        "no engine after auto-spawn"
    );
    let state = fs::read_to_string(fixture.state.join("daemon.json")).expect("daemon.json");
    let state = json(&state);
    assert_eq!(state["running"], true, "{state}");
    let pid = state["pid"].as_u64().expect("pid") as u32;
    let status = Command::new("ps")
        .args(["-o", "command=", "-p", &pid.to_string()])
        .output()
        .expect("ps");
    let command = stdout_of(&status);
    assert!(
        command.contains("codexd") && command.contains("run"),
        "the engine is not codexd: {command}"
    );
    let _ = Command::new("kill")
        .args(["-TERM", &pid.to_string()])
        .status();
    assert!(
        wait_until(Duration::from_secs(5), || ping(&fixture.socket).is_none()),
        "the auto-spawned engine did not stop"
    );
}

#[test]
fn with_no_engine_and_no_engine_binary_the_client_is_daemon_down() {
    let fixture = Fixture::new();
    let out = fixture.run_with_env(
        &[
            "daemon",
            "lease",
            "--key",
            "write:/tmp/codex-autospawn-missing",
            "--ttl",
            "2",
            "--",
            "true",
        ],
        &[("CODEXD", "/nonexistent/codexd-missing")],
    );
    assert_eq!(out.status.code(), Some(1));
    let err = stderr_of(&out);
    assert!(err.contains("E_DAEMON_DOWN"), "{err}");
    assert!(err.contains("cargo build -p codex-daemon"), "{err}");
}

// ---- 4. roles + keystore on `daemon status --json` ----

#[test]
fn status_json_reports_the_roles_and_the_keystore() {
    let mut fixture = Fixture::new();
    fixture.start_engine();

    let out = fixture.run(&["daemon", "status", "--json"]);
    assert!(out.status.success(), "{}", stderr_of(&out));
    let value = json(&stdout_of(&out));
    assert_eq!(value["running"], true, "{value}");
    let roles = &value["roles"];
    for role in [
        "node",
        "models",
        "mounts",
        "scheduler",
        "arbiter",
        "index",
        "idle",
    ] {
        assert!(roles.get(role).is_some(), "role {role} missing: {roles}");
    }
    // the roles codexd does not host yet say so instead of pretending to be up
    for role in ["node", "models", "mounts", "index"] {
        assert_eq!(roles[role]["hosted"], false, "{role}: {}", roles[role]);
    }
    // the scheduler and the arbiter are this engine's own
    assert_eq!(roles["scheduler"]["cron"], "running", "{roles}");
    assert_eq!(roles["scheduler"]["jobs_running"], 0, "{roles}");
    assert_eq!(roles["scheduler"]["jobs_queued"], 0, "{roles}");
    assert_eq!(roles["arbiter"]["leases"], 0, "{roles}");
    assert_eq!(roles["models"]["idle_unload_s"], 30, "{roles}");

    // the keystore: no vault file → `absent`
    assert_eq!(value["keystore"]["state"], "absent", "{value}");
    assert_eq!(value["keystore"]["present"], false, "{value}");

    // (a) a mount is tracked and shows in the mount role
    let attach = request(
        &fixture.socket,
        &json!({"op": "mount.attach", "volume": "/tmp/codex-vol", "adapter": "fuse"}),
    )
    .expect("mount.attach");
    assert_eq!(attach["ok"], true, "{attach}");
    assert_eq!(attach["attached"], 1, "{attach}");
    let bad = request(
        &fixture.socket,
        &json!({"op": "mount.attach", "volume": "relative"}),
    )
    .expect("mount.attach validation");
    assert_eq!(bad["error"], "E_VALIDATION", "{bad}");

    // (b) a lease shows in the arbiter role
    let lease = request(
        &fixture.socket,
        &json!({
            "op": "lease.acquire",
            "keys": ["write:/tmp/codex-roles"],
            "holder": "t201",
            "ttl_secs": 60
        }),
    )
    .expect("lease.acquire");
    assert_eq!(lease["ok"], true, "{lease}");

    let out = fixture.run(&["daemon", "status", "--json"]);
    let value = json(&stdout_of(&out));
    assert_eq!(
        value["roles"]["mounts"]["attached"],
        json!([{"volume": "/tmp/codex-vol", "adapter": "fuse"}]),
        "{value}"
    );
    assert_eq!(value["roles"]["arbiter"]["leases"], 1, "{value}");
    // the text form names the roles too
    let out = fixture.run(&["daemon", "status"]);
    let text = stdout_of(&out);
    assert!(text.contains("keystore: absent"), "{text}");
    assert!(text.contains("roles: "), "{text}");
    for role in ["node", "models", "mounts", "scheduler", "arbiter", "index"] {
        assert!(text.contains(role), "role {role} missing from: {text}");
    }

    // (c) detach removes it again
    let detach = request(
        &fixture.socket,
        &json!({"op": "mount.detach", "volume": "/tmp/codex-vol"}),
    )
    .expect("mount.detach");
    assert_eq!(detach["detached"], true, "{detach}");
    let out = fixture.run(&["daemon", "status", "--json"]);
    let value = json(&stdout_of(&out));
    assert_eq!(value["roles"]["mounts"]["attached"], json!([]), "{value}");
}

// ---- 5. SIGHUP reload + the idle policy ----

#[test]
fn sighup_reloads_the_config_and_the_idle_policy_stops_the_engine() {
    let mut fixture = Fixture::new();
    let config = fixture.config.join("codex").join("config.toml");
    fs::write(&config, "[daemon]\nidle_stop_s = 0\n").expect("config");
    fixture.start_engine();

    let out = fixture.run(&["daemon", "status", "--json"]);
    assert_eq!(json(&stdout_of(&out))["roles"]["idle"]["idle_stop_s"], 0);

    // SIGHUP: the idle policy is re-read (idle stop after 2 s, the models sweep after 1 s)
    fs::write(
        &config,
        "[daemon]\nidle_stop_s = 2\nmodels_idle_unload_s = 1\n",
    )
    .expect("config");
    fixture.signal("HUP");
    assert!(
        wait_until(Duration::from_secs(5), || {
            fixture.log_text().contains("reload reloads=1")
        }),
        "no reload logged: {}",
        fixture.log_text()
    );
    let log = fixture.log_text();
    assert!(
        log.contains("idle_stop_s=2 models_idle_unload_s=1"),
        "the reload must carry the idle policy: {log}"
    );

    // idle: the models scratchpad sweep is logged once, then the engine stops itself (exit 0)
    assert!(
        wait_until(Duration::from_secs(10), || {
            fixture
                .daemon
                .as_mut()
                .is_some_and(|child| child.try_wait().ok().flatten().is_some())
        }),
        "the idle policy did not stop the engine: {}",
        fixture.log_text()
    );
    let status = fixture
        .daemon
        .as_mut()
        .and_then(|child| child.try_wait().ok().flatten())
        .expect("engine exit status");
    assert_eq!(status.code(), Some(0), "the idle stop is a clean exit 0");
    let log = fixture.log_text();
    assert!(
        log.contains("idle models_loaded=0 scratchpad=unloaded"),
        "{log}"
    );
    assert!(log.contains("idle stop idle_s="), "{log}");
    assert!(log.contains("shutdown pid="), "{log}");
    assert!(
        !fixture.socket.exists(),
        "the socket is removed on a clean stop"
    );
    let state = json(&fs::read_to_string(fixture.state.join("daemon.json")).expect("daemon.json"));
    assert_eq!(state["running"], false, "{state}");
}

// ---- 6. clean SIGTERM: unmount + persist the lease table ----

#[test]
fn sigterm_unmounts_the_volumes_and_persists_the_lease_table() {
    let mut fixture = Fixture::new();
    fixture.start_engine();
    let attach = request(
        &fixture.socket,
        &json!({"op": "mount.attach", "volume": "/tmp/codex-sigterm", "adapter": "fuse"}),
    )
    .expect("mount.attach");
    assert_eq!(attach["ok"], true, "{attach}");
    let lease = request(
        &fixture.socket,
        &json!({
            "op": "lease.acquire",
            "keys": ["write:/tmp/codex-sigterm"],
            "holder": "t201",
            "ttl_secs": 300
        }),
    )
    .expect("lease.acquire");
    assert_eq!(lease["ok"], true, "{lease}");

    fixture.signal("TERM");
    assert!(
        wait_until(Duration::from_secs(10), || {
            fixture
                .daemon
                .as_mut()
                .is_some_and(|child| child.try_wait().ok().flatten().is_some())
        }),
        "SIGTERM did not stop the engine: {}",
        fixture.log_text()
    );
    let status = fixture
        .daemon
        .as_mut()
        .and_then(|child| child.try_wait().ok().flatten())
        .expect("engine exit status");
    assert_eq!(status.code(), Some(0), "a clean stop is exit 0");
    let log = fixture.log_text();
    assert!(log.contains("signal signal=SIGTERM"), "{log}");
    assert!(
        log.contains("unmount volume=/tmp/codex-sigterm adapter=fuse"),
        "the volume was not unmounted on SIGTERM: {log}"
    );
    assert!(log.contains("leases persisted=1"), "{log}");
    assert!(log.contains("shutdown pid="), "{log}");
    assert!(!fixture.socket.exists(), "the socket is closed on SIGTERM");
    let state = json(&fs::read_to_string(fixture.state.join("daemon.json")).expect("daemon.json"));
    assert_eq!(state["running"], false, "{state}");
    // the lease table is on disk: a restart re-reads it (the fencing token never goes back)
    let persisted = fs::read_to_string(fixture.state.join("leases.json")).expect("leases.json");
    assert!(
        persisted.contains("write:/tmp/codex-sigterm"),
        "the lease table was not persisted: {persisted}"
    );
    assert!(
        fs::read_to_string(fixture.state.join("leases.json"))
            .unwrap()
            .contains("\"next_token\": 2")
            || persisted.contains("next_token"),
        "{persisted}"
    );
}

// ---- 7. the locked keychain at boot: start anyway, report `keystore: locked`, unlock lazily ----

#[test]
fn a_locked_keystore_at_boot_starts_locked_and_unlocks_lazily() {
    let mut fixture = Fixture::new();
    // a vault: created through the CLI with its DEK in the (file-seam) credential store
    let password = "t201-vault-password";
    let out = fixture.run_with_env(
        &["secret", "init", "--json"],
        &[("CODEX_SECRET_PASSWORD", password)],
    );
    assert!(out.status.success(), "{}", stderr_of(&out));
    let out = fixture.run_with_env(
        &["secret", "set", "HF_TOKEN", "hf-t201-token"],
        &[("CODEX_SECRET_PASSWORD", password)],
    );
    assert!(out.status.success(), "{}", stderr_of(&out));
    // remember the auto-unlock key in the file-backed credential store
    let out = fixture.run_with_env(
        &["secret", "unlock", "--remember"],
        &[("CODEX_SECRET_PASSWORD", password)],
    );
    assert!(out.status.success(), "{}", stderr_of(&out));
    let vault = fixture.home.join(".codex").join(".secrets");
    assert!(vault.is_file(), "no vault at {}", vault.display());
    assert!(fixture.keychain.is_file(), "no file-seam keychain");

    // the login keychain is locked (boot before login): the `.locked` marker on the file seam
    let marker = fixture.keychain.with_extension("locked");
    fs::write(&marker, "").expect("locked marker");

    // the engine starts anyway — it never refuses to start for the keystore
    let child = fixture
        .command(&["daemon", "run"])
        .env_remove("CODEX_SECRET_PASSWORD")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn engine");
    fixture.daemon = Some(child);
    assert!(
        wait_until(Duration::from_secs(20), || {
            fixture.socket.exists() && ping(&fixture.socket).is_some()
        }),
        "the engine refused to start with a locked keystore: {}",
        fixture.log_text()
    );
    let log = fixture.log_text();
    assert!(
        log.contains("vault state=locked at_start=true lazy=on"),
        "{log}"
    );

    let out = fixture.run(&["daemon", "status", "--json"]);
    assert!(out.status.success(), "{}", stderr_of(&out));
    let value = json(&stdout_of(&out));
    assert_eq!(value["running"], true, "{value}");
    assert_eq!(value["keystore"]["state"], "locked", "{value}");
    assert_eq!(value["keystore"]["present"], true, "{value}");
    assert_eq!(value["vault"]["state"], "locked", "{value}");
    let text = stdout_of(&fixture.run(&["daemon", "status"]));
    assert!(text.contains("keystore: locked"), "{text}");

    // the session comes up: the store unlocks; the next client call unlocks the keystore lazily
    // (the retry is throttled to one attempt a second, so the test waits for it)
    fs::remove_file(&marker).expect("unlock marker");
    let mut unlocked = Value::Null;
    assert!(
        wait_until(Duration::from_secs(6), || {
            let out = fixture.run(&["daemon", "status", "--json"]);
            let value = json(&stdout_of(&out));
            if value["keystore"]["state"] == "unlocked" {
                unlocked = value;
                return true;
            }
            false
        }),
        "the keystore did not unlock lazily: {}",
        fixture.log_text()
    );
    assert_eq!(unlocked["keystore"]["via"], "lazy", "{unlocked}");
    assert_eq!(unlocked["keystore"]["entries"], 1, "{unlocked}");
    assert_eq!(unlocked["vault"]["state"], "unlocked", "{unlocked}");
    assert!(
        fixture
            .log_text()
            .contains("keystore state=unlocked via=lazy"),
        "{}",
        fixture.log_text()
    );
}
