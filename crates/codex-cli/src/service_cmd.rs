//! `codex service` — the service-attachment verb set and shipped unit templates (§18.1–18.3,
//! §18.6; M7.0-DoR D1/D2/D3/D8; ORD-137).
//!
//! One verb set maps to launchd (macOS user LaunchAgent / system LaunchDaemon), systemd
//! (`--user` unit / system unit) and OpenRC (print-only in M7.0). `--print` renders the exact
//! plan (writes, removals and manager commands in order) and executes nothing; the same plan is
//! what a live run executes. A manager-free test seam is the `Manager` trait over
//! [`ManagerKind`] plus the [`Runner`] abstraction: live manager commands run only when
//! `CODEX_SERVICE_LIVE=1`, so CI exercises plans and parsers without touching a real manager.
//!
//! The unit templates are inline constants in this module (one shipped source of truth):
//! `dev.codex.engine.daemon.plist`, `codex-daemon.service`, `/etc/init.d/codex-daemon` (+ `/etc/conf.d/codex-daemon`).
//! The binary path is `current_exe()`, falling back to argv[0] then `codex`. State lives under
//! `CODEX_STATE_DIR` / `$XDG_STATE_HOME/codex` / the platform default; the runtime socket is
//! `$XDG_RUNTIME_DIR/codex/daemon.sock` on Linux and `~/Library/Runtime/codex/daemon.sock` on
//! macOS (never `$TMPDIR`), shortened to `/tmp/codex-<uid>/daemon.sock` only if it would exceed
//! the `sun_path` limit. T138 implements the daemon side of `CODEX_SOCKET` and `CODEX_STATE_DIR`.

use std::env;
use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use codex_proto::{CodexError, ErrorCode, ErrorPayload};
use codex_write::StateDir;
use serde_json::{Map, Value, json};

use crate::cli::{ServiceCommand, ServiceManagerArg, ServiceOptions};

/// Unit label / filename stems and paths (§18.2, §18.3).
const LAUNCHD_LABEL: &str = "dev.codex.engine.daemon";
const SYSTEMD_UNIT: &str = "codex-daemon.service";
const SYSTEMD_NAME: &str = "codex-daemon.service";
const OPENRC_NAME: &str = "codex-daemon";
const LIVE_ENV: &str = "CODEX_SERVICE_LIVE";

/// The launchd plist template, shipped by the binary (valid XML plist; placeholders are
/// replaced and XML-escaped when rendered).
const LAUNCHD_PLIST: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>dev.codex.engine.daemon</string>
{{USER_LINES}}    <key>ProgramArguments</key>
    <array>
        <string>{{ENGINE}}</string>
{{ENGINE_ARG_LINES}}    </array>
    <key>RunAtLoad</key>
    <true/>
    <key>KeepAlive</key>
    <dict>
        <key>SuccessfulExit</key>
        <false/>
    </dict>
    <key>StandardOutPath</key>
    <string>{{OUT}}</string>
    <key>StandardErrorPath</key>
    <string>{{ERR}}</string>
    <key>EnvironmentVariables</key>
    <dict>
        <key>CODEX_STATE_DIR</key>
        <string>{{STATE_DIR}}</string>
        <key>CODEX_SOCKET</key>
        <string>{{SOCKET}}</string>
    </dict>
    <key>ProcessType</key>
    <string>Background</string>
</dict>
</plist>
"#;

/// The systemd (user) unit template.
const SYSTEMD_UNIT_TEMPLATE: &str = r#"[Unit]
Description=Codex Engine daemon
After=network.target

[Service]
Type=simple
{{USER_LINES}}ExecStart={{ENGINE}}{{ENGINE_ARGS}}
Restart=always
RestartSec=2
Environment=CODEX_STATE_DIR={{STATE_DIR}}
Environment=CODEX_SOCKET={{SOCKET}}

[Install]
WantedBy=default.target
"#;

/// The OpenRC init script template (print-only in M7.0; system service).
const OPENRC_SCRIPT: &str = r#"#!/sbin/openrc-run
# Codex Engine daemon (OpenRC), shipped by `codex daemon unit --print --manager openrc`
name="codex-daemon"
{{USER_LINES}}
description="Codex Engine daemon"
command="{{ENGINE}}"
command_args="{{ENGINE_ARGS_RAW}}"
command_background="yes"
pidfile="/run/codex-daemon.pid"
output_log="{{STATE_DIR}}/logs/daemon.out"
error_log="{{STATE_DIR}}/logs/daemon.err"
export CODEX_STATE_DIR="{{STATE_DIR}}"
export CODEX_SOCKET="{{SOCKET}}"

depend() {
    need net
    after firewall
}
"#;

/// The OpenRC `/etc/conf.d/codex-daemon` companion file (print-only in M7.0).
const OPENRC_CONF: &str = r#"# Codex Engine daemon configuration (OpenRC)
CODEX_STATE_DIR="{{STATE_DIR}}"
CODEX_SOCKET="{{SOCKET}}"
"#;

/// The service verbs (`unit` prints templates; `upgrade` is T139).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ServiceOp {
    Unit,
    Install,
    Load,
    Start,
    Status,
    Stop,
    Unload,
    Uninstall,
    Restart,
    Upgrade,
}

/// The scope selector: user unless `--system` (D3; system is refused in T137 pending M6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Scope {
    User,
    System,
}

impl Scope {
    fn name(self) -> &'static str {
        match self {
            Scope::User => "user",
            Scope::System => "system",
        }
    }
}

/// The manager enum of the seam (`Launchd`, `Systemd`, `Openrc`, `None`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ManagerKind {
    Launchd,
    Systemd,
    Openrc,
    None,
}

impl ManagerKind {
    fn name(self) -> &'static str {
        match self {
            ManagerKind::Launchd => "launchd",
            ManagerKind::Systemd => "systemd",
            ManagerKind::Openrc => "openrc",
            ManagerKind::None => "none",
        }
    }
}

fn manager_from_arg(arg: ServiceManagerArg) -> ManagerKind {
    match arg {
        ServiceManagerArg::Launchd => ManagerKind::Launchd,
        ServiceManagerArg::Systemd => ManagerKind::Systemd,
        ServiceManagerArg::Openrc => ManagerKind::Openrc,
        ServiceManagerArg::None => ManagerKind::None,
    }
}

/// The resolved environment for one service invocation.
#[derive(Debug, Clone)]
struct ServiceContext {
    manager: ManagerKind,
    scope: Scope,
    binary: String,
    /// The command the unit runs (ORD-197): `codexd run`, or the compat `codex daemon run`
    /// when no engine binary is installed beside `codex`.
    engine: String,
    engine_args: Vec<String>,
    uid: String,
    state_dir: PathBuf,
    socket: PathBuf,
    unit_name: String,
    unit_path: Option<PathBuf>,
    /// The installing user and primary group (system scope only: the unit runs as that user).
    user: String,
    group: String,
}

impl ServiceContext {
    fn new(manager: ManagerKind, scope: Scope) -> Result<Self, CodexError> {
        let home = home_dir();
        let binary = resolve_binary();
        let uid = current_uid(&home);
        let state_dir = resolve_state_dir(&home);
        let socket = resolve_socket(&home, &state_dir, &uid);
        let unit_name = unit_name_for(manager).to_string();
        let unit_path = unit_path_for(manager, scope, &home);
        let (user, group) = match scope {
            Scope::System => installing_identity(&home)?,
            Scope::User => (String::new(), String::new()),
        };
        let (engine, engine_args) = engine_command(&binary);
        Ok(Self {
            manager,
            scope,
            binary,
            engine,
            engine_args,
            uid,
            state_dir,
            socket,
            unit_name,
            unit_path,
            user,
            group,
        })
    }

    /// The manager-specific lines that make a system-scope unit run as the installing user
    /// (empty in the user scope: the LaunchAgent / user unit already runs as the user).
    fn user_lines(&self) -> String {
        if self.scope != Scope::System {
            return String::new();
        }
        match self.manager {
            ManagerKind::Launchd => format!(
                "    <key>UserName</key>\n    <string>{}</string>\n    <key>GroupName</key>\n    <string>{}</string>\n",
                xml_escape(&self.user),
                xml_escape(&self.group)
            ),
            ManagerKind::Systemd => format!("User={}\nGroup={}\n", self.user, self.group),
            ManagerKind::Openrc => format!("command_user=\"{}:{}\"\n", self.user, self.group),
            ManagerKind::None => String::new(),
        }
    }

    fn path_display(&self) -> String {
        self.unit_path
            .as_ref()
            .map(|path| path.display().to_string())
            .unwrap_or_default()
    }

    fn template(&self) -> String {
        render_unit(self.manager, self)
    }
}

/// The manager seam. Every manager implements the same plan/template/status mapping; tests and
/// `--print` use `plan` and the parsers without executing anything.
trait Manager {
    fn kind(self) -> ManagerKind;
    fn template(self, ctx: &ServiceContext) -> String;
    fn plan(
        self,
        op: ServiceOp,
        ctx: &ServiceContext,
        current: Option<&str>,
    ) -> Result<Vec<PlanStep>, CodexError>;
}

fn manager_for(kind: ManagerKind) -> ManagerKind {
    kind
}

/// A single planned action; `Write`/`Remove`/`Read` touch the unit file, `Run` is a manager
/// command. `content` is carried for execution but omitted from the JSON plan.
#[derive(Debug, Clone)]
struct PlanStep {
    action: StepAction,
    path: Option<PathBuf>,
    mode: Option<u32>,
    command: Option<CommandSpec>,
    content: Option<String>,
    /// System scope: this step goes through the elevated path (consent, grant, audit).
    elevated: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StepAction {
    Write,
    Remove,
    Run,
    Read,
}

impl PlanStep {
    fn write(path: PathBuf, mode: u32, content: String) -> Self {
        Self {
            action: StepAction::Write,
            path: Some(path),
            mode: Some(mode),
            command: None,
            content: Some(content),
            elevated: false,
        }
    }

    fn remove(path: PathBuf) -> Self {
        Self {
            action: StepAction::Remove,
            path: Some(path),
            mode: None,
            command: None,
            content: None,
            elevated: false,
        }
    }

    fn read(path: PathBuf) -> Self {
        Self {
            action: StepAction::Read,
            path: Some(path),
            mode: None,
            command: None,
            content: None,
            elevated: false,
        }
    }

    fn run(program: &str, args: &[&str]) -> Self {
        Self {
            action: StepAction::Run,
            path: None,
            mode: None,
            command: Some(CommandSpec::new(program, args)),
            content: None,
            elevated: false,
        }
    }

    fn to_json(&self) -> Value {
        let mut map = Map::new();
        map.insert(
            "action".to_string(),
            Value::String(
                match self.action {
                    StepAction::Write => "write",
                    StepAction::Remove => "remove",
                    StepAction::Run => "run",
                    StepAction::Read => "read",
                }
                .to_string(),
            ),
        );
        if let Some(path) = &self.path {
            map.insert(
                "path".to_string(),
                Value::String(path.display().to_string()),
            );
        }
        if let Some(mode) = self.mode {
            map.insert("mode".to_string(), Value::String(format!("{mode:04o}")));
        }
        if self.elevated {
            map.insert("elevated".to_string(), Value::Bool(true));
        }
        if let Some(command) = &self.command {
            map.insert("command".to_string(), Value::String(command.display()));
            map.insert(
                "program".to_string(),
                Value::String(command.program.clone()),
            );
            map.insert(
                "args".to_string(),
                Value::Array(
                    command
                        .args
                        .iter()
                        .map(|arg| Value::String(arg.clone()))
                        .collect(),
                ),
            );
        }
        Value::Object(map)
    }
}

/// A manager command (program + argv, never a shell string).
#[derive(Debug, Clone)]
struct CommandSpec {
    program: String,
    args: Vec<String>,
}

impl CommandSpec {
    fn new(program: &str, args: &[&str]) -> Self {
        Self {
            program: program.to_string(),
            args: args.iter().map(|arg| (*arg).to_string()).collect(),
        }
    }

    fn display(&self) -> String {
        let mut parts = vec![quote_argv(&self.program)];
        parts.extend(self.args.iter().map(|arg| quote_argv(arg)));
        parts.join(" ")
    }
}

/// The runner abstraction: a live process runner gated by `CODEX_SERVICE_LIVE=1`, and a fake
/// implementation for unit tests of the plan/parser paths without touching a manager.
trait Runner {
    fn run(&mut self, command: &CommandSpec) -> Result<CommandOutput, CodexError>;
}

#[derive(Debug, Clone)]
struct CommandOutput {
    exit_code: i32,
    stdout: String,
    stderr: String,
    skipped: bool,
}

struct ProcessRunner {
    live: bool,
}

impl Runner for ProcessRunner {
    fn run(&mut self, command: &CommandSpec) -> Result<CommandOutput, CodexError> {
        if !self.live {
            return Ok(CommandOutput {
                exit_code: 0,
                stdout: String::new(),
                stderr: String::new(),
                skipped: true,
            });
        }
        let output = Command::new(&command.program)
            .args(&command.args)
            .output()
            .map_err(|error| {
                coded(
                    ErrorCode::Validation,
                    format!(
                        "cannot run manager command `{}`: {error}",
                        command.display()
                    ),
                )
            })?;
        Ok(CommandOutput {
            exit_code: output.status.code().unwrap_or(-1),
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
            skipped: false,
        })
    }
}

/// Entry point from `main`: dispatch a `codex service` subcommand.
pub(crate) fn run_command(command: ServiceCommand) -> Result<String, CodexError> {
    let (op, options) = match command {
        ServiceCommand::Unit { options } => (ServiceOp::Unit, options),
        ServiceCommand::Install { options } => (ServiceOp::Install, options),
        ServiceCommand::Load { options } => (ServiceOp::Load, options),
        ServiceCommand::Start { options } => (ServiceOp::Start, options),
        ServiceCommand::Status { options } => (ServiceOp::Status, options),
        ServiceCommand::Stop { options } => (ServiceOp::Stop, options),
        ServiceCommand::Unload { options } => (ServiceOp::Unload, options),
        ServiceCommand::Uninstall { options } => (ServiceOp::Uninstall, options),
        ServiceCommand::Restart { options } => (ServiceOp::Restart, options),
        ServiceCommand::Upgrade {
            options,
            to,
            drain_timeout,
        } => return run_upgrade(&options, to.as_deref(), drain_timeout),
    };
    run(op, &options)
}

/// Scope precedence (2-R101 §8.1): `--system` / `--user` flag > env `CODEX_DAEMON_MODE` >
/// config `daemon.mode` > **proposed: the system scope first**, falling back to the user scope
/// when the elevated consent is refused. `proposed` is true only for that last case — the
/// installer may then fall back to `user` without asking again.
fn scope_from(
    system_flag: bool,
    user_flag: bool,
    env_value: Option<&str>,
    config_value: Option<&str>,
) -> Result<(Scope, bool), CodexError> {
    if system_flag && user_flag {
        return Err(validation(
            "--system and --user are exclusive: pick one (no flag proposes the system scope and falls back to the user scope on refusal)",
        ));
    }
    if user_flag {
        return Ok((Scope::User, false));
    }
    if system_flag {
        return Ok((Scope::System, false));
    }
    let pick = |value: &str| -> Option<(Scope, bool)> {
        match value.trim() {
            "auto" => Some((Scope::System, true)),
            "system" => Some((Scope::System, false)),
            "user" => Some((Scope::User, false)),
            _ => None,
        }
    };
    if let Some(choice) = env_value
        .and_then(pick)
        .or_else(|| config_value.and_then(pick))
    {
        return Ok(choice);
    }
    Ok((Scope::System, true))
}

fn resolve_scope(options: &ServiceOptions) -> Result<(Scope, bool), CodexError> {
    let env_value = env_nonempty("CODEX_DAEMON_MODE");
    let config_value = crate::config_cmd::palette_string("daemon", "mode");
    scope_from(
        options.system,
        options.user,
        env_value.as_deref(),
        config_value.as_deref(),
    )
}

/// An elevated-step refusal: the consent was declined, the grant was not there, or the elevated
/// path is not set up at all. The only errors the system-first proposal falls back to the user
/// scope on.
fn is_refusal(error: &CodexError) -> bool {
    matches!(
        error,
        CodexError::Coded(payload)
            if matches!(
                payload.code,
                ErrorCode::GrantDenied | ErrorCode::Forbidden | ErrorCode::NeedsElevation
            )
    )
}

fn run(op: ServiceOp, options: &ServiceOptions) -> Result<String, CodexError> {
    let manager = resolve_manager(options.manager.map(manager_from_arg));
    let (scope, proposed) = resolve_scope(options)?;
    let mut ctx = ServiceContext::new(manager, scope)?;

    if op == ServiceOp::Unit {
        return render_unit_output(&ctx, options.json);
    }

    let current = ctx
        .unit_path
        .as_ref()
        .and_then(|path| fs::read_to_string(path).ok());
    let mut steps = manager_for(manager).plan(op, &ctx, current.as_deref())?;
    // T176: in the system scope every step that writes a system path or calls a manager is
    // elevated; reads (`status`) stay plain. The plan marks them.
    if scope == Scope::System {
        for step in &mut steps {
            let is_read = step.action == StepAction::Read || is_read_command(step);
            if !is_read {
                step.elevated = true;
            }
        }
    }

    if options.print {
        return Ok(if options.json {
            render_plan_json(op, &ctx, options, &steps, false, &[]).to_string() + "\n"
        } else {
            render_plan_text(op, &ctx, &steps, true)
        });
    }

    if op == ServiceOp::Status {
        return status_output(&ctx, options.json);
    }

    if manager == ManagerKind::None {
        return Err(coded(
            ErrorCode::Unsupported,
            "no supported service manager on this host (use `codex daemon run` in the foreground; use --print to inspect a plan)",
        ));
    }
    if manager == ManagerKind::Openrc {
        return Err(coded(
            ErrorCode::GrantDenied,
            "OpenRC installation is print-only in M7.0 (system service paths /etc/init.d/codex-daemon and /etc/conf.d/codex-daemon); use --print",
        ));
    }

    if matches!(op, ServiceOp::Install | ServiceOp::Load) {
        ensure_logs_dir(&ctx)?;
    }
    let live = env_nonempty(LIVE_ENV).as_deref() == Some("1");
    let mut runner = ProcessRunner { live };
    let mut notes = Vec::new();
    let mut executed = execute_steps(&steps, &ctx, &mut runner, &mut notes, live);
    if let Err(error) = &executed
        && proposed
        && scope == Scope::System
        && matches!(op, ServiceOp::Install | ServiceOp::Load)
        && is_refusal(error)
    {
        // 2-R101 §8.1: the system scope was proposed and the consent was refused — fall back to
        // the user scope instead of failing the install.
        let refused = match error {
            CodexError::Coded(payload) => payload.message.clone(),
            other => other.to_string(),
        };
        let user_ctx = ServiceContext::new(manager, Scope::User)?;
        let current_user = user_ctx
            .unit_path
            .as_ref()
            .and_then(|path| fs::read_to_string(path).ok());
        let user_steps = manager_for(manager).plan(op, &user_ctx, current_user.as_deref())?;
        ensure_logs_dir(&user_ctx)?;
        let mut user_notes = Vec::new();
        executed = execute_steps(&user_steps, &user_ctx, &mut runner, &mut user_notes, live);
        notes = user_notes;
        notes.push(format!(
            "system scope refused ({refused}); the user scope was installed instead"
        ));
        ctx = user_ctx;
        steps = user_steps;
    }
    executed?;

    if options.json {
        return Ok(render_plan_json(op, &ctx, options, &steps, true, &notes).to_string() + "\n");
    }
    let mut out = render_plan_text(op, &ctx, &steps, false);
    for note in &notes {
        out.push_str(&format!("  note: {note}\n"));
    }
    Ok(out)
}

fn coded(code: ErrorCode, message: impl Into<String>) -> CodexError {
    CodexError::Coded(ErrorPayload::new(code, message))
}

fn validation(message: impl Into<String>) -> CodexError {
    coded(ErrorCode::Validation, message)
}

fn env_nonempty(name: &str) -> Option<String> {
    env::var_os(name)
        .and_then(|value| value.into_string().ok())
        .filter(|value| !value.is_empty())
}

fn home_dir() -> PathBuf {
    env::var_os("HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/"))
}

fn resolve_binary() -> String {
    if let Ok(exe) = env::current_exe()
        && !exe.as_os_str().is_empty()
    {
        return exe.display().to_string();
    }
    if let Some(arg0) = env::args_os().next()
        && !arg0.is_empty()
    {
        return PathBuf::from(arg0).display().to_string();
    }
    "codex".to_string()
}

fn current_uid(home: &Path) -> String {
    if let Some(uid) = env_nonempty("UID") {
        return uid;
    }
    if let Ok(metadata) = fs::metadata(home) {
        return metadata.uid().to_string();
    }
    "501".to_string()
}

fn resolve_manager(requested: Option<ManagerKind>) -> ManagerKind {
    if let Some(manager) = requested {
        return manager;
    }
    if cfg!(target_os = "macos") {
        if executable_in_path("launchctl") {
            return ManagerKind::Launchd;
        }
        return ManagerKind::None;
    }
    if executable_in_path("systemctl") {
        return ManagerKind::Systemd;
    }
    if executable_in_path("rc-service") || Path::new("/sbin/openrc-run").is_file() {
        return ManagerKind::Openrc;
    }
    ManagerKind::None
}

fn executable_in_path(name: &str) -> bool {
    let Some(path_var) = env::var_os("PATH") else {
        return false;
    };
    for dir in env::split_paths(&path_var) {
        if dir.as_os_str().is_empty() {
            continue;
        }
        let candidate = dir.join(name);
        if let Ok(metadata) = fs::metadata(&candidate)
            && metadata.is_file()
            && metadata.permissions().mode() & 0o111 != 0
        {
            return true;
        }
    }
    false
}

fn resolve_state_dir(home: &Path) -> PathBuf {
    // T176: both scopes keep the state under the user's own directories — a system-scope unit
    // runs as the installing user, so nothing under the state root is ever root-owned.
    let env_state = env_nonempty("CODEX_STATE_DIR");
    let xdg_state = env_nonempty("XDG_STATE_HOME");
    StateDir::resolve(env_state.as_deref(), xdg_state.as_deref(), Some(home)).unwrap_or_else(|| {
        if cfg!(target_os = "macos") {
            home.join("Library/Application Support/codex")
        } else {
            home.join(".local/state/codex")
        }
    })
}

/// The runtime socket rule of §18.3: `$XDG_RUNTIME_DIR/codex/daemon.sock` on Linux and a
/// Library path on macOS (never `$TMPDIR`), kept under the `sun_path` limit.
fn resolve_socket(home: &Path, state_dir: &Path, uid: &str) -> PathBuf {
    if let Some(socket) = env_nonempty("CODEX_SOCKET") {
        return PathBuf::from(socket);
    }
    // `home` is only read by the macOS Library path branch (Linux resolves the socket from
    // XDG_RUNTIME_DIR/state); keep the parameter warning-free on Linux builds.
    let _ = home;
    #[cfg(target_os = "macos")]
    {
        let _ = state_dir;
        let candidate = home.join("Library/Runtime/codex/daemon.sock");
        if candidate.as_os_str().as_encoded_bytes().len() <= 103 {
            return candidate;
        }
        PathBuf::from(format!("/tmp/codex-{uid}/daemon.sock"))
    }
    #[cfg(not(target_os = "macos"))]
    {
        if let Some(runtime) = env_nonempty("XDG_RUNTIME_DIR") {
            let candidate = Path::new(&runtime).join("codex/daemon.sock");
            if candidate.as_os_str().as_encoded_bytes().len() <= 107 {
                return candidate;
            }
        }
        let candidate = state_dir.join("run/daemon.sock");
        if candidate.as_os_str().as_encoded_bytes().len() <= 107 {
            return candidate;
        }
        PathBuf::from(format!("/tmp/codex-{uid}/daemon.sock"))
    }
}

fn unit_name_for(manager: ManagerKind) -> &'static str {
    match manager {
        ManagerKind::Launchd => LAUNCHD_LABEL,
        ManagerKind::Systemd => SYSTEMD_UNIT,
        ManagerKind::Openrc => OPENRC_NAME,
        ManagerKind::None => "none",
    }
}

fn config_home(home: &Path) -> PathBuf {
    if let Some(xdg) = env_nonempty("XDG_CONFIG_HOME") {
        return PathBuf::from(xdg);
    }
    home.join(".config")
}

fn unit_path_for(manager: ManagerKind, scope: Scope, home: &Path) -> Option<PathBuf> {
    match (manager, scope) {
        (ManagerKind::Launchd, Scope::User) => Some(
            home.join("Library/LaunchAgents")
                .join(format!("{LAUNCHD_LABEL}.plist")),
        ),
        (ManagerKind::Launchd, Scope::System) => {
            Some(PathBuf::from("/Library/LaunchDaemons").join(format!("{LAUNCHD_LABEL}.plist")))
        }
        (ManagerKind::Systemd, Scope::User) => {
            Some(config_home(home).join("systemd/user").join(SYSTEMD_UNIT))
        }
        (ManagerKind::Systemd, Scope::System) => {
            Some(PathBuf::from("/etc/systemd/system").join(SYSTEMD_UNIT))
        }
        (ManagerKind::Openrc, _) => Some(PathBuf::from("/etc/init.d").join(OPENRC_NAME)),
        (ManagerKind::None, _) => None,
    }
}

fn openrc_conf_path() -> PathBuf {
    PathBuf::from("/etc/conf.d").join(OPENRC_NAME)
}

fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn quote_argv(arg: &str) -> String {
    if !arg.is_empty()
        && arg
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || "-_./:=@,+".contains(ch))
    {
        arg.to_string()
    } else {
        format!("'{}'", arg.replace('\'', "'\\''"))
    }
}

fn systemd_quote(arg: &str) -> String {
    if arg.contains(char::is_whitespace) || arg.contains('"') || arg.contains('\\') {
        format!("\"{}\"", arg.replace('\\', "\\\\").replace('"', "\\\""))
    } else {
        arg.to_string()
    }
}

fn render_unit(manager: ManagerKind, ctx: &ServiceContext) -> String {
    let state = ctx.state_dir.display().to_string();
    let socket = ctx.socket.display().to_string();
    let engine = ctx.engine.clone();
    let engine_args = ctx.engine_args.join(" ");
    let xml_args: Vec<String> = ctx
        .engine_args
        .iter()
        .map(|arg| format!("        <string>{}</string>\n", xml_escape(arg)))
        .collect();
    let xml_args = xml_args.concat();
    let user_lines = ctx.user_lines();
    match manager {
        ManagerKind::Launchd => LAUNCHD_PLIST
            .replace("{{ENGINE}}", &xml_escape(&engine))
            .replace("{{ENGINE_ARG_LINES}}", &xml_args)
            .replace("{{STATE_DIR}}", &xml_escape(&state))
            .replace("{{SOCKET}}", &xml_escape(&socket))
            .replace("{{OUT}}", &xml_escape(&format!("{state}/logs/daemon.out")))
            .replace("{{ERR}}", &xml_escape(&format!("{state}/logs/daemon.err")))
            .replace("{{USER_LINES}}", &user_lines),
        ManagerKind::Systemd => SYSTEMD_UNIT_TEMPLATE
            .replace("{{ENGINE}}", &systemd_quote(&engine))
            .replace(
                "{{ENGINE_ARGS}}",
                &ctx.engine_args
                    .iter()
                    .map(|arg| format!(" {}", systemd_quote(arg)))
                    .collect::<String>(),
            )
            .replace("{{STATE_DIR}}", &state)
            .replace("{{SOCKET}}", &socket)
            .replace("{{USER_LINES}}", &user_lines),
        ManagerKind::Openrc => OPENRC_SCRIPT
            .replace("{{ENGINE}}", &engine)
            .replace("{{ENGINE_ARGS_RAW}}", &engine_args)
            .replace("{{STATE_DIR}}", &state)
            .replace("{{SOCKET}}", &socket)
            .replace("{{USER_LINES}}", &user_lines),
        ManagerKind::None => String::new(),
    }
}

/// The command the unit runs (ORD-197): the engine binary `codexd` (`$CODEXD`, else beside
/// `codex`) with `run`, or the compat entry `<codex> daemon run` when no engine binary is
/// installed — so an installed unit names the engine, and a checkout without one still renders.
fn engine_command(binary: &str) -> (String, Vec<String>) {
    if let Some(explicit) = env_nonempty("CODEXD") {
        return (explicit, vec!["run".to_string()]);
    }
    if let Some(dir) = Path::new(binary).parent() {
        let candidate = dir.join("codexd");
        if candidate.is_file() {
            return (candidate.display().to_string(), vec!["run".to_string()]);
        }
    }
    (
        binary.to_string(),
        vec!["daemon".to_string(), "run".to_string()],
    )
}

fn render_openrc_conf(ctx: &ServiceContext) -> String {
    OPENRC_CONF
        .replace("{{STATE_DIR}}", &ctx.state_dir.display().to_string())
        .replace("{{SOCKET}}", &ctx.socket.display().to_string())
}

impl Manager for ManagerKind {
    fn kind(self) -> ManagerKind {
        self
    }

    fn template(self, ctx: &ServiceContext) -> String {
        render_unit(self, ctx)
    }

    fn plan(
        self,
        op: ServiceOp,
        ctx: &ServiceContext,
        current: Option<&str>,
    ) -> Result<Vec<PlanStep>, CodexError> {
        if op == ServiceOp::Upgrade {
            return Err(validation("codex service upgrade: not yet (T139)"));
        }
        match self {
            ManagerKind::Launchd => launchd_plan(op, ctx, current),
            ManagerKind::Systemd => systemd_plan(op, ctx, current),
            ManagerKind::Openrc => openrc_plan(op, ctx, current),
            ManagerKind::None => Ok(Vec::new()),
        }
    }
}

fn launchd_domain(ctx: &ServiceContext) -> String {
    match ctx.scope {
        Scope::User => format!("gui/{}", ctx.uid),
        Scope::System => "system".to_string(),
    }
}

fn launchd_target(ctx: &ServiceContext) -> String {
    format!("{}/{}", launchd_domain(ctx), LAUNCHD_LABEL)
}

fn systemd_spec(ctx: &ServiceContext, args: &[&str]) -> CommandSpec {
    let mut full = Vec::new();
    if ctx.scope == Scope::User {
        full.push("--user".to_string());
    }
    full.extend(args.iter().map(|arg| (*arg).to_string()));
    CommandSpec {
        program: "systemctl".to_string(),
        args: full,
    }
}

fn systemd_step(ctx: &ServiceContext, args: &[&str]) -> PlanStep {
    PlanStep {
        action: StepAction::Run,
        path: None,
        mode: None,
        command: Some(systemd_spec(ctx, args)),
        content: None,
        elevated: false,
    }
}

fn launchd_plan(
    op: ServiceOp,
    ctx: &ServiceContext,
    current: Option<&str>,
) -> Result<Vec<PlanStep>, CodexError> {
    let path = ctx
        .unit_path
        .clone()
        .ok_or_else(|| validation("launchd unit path is unavailable"))?;
    let rendered = ctx.template();
    let target = launchd_target(ctx);
    let domain = launchd_domain(ctx);
    let path_arg = path.display().to_string();
    let mut steps = Vec::new();
    match op {
        ServiceOp::Unit => {}
        ServiceOp::Upgrade => return Err(validation("codex service upgrade: not yet (T139)")),
        ServiceOp::Install => {
            steps.push(PlanStep::write(path, 0o600, rendered));
            steps.push(PlanStep::run(
                "launchctl",
                &["bootstrap", &domain, &path_arg],
            ));
        }
        ServiceOp::Load => {
            let changed = current != Some(rendered.as_str());
            if changed {
                steps.push(PlanStep::write(path.clone(), 0o600, rendered));
                if current.is_some() {
                    // Changing a plist needs bootout then bootstrap (never legacy load/unload).
                    steps.push(PlanStep::run("launchctl", &["bootout", &target]));
                }
            }
            steps.push(PlanStep::run(
                "launchctl",
                &["bootstrap", &domain, &path_arg],
            ));
        }
        ServiceOp::Unload => {
            steps.push(PlanStep::run("launchctl", &["bootout", &target]));
        }
        ServiceOp::Start => {
            steps.push(PlanStep::run("launchctl", &["kickstart", &target]));
        }
        ServiceOp::Stop => {
            steps.push(PlanStep::run("launchctl", &["kill", "SIGTERM", &target]));
        }
        ServiceOp::Restart => {
            steps.push(PlanStep::run("launchctl", &["kickstart", "-k", &target]));
        }
        ServiceOp::Uninstall => {
            steps.push(PlanStep::run("launchctl", &["bootout", &target]));
            steps.push(PlanStep::remove(path));
        }
        ServiceOp::Status => {
            steps.push(PlanStep::read(path));
            steps.push(PlanStep::run("launchctl", &["print", &target]));
        }
    }
    Ok(steps)
}

fn systemd_plan(
    op: ServiceOp,
    ctx: &ServiceContext,
    current: Option<&str>,
) -> Result<Vec<PlanStep>, CodexError> {
    let path = ctx
        .unit_path
        .clone()
        .ok_or_else(|| validation("systemd unit path is unavailable"))?;
    let rendered = ctx.template();
    let mut steps = Vec::new();
    match op {
        ServiceOp::Unit => {}
        ServiceOp::Upgrade => return Err(validation("codex service upgrade: not yet (T139)")),
        ServiceOp::Install => {
            steps.push(PlanStep::write(path, 0o600, rendered));
            steps.push(systemd_step(ctx, &["daemon-reload"]));
            steps.push(systemd_step(ctx, &["enable", "--now", SYSTEMD_NAME]));
        }
        ServiceOp::Load => {
            let changed = current != Some(rendered.as_str());
            if changed {
                steps.push(PlanStep::write(path, 0o600, rendered));
            }
            steps.push(systemd_step(ctx, &["daemon-reload"]));
            steps.push(systemd_step(ctx, &["enable", SYSTEMD_NAME]));
        }
        ServiceOp::Unload => {
            steps.push(systemd_step(ctx, &["disable", SYSTEMD_NAME]));
            steps.push(systemd_step(ctx, &["daemon-reload"]));
        }
        ServiceOp::Start => {
            steps.push(systemd_step(ctx, &["start", SYSTEMD_NAME]));
        }
        ServiceOp::Stop => {
            steps.push(systemd_step(ctx, &["stop", SYSTEMD_NAME]));
        }
        ServiceOp::Restart => {
            steps.push(systemd_step(ctx, &["restart", SYSTEMD_NAME]));
        }
        ServiceOp::Uninstall => {
            steps.push(systemd_step(ctx, &["disable", "--now", SYSTEMD_NAME]));
            steps.push(PlanStep::remove(path));
        }
        ServiceOp::Status => {
            steps.push(PlanStep::read(path));
            steps.push(systemd_step(ctx, &["status", SYSTEMD_NAME]));
            steps.push(systemd_step(
                ctx,
                &[
                    "show",
                    "-p",
                    "LoadState",
                    "-p",
                    "ActiveState",
                    "-p",
                    "MainPID",
                    SYSTEMD_NAME,
                ],
            ));
        }
    }
    Ok(steps)
}

fn openrc_plan(
    op: ServiceOp,
    ctx: &ServiceContext,
    current: Option<&str>,
) -> Result<Vec<PlanStep>, CodexError> {
    let init = ctx
        .unit_path
        .clone()
        .ok_or_else(|| validation("openrc unit path is unavailable"))?;
    let conf = openrc_conf_path();
    let rendered = ctx.template();
    let conf_rendered = render_openrc_conf(ctx);
    let mut steps = Vec::new();
    match op {
        ServiceOp::Unit => {}
        ServiceOp::Upgrade => return Err(validation("codex service upgrade: not yet (T139)")),
        ServiceOp::Install => {
            steps.push(PlanStep::write(init, 0o755, rendered));
            steps.push(PlanStep::write(conf, 0o644, conf_rendered));
            steps.push(PlanStep::run("rc-update", &["add", OPENRC_NAME, "default"]));
        }
        ServiceOp::Load => {
            let changed = current != Some(rendered.as_str());
            if changed {
                steps.push(PlanStep::write(init, 0o755, rendered));
                steps.push(PlanStep::write(conf, 0o644, conf_rendered));
            }
            steps.push(PlanStep::run("rc-update", &["add", OPENRC_NAME, "default"]));
        }
        ServiceOp::Unload => {
            steps.push(PlanStep::run("rc-update", &["del", OPENRC_NAME]));
        }
        ServiceOp::Start => {
            steps.push(PlanStep::run("rc-service", &[OPENRC_NAME, "start"]));
        }
        ServiceOp::Stop => {
            steps.push(PlanStep::run("rc-service", &[OPENRC_NAME, "stop"]));
        }
        ServiceOp::Restart => {
            steps.push(PlanStep::run("rc-service", &[OPENRC_NAME, "restart"]));
        }
        ServiceOp::Uninstall => {
            steps.push(PlanStep::run("rc-service", &[OPENRC_NAME, "stop"]));
            steps.push(PlanStep::run("rc-update", &["del", OPENRC_NAME]));
            steps.push(PlanStep::remove(init));
            steps.push(PlanStep::remove(conf));
        }
        ServiceOp::Status => {
            steps.push(PlanStep::read(init));
            steps.push(PlanStep::run("rc-service", &[OPENRC_NAME, "status"]));
        }
    }
    Ok(steps)
}

fn render_unit_output(ctx: &ServiceContext, json_output: bool) -> Result<String, CodexError> {
    let kind = manager_for(ctx.manager);
    let template = kind.template(ctx);
    let path = ctx.path_display();
    if !json_output {
        return Ok(template);
    }
    let mut map = Map::new();
    map.insert(
        "manager".to_string(),
        Value::String(kind.kind().name().to_string()),
    );
    map.insert(
        "scope".to_string(),
        Value::String(ctx.scope.name().to_string()),
    );
    map.insert("unit".to_string(), Value::String(ctx.unit_name.clone()));
    map.insert("path".to_string(), Value::String(path.clone()));
    map.insert("unit_path".to_string(), Value::String(path));
    map.insert("template".to_string(), Value::String(template.clone()));
    map.insert("content".to_string(), Value::String(template));
    map.insert("binary".to_string(), Value::String(ctx.binary.clone()));
    map.insert("engine".to_string(), Value::String(ctx.engine.clone()));
    map.insert(
        "engine_args".to_string(),
        Value::Array(
            ctx.engine_args
                .iter()
                .map(|arg| Value::String(arg.clone()))
                .collect(),
        ),
    );
    map.insert(
        "state_dir".to_string(),
        Value::String(ctx.state_dir.display().to_string()),
    );
    map.insert(
        "socket".to_string(),
        Value::String(ctx.socket.display().to_string()),
    );
    if ctx.manager == ManagerKind::Openrc {
        map.insert(
            "conf_d_path".to_string(),
            Value::String(openrc_conf_path().display().to_string()),
        );
        map.insert(
            "conf_d_content".to_string(),
            Value::String(render_openrc_conf(ctx)),
        );
    }
    let mut text = serde_json::to_string(&Value::Object(map))
        .map_err(|error| validation(format!("cannot render service unit JSON: {error}")))?;
    text.push('\n');
    Ok(text)
}

fn render_plan_text(
    op: ServiceOp,
    ctx: &ServiceContext,
    steps: &[PlanStep],
    printing: bool,
) -> String {
    let mut out = format!(
        "{} ({}, {}, {})\n",
        op_name(op),
        ctx.manager.name(),
        ctx.scope.name(),
        if printing {
            "--print; nothing executed"
        } else {
            "executing"
        }
    );
    if let Some(path) = &ctx.unit_path {
        out.push_str(&format!("unit: {}\n", path.display()));
    }
    for step in steps {
        let tag = if step.elevated { "elevated " } else { "" };
        match step.action {
            StepAction::Write => {
                if let Some(path) = &step.path {
                    let mode = step
                        .mode
                        .map(|bits| format!("{bits:04o}"))
                        .unwrap_or_else(|| "0600".to_string());
                    out.push_str(&format!("  {tag}write  {} ({mode})\n", path.display()));
                }
            }
            StepAction::Remove => {
                if let Some(path) = &step.path {
                    out.push_str(&format!("  {tag}remove {}\n", path.display()));
                }
            }
            StepAction::Read => {
                if let Some(path) = &step.path {
                    out.push_str(&format!("  read   {}\n", path.display()));
                }
            }
            StepAction::Run => {
                if let Some(command) = &step.command {
                    out.push_str(&format!("  {tag}run    {}\n", command.display()));
                }
            }
        }
    }
    out
}

fn render_plan_json(
    op: ServiceOp,
    ctx: &ServiceContext,
    options: &ServiceOptions,
    steps: &[PlanStep],
    executed: bool,
    notes: &[String],
) -> Value {
    let commands: Vec<Value> = steps
        .iter()
        .filter_map(|step| {
            step.command
                .as_ref()
                .map(|command| Value::String(command.display()))
        })
        .collect();
    let steps_json: Vec<Value> = steps.iter().map(PlanStep::to_json).collect();
    json!({
        "op": op_name(op),
        "manager": ctx.manager.name(),
        "scope": ctx.scope.name(),
        "print": options.print,
        "dry_run": !executed,
        "executed": executed,
        "unit": ctx.unit_name,
        "unit_path": ctx.path_display(),
        "binary": ctx.binary,
        "state_dir": ctx.state_dir.display().to_string(),
        "socket": ctx.socket.display().to_string(),
        "steps": steps_json,
        "commands": commands,
        "notes": notes,
    })
}

fn op_name(op: ServiceOp) -> &'static str {
    match op {
        ServiceOp::Unit => "unit",
        ServiceOp::Install => "install",
        ServiceOp::Load => "load",
        ServiceOp::Start => "start",
        ServiceOp::Status => "status",
        ServiceOp::Stop => "stop",
        ServiceOp::Unload => "unload",
        ServiceOp::Uninstall => "uninstall",
        ServiceOp::Restart => "restart",
        ServiceOp::Upgrade => "upgrade",
    }
}

fn ensure_logs_dir(ctx: &ServiceContext) -> Result<(), CodexError> {
    let logs = ctx.state_dir.join("logs");
    fs::create_dir_all(&logs).map_err(|error| {
        validation(format!(
            "cannot create codex log directory `{}`: {error}",
            logs.display()
        ))
    })?;
    let _ = fs::set_permissions(&logs, fs::Permissions::from_mode(0o700));
    Ok(())
}

fn execute_steps(
    steps: &[PlanStep],
    ctx: &ServiceContext,
    runner: &mut ProcessRunner,
    notes: &mut Vec<String>,
    live: bool,
) -> Result<(), CodexError> {
    for step in steps {
        match step.action {
            StepAction::Write => {
                let Some(path) = &step.path else {
                    continue;
                };
                let content = step.content.as_deref().unwrap_or("");
                let mode = step.mode.unwrap_or(0o600);
                if step.elevated {
                    if live {
                        execute_elevated(step)?;
                    } else {
                        notes.push(format!(
                            "skipped elevated write `{}` (set {LIVE_ENV}=1 to run elevated steps)",
                            path.display()
                        ));
                    }
                    continue;
                }
                write_unit_file(path, content, mode)?;
            }
            StepAction::Remove => {
                if step.elevated {
                    if live {
                        execute_elevated(step)?;
                    } else if let Some(path) = &step.path {
                        notes.push(format!(
                            "skipped elevated remove `{}` (set {LIVE_ENV}=1 to run elevated steps)",
                            path.display()
                        ));
                    }
                    continue;
                }
                if let Some(path) = &step.path
                    && let Err(error) = fs::remove_file(path)
                    && error.kind() != std::io::ErrorKind::NotFound
                {
                    return Err(validation(format!(
                        "cannot remove unit file `{}`: {error}",
                        path.display()
                    )));
                }
            }
            StepAction::Run => {
                let Some(command) = &step.command else {
                    continue;
                };
                if step.elevated {
                    if live {
                        execute_elevated(step)?;
                    } else {
                        notes.push(format!(
                            "skipped elevated command `{}` (set {LIVE_ENV}=1 to run elevated steps)",
                            command.display()
                        ));
                    }
                    continue;
                }
                let output = runner.run(command)?;
                if output.skipped {
                    notes.push(format!(
                        "skipped `{}` (set {LIVE_ENV}=1 to run live manager commands)",
                        command.display()
                    ));
                } else if output.exit_code != 0 {
                    return Err(validation(format!(
                        "manager command `{}` exited with status {}: {}",
                        command.display(),
                        output.exit_code,
                        output.stderr.trim()
                    )));
                }
            }
            StepAction::Read => {}
        }
    }
    let _ = (ctx, live);
    Ok(())
}

fn write_unit_file(path: &Path, content: &str, mode: u32) -> Result<(), CodexError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| {
            validation(format!(
                "cannot create unit directory `{}`: {error}",
                parent.display()
            ))
        })?;
    }
    if let Ok(metadata) = fs::symlink_metadata(path)
        && metadata.file_type().is_symlink()
    {
        return Err(coded(
            ErrorCode::UnsafePath,
            format!(
                "unit path `{}` is a symlink; refusing to overwrite",
                path.display()
            ),
        ));
    }
    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(mode)
        .open(path)
        .map_err(|error| {
            validation(format!(
                "cannot write unit file `{}`: {error}",
                path.display()
            ))
        })?;
    file.write_all(content.as_bytes()).map_err(|error| {
        validation(format!(
            "cannot write unit file `{}`: {error}",
            path.display()
        ))
    })?;
    let _ = file.sync_all();
    drop(file);
    let _ = fs::set_permissions(path, fs::Permissions::from_mode(mode));
    Ok(())
}

fn status_output(ctx: &ServiceContext, json_output: bool) -> Result<String, CodexError> {
    let installed = ctx.unit_path.as_ref().is_some_and(|path| path.is_file());
    let mut loaded = false;
    let mut running = false;
    let mut pid: Option<u32> = None;
    let live = env_nonempty(LIVE_ENV).as_deref() == Some("1");
    if ctx.manager != ManagerKind::None && live {
        let mut runner = ProcessRunner { live };
        for command in status_commands(ctx.manager, ctx) {
            if let Ok(output) = runner.run(&command)
                && !output.skipped
            {
                merge_status(ctx.manager, &output, &mut loaded, &mut running, &mut pid);
            }
        }
    }
    // §18.6: merge the manager state (T137) with the daemon's own state and live socket status.
    let daemon = crate::daemon_cmd::probe_daemon(&ctx.state_dir, &ctx.socket);
    let running = running || daemon.running;
    let pid = daemon.pid.or(pid);
    let segment = crate::segment::render(&crate::segment::SegmentInput {
        own: crate::segment::SegmentOwn::Idle,
        cols: 120,
        motion: crate::segment::SegmentMotion::Full,
    })
    .display();
    if !json_output {
        let optional = |value: Option<u64>| {
            value
                .map(|value| value.to_string())
                .unwrap_or_else(|| "null".to_string())
        };
        return Ok(format!(
            "manager: {}\nunit: {}\ninstalled: {installed}\nloaded: {loaded}\nrunning: {running}\npid: {}\nlive: {}\nuptime_s: {}\nversion: {}\nsocket: {}\nworkers: {}\nqueue_depth: {}\nlast_restart: {}\nreloads: {}\nleases: {}\nkeystore: {}\nroles: {}\nsegment: {}\n",
            ctx.manager.name(),
            ctx.unit_path
                .as_ref()
                .map(|path| path.display().to_string())
                .unwrap_or_else(|| "none".to_string()),
            pid.map(|pid| pid.to_string())
                .unwrap_or_else(|| "null".to_string()),
            daemon.live,
            optional(daemon.uptime_s),
            daemon.version.as_deref().unwrap_or("null"),
            daemon.socket,
            optional(daemon.workers),
            optional(daemon.queue_depth),
            daemon
                .last_restart
                .as_ref()
                .map(Value::to_string)
                .unwrap_or_else(|| "null".to_string()),
            optional(daemon.reloads),
            daemon.leases.len(),
            daemon
                .keystore
                .as_ref()
                .and_then(|value| value.get("state"))
                .and_then(Value::as_str)
                .unwrap_or("unknown"),
            daemon
                .roles
                .as_ref()
                .map(|roles| {
                    roles
                        .as_object()
                        .map(|map| map.keys().cloned().collect::<Vec<_>>().join(","))
                        .unwrap_or_default()
                })
                .unwrap_or_else(|| "unknown".to_string()),
            segment
        ));
    }
    let unit = ctx
        .unit_path
        .as_ref()
        .map(|path| Value::String(path.display().to_string()))
        .unwrap_or(Value::Null);
    let pid_json = pid.map_or(Value::Null, |pid| json!(pid));
    let value = json!({
        "installed": installed,
        "loaded": loaded,
        "running": running,
        "pid": pid_json,
        "unit": unit,
        "manager": ctx.manager.name(),
        "live": daemon.live,
        "uptime_s": daemon.uptime_s,
        "version": daemon.version,
        "socket": daemon.socket,
        "workers": daemon.workers,
        "queue_depth": daemon.queue_depth,
        "last_restart": daemon.last_restart,
        "reloads": daemon.reloads,
        "vault": daemon.vault,
        "keystore": daemon.keystore,
        "roles": daemon.roles,
        "leases": daemon.leases,
        "segment": segment,
    });
    let mut text = serde_json::to_string(&value)
        .map_err(|error| validation(format!("cannot render status JSON: {error}")))?;
    text.push('\n');
    Ok(text)
}

fn status_commands(manager: ManagerKind, ctx: &ServiceContext) -> Vec<CommandSpec> {
    match manager {
        ManagerKind::Launchd => {
            let target = launchd_target(ctx);
            vec![CommandSpec::new("launchctl", &["print", &target])]
        }
        ManagerKind::Systemd => vec![
            systemd_spec(ctx, &["status", SYSTEMD_NAME]),
            systemd_spec(
                ctx,
                &[
                    "show",
                    "-p",
                    "LoadState",
                    "-p",
                    "ActiveState",
                    "-p",
                    "MainPID",
                    SYSTEMD_NAME,
                ],
            ),
        ],
        ManagerKind::Openrc => vec![CommandSpec::new("rc-service", &[OPENRC_NAME, "status"])],
        ManagerKind::None => Vec::new(),
    }
}

fn merge_status(
    manager: ManagerKind,
    output: &CommandOutput,
    loaded: &mut bool,
    running: &mut bool,
    pid: &mut Option<u32>,
) {
    match manager {
        ManagerKind::Launchd => {
            if output.exit_code == 0 {
                *loaded = true;
                let (is_running, parsed_pid) = parse_launchctl_print(&output.stdout);
                *running = is_running;
                *pid = parsed_pid;
            }
        }
        ManagerKind::Systemd => {
            if output.exit_code == 0
                && (output.stdout.contains("LoadState=")
                    || output.stdout.contains("MainPID=")
                    || output.stdout.contains("ActiveState="))
            {
                let (is_loaded, is_running, parsed_pid) = parse_systemctl_show(&output.stdout);
                *loaded = is_loaded;
                *running = is_running;
                *pid = parsed_pid;
            }
        }
        ManagerKind::Openrc => {
            if output.exit_code == 0 {
                *loaded = true;
                *running = true;
                *pid = parse_pid_line(&output.stdout);
            }
        }
        ManagerKind::None => {}
    }
}

fn parse_launchctl_print(text: &str) -> (bool, Option<u32>) {
    let mut running = false;
    let mut pid = None;
    for line in text.lines() {
        let Some((raw_key, raw_value)) = line.split_once('=') else {
            continue;
        };
        let key = raw_key.trim().trim_matches('"');
        let value = raw_value.trim().trim_end_matches([',', ';']).trim();
        if key == "pid" {
            if let Ok(parsed) = value.parse::<u32>()
                && parsed > 0
            {
                pid = Some(parsed);
                running = true;
            }
        } else if key == "state" && value == "running" {
            running = true;
        }
    }
    (running, pid)
}

fn parse_systemctl_show(text: &str) -> (bool, bool, Option<u32>) {
    let mut load_state = None;
    let mut active_state = None;
    let mut sub_state = None;
    let mut pid = None;
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let value = value.trim();
        match key {
            "LoadState" => load_state = Some(value.to_string()),
            "ActiveState" => active_state = Some(value.to_string()),
            "SubState" => sub_state = Some(value.to_string()),
            "MainPID" => {
                if let Ok(parsed) = value.parse::<u32>()
                    && parsed > 0
                {
                    pid = Some(parsed);
                }
            }
            _ => {}
        }
    }
    let running = active_state.as_deref() == Some("active")
        || sub_state.as_deref() == Some("running")
        || pid.is_some();
    let loaded = load_state
        .as_deref()
        .map(|state| state == "loaded")
        .unwrap_or(running);
    (loaded, running, pid)
}

fn parse_pid_line(text: &str) -> Option<u32> {
    for line in text.lines() {
        let lower = line.to_ascii_lowercase();
        if let Some(rest) = lower.strip_prefix("pid") {
            let digits: String = rest
                .trim_start_matches(|ch: char| !ch.is_ascii_digit())
                .chars()
                .take_while(|ch| ch.is_ascii_digit())
                .collect();
            if let Ok(parsed) = digits.parse::<u32>()
                && parsed > 0
            {
                return Some(parsed);
            }
        }
    }
    None
}

// ---------------------------------------------------------------------------------------------
// Upgrade handoff (M7.0 T139; §18.5): prepare -> drain -> hand off -> verify -> commit/rollback
// ---------------------------------------------------------------------------------------------

/// T139 `codex service upgrade` scaffolding notes:
/// - prepare: target executable check, `<target> daemon check`, write `<state>/upgrade.json`
/// - drain: socket `{"op":"drain","drain_timeout_s":N}`; clean finish or checkpoint running job
/// - handoff: write `<state>/handoff.json`, old daemon exits via `handoff_exit`, spawn target
///   `daemon run --adopt` directly (M7.0 direct spawn path; packaged manager-supervisor flow
///   lives with the manager unit, recorded in ORD-139 result)
/// - verify: socket status ≤10 s and `<target> daemon check` health ≤5 s; schema epoch not lower
/// - commit: generation n+1, two generation records, remove handoff.json
/// - failure after handoff: kill new process, mark rolled_back, respawn previous binary with
///   `daemon run --adopt` (same journal, resumes from checkpoint), `E_UPGRADE_ROLLED_BACK`.

#[derive(Debug, Clone)]
struct UpgradeCheckInfo {
    schema_epoch: Option<u64>,
    version: Option<String>,
}

fn upgrade_check_error(message: impl Into<String>) -> CodexError {
    coded(
        ErrorCode::Validation,
        format!("E_UPGRADE_CHECK: {}", message.into()),
    )
}

fn upgrade_rolled_back_error(message: impl Into<String>) -> CodexError {
    coded(
        ErrorCode::Validation,
        format!("E_UPGRADE_ROLLED_BACK: {}", message.into()),
    )
}

fn upgrade_target(to: Option<&str>) -> PathBuf {
    match to {
        Some(to) if !to.is_empty() => PathBuf::from(to),
        _ => PathBuf::from(resolve_binary()),
    }
}

fn ensure_executable(path: &Path) -> Result<(), CodexError> {
    let metadata = fs::metadata(path).map_err(|error| {
        upgrade_check_error(format!(
            "target binary `{}` is not accessible: {error}",
            path.display()
        ))
    })?;
    if !metadata.is_file() {
        return Err(upgrade_check_error(format!(
            "target binary `{}` is not a file",
            path.display()
        )));
    }
    if metadata.permissions().mode() & 0o111 == 0 {
        return Err(upgrade_check_error(format!(
            "target binary `{}` is not executable",
            path.display()
        )));
    }
    Ok(())
}

fn upgrade_request(socket: &Path, payload: &Value, timeout: Duration) -> Result<Value, CodexError> {
    let mut stream = UnixStream::connect(socket).map_err(|error| {
        validation(format!(
            "cannot connect to daemon socket `{}`: {error}",
            socket.display()
        ))
    })?;
    let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
    let _ = stream.set_read_timeout(Some(timeout));
    let mut line = serde_json::to_string(payload)
        .map_err(|error| validation(format!("cannot encode daemon request: {error}")))?;
    line.push('\n');
    stream
        .write_all(line.as_bytes())
        .map_err(|error| validation(format!("cannot write daemon request: {error}")))?;
    let _ = stream.flush();
    let mut reader = BufReader::new(stream);
    let mut reply = String::new();
    reader
        .read_line(&mut reply)
        .map_err(|error| validation(format!("cannot read daemon reply: {error}")))?;
    if reply.trim().is_empty() {
        return Err(validation("daemon closed the socket without a reply"));
    }
    serde_json::from_str(reply.trim())
        .map_err(|error| validation(format!("daemon reply is not JSON: {error}")))
}

fn run_target_daemon_check(
    binary: &Path,
    ctx: &ServiceContext,
) -> Result<UpgradeCheckInfo, CodexError> {
    let output = Command::new(binary)
        .arg("daemon")
        .arg("check")
        .env("CODEX_STATE_DIR", &ctx.state_dir)
        .env("CODEX_SOCKET", &ctx.socket)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|error| {
            upgrade_check_error(format!(
                "cannot run `{}` daemon check: {error}",
                binary.display()
            ))
        })?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(upgrade_check_error(format!(
            "`{}` daemon check exited with {}: {}",
            binary.display(),
            output
                .status
                .code()
                .map(|code| code.to_string())
                .unwrap_or_else(|| "signal".to_string()),
            stderr.trim()
        )));
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let value = serde_json::from_str::<Value>(stdout.trim()).ok();
    let info = UpgradeCheckInfo {
        schema_epoch: value
            .as_ref()
            .and_then(|value| value.get("schema_epoch").or_else(|| value.get("epoch")))
            .and_then(Value::as_u64),
        version: value
            .as_ref()
            .and_then(|value| value.get("version"))
            .and_then(Value::as_str)
            .map(str::to_string),
    };
    Ok(info)
}

fn read_json_optional(path: &Path) -> Option<Value> {
    fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
}

/// Pre-flight failure before prepare writes: nothing is touched, but `--json` still reports the
/// complete result shape with `rolled_back: true` (the old daemon never left its job).
fn emit_noop_upgrade_rollback(old_pid: u32, old_generation: u64, elapsed: Duration) {
    let duration_ms = u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX);
    let result = json!({
        "ok": false,
        "from_pid": old_pid,
        "to_pid": Value::Null,
        "generation": old_generation,
        "drained": "clean",
        "adopted": [],
        "rolled_back": true,
        "duration_ms": duration_ms,
    });
    let Ok(mut text) = serde_json::to_string(&result) else {
        return;
    };
    text.push('\n');
    let mut out = std::io::stdout().lock();
    let _ = out.write_all(text.as_bytes());
    let _ = out.flush();
}

fn upgrade_generations(
    previous: Option<&Value>,
    old_generation: u64,
    old_binary: &Path,
) -> Vec<Value> {
    let mut generations: Vec<Value> = Vec::new();
    if let Some(previous) = previous
        && let Some(items) = previous.get("generations").and_then(Value::as_array)
    {
        for item in items {
            if let (Some(generation), Some(binary)) = (
                item.get("generation").and_then(Value::as_u64),
                item.get("binary").and_then(Value::as_str),
            ) {
                generations.push(json!({"generation": generation, "binary": binary}));
            }
        }
    }
    if !generations
        .iter()
        .any(|item| item.get("generation").and_then(Value::as_u64) == Some(old_generation))
    {
        generations.push(json!({
            "generation": old_generation,
            "binary": old_binary.display().to_string(),
        }));
    }
    generations.sort_by_key(|item| item.get("generation").and_then(Value::as_u64).unwrap_or(0));
    if generations.len() > 2 {
        let start = generations.len() - 2;
        generations.drain(..start);
    }
    generations
}

fn upgrade_print(
    ctx: &ServiceContext,
    target: &Path,
    drain_timeout: u64,
    json_output: bool,
) -> Result<String, CodexError> {
    let upgrade_path = ctx.state_dir.join("upgrade.json");
    let handoff_path = ctx.state_dir.join("handoff.json");
    let steps = vec![
        format!(
            "prepare: check `{}` is executable and run `{} daemon check`",
            target.display(),
            target.display()
        ),
        format!("prepare: write `{}` (mode 0600, generation n)", upgrade_path.display()),
        format!(
            "drain: socket `{}` {{\"op\":\"drain\",\"drain_timeout_s\":{drain_timeout}}}",
            ctx.socket.display()
        ),
        "drain: reject new work with E_RETRY, keep reads, checkpoint at budget".to_string(),
        format!(
            "handoff: write `{}` (jobs + journal_flush_seq) and send handoff_exit",
            handoff_path.display()
        ),
        format!("handoff: spawn `{} daemon run --adopt`", target.display()),
        "verify: socket status within 10 s; daemon check health within 5 s; schema epoch not lower"
            .to_string(),
        "commit: generation n+1, upgrade record, remove handoff.json".to_string(),
        "rollback on verify failure: stop new daemon, respawn previous binary --adopt, mark rolled_back"
            .to_string(),
    ];
    if json_output {
        let value = json!({
            "op": "upgrade",
            "print": true,
            "dry_run": true,
            "scope": ctx.scope.name(),
            "unit": ctx.unit_path.as_ref().map(|path| path.display().to_string()),
            "to": target.display().to_string(),
            "drain_timeout_s": drain_timeout,
            "state_dir": ctx.state_dir.display().to_string(),
            "socket": ctx.socket.display().to_string(),
            "upgrade_path": upgrade_path.display().to_string(),
            "handoff_path": handoff_path.display().to_string(),
            "steps": steps,
        });
        let mut text = serde_json::to_string(&value)
            .map_err(|error| validation(format!("cannot encode upgrade plan: {error}")))?;
        text.push('\n');
        Ok(text)
    } else {
        let mut text = String::new();
        text.push_str("upgrade plan (--print; nothing executed):\n");
        text.push_str(&format!("  to: {}\n", target.display()));
        text.push_str(&format!(
            "  drain_timeout_s: {drain_timeout}\n  state_dir: {}\n  socket: {}\n",
            ctx.state_dir.display(),
            ctx.socket.display()
        ));
        for (index, step) in steps.iter().enumerate() {
            text.push_str(&format!("  {}. {step}\n", index + 1));
        }
        Ok(text)
    }
}

fn spawn_upgrade_daemon(binary: &Path, ctx: &ServiceContext) -> Result<Child, CodexError> {
    // After ORD-195 the running engine's recorded binary is `codexd`, whose verb is `run`; the
    // `codex` front keeps `daemon run` (compat — it execs `codexd run` with the same arguments).
    let engine_named = binary
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.starts_with("codexd"));
    let mut command = Command::new(binary);
    if !engine_named {
        command.arg("daemon");
    }
    command
        .arg("run")
        .arg("--adopt")
        .env("CODEX_STATE_DIR", &ctx.state_dir)
        .env("CODEX_SOCKET", &ctx.socket)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| {
            validation(format!(
                "cannot spawn `{} daemon run --adopt`: {error}",
                binary.display()
            ))
        })
}

fn wait_lock_and_socket_clear(ctx: &ServiceContext, timeout: Duration) -> bool {
    let lock_path = ctx.state_dir.join("daemon.lock");
    let deadline = Instant::now() + timeout;
    loop {
        if !lock_path.exists() && !ctx.socket.exists() {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn cleanup_killed_daemon(ctx: &ServiceContext, pid: Option<u32>) {
    let lock_path = ctx.state_dir.join("daemon.lock");
    let remove_lock = match (pid, fs::read_to_string(&lock_path).ok()) {
        (Some(pid), Some(text)) => {
            text.split_whitespace()
                .next()
                .and_then(|value| value.parse::<u32>().ok())
                == Some(pid)
        }
        (None, _) => true,
        (Some(_), None) => false,
    };
    if remove_lock {
        let _ = fs::remove_file(&lock_path);
    }
    if ctx.socket.exists() {
        let _ = fs::remove_file(&ctx.socket);
    }
}

fn terminate_child(child: &mut Child, pid: u32) {
    let already_exited = child.try_wait().ok().flatten().is_some();
    if !already_exited {
        let _ = Command::new(crate::daemon_cmd::kill_program())
            .arg("-TERM")
            .arg(pid.to_string())
            .status();
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            if child.try_wait().ok().flatten().is_some() {
                break;
            }
            if Instant::now() >= deadline {
                let _ = child.kill();
                let _ = child.wait();
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

fn verify_new_daemon(
    child: &mut Child,
    to_pid: u32,
    ctx: &ServiceContext,
    target: &Path,
    old_epoch: u64,
    old_version: Option<&str>,
) -> Result<(), String> {
    let ready_deadline = Instant::now() + Duration::from_secs(10);
    let mut live = false;
    loop {
        if let Ok(Some(status)) = child.try_wait() {
            return Err(format!("new daemon exited before ready ({status})"));
        }
        if let Ok(status) = upgrade_request(
            &ctx.socket,
            &json!({"op": "status"}),
            Duration::from_millis(300),
        ) && status.get("pid").and_then(Value::as_u64) == Some(u64::from(to_pid))
        {
            live = true;
            break;
        }
        if Instant::now() >= ready_deadline {
            break;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    if !live {
        return Err("new daemon did not answer socket status within 10 s".to_string());
    }
    let health_deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if let Ok(Some(status)) = child.try_wait() {
            return Err(format!("new daemon exited during health check ({status})"));
        }
        match run_target_daemon_check(target, ctx) {
            Ok(info) => {
                if let Some(epoch) = info.schema_epoch
                    && epoch < old_epoch
                {
                    return Err(format!(
                        "new daemon schema epoch {epoch} is lower than {old_epoch}"
                    ));
                }
                if let (Some(version), Some(old_version)) = (info.version.as_deref(), old_version)
                    && !old_version.is_empty()
                    && version.is_empty()
                {
                    return Err("new daemon check reported an empty version".to_string());
                }
                return Ok(());
            }
            Err(error) => {
                if Instant::now() >= health_deadline {
                    return Err(format!(
                        "new daemon health check failed within 5 s: {}",
                        error.to_payload().message
                    ));
                }
            }
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn wait_daemon_pid(
    child: &mut Child,
    pid: u32,
    ctx: &ServiceContext,
    timeout: Duration,
) -> Result<(), String> {
    let deadline = Instant::now() + timeout;
    loop {
        if let Ok(Some(status)) = child.try_wait() {
            return Err(format!("daemon pid {pid} exited ({status})"));
        }
        if let Ok(status) = upgrade_request(
            &ctx.socket,
            &json!({"op": "status"}),
            Duration::from_millis(300),
        ) && status.get("pid").and_then(Value::as_u64) == Some(u64::from(pid))
        {
            return Ok(());
        }
        if Instant::now() >= deadline {
            return Err(format!(
                "daemon pid {pid} did not answer status within {} s",
                timeout.as_secs()
            ));
        }
        std::thread::sleep(Duration::from_millis(25));
    }
}

#[allow(clippy::too_many_arguments)]
fn rollback_upgrade(
    ctx: &ServiceContext,
    mut new_child: Option<Child>,
    old_pid: u32,
    old_binary: &Path,
    old_generation: u64,
    drained: &str,
    adopted: &[String],
    upgrade_path: &Path,
    handoff_path: &Path,
    started: Instant,
    json_output: bool,
    reason: &str,
) -> Result<String, CodexError> {
    let to_pid = new_child.as_ref().map(Child::id);
    if let Some(child) = new_child.as_mut() {
        terminate_child(child, child.id());
    }
    cleanup_killed_daemon(ctx, to_pid);
    let _ = wait_lock_and_socket_clear(ctx, Duration::from_secs(2));

    // The previous binary adopts the same handoff/journal; mark the handoff rolled_back so the
    // respawned daemon keeps the generation and records `rolled_back: true` in daemon.json.
    if fs::read_to_string(handoff_path).is_ok() {
        let mut handoff = read_json_optional(handoff_path).unwrap_or_else(|| json!({}));
        if let Some(object) = handoff.as_object_mut() {
            object.insert("rolled_back".to_string(), Value::Bool(true));
        }
        let _ = crate::daemon_cmd::write_json_atomic(handoff_path, &handoff, 0o600);
    }

    let mut upgrade_value = read_json_optional(upgrade_path).unwrap_or_else(|| json!({}));
    if let Some(object) = upgrade_value.as_object_mut() {
        object.insert("rolled_back".to_string(), Value::Bool(true));
        object.insert(
            "rolled_back_at".to_string(),
            Value::String(crate::daemon_cmd::now_iso()),
        );
        object.insert("generation".to_string(), json!(old_generation));
        object.insert("committed_at".to_string(), Value::Null);
    }
    let _ = crate::daemon_cmd::write_json_atomic(upgrade_path, &upgrade_value, 0o600);

    let mut previous_child = spawn_upgrade_daemon(old_binary, ctx).map_err(|error| {
        upgrade_rolled_back_error(format!(
            "upgrade failed ({reason}); rollback could not restart `{}`: {}",
            old_binary.display(),
            error.to_payload().message
        ))
    })?;
    let previous_pid = previous_child.id();
    if let Err(error) = wait_daemon_pid(
        &mut previous_child,
        previous_pid,
        ctx,
        Duration::from_secs(10),
    ) {
        terminate_child(&mut previous_child, previous_pid);
        return Err(upgrade_rolled_back_error(format!(
            "upgrade failed ({reason}); previous daemon restart failed: {error}; rolled_back=true"
        )));
    }
    // Previous daemon adopted and is serving; the handoff has been consumed.
    let _ = fs::remove_file(handoff_path);
    let _ = crate::daemon_cmd::append_log_line(
        &ctx.state_dir,
        "upgrade_rollback",
        &format!(
            "from_pid={old_pid} previous_pid={previous_pid} generation={old_generation} reason={reason}"
        ),
    );
    let duration_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    let result = json!({
        "ok": false,
        "from_pid": old_pid,
        "to_pid": Value::Null,
        "generation": old_generation,
        "drained": drained,
        "adopted": adopted,
        "rolled_back": true,
        "duration_ms": duration_ms,
    });
    if json_output {
        let mut text = serde_json::to_string(&result)
            .map_err(|error| validation(format!("cannot encode upgrade result: {error}")))?;
        text.push('\n');
        let mut out = std::io::stdout().lock();
        let _ = out.write_all(text.as_bytes());
        let _ = out.flush();
    }
    Err(upgrade_rolled_back_error(format!(
        "upgrade failed ({reason}); rolled back to `{}` (pid {previous_pid}); rolled_back=true",
        old_binary.display()
    )))
}

fn run_upgrade(
    options: &ServiceOptions,
    to: Option<&str>,
    drain_timeout: u64,
) -> Result<String, CodexError> {
    // T176: `--system` (or `daemon.mode = system`) selects the scope; the unit runs as the
    // installing user in either scope, and the socket and state directory are the same — so the
    // handoff is the same procedure in both scopes (T191): the system unit's ExecStart names the
    // binary the handoff replaces, and its scope is reported in the result.
    let (scope, _proposed) = resolve_scope(options)?;
    let manager = resolve_manager(options.manager.map(manager_from_arg));
    let ctx = ServiceContext::new(manager, scope)?;
    let target = upgrade_target(to);
    if options.print {
        return upgrade_print(&ctx, &target, drain_timeout, options.json);
    }
    ensure_executable(&target)?;
    let started = Instant::now();

    // Prepare reads before touching state: current daemon status and target `daemon check`.
    let old_status = upgrade_request(
        &ctx.socket,
        &json!({"op": "status"}),
        Duration::from_secs(3),
    )
    .map_err(|error| {
        coded(
            ErrorCode::Unavailable,
            format!(
                "upgrade needs a live daemon on `{}`: {}",
                ctx.socket.display(),
                error.to_payload().message
            ),
        )
    })?;
    let old_pid = old_status
        .get("pid")
        .and_then(Value::as_u64)
        .and_then(|pid| u32::try_from(pid).ok())
        .ok_or_else(|| upgrade_check_error("live daemon status has no pid"))?;
    let old_generation = old_status
        .get("generation")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let old_epoch = old_status.get("epoch").and_then(Value::as_u64).unwrap_or(0);
    let old_version = old_status
        .get("version")
        .and_then(Value::as_str)
        .map(str::to_string);
    let old_binary = old_status
        .get("binary")
        .and_then(Value::as_str)
        .filter(|binary| !binary.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(resolve_binary()));

    let check = match run_target_daemon_check(&target, &ctx) {
        Ok(check) => check,
        Err(error) => {
            if options.json {
                emit_noop_upgrade_rollback(old_pid, old_generation, started.elapsed());
            }
            return Err(error);
        }
    };
    if let Some(new_epoch) = check.schema_epoch
        && new_epoch < old_epoch
    {
        if options.json {
            emit_noop_upgrade_rollback(old_pid, old_generation, started.elapsed());
        }
        return Err(upgrade_check_error(format!(
            "target schema epoch {new_epoch} is lower than running daemon epoch {old_epoch}"
        )));
    }

    // Prepare record: only now is anything written.
    fs::create_dir_all(&ctx.state_dir).map_err(|error| {
        validation(format!(
            "cannot create state directory `{}`: {error}",
            ctx.state_dir.display()
        ))
    })?;
    let _ = fs::set_permissions(&ctx.state_dir, fs::Permissions::from_mode(0o700));
    let upgrade_path = ctx.state_dir.join("upgrade.json");
    let handoff_path = ctx.state_dir.join("handoff.json");
    let previous_record = read_json_optional(&upgrade_path);
    let generations_prepare =
        upgrade_generations(previous_record.as_ref(), old_generation, &old_binary);
    let started_at = crate::daemon_cmd::now_iso();
    let prepare = json!({
        "generation": old_generation,
        "prev_binary": old_binary.display().to_string(),
        "new_binary": target.display().to_string(),
        "started_at": started_at,
        "drain_timeout_s": drain_timeout,
        "committed_at": Value::Null,
        "rolled_back": false,
        "generations": generations_prepare,
    });
    crate::daemon_cmd::write_json_atomic(&upgrade_path, &prepare, 0o600)?;
    let _ = crate::daemon_cmd::append_log_line(
        &ctx.state_dir,
        "upgrade_prepare",
        &format!(
            "from_pid={old_pid} generation={old_generation} to={}",
            target.display()
        ),
    );

    // Drain: wait for clean completion or checkpoint at the drain budget.
    let drain = upgrade_request(
        &ctx.socket,
        &json!({"op": "drain", "drain_timeout_s": drain_timeout}),
        Duration::from_secs(drain_timeout.saturating_add(15)),
    )?;
    let drained = drain
        .get("drained")
        .and_then(Value::as_str)
        .unwrap_or("clean")
        .to_string();
    let handoff_jobs = drain
        .get("jobs")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let adopted_ids: Vec<String> = handoff_jobs
        .iter()
        .filter_map(|job| job.get("job_id").and_then(Value::as_str))
        .map(str::to_string)
        .collect();
    let journal_flush_seq = drain
        .get("journal_flush_seq")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let _ = crate::daemon_cmd::append_log_line(
        &ctx.state_dir,
        "upgrade_drain",
        &format!(
            "result={drained} jobs={} journal_flush_seq={journal_flush_seq}",
            adopted_ids.join(",")
        ),
    );

    // Hand off: write handoff.json, ask the old daemon to exit, spawn the new binary --adopt.
    let handoff = json!({
        "generation": old_generation,
        "from_pid": old_pid,
        "to_binary": target.display().to_string(),
        "started_at": crate::daemon_cmd::now_iso(),
        "jobs": handoff_jobs,
        "journal_flush_seq": journal_flush_seq,
    });
    crate::daemon_cmd::write_json_atomic(&handoff_path, &handoff, 0o600)?;
    let _ = crate::daemon_cmd::append_log_line(
        &ctx.state_dir,
        "upgrade_handoff",
        &format!(
            "from_pid={old_pid} generation={old_generation} jobs={} to={}",
            adopted_ids.join(","),
            target.display()
        ),
    );
    let _ = upgrade_request(
        &ctx.socket,
        &json!({"op": "handoff_exit"}),
        Duration::from_secs(2),
    );
    if !wait_lock_and_socket_clear(&ctx, Duration::from_secs(5)) {
        return Err(validation(format!(
            "old daemon pid {old_pid} did not release the lock and socket within 5 s"
        )));
    }

    let mut child = match spawn_upgrade_daemon(&target, &ctx) {
        Ok(child) => child,
        Err(error) => {
            return rollback_upgrade(
                &ctx,
                None,
                old_pid,
                &old_binary,
                old_generation,
                &drained,
                &adopted_ids,
                &upgrade_path,
                &handoff_path,
                started,
                options.json,
                error.to_payload().message.as_str(),
            );
        }
    };
    let to_pid = child.id();
    if let Err(reason) = verify_new_daemon(
        &mut child,
        to_pid,
        &ctx,
        &target,
        old_epoch,
        old_version.as_deref(),
    ) {
        return rollback_upgrade(
            &ctx,
            Some(child),
            old_pid,
            &old_binary,
            old_generation,
            &drained,
            &adopted_ids,
            &upgrade_path,
            &handoff_path,
            started,
            options.json,
            &reason,
        );
    }

    // Commit: generation n+1, keep the two latest generation records, remove handoff.json.
    let new_generation = old_generation.saturating_add(1);
    let mut committed = prepare.clone();
    if let Some(object) = committed.as_object_mut() {
        object.insert("generation".to_string(), json!(new_generation));
        object.insert(
            "committed_at".to_string(),
            Value::String(crate::daemon_cmd::now_iso()),
        );
        object.insert("rolled_back".to_string(), Value::Bool(false));
        let mut generations = upgrade_generations(Some(&prepare), old_generation, &old_binary);
        if !generations
            .iter()
            .any(|item| item.get("generation").and_then(Value::as_u64) == Some(new_generation))
        {
            generations.push(json!({
                "generation": new_generation,
                "binary": target.display().to_string(),
            }));
        }
        generations.sort_by_key(|item| item.get("generation").and_then(Value::as_u64).unwrap_or(0));
        if generations.len() > 2 {
            let start = generations.len() - 2;
            generations.drain(..start);
        }
        object.insert("generations".to_string(), Value::Array(generations));
    }
    crate::daemon_cmd::write_json_atomic(&upgrade_path, &committed, 0o600)?;
    let _ = fs::remove_file(&handoff_path);
    let _ = crate::daemon_cmd::append_log_line(
        &ctx.state_dir,
        "upgrade_commit",
        &format!(
            "from_pid={old_pid} to_pid={to_pid} generation={new_generation} drained={drained} adopted={}",
            adopted_ids.join(",")
        ),
    );
    let duration_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    let result = json!({
        "ok": true,
        "scope": ctx.scope.name(),
        "unit": ctx.unit_path.as_ref().map(|path| path.display().to_string()),
        "from_pid": old_pid,
        "to_pid": to_pid,
        "generation": new_generation,
        "drained": drained,
        "adopted": adopted_ids,
        "rolled_back": false,
        "duration_ms": duration_ms,
    });
    if options.json {
        let mut text = serde_json::to_string(&result)
            .map_err(|error| validation(format!("cannot encode upgrade result: {error}")))?;
        text.push('\n');
        Ok(text)
    } else {
        Ok(format!(
            "upgraded pid {old_pid} -> {to_pid} generation={new_generation} drained={drained} adopted={} duration={duration_ms}ms\n",
            adopted_ids.len()
        ))
    }
}

/// Whether a planned `Run` step only reads manager state (a status query stays un-elevated).
fn is_read_command(step: &PlanStep) -> bool {
    let Some(command) = &step.command else {
        return false;
    };
    match command.program.as_str() {
        "launchctl" => command.args.first().map(String::as_str) == Some("print"),
        "systemctl" => command
            .args
            .iter()
            .any(|arg| arg == "status" || arg == "show"),
        "rc-service" => command.args.last().map(String::as_str) == Some("status"),
        _ => false,
    }
}

/// Run one elevated plan step through the existing elevated path (allowlist, consent, exec).
fn execute_elevated(step: &PlanStep) -> Result<(), CodexError> {
    use codex_elevated::{ElevatedOp, ElevatedServer};
    let op = match step.action {
        StepAction::Write => {
            let path = step
                .path
                .clone()
                .ok_or_else(|| validation("elevated write without a path"))?;
            let content = step.content.clone().unwrap_or_default();
            ElevatedOp::WriteFile { path, content }
        }
        StepAction::Remove => {
            let path = step
                .path
                .clone()
                .ok_or_else(|| validation("elevated remove without a path"))?;
            ElevatedOp::Custom {
                command: "rm".to_string(),
                args: vec!["-f".to_string(), path.display().to_string()],
            }
        }
        StepAction::Run => {
            let command = step
                .command
                .clone()
                .ok_or_else(|| validation("elevated run without a command"))?;
            match command.program.as_str() {
                "launchctl" => ElevatedOp::Launchctl {
                    args: command.args.clone(),
                },
                "systemctl" => ElevatedOp::Systemctl {
                    args: command.args.clone(),
                },
                other => ElevatedOp::Custom {
                    command: other.to_string(),
                    args: command.args.clone(),
                },
            }
        }
        StepAction::Read => return Ok(()),
    };
    let config = codex_elevated::load_config().map_err(|error| {
        coded(
            ErrorCode::NeedsElevation,
            format!("elevated config unavailable: {error}"),
        )
    })?;
    let server = ElevatedServer::new(config);
    crate::block_on(async move { server.execute(op).await })
        .map(|_result| ())
        .map_err(|error| {
            coded(
                ErrorCode::GrantDenied,
                format!("elevated step refused: {error}"),
            )
        })
}

/// The installing user and its primary group for a system-scope unit: `$SUDO_USER` when the
/// installer ran under sudo, else the effective user; `root` is refused (the daemon never runs
/// as a root resident — the unit carries this user's `UserName`/`User=`).
fn installing_identity(home: &Path) -> Result<(String, String), CodexError> {
    let name = env_nonempty("SUDO_USER")
        .or_else(|| effective_user(home))
        .filter(|candidate| !candidate.is_empty() && candidate != "root")
        .ok_or_else(|| {
            coded(
                ErrorCode::Validation,
                "cannot determine the installing user for the system scope: set SUDO_USER or run as a regular user (the system-scope daemon runs as that user, not root)",
            )
        })?;
    let group = match passwd_entry(&name).map(|(_, gid)| gid) {
        Some(gid) => group_name(gid).unwrap_or_else(|| gid.to_string()),
        None => id_gn(&name).ok_or_else(|| {
            validation(format!(
                "cannot determine the primary group of `{name}` for the system scope"
            ))
        })?,
    };
    Ok((name, group))
}

/// The effective user: the owner of `$HOME` via `/etc/passwd`, else `$USER`/`$LOGNAME`, else
/// `id -un` (macOS keeps accounts in the directory service, not in `/etc/passwd`).
fn effective_user(home: &Path) -> Option<String> {
    if let Some(uid) = env_nonempty("UID").and_then(|value| value.parse::<u32>().ok())
        && let Some((name, _)) = passwd_by_uid(uid)
    {
        return Some(name);
    }
    if let Ok(metadata) = fs::metadata(home)
        && let Some((name, _)) = passwd_by_uid(metadata.uid())
    {
        return Some(name);
    }
    env_nonempty("USER")
        .or_else(|| env_nonempty("LOGNAME"))
        .or_else(id_un)
}

fn id_un() -> Option<String> {
    let output = std::process::Command::new("id").arg("-un").output().ok()?;
    if !output.status.success() {
        return None;
    }
    let name = String::from_utf8_lossy(&output.stdout).trim().to_string();
    (!name.is_empty()).then_some(name)
}

fn id_gn(user: &str) -> Option<String> {
    let output = std::process::Command::new("id")
        .args(["-gn", user])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let name = String::from_utf8_lossy(&output.stdout).trim().to_string();
    (!name.is_empty()).then_some(name)
}

/// `(uid, gid)` of a user from `/etc/passwd`.
fn passwd_entry(name: &str) -> Option<(u32, u32)> {
    let text = fs::read_to_string("/etc/passwd").ok()?;
    for line in text.lines() {
        let mut fields = line.split(':');
        let user = fields.next()?;
        if user != name {
            continue;
        }
        let _password = fields.next()?;
        let uid = fields.next()?.parse::<u32>().ok()?;
        let gid = fields.next()?.parse::<u32>().ok()?;
        return Some((uid, gid));
    }
    None
}

fn passwd_by_uid(uid: u32) -> Option<(String, u32)> {
    let text = fs::read_to_string("/etc/passwd").ok()?;
    for line in text.lines() {
        let fields: Vec<&str> = line.split(':').collect();
        if fields.len() >= 4 && fields[2].parse::<u32>().ok() == Some(uid) {
            return Some((fields[0].to_string(), fields[3].parse::<u32>().ok()?));
        }
    }
    None
}

fn group_name(gid: u32) -> Option<String> {
    let text = fs::read_to_string("/etc/group").ok()?;
    for line in text.lines() {
        let fields: Vec<&str> = line.split(':').collect();
        if fields.len() >= 3 && fields[2].parse::<u32>().ok() == Some(gid) {
            return Some(fields[0].to_string());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn launchctl_print_sample_parses_pid_and_running() {
        let sample = "gui/501/dev.codex.engine.daemon = {\n\
                      \tactive count = 1\n\
                      \tpath = /Users/me/bin/codex\n\
                      \tstate = running\n\
                      \tpid = 4242\n\
                      }\n";
        let (running, pid) = parse_launchctl_print(sample);
        assert!(running);
        assert_eq!(pid, Some(4242));
        let (running, pid) = parse_launchctl_print("\tstate = waiting\n");
        assert!(!running);
        assert_eq!(pid, None);
    }

    #[test]
    fn systemctl_show_sample_parses_pid_and_loaded() {
        let sample = "LoadState=loaded\nActiveState=active\nSubState=running\nMainPID=1234\n";
        let (loaded, running, pid) = parse_systemctl_show(sample);
        assert!(loaded);
        assert!(running);
        assert_eq!(pid, Some(1234));
        let sample = "LoadState=loaded\nActiveState=inactive\nMainPID=0\n";
        let (loaded, running, pid) = parse_systemctl_show(sample);
        assert!(loaded);
        assert!(!running);
        assert_eq!(pid, None);
        let sample = "MainPID=77\n";
        let (loaded, running, pid) = parse_systemctl_show(sample);
        assert!(loaded);
        assert!(running);
        assert_eq!(pid, Some(77));
    }
}
