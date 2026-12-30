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
//! `dev.codex.engine.agent.plist`, `codex.service`, `/etc/init.d/codex` (+ `/etc/conf.d/codex`).
//! The binary path is `current_exe()`, falling back to argv[0] then `codex`. State lives under
//! `CODEX_STATE_DIR` / `$XDG_STATE_HOME/codex` / the platform default; the runtime socket is
//! `$XDG_RUNTIME_DIR/codex/daemon.sock` on Linux and `~/Library/Runtime/codex/daemon.sock` on
//! macOS (never `$TMPDIR`), shortened to `/tmp/codex-<uid>/daemon.sock` only if it would exceed
//! the `sun_path` limit. T138 implements the daemon side of `CODEX_SOCKET` and `CODEX_STATE_DIR`.

use std::env;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;

use codex_proto::{CodexError, ErrorCode, ErrorPayload};
use codex_write::StateDir;
use serde_json::{Map, Value, json};

use crate::cli::{ServiceCommand, ServiceManagerArg, ServiceOptions};

/// Unit label / filename stems and paths (§18.2, §18.3).
const LAUNCHD_LABEL: &str = "dev.codex.engine.agent";
const SYSTEMD_UNIT: &str = "codex.service";
const SYSTEMD_NAME: &str = "codex";
const OPENRC_NAME: &str = "codex";
const LIVE_ENV: &str = "CODEX_SERVICE_LIVE";

/// The launchd plist template, shipped by the binary (valid XML plist; placeholders are
/// replaced and XML-escaped when rendered).
const LAUNCHD_PLIST: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>dev.codex.engine.agent</string>
    <key>ProgramArguments</key>
    <array>
        <string>{{BIN}}</string>
        <string>daemon</string>
        <string>run</string>
    </array>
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
ExecStart={{BIN}} daemon run
Restart=on-failure
RestartSec=2
Environment=CODEX_STATE_DIR={{STATE_DIR}}
Environment=CODEX_SOCKET={{SOCKET}}

[Install]
WantedBy=default.target
"#;

/// The OpenRC init script template (print-only in M7.0; system service).
const OPENRC_SCRIPT: &str = r#"#!/sbin/openrc-run
# Codex Engine daemon (OpenRC), shipped by `codex service unit --print --manager openrc`
name="codex"
description="Codex Engine daemon"
command="{{BIN}}"
command_args="daemon run"
command_background="yes"
pidfile="/run/codex.pid"
output_log="{{STATE_DIR}}/logs/daemon.out"
error_log="{{STATE_DIR}}/logs/daemon.err"
export CODEX_STATE_DIR="{{STATE_DIR}}"
export CODEX_SOCKET="{{SOCKET}}"

depend() {
    need net
    after firewall
}
"#;

/// The OpenRC `/etc/conf.d/codex` companion file (print-only in M7.0).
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
    uid: String,
    state_dir: PathBuf,
    socket: PathBuf,
    unit_name: String,
    unit_path: Option<PathBuf>,
}

impl ServiceContext {
    fn new(manager: ManagerKind, scope: Scope) -> Self {
        let home = home_dir();
        let binary = resolve_binary();
        let uid = current_uid(&home);
        let state_dir = resolve_state_dir(scope, &home);
        let socket = resolve_socket(scope, &home, &state_dir, &uid);
        let unit_name = unit_name_for(manager).to_string();
        let unit_path = unit_path_for(manager, scope, &home);
        Self {
            manager,
            scope,
            binary,
            uid,
            state_dir,
            socket,
            unit_name,
            unit_path,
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
        }
    }

    fn remove(path: PathBuf) -> Self {
        Self {
            action: StepAction::Remove,
            path: Some(path),
            mode: None,
            command: None,
            content: None,
        }
    }

    fn read(path: PathBuf) -> Self {
        Self {
            action: StepAction::Read,
            path: Some(path),
            mode: None,
            command: None,
            content: None,
        }
    }

    fn run(program: &str, args: &[&str]) -> Self {
        Self {
            action: StepAction::Run,
            path: None,
            mode: None,
            command: Some(CommandSpec::new(program, args)),
            content: None,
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
        ServiceCommand::Upgrade { options } => (ServiceOp::Upgrade, options),
    };
    run(op, &options)
}

fn run(op: ServiceOp, options: &ServiceOptions) -> Result<String, CodexError> {
    if op == ServiceOp::Upgrade {
        return Err(coded(
            ErrorCode::Validation,
            "codex service upgrade: not yet (T139)",
        ));
    }
    let manager = resolve_manager(options.manager.map(manager_from_arg));
    let scope = if options.system {
        Scope::System
    } else {
        Scope::User
    };
    let ctx = ServiceContext::new(manager, scope);

    if op == ServiceOp::Unit {
        return render_unit_output(&ctx, options.json);
    }

    let current = ctx
        .unit_path
        .as_ref()
        .and_then(|path| fs::read_to_string(path).ok());
    let steps = manager_for(manager).plan(op, &ctx, current.as_deref())?;

    // D3: system scope is print-only + refused until M6 elevation; status remains read-only.
    if scope == Scope::System && op != ServiceOp::Status {
        let plan = render_plan_text(op, &ctx, &steps, true);
        return Err(coded(
            ErrorCode::GrantDenied,
            format!(
                "--system requires elevation (codex-elevated is M6); system paths: {}; plan not executed:\n{plan}",
                system_paths_note(manager)
            ),
        ));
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
            "OpenRC installation is print-only in M7.0 (system service paths /etc/init.d/codex and /etc/conf.d/codex); use --print",
        ));
    }

    if matches!(op, ServiceOp::Install | ServiceOp::Load) {
        ensure_logs_dir(&ctx)?;
    }
    let live = env_nonempty(LIVE_ENV).as_deref() == Some("1");
    let mut runner = ProcessRunner { live };
    let mut notes = Vec::new();
    execute_steps(&steps, &ctx, &mut runner, &mut notes, live)?;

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

fn resolve_state_dir(scope: Scope, home: &Path) -> PathBuf {
    match scope {
        Scope::System => {
            if cfg!(target_os = "macos") {
                PathBuf::from("/Library/Application Support/codex")
            } else {
                PathBuf::from("/var/lib/codex")
            }
        }
        Scope::User => {
            let env_state = env_nonempty("CODEX_STATE_DIR");
            let xdg_state = env_nonempty("XDG_STATE_HOME");
            StateDir::resolve(env_state.as_deref(), xdg_state.as_deref(), Some(home))
                .unwrap_or_else(|| {
                    if cfg!(target_os = "macos") {
                        home.join("Library/Application Support/codex")
                    } else {
                        home.join(".local/state/codex")
                    }
                })
        }
    }
}

/// The runtime socket rule of §18.3: `$XDG_RUNTIME_DIR/codex/daemon.sock` on Linux and a
/// Library path on macOS (never `$TMPDIR`), kept under the `sun_path` limit.
fn resolve_socket(scope: Scope, home: &Path, state_dir: &Path, uid: &str) -> PathBuf {
    if scope == Scope::System {
        return PathBuf::from("/run/codex/daemon.sock");
    }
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

fn system_paths_note(_manager: ManagerKind) -> &'static str {
    "/Library/LaunchDaemons/dev.codex.engine.agent.plist, /etc/systemd/system/codex.service, /etc/init.d/codex (+ /etc/conf.d/codex)"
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
    let bin = ctx.binary.clone();
    match manager {
        ManagerKind::Launchd => LAUNCHD_PLIST
            .replace("{{BIN}}", &xml_escape(&bin))
            .replace("{{STATE_DIR}}", &xml_escape(&state))
            .replace("{{SOCKET}}", &xml_escape(&socket))
            .replace("{{OUT}}", &xml_escape(&format!("{state}/logs/daemon.out")))
            .replace("{{ERR}}", &xml_escape(&format!("{state}/logs/daemon.err"))),
        ManagerKind::Systemd => SYSTEMD_UNIT_TEMPLATE
            .replace("{{BIN}}", &systemd_quote(&bin))
            .replace("{{STATE_DIR}}", &state)
            .replace("{{SOCKET}}", &socket),
        ManagerKind::Openrc => OPENRC_SCRIPT
            .replace("{{BIN}}", &bin)
            .replace("{{STATE_DIR}}", &state)
            .replace("{{SOCKET}}", &socket),
        ManagerKind::None => String::new(),
    }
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
        match step.action {
            StepAction::Write => {
                if let Some(path) = &step.path {
                    let mode = step
                        .mode
                        .map(|bits| format!("{bits:04o}"))
                        .unwrap_or_else(|| "0600".to_string());
                    out.push_str(&format!("  write  {} ({mode})\n", path.display()));
                }
            }
            StepAction::Remove => {
                if let Some(path) = &step.path {
                    out.push_str(&format!("  remove {}\n", path.display()));
                }
            }
            StepAction::Read => {
                if let Some(path) = &step.path {
                    out.push_str(&format!("  read   {}\n", path.display()));
                }
            }
            StepAction::Run => {
                if let Some(command) = &step.command {
                    out.push_str(&format!("  run    {}\n", command.display()));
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
    if matches!(ctx.scope, Scope::System) {
        return Ok(());
    }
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
                write_unit_file(path, content, mode)?;
            }
            StepAction::Remove => {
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
            "manager: {}\nunit: {}\ninstalled: {installed}\nloaded: {loaded}\nrunning: {running}\npid: {}\nlive: {}\nuptime_s: {}\nversion: {}\nsocket: {}\nworkers: {}\nqueue_depth: {}\nlast_restart: {}\nreloads: {}\nsegment: {}\n",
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn launchctl_print_sample_parses_pid_and_running() {
        let sample = "gui/501/dev.codex.engine.agent = {\n\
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
