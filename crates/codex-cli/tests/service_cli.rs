//! T137 service CLI tests (manager-free): shipped launchd/systemd/OpenRC templates, XML
//! well-formedness of the plist, `--print` plans for every verb and both managers, the
//! install --print no-write rule, status shape, upgrade T139 error, the system scope (unit as
//! the installing user, elevated steps, daemon.mode precedence), the
//! live gate, and parsed manager status samples through fake `launchctl`/`systemctl` scripts.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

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
    bindir: PathBuf,
    runtime: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let home = dir.path().to_path_buf();
        let state = home.join("state");
        let config = home.join("config");
        let bindir = home.join("bin");
        let runtime = home.join("runtime");
        for path in [&home, &state, &config, &bindir, &runtime] {
            fs::create_dir_all(path).expect("fixture dir");
        }
        Self {
            _dir: dir,
            home,
            state,
            config,
            bindir,
            runtime,
        }
    }

    fn codex(&self, args: &[&str]) -> Output {
        self.codex_with_env(args, &[])
    }

    fn base_command(&self, args: &[&str]) -> Command {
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
            .env("XDG_RUNTIME_DIR", &self.runtime)
            .env("CODEX_STATE_DIR", &self.state);
        command
    }

    fn codex_with_env(&self, args: &[&str], extra: &[(&str, &str)]) -> Output {
        let mut command = self.base_command(args);
        for (key, value) in extra {
            command.env(key, value);
        }
        command.output().expect("run codex")
    }

    #[cfg(not(target_os = "macos"))]
    fn codex_without_runtime(&self, args: &[&str]) -> Output {
        let mut command = self.base_command(args);
        command.env_remove("XDG_RUNTIME_DIR");
        command.output().expect("run codex")
    }

    fn fake_manager(&self, name: &str, body: &str) -> String {
        let path = self.bindir.join(name);
        fs::write(&path, body).expect("fake manager");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("exec");
        format!("{}:/bin:/usr/bin:/usr/sbin", self.bindir.display())
    }

    fn launchd_path(&self) -> PathBuf {
        self.home
            .join("Library/LaunchAgents/dev.codex.engine.daemon.plist")
    }

    fn systemd_path(&self) -> PathBuf {
        self.config.join("systemd/user/codex-daemon.service")
    }
}

fn stdout_of(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).expect("stdout")
}

fn stderr_of(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).expect("stderr")
}

fn expect_ok(output: Output) -> String {
    assert!(
        output.status.success(),
        "status {:?}, stderr: {}",
        output.status.code(),
        stderr_of(&output)
    );
    stdout_of(&output)
}

fn expect_fail(output: Output) -> String {
    assert_eq!(
        output.status.code(),
        Some(1),
        "stdout: {}",
        stdout_of(&output)
    );
    stderr_of(&output)
}

fn json_of(text: &str) -> Value {
    serde_json::from_str(text).expect("json")
}

fn plan(fixture: &Fixture, op: &str, manager: &str) -> Value {
    // `--user` pins the user scope: with no flag `daemon install` proposes the system scope
    // (ORD-197, 2-R101 §8.1) — the system proposal is exercised in `engine_autonomy.rs`.
    let out = expect_ok(fixture.codex(&[
        "service",
        op,
        "--print",
        "--json",
        "--manager",
        manager,
        "--user",
    ]));
    json_of(&out)
}

fn commands(plan: &Value) -> Vec<String> {
    plan["commands"]
        .as_array()
        .expect("commands array")
        .iter()
        .map(|value| value.as_str().expect("command string").to_string())
        .collect()
}

fn steps(plan: &Value) -> &Vec<Value> {
    plan["steps"].as_array().expect("steps array")
}

/// A strict tag-balance XML check for the plist template (no plist crate is a workspace dep):
/// every non-self-closing tag is closed in order, processing instructions/doctype are skipped,
/// and no placeholder marker remains.
fn xml_well_formed(text: &str) -> bool {
    if text.contains("{{") || text.contains("}}") {
        return false;
    }
    let mut stack: Vec<String> = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.find('<') {
        let after = &rest[open + 1..];
        let Some(close) = after.find('>') else {
            return false;
        };
        let token = &after[..close];
        rest = &after[close + 1..];
        if token.starts_with('?') || token.starts_with('!') {
            continue;
        }
        if let Some(name) = token.strip_prefix('/') {
            if stack.pop().as_deref() != Some(name.trim()) {
                return false;
            }
        } else if token.trim_end().ends_with('/') {
            continue;
        } else {
            let name = token.split_whitespace().next().unwrap_or("").to_string();
            if name.is_empty() {
                return false;
            }
            stack.push(name);
        }
    }
    stack.is_empty()
}

#[test]
fn unit_launchd_is_a_well_formed_plist_with_required_keys() {
    let fixture = Fixture::new();
    let out = expect_ok(fixture.codex(&[
        "service",
        "unit",
        "--print",
        "--manager",
        "launchd",
        "--user",
        "--json",
    ]));
    let value = json_of(&out);
    assert_eq!(value["manager"], "launchd");
    assert_eq!(value["unit"], "dev.codex.engine.daemon");
    assert_eq!(value["path"], fixture.launchd_path().display().to_string());
    let content = value["content"].as_str().expect("content");
    assert_eq!(value["template"].as_str(), Some(content));
    assert!(content.contains("<key>Label</key>"));
    assert!(content.contains("<string>dev.codex.engine.daemon</string>"));
    assert!(content.contains("<key>ProgramArguments</key>"));
    // the unit runs the engine binary (`codexd run`, ORD-197), not `codex daemon run`
    let engine = value["engine"].as_str().expect("engine");
    assert!(engine.ends_with("codexd"), "engine path: {engine}");
    assert!(
        content.contains(&format!("<string>{engine}</string>")),
        "engine path missing from plist"
    );
    assert!(content.contains("<string>run</string>"));
    assert!(!content.contains("<string>daemon</string>"));
    assert!(content.contains("<key>RunAtLoad</key>"));
    assert!(content.contains("<true/>"));
    assert!(content.contains("<key>KeepAlive</key>"));
    assert!(content.contains("<key>SuccessfulExit</key>"));
    assert!(content.contains("<false/>"));
    assert!(content.contains("<key>StandardOutPath</key>"));
    assert!(content.contains("logs/daemon.out"));
    assert!(content.contains("<key>StandardErrorPath</key>"));
    assert!(content.contains("logs/daemon.err"));
    assert!(content.contains("<key>ProcessType</key>"));
    assert!(content.contains("<string>Background</string>"));
    assert!(content.contains("<key>CODEX_SOCKET</key>"));
    assert!(
        xml_well_formed(content),
        "plist XML is not well formed:\n{content}"
    );
    let binary = value["binary"].as_str().expect("binary");
    assert!(binary.ends_with("codex"), "binary path: {binary}");
    let _ = binary;
    // The socket path is under Library on macOS (never $TMPDIR), and under the runtime/state
    // path on Linux.
    let socket = value["socket"].as_str().expect("socket");
    #[cfg(target_os = "macos")]
    {
        assert_eq!(
            socket,
            fixture
                .runtime
                .join("codex/daemon.sock")
                .display()
                .to_string(),
            "macOS per-user socket must be $XDG_RUNTIME_DIR/codex/daemon.sock"
        );
    }
    #[cfg(not(target_os = "macos"))]
    {
        assert_eq!(
            socket,
            fixture
                .runtime
                .join("codex/daemon.sock")
                .display()
                .to_string(),
            "Linux socket must be $XDG_RUNTIME_DIR/codex/daemon.sock"
        );
    }
}

#[test]
#[cfg(not(target_os = "macos"))]
fn unit_socket_falls_back_when_xdg_runtime_dir_is_unset() {
    let fixture = Fixture::new();
    let value = json_of(&expect_ok(fixture.codex_without_runtime(&[
        "service",
        "unit",
        "--print",
        "--manager",
        "launchd",
        "--user",
        "--json",
    ])));
    let socket = value["socket"].as_str().expect("socket");
    assert!(socket.ends_with("/daemon.sock"), "{socket}");
    assert!(
        !socket.ends_with("/codex/daemon.sock"),
        "fallback must not use the XDG codex subdirectory: {socket}"
    );
}

#[test]
fn unit_systemd_and_openrc_templates_have_required_keys() {
    let fixture = Fixture::new();
    let value = json_of(&expect_ok(fixture.codex(&[
        "service",
        "unit",
        "--print",
        "--manager",
        "systemd",
        "--user",
        "--json",
    ])));
    assert_eq!(value["manager"], "systemd");
    assert_eq!(value["unit"], "codex-daemon.service");
    assert_eq!(value["path"], fixture.systemd_path().display().to_string());
    let content = value["content"].as_str().expect("content");
    assert!(content.contains("[Unit]"));
    assert!(content.contains("Description=Codex Engine daemon"));
    assert!(content.contains("[Service]"));
    assert!(content.contains("ExecStart="));
    assert!(content.contains(" run\n"));
    assert!(content.contains("Restart=always"));
    assert!(!content.contains("Restart=on-failure"));
    assert!(content.contains("Environment=CODEX_STATE_DIR="));
    assert!(content.contains("Environment=CODEX_SOCKET="));
    assert!(content.contains("[Install]"));
    assert!(content.contains("WantedBy=default.target"));
    let engine = value["engine"].as_str().expect("engine");
    assert!(engine.ends_with("codexd"), "engine path: {engine}");
    assert!(content.contains(&format!("ExecStart={engine} run")));

    let openrc = expect_ok(fixture.codex(&[
        "service",
        "unit",
        "--print",
        "--manager",
        "openrc",
        "--user",
        "--json",
    ]));
    let openrc = json_of(&openrc);
    assert_eq!(openrc["manager"], "openrc");
    assert_eq!(openrc["path"], "/etc/init.d/codex-daemon");
    let script = openrc["content"].as_str().expect("openrc script");
    assert!(script.contains("#!/sbin/openrc-run"));
    assert!(script.contains("command_args=\"run\""));
    assert!(script.contains("export CODEX_SOCKET="));
    assert_eq!(openrc["conf_d_path"], "/etc/conf.d/codex-daemon");
    assert!(openrc["conf_d_content"].as_str().is_some());
}

#[test]
fn launchd_plans_are_exact_and_ordered() {
    let fixture = Fixture::new();
    let plist = fixture.launchd_path().display().to_string();

    let install = plan(&fixture, "install", "launchd");
    let cmds = commands(&install);
    assert_eq!(cmds.len(), 1);
    assert!(cmds[0].starts_with("launchctl bootstrap gui/"), "{cmds:?}");
    assert!(cmds[0].ends_with(&plist), "{cmds:?}");
    let write = &steps(&install)[0];
    assert_eq!(write["action"], "write");
    assert_eq!(write["path"], plist);
    assert_eq!(write["mode"], "0600");
    assert!(
        !fixture.launchd_path().exists(),
        "install --print wrote the plist"
    );

    let load = plan(&fixture, "load", "launchd");
    assert!(
        commands(&load)
            .iter()
            .any(|c| c.starts_with("launchctl bootstrap gui/"))
    );
    assert!(
        load["steps"]
            .as_array()
            .is_some_and(|s| s.iter().any(|step| step["action"] == "write"))
    );

    let start = plan(&fixture, "start", "launchd");
    assert_eq!(commands(&start).len(), 1);
    assert!(commands(&start)[0].starts_with("launchctl kickstart gui/"));
    assert!(!commands(&start)[0].contains(" -k "));

    let stop = plan(&fixture, "stop", "launchd");
    assert!(commands(&stop)[0].starts_with("launchctl kill SIGTERM gui/"));

    let unload = plan(&fixture, "unload", "launchd");
    assert!(commands(&unload)[0].starts_with("launchctl bootout gui/"));
    assert!(!commands(&unload)[0].contains("launchctl unload"));

    let restart = plan(&fixture, "restart", "launchd");
    assert!(commands(&restart)[0].starts_with("launchctl kickstart -k gui/"));

    let uninstall = plan(&fixture, "uninstall", "launchd");
    assert!(commands(&uninstall)[0].starts_with("launchctl bootout gui/"));
    assert!(
        steps(&uninstall)
            .iter()
            .any(|step| { step["action"] == "remove" && step["path"] == plist })
    );
    assert!(!fixture.launchd_path().exists());

    let status = plan(&fixture, "status", "launchd");
    assert!(commands(&status)[0].starts_with("launchctl print gui/"));
    assert!(steps(&status).iter().any(|step| step["action"] == "read"));
}

#[test]
fn systemd_plans_are_exact_and_ordered() {
    let fixture = Fixture::new();
    let unit = fixture.systemd_path().display().to_string();

    let install = plan(&fixture, "install", "systemd");
    assert_eq!(
        commands(&install),
        vec![
            "systemctl --user daemon-reload".to_string(),
            "systemctl --user enable --now codex-daemon.service".to_string()
        ]
    );
    assert_eq!(steps(&install)[0]["action"], "write");
    assert_eq!(steps(&install)[0]["path"], unit);
    assert_eq!(steps(&install)[0]["mode"], "0600");
    assert!(!fixture.systemd_path().exists());

    let load = plan(&fixture, "load", "systemd");
    let load_cmds = commands(&load);
    assert_eq!(
        load_cmds,
        vec![
            "systemctl --user daemon-reload".to_string(),
            "systemctl --user enable codex-daemon.service".to_string()
        ]
    );
    assert!(steps(&load).iter().any(|step| step["action"] == "write"));

    let unload = plan(&fixture, "unload", "systemd");
    assert_eq!(
        commands(&unload),
        vec![
            "systemctl --user disable codex-daemon.service".to_string(),
            "systemctl --user daemon-reload".to_string()
        ]
    );

    let start = plan(&fixture, "start", "systemd");
    assert_eq!(
        commands(&start),
        vec!["systemctl --user start codex-daemon.service".to_string()]
    );
    let stop = plan(&fixture, "stop", "systemd");
    assert_eq!(
        commands(&stop),
        vec!["systemctl --user stop codex-daemon.service".to_string()]
    );
    let restart = plan(&fixture, "restart", "systemd");
    assert_eq!(
        commands(&restart),
        vec!["systemctl --user restart codex-daemon.service".to_string()]
    );

    let status = plan(&fixture, "status", "systemd");
    assert!(
        commands(&status)
            .iter()
            .any(|c| c == "systemctl --user status codex-daemon.service")
    );
    let show = commands(&status)
        .into_iter()
        .find(|c| c.starts_with("systemctl --user show -p "))
        .expect("systemd show command");
    assert!(show.contains("MainPID"));
    assert!(show.ends_with(" codex-daemon.service"));

    let uninstall = plan(&fixture, "uninstall", "systemd");
    assert_eq!(
        commands(&uninstall),
        vec!["systemctl --user disable --now codex-daemon.service".to_string()]
    );
    assert!(
        steps(&uninstall)
            .iter()
            .any(|step| { step["action"] == "remove" && step["path"] == unit })
    );
    assert!(!fixture.systemd_path().exists());
}

#[test]
fn install_print_writes_nothing_for_both_managers() {
    let fixture = Fixture::new();
    let _ = plan(&fixture, "install", "launchd");
    let _ = plan(&fixture, "install", "systemd");
    assert!(!fixture.launchd_path().exists());
    assert!(!fixture.systemd_path().exists());
    assert!(!fixture.home.join("Library").exists());
    assert!(!fixture.config.join("systemd").exists());

    // Non-print install writes the one unit file 0600 and skips manager commands unless live.
    let output = fixture.codex(&["service", "install", "--manager", "launchd", "--user"]);
    let text = expect_ok(output);
    let path = fixture.launchd_path();
    assert!(path.is_file());
    assert_eq!(
        fs::metadata(&path).expect("unit meta").permissions().mode() & 0o777,
        0o600
    );
    assert!(text.contains("note: skipped"), "{text}");
    let content = fs::read_to_string(&path).expect("unit content");
    assert!(content.contains("<key>Label</key>"));
}

#[test]
fn status_shape_without_unit_and_managers() {
    let fixture = Fixture::new();
    for manager in ["launchd", "systemd", "openrc", "none"] {
        let value = json_of(&expect_ok(fixture.codex(&[
            "service",
            "status",
            "--json",
            "--manager",
            manager,
        ])));
        for key in ["installed", "loaded", "running", "pid", "unit", "manager"] {
            assert!(
                value.get(key).is_some(),
                "{manager} missing key {key}: {value}"
            );
        }
        assert_eq!(value["installed"], false, "{manager}");
        assert_eq!(value["loaded"], false, "{manager}");
        assert_eq!(value["running"], false, "{manager}");
        assert!(value["pid"].is_null(), "{manager}");
        assert_eq!(value["manager"], manager);
    }
    let text = expect_ok(fixture.codex(&[
        "service",
        "status",
        "--json",
        "--manager",
        "launchd",
        "--user",
    ]));
    let value = json_of(&text);
    assert_eq!(value["unit"], fixture.launchd_path().display().to_string());
}

#[test]
fn upgrade_print_is_planned() {
    let fixture = Fixture::new();
    let upgrade = expect_ok(fixture.codex(&["service", "upgrade", "--print"]));
    assert!(upgrade.contains("upgrade plan"), "{upgrade}");
    assert!(upgrade.contains("daemon check"), "{upgrade}");
    assert!(upgrade.contains("daemon run --adopt"), "{upgrade}");
    assert!(!fixture.state.join("upgrade.json").exists());
    assert!(!fixture.state.join("handoff.json").exists());
}

#[test]
fn system_scope_plans_mark_the_launchd_elevated_steps_and_name_the_unit() {
    let fixture = Fixture::new();
    let out = expect_ok(fixture.codex(&[
        "daemon",
        "install",
        "--system",
        "--print",
        "--manager",
        "launchd",
    ]));
    // the plan carries the new label and path, in the system scope, printing only
    assert!(
        out.contains("install (launchd, system, --print; nothing executed)"),
        "{out}"
    );
    assert!(
        out.contains("unit: /Library/LaunchDaemons/dev.codex.engine.daemon.plist"),
        "{out}"
    );
    // exactly the two elevated steps: the plist write and `launchctl bootstrap system`
    let elevated: Vec<&str> = out
        .lines()
        .filter(|line| line.contains("elevated"))
        .collect();
    assert_eq!(elevated.len(), 2, "{out}");
    assert!(
        elevated[0]
            .contains("elevated write  /Library/LaunchDaemons/dev.codex.engine.daemon.plist"),
        "{out}"
    );
    assert!(
        elevated[1].contains("elevated run    launchctl bootstrap system /Library/LaunchDaemons/dev.codex.engine.daemon.plist"),
        "{out}"
    );
    // nothing else is elevated; the user's home is untouched
    for line in out
        .lines()
        .filter(|line| line.contains("  run ") || line.contains("  write "))
    {
        assert!(
            line.contains("elevated"),
            "un-elevated step in the system plan: {line}"
        );
    }
    assert!(!fixture.home.join("Library").exists());
    // no old unit names anywhere in the plan
    for old in ["dev.codex.engine.agent", "codex.service"] {
        assert!(!out.contains(old), "{old} in {out}");
    }
}

#[test]
fn system_scope_plist_and_systemd_unit_run_as_the_installing_user() {
    let fixture = Fixture::new();
    // the installing user is this test process's user (or SUDO_USER when set)
    let user = std::env::var("SUDO_USER")
        .ok()
        .filter(|value| !value.is_empty() && value != "root")
        .or_else(|| std::env::var("USER").ok())
        .expect("a user name to test with");
    assert_ne!(user, "root");

    // launchd: the LaunchDaemon template (unit --print --system) carries UserName/GroupName
    let plist = expect_ok(fixture.codex(&[
        "daemon",
        "unit",
        "--print",
        "--system",
        "--manager",
        "launchd",
    ]));
    assert!(plist.contains("<key>Label</key>"), "{plist}");
    assert!(
        plist.contains("<string>dev.codex.engine.daemon</string>"),
        "{plist}"
    );
    assert!(plist.contains("<key>UserName</key>"), "{plist}");
    assert!(
        plist.contains(&format!("<string>{user}</string>")),
        "{plist}"
    );
    assert!(plist.contains("<key>GroupName</key>"), "{plist}");
    assert!(plist.contains("<key>RunAtLoad</key>"), "{plist}");
    assert!(plist.contains("<key>KeepAlive</key>"), "{plist}");
    assert!(plist.contains("<key>EnvironmentVariables</key>"), "{plist}");
    assert!(plist.contains("<key>CODEX_STATE_DIR</key>"), "{plist}");
    assert!(plist.contains("<key>CODEX_SOCKET</key>"), "{plist}");
    // it runs as that user, not root
    let between = plist
        .split("<key>UserName</key>")
        .nth(1)
        .expect("UserName block");
    let name = between
        .split("<string>")
        .nth(1)
        .and_then(|rest| rest.split("</string>").next())
        .unwrap_or("");
    assert_eq!(
        name,
        user.as_str(),
        "the LaunchDaemon must run as the installing user: {plist}"
    );
    // the user-scope LaunchAgent carries no UserName
    let agent = expect_ok(fixture.codex(&[
        "daemon",
        "unit",
        "--print",
        "--manager",
        "launchd",
        "--user",
    ]));
    assert!(!agent.contains("<key>UserName</key>"), "{agent}");

    // systemd: the system unit carries User=/Group=
    let unit = expect_ok(fixture.codex(&[
        "daemon",
        "unit",
        "--print",
        "--system",
        "--manager",
        "systemd",
    ]));
    assert!(unit.contains(&format!("User={user}")), "{unit}");
    assert!(unit.contains("Group="), "{unit}");
    let user_unit = expect_ok(fixture.codex(&[
        "daemon",
        "unit",
        "--print",
        "--manager",
        "systemd",
        "--user",
    ]));
    assert!(!user_unit.contains("User="), "{user_unit}");

    // the system scope's state dir and socket stay the user's own (never /var/lib or /Library)
    assert!(
        plist.contains(&format!("{}", fixture.state.display())),
        "the state dir is the user's own: {plist}"
    );
    assert!(!plist.contains("/Library/Application Support"), "{plist}");
    assert!(!unit.contains("/var/lib"), "{unit}");
    assert!(!unit.contains("/run/codex"), "{unit}");
    let socket_line = plist
        .lines()
        .find(|line| line.contains("daemon.sock"))
        .unwrap_or("");
    assert!(!socket_line.contains("/run/"), "{plist}");
    // and the plan itself never names a root-owned state location
    let plan = expect_ok(fixture.codex(&[
        "daemon",
        "install",
        "--system",
        "--print",
        "--manager",
        "launchd",
    ]));
    assert!(!plan.contains("/Library/Application Support"), "{plan}");
    assert!(!plan.contains("/var/lib/codex"), "{plan}");
}

#[test]
fn scope_precedence_flag_beats_env_beats_config_beats_user() {
    let fixture = Fixture::new();
    // config daemon.mode = system selects the system scope without any flag
    expect_ok(fixture.codex(&["config", "set", "daemon.mode", "system"]));
    let from_config =
        expect_ok(fixture.codex(&["daemon", "install", "--print", "--manager", "launchd"]));
    assert!(
        from_config.contains("(launchd, system, --print; nothing executed)"),
        "{from_config}"
    );
    assert!(
        from_config.contains("/Library/LaunchDaemons/"),
        "{from_config}"
    );

    // env CODEX_DAEMON_MODE=user beats the config
    let from_env = stdout_of(&fixture.codex_with_env(
        &["daemon", "install", "--print", "--manager", "launchd"],
        &[("CODEX_DAEMON_MODE", "user")],
    ));
    assert!(
        from_env.contains("(launchd, user, --print; nothing executed)"),
        "{from_env}"
    );
    assert!(from_env.contains("Library/LaunchAgents/"), "{from_env}");

    // the --system flag beats both
    expect_ok(fixture.codex(&["config", "set", "daemon.mode", "user"]));
    let from_flag = stdout_of(&fixture.codex_with_env(
        &[
            "daemon",
            "install",
            "--system",
            "--print",
            "--manager",
            "launchd",
        ],
        &[("CODEX_DAEMON_MODE", "user")],
    ));
    assert!(
        from_flag.contains("(launchd, system, --print; nothing executed)"),
        "{from_flag}"
    );
    // and the config key is in the palette with the documented values
    let listed = expect_ok(fixture.codex(&["config", "list", "--all"]));
    assert!(listed.contains("daemon.mode = \"user\""), "{listed}");
}

#[test]
fn daemon_alias_paths_reach_the_same_plans() {
    let fixture = Fixture::new();
    // `codex service install --print` (old alias) and `codex daemon install --print` agree
    let via_service =
        expect_ok(fixture.codex(&["service", "install", "--print", "--manager", "launchd"]));
    let via_daemon =
        expect_ok(fixture.codex(&["daemon", "install", "--print", "--manager", "launchd"]));
    assert_eq!(via_service, via_daemon);
    assert!(
        via_daemon.contains("dev.codex.engine.daemon.plist"),
        "{via_daemon}"
    );
    // job / cron under the daemon domain and at the top level agree
    let job_top = expect_ok(fixture.codex(&["job", "list", "--json"]));
    let job_domain = expect_ok(fixture.codex(&["daemon", "job", "list", "--json"]));
    assert_eq!(job_top, job_domain);
    let cron_top = expect_ok(fixture.codex(&["cron", "list", "--json"]));
    let cron_domain = expect_ok(fixture.codex(&["daemon", "cron", "list", "--json"]));
    assert_eq!(cron_top, cron_domain);
}

#[test]
fn fake_manager_status_samples_parse_pid_and_loaded_under_live_gate() {
    let fixture = Fixture::new();
    let path = fixture.fake_manager(
        "launchctl",
        "#!/bin/sh\nprintf 'state = running\\npid = 4242\\n'\nexit 0\n",
    );
    fs::create_dir_all(fixture.launchd_path().parent().expect("parent")).expect("dir");
    fs::write(fixture.launchd_path(), "plist").expect("unit");
    let value = json_of(&expect_ok(fixture.codex_with_env(
        &[
            "service",
            "status",
            "--json",
            "--manager",
            "launchd",
            "--user",
        ],
        &[("PATH", &path), ("CODEX_SERVICE_LIVE", "1")],
    )));
    assert_eq!(value["installed"], true);
    assert_eq!(value["loaded"], true);
    assert_eq!(value["running"], true);
    assert_eq!(value["pid"], 4242);

    let path = fixture.fake_manager(
        "systemctl",
        "#!/bin/sh\nprintf 'LoadState=loaded\\nActiveState=active\\nSubState=running\\nMainPID=1234\\n'\nexit 0\n",
    );
    fs::create_dir_all(fixture.systemd_path().parent().expect("parent")).expect("dir");
    fs::write(fixture.systemd_path(), "unit").expect("unit");
    let value = json_of(&expect_ok(fixture.codex_with_env(
        &[
            "service",
            "status",
            "--json",
            "--manager",
            "systemd",
            "--user",
        ],
        &[("PATH", &path), ("CODEX_SERVICE_LIVE", "1")],
    )));
    assert_eq!(value["installed"], true);
    assert_eq!(value["loaded"], true);
    assert_eq!(value["running"], true);
    assert_eq!(value["pid"], 1234);
}

#[test]
fn plan_shows_the_same_commands_without_a_manager_process() {
    let fixture = Fixture::new();
    // A plan marker fake manager proves --print executes nothing even when live is enabled.
    let path = fixture.fake_manager(
        "launchctl",
        "#!/bin/sh\necho spawned >> \"$MARKER\"\nexit 0\n",
    );
    let marker = fixture.home.join("marker");
    let out = fixture.codex_with_env(
        &[
            "service",
            "install",
            "--print",
            "--manager",
            "launchd",
            "--user",
        ],
        &[
            ("PATH", &path),
            ("CODEX_SERVICE_LIVE", "1"),
            ("MARKER", &marker.display().to_string()),
        ],
    );
    let text = expect_ok(out);
    assert!(text.contains("launchctl bootstrap gui/"), "{text}");
    assert!(
        !marker.exists(),
        "--print must not execute manager commands"
    );
    assert!(!fixture.launchd_path().exists());
}

#[test]
fn current_exe_resolution_is_used_in_templates() {
    let fixture = Fixture::new();
    let text = expect_ok(fixture.codex(&[
        "service",
        "unit",
        "--print",
        "--manager",
        "systemd",
        "--json",
    ]));
    let value = json_of(&text);
    let binary = value["binary"].as_str().expect("binary");
    assert!(!binary.is_empty());
    assert!(Path::new(binary).is_absolute(), "{binary}");
    assert!(binary.ends_with("codex"), "{binary}");
}

#[test]
fn daemon_domain_page_lists_the_four_primary_verbs_first() {
    let fixture = Fixture::new();
    let page = expect_ok(fixture.codex(&["help", "daemon"]));
    let primary = page.find("PRIMARY").expect("PRIMARY caption");
    let advanced = page.find("ADVANCED").expect("ADVANCED caption");
    let schedules = page.find("SCHEDULES").expect("SCHEDULES caption");
    assert!(primary < advanced && advanced < schedules, "{page}");
    // the four everyday verbs come first, in order, each before the ADVANCED block
    let head = &page[primary..advanced];
    let mut at = 0usize;
    for verb in ["install", "uninstall", "status", "run"] {
        let found = head[at..]
            .find(verb)
            .unwrap_or_else(|| panic!("{verb} missing: {page}"));
        at += found + verb.len();
    }
    // the ADVANCED block names the long verbs, the CONFIGURATION block lists daemon.mode
    for verb in [
        "start", "stop", "restart", "upgrade", "unit", "load", "unload", "check", "segment",
        "sessions", "journal",
    ] {
        assert!(
            page[advanced..schedules].contains(verb),
            "{verb} missing: {page}"
        );
    }
    assert!(page.contains("CONFIGURATION"), "{page}");
    assert!(page.contains("daemon.mode"), "{page}");
    assert!(page.contains("daemon.autostart"), "{page}");
    assert!(page.contains("--system"), "{page}");
    // and it is the same through the flag spelling
    let via_flag = expect_ok(fixture.codex(&["daemon", "--help"]));
    assert_eq!(via_flag, page);
}

#[test]
fn a_root_install_without_a_sudo_user_is_refused() {
    let fixture = Fixture::new();
    let out = expect_fail(fixture.codex_with_env(
        &[
            "daemon",
            "install",
            "--print",
            "--system",
            "--manager",
            "launchd",
        ],
        &[("SUDO_USER", "root")],
    ));
    assert!(out.contains("E_VALIDATION"), "{out}");
    assert!(out.contains("installing user"), "{out}");
    assert!(out.contains("not root"), "{out}");
}
