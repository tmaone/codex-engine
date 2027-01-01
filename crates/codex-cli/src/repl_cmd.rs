//! The pythonic root invocation and the REPL (T202 / ORD-198; 2-R101 §8.3, §9.4).
//!
//! Forms: bare `codex` (a TTY → the REPL), `codex <file> [args…]`, `codex -` (the program on
//! stdin), `codex -e/--eval '<expr>'`, `codex --check [file]`. Options: `-q/--quiet`,
//! `-V/--version`, `-h/--help`, `--no-startup`, `--workspace <dir>`, `--prompt <str>`,
//! `--no-color`, `--json`, `--inspect` (stay interactive after a script; `-i` its hidden
//! spelling — Python's `-i` is not the workspace front's `i`).
//!
//! Environment: `CODEX_PATH` (the script search path), `CODEX_STARTUP` (the startup file),
//! `CODEX_HISTORY` (the history file), `CODEX_COLOR` (auto|always|never), `CODEX_HOME` (the
//! codex home: the history file lands there when `CODEX_HISTORY` is unset).
//!
//! The startup file is `~/.config/codex/init.codex` (preferred) or `~/.config/codex/startup.codex`
//! (fallback) — one of the two, init first — evaluated silently before the REPL; `--no-startup`
//! skips it; a broken startup file is a typed error, never a panic.
//!
//! The REPL commands are `:help`, `:type <expr>`, `:load <file>`, `:quit` (with the language
//! aliases `help`, `exit`, `quit`). Exit codes: 0 ok, 1 the program failed, 2 usage, 130 SIGINT
//! (the default disposition: the process dies by SIGINT, 128+2).

use std::cell::RefCell;
use std::io::{BufRead, IsTerminal, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::rc::Rc;

use codex_proto::{CodexError, ErrorCode, ErrorPayload};

use crate::run;

/// The default prompt: the REPL prints it verbatim before each line.
pub(crate) const DEFAULT_PROMPT: &str = "codex> ";

/// The history file keeps at most this many lines (the oldest are dropped).
const HISTORY_CAP: usize = 1000;

/// The REPL options, shared by the bare invocation and the `eval` surface.
#[derive(Debug, Clone, Default)]
pub(crate) struct ReplOptions {
    /// `--prompt <str>`: the prompt symbol; `--prompt ''` empties it.
    pub prompt: Option<String>,
    /// `--no-startup`: do not read the startup file.
    pub no_startup: bool,
    /// `-q`/`--quiet`: no banner.
    pub quiet: bool,
    /// `--json`: values printed as JSON (kept on the surface).
    pub json: bool,
    /// `--workspace <dir>`: enter this directory before evaluating.
    pub workspace: Option<String>,
}

fn coded(code: ErrorCode, message: impl Into<String>) -> CodexError {
    CodexError::Coded(ErrorPayload::new(code, message))
}

fn usage(message: impl Into<String>) -> CodexError {
    coded(ErrorCode::Validation, message)
}

fn env_nonempty(name: &str) -> Option<String> {
    std::env::var_os(name)
        .and_then(|value| value.into_string().ok())
        .filter(|value| !value.is_empty())
}

/// The codex home: `CODEX_HOME`, else the state root (`CODEX_STATE_DIR` → `XDG_STATE_HOME/codex`
/// → `~/.local/state/codex`). The history file lives here unless `CODEX_HISTORY` names one.
fn home_root() -> PathBuf {
    if let Some(home) = env_nonempty("CODEX_HOME") {
        return PathBuf::from(home);
    }
    if let Some(dir) = env_nonempty("CODEX_STATE_DIR") {
        return PathBuf::from(dir);
    }
    if let Some(xdg) = env_nonempty("XDG_STATE_HOME") {
        return PathBuf::from(xdg).join("codex");
    }
    env_nonempty("HOME")
        .map(|home| PathBuf::from(home).join(".local/state/codex"))
        .unwrap_or_else(|| PathBuf::from(".codex"))
}

/// The history file: `CODEX_HISTORY`, else `<home root>/history.codex`.
pub(crate) fn history_path() -> PathBuf {
    if let Some(explicit) = env_nonempty("CODEX_HISTORY") {
        return PathBuf::from(explicit);
    }
    home_root().join("history.codex")
}

/// The startup file (2-R101 §8.3, §9.4): `--no-startup` → none; `CODEX_STARTUP` → that file
/// (missing is a typed error — it was asked for by name); else `~/.config/codex/init.codex`,
/// else `~/.config/codex/startup.codex` — one of the two, init first, a missing candidate is
/// simply none.
pub(crate) fn startup_path(no_startup: bool) -> Result<Option<PathBuf>, CodexError> {
    if no_startup {
        return Ok(None);
    }
    if let Some(explicit) = env_nonempty("CODEX_STARTUP") {
        let path = PathBuf::from(explicit);
        if !path.is_file() {
            return Err(coded(
                ErrorCode::NotFound,
                format!(
                    "CODEX_STARTUP names `{}`, which is not a file",
                    path.display()
                ),
            ));
        }
        return Ok(Some(path));
    }
    let root = codex_client::state::config_root().unwrap_or_else(|| PathBuf::from(".config/codex"));
    for name in ["init.codex", "startup.codex"] {
        let candidate = root.join(name);
        if candidate.is_file() {
            return Ok(Some(candidate));
        }
    }
    Ok(None)
}

/// Resolve a program path: as given when it exists, else the first `CODEX_PATH` entry holding it
/// (the `CODEX_PATH` search path, `:`-separated).
pub(crate) fn resolve_program(name: &str) -> Option<PathBuf> {
    let direct = PathBuf::from(name);
    if direct.is_file() {
        return Some(direct);
    }
    let search = env_nonempty("CODEX_PATH")?;
    for dir in search.split(':').filter(|dir| !dir.is_empty()) {
        let candidate = Path::new(dir).join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

/// The prompt for the options: `--prompt <str>` verbatim (one trailing space when it does not end
/// in one), `--prompt ''` nothing, the default `codex> `.
fn prompt_text(opts: &ReplOptions) -> String {
    match &opts.prompt {
        None => DEFAULT_PROMPT.to_string(),
        Some(text) if text.is_empty() => String::new(),
        Some(text) if text.ends_with(' ') => text.clone(),
        Some(text) => format!("{text} "),
    }
}

/// The history file: lines read back at start, appended as they are entered, capped.
struct History {
    path: PathBuf,
    lines: Vec<String>,
}

impl History {
    fn load(path: PathBuf) -> Self {
        let lines = std::fs::read_to_string(&path)
            .map(|text| text.lines().map(str::to_string).collect())
            .unwrap_or_default();
        Self { path, lines }
    }

    /// Record one entered line (a repeat of the last line is not stored twice) and write the file.
    fn record(&mut self, line: &str) {
        if self.lines.last().map(String::as_str) != Some(line) {
            self.lines.push(line.to_string());
        }
        if self.lines.len() > HISTORY_CAP {
            let drop = self.lines.len() - HISTORY_CAP;
            self.lines.drain(..drop);
        }
        self.save();
    }

    fn save(&self) {
        if let Some(parent) = self.path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let mut text = String::new();
        for line in &self.lines {
            text.push_str(line);
            text.push('\n');
        }
        let _ = std::fs::write(&self.path, text);
    }
}

/// One REPL session: a long-lived evaluator context (bindings survive across lines), the plan
/// buffer, and the output mode.
pub(crate) struct Session {
    ctx: codex_lang::Ctx,
    plans: run::Plans,
    json: bool,
}

impl Session {
    pub(crate) fn new(args: &[String], json: bool, grant: bool) -> Result<Self, CodexError> {
        let plans: run::Plans = Rc::new(RefCell::new(Vec::new()));
        let ctx = run::session_ctx(args, false, grant, &plans)?;
        Ok(Self { ctx, plans, json })
    }

    /// Evaluate one line (or a whole file, for `:load`); returns the stdout text.
    fn eval(&mut self, source: &str) -> Result<String, CodexError> {
        self.plans.borrow_mut().clear();
        run::eval_on(&mut self.ctx, source, self.json, &self.plans)
    }

    /// `:type <expr>` — evaluate the expression and report its type name.
    fn type_of(&mut self, expr: &str) -> Result<String, CodexError> {
        self.plans.borrow_mut().clear();
        let value = run::eval_value_on(&mut self.ctx, expr)?;
        Ok(format!("{}\n", value.type_name()))
    }
}

/// Read a program file, blanking a leading `#!` line (keeping its newline, so line numbers stay).
fn read_program(path: &Path) -> Result<String, CodexError> {
    let text = std::fs::read_to_string(path).map_err(|error| {
        coded(
            ErrorCode::NotFound,
            format!("cannot read `{}`: {error}", path.display()),
        )
    })?;
    Ok(if let Some(rest) = text.strip_prefix("#!") {
        match rest.find('\n') {
            Some(end) => format!("\n{}", &rest[end + 1..]),
            None => String::new(),
        }
    } else {
        text
    })
}

fn report(error: &CodexError) -> String {
    crate::render_cli_error(error)
}

/// The interactive loop. Writes the prompt, the values and the banner to stdout; errors to
/// stderr; the history file is read at start and appended on every entered line.
pub(crate) fn run_repl(opts: &ReplOptions, args: &[String]) -> Result<String, CodexError> {
    let session = Session::new(args, opts.json, false)?;
    run_repl_with(session, opts)
}

/// The loop on an existing session (`--inspect` keeps the session the program ran in).
fn run_repl_with(mut session: Session, opts: &ReplOptions) -> Result<String, CodexError> {
    // the startup program, silently, before the prompt (a broken one is a typed error)
    if let Some(path) = startup_path(opts.no_startup)? {
        let source = read_program(&path)?;
        session.eval(&source).map_err(|error| {
            let mut out = error;
            if let CodexError::Coded(payload) = &mut out {
                payload.message = format!(
                    "the startup file `{}` failed: {}",
                    path.display(),
                    payload.message
                );
            }
            out
        })?;
    }
    let mut history = History::load(history_path());
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    if !opts.quiet {
        let _ = writeln!(
            out,
            "codex {} — the REPL (:help for the commands, :quit to leave)",
            env!("CARGO_PKG_VERSION")
        );
    }
    let prompt = prompt_text(opts);
    let stdin = std::io::stdin();
    loop {
        if !prompt.is_empty() {
            let _ = write!(out, "{prompt}");
            let _ = out.flush();
        }
        let mut line = String::new();
        match stdin.lock().read_line(&mut line) {
            Ok(0) | Err(_) => break, // EOF (Ctrl-D): exit 0
            Ok(_) => {}
        }
        let entered = line.trim_end_matches(['\n', '\r']);
        let trimmed = entered.trim();
        if trimmed.is_empty() {
            continue;
        }
        history.record(entered);
        if let Some(rest) = trimmed.strip_prefix(':') {
            match repl_command(&mut session, rest, &mut out) {
                CommandOutcome::Quit => break,
                CommandOutcome::Continue => {}
            }
            continue;
        }
        match trimmed {
            "quit" | "exit" => break,
            "help" => {
                let _ = out.write_all(crate::help::repl_help().as_bytes());
                let _ = out.flush();
            }
            source => {
                let _ = out.flush();
                match session.eval(source) {
                    Ok(text) => {
                        let _ = out.write_all(text.as_bytes());
                        let _ = out.flush();
                    }
                    Err(error) => {
                        let _ = std::io::stderr().write_all(report(&error).as_bytes());
                    }
                }
            }
        }
    }
    Ok(String::new())
}

enum CommandOutcome {
    Continue,
    Quit,
}

/// One `:command` line. `:help`, `:type <expr>`, `:load <file>`, `:quit`; an unknown command is a
/// one-line error on stderr and the loop continues.
fn repl_command(session: &mut Session, rest: &str, out: &mut impl Write) -> CommandOutcome {
    let rest = rest.trim();
    let (name, argument) = match rest.find(char::is_whitespace) {
        Some(index) => (&rest[..index], rest[index..].trim()),
        None => (rest, ""),
    };
    match name {
        "help" | "h" | "?" => {
            let _ = out.write_all(crate::help::repl_help().as_bytes());
            let _ = out.flush();
            CommandOutcome::Continue
        }
        "quit" | "q" | "exit" => CommandOutcome::Quit,
        "type" | "t" => {
            if argument.is_empty() {
                let _ = std::io::stderr().write_all(b"usage: :type <expr>\n");
                return CommandOutcome::Continue;
            }
            match session.type_of(argument) {
                Ok(text) => {
                    let _ = out.write_all(text.as_bytes());
                    let _ = out.flush();
                }
                Err(error) => {
                    let _ = std::io::stderr().write_all(report(&error).as_bytes());
                }
            }
            CommandOutcome::Continue
        }
        "load" | "l" => {
            if argument.is_empty() {
                let _ = std::io::stderr().write_all(b"usage: :load <file>\n");
                return CommandOutcome::Continue;
            }
            match resolve_program(argument) {
                None => {
                    let _ = std::io::stderr().write_all(
                        format!(":load: `{argument}` is not a file (and not on CODEX_PATH)\n")
                            .as_bytes(),
                    );
                }
                Some(path) => match read_program(&path) {
                    Err(error) => {
                        let _ = std::io::stderr().write_all(report(&error).as_bytes());
                    }
                    Ok(source) => match session.eval(&source) {
                        Ok(text) => {
                            let _ = out.write_all(text.as_bytes());
                            let _ = out.flush();
                        }
                        Err(error) => {
                            let _ = std::io::stderr().write_all(report(&error).as_bytes());
                        }
                    },
                },
            }
            CommandOutcome::Continue
        }
        other => {
            let _ = std::io::stderr()
                .write_all(format!("unknown REPL command `:{other}` — try `:help`\n").as_bytes());
            CommandOutcome::Continue
        }
    }
}

/// The root invocation parsed from the argv (the forms clap's subcommand tree does not own).
#[derive(Debug, Default, Clone)]
pub(crate) struct RootInvocation {
    pub expr: Option<String>,
    pub file: Option<String>,
    pub stdin: bool,
    pub args: Vec<String>,
    pub check: bool,
    pub inspect: bool,
    pub quiet: bool,
    pub json: bool,
    pub no_startup: bool,
    pub no_color: bool,
    pub prompt: Option<String>,
    pub workspace: Option<String>,
    pub help: bool,
    pub version: bool,
}

/// Parse the root invocation. Any flag clap does not know is a usage error (exit 2).
pub(crate) fn parse_root(raw: &[String]) -> Result<RootInvocation, CodexError> {
    let mut inv = RootInvocation::default();
    let mut positional: Vec<String> = Vec::new();
    let mut index = 0;
    while index < raw.len() {
        let arg = raw[index].as_str();
        let (flag, inline) = match arg.split_once('=') {
            Some((flag, value)) if flag.starts_with('-') => (flag, Some(value.to_string())),
            _ => (arg, None),
        };
        let mut take_value = |name: &str| -> Result<String, CodexError> {
            match inline.clone() {
                Some(value) => Ok(value),
                None => {
                    index += 1;
                    raw.get(index)
                        .cloned()
                        .ok_or_else(|| usage(format!("option `{name}` needs a value")))
                }
            }
        };
        match flag {
            "-e" | "--eval" => inv.expr = Some(take_value(flag)?),
            "--check" => inv.check = true,
            "-q" | "--quiet" => inv.quiet = true,
            "--no-startup" => inv.no_startup = true,
            "--no-color" => inv.no_color = true,
            "--json" => inv.json = true,
            "--inspect" | "-i" => inv.inspect = true,
            "--prompt" => inv.prompt = Some(take_value(flag)?),
            "--workspace" => inv.workspace = Some(take_value(flag)?),
            "--" => {
                inv.args.extend(raw[index + 1..].iter().cloned());
                break;
            }
            "-" => inv.stdin = true,
            "-h" | "--help" => inv.help = true,
            "-V" | "--version" => inv.version = true,
            other if other.starts_with('-') && other.len() > 1 => {
                return Err(usage(format!(
                    "unknown option `{other}` for `codex` (try `codex --help`)"
                )));
            }
            _ => positional.push(arg.to_string()),
        }
        index += 1;
    }
    if let Some(first) = positional.first() {
        inv.file = Some(first.clone());
        inv.args.extend(positional[1..].iter().cloned());
    }
    if inv.file.is_some() && inv.stdin {
        return Err(usage("give either a file or `-` (stdin), not both"));
    }
    if inv.expr.is_some() && (inv.file.is_some() || inv.stdin) {
        return Err(usage(
            "`-e/--eval` takes the expression; give it or a file, not both",
        ));
    }
    if inv.inspect && inv.file.is_none() && inv.expr.is_none() && !inv.stdin {
        return Err(usage(
            "`--inspect` stays interactive after a program: give a file, `-e` or `-`",
        ));
    }
    Ok(inv)
}

/// Print a rendered error on stderr and return the exit code for it.
fn fail(code: u8, error: &CodexError) -> ExitCode {
    let mut stderr = std::io::stderr().lock();
    let _ = stderr.write_all(report(error).as_bytes());
    ExitCode::from(code)
}

fn usage_fail(error: &CodexError) -> ExitCode {
    let mut stderr = std::io::stderr().lock();
    let payload = error.to_payload();
    let _ = writeln!(stderr, "codex: {}", payload.message);
    let _ = writeln!(
        stderr,
        "  usage: codex [options] [file | -e <expr> | -] [-- args…]"
    );
    ExitCode::from(2)
}

fn emit(result: Result<String, CodexError>) -> ExitCode {
    crate::finish(result)
}

/// `codex [options] [file | -e <expr> | -] [-- args…]` — the pythonic root invocation.
pub(crate) fn run_root(raw: &[String]) -> ExitCode {
    let inv = match parse_root(raw) {
        Ok(inv) => inv,
        Err(error) => return usage_fail(&error),
    };
    let color = if inv.no_color {
        crate::help::ColorMode::Never
    } else {
        crate::help::ColorMode::Auto
    };
    let on = crate::help::color_enabled(color);
    if inv.help {
        print!("{}", crate::help::render_root(on));
        return ExitCode::SUCCESS;
    }
    if inv.version {
        println!("codex {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    if let Some(dir) = &inv.workspace
        && let Err(error) = std::env::set_current_dir(dir)
    {
        return usage_fail(&usage(format!(
            "`--workspace {dir}`: cannot enter the directory: {error}"
        )));
    }
    let opts = ReplOptions {
        prompt: inv.prompt.clone(),
        no_startup: inv.no_startup,
        quiet: inv.quiet,
        json: inv.json,
        workspace: inv.workspace.clone(),
    };

    // `--check [file]`: parse/compile only — 0 when it parses, 1 on a syntax error
    if inv.check {
        let (label, source) = match (&inv.expr, &inv.file, inv.stdin) {
            (Some(expr), _, _) => ("<eval>".to_string(), expr.clone()),
            (_, Some(file), _) => match resolve_program(file) {
                Some(path) => match read_program(&path) {
                    Ok(source) => (file.clone(), source),
                    Err(error) => return fail(1, &error),
                },
                None => {
                    return usage_fail(&usage(format!("`{file}` is not a file")));
                }
            },
            (_, _, true) => ("<stdin>".to_string(), read_stdin().unwrap_or_default()),
            _ => {
                if std::io::stdin().is_terminal() {
                    return usage_fail(&usage(
                        "`--check` needs a file, `-e <expr>` or a program on stdin",
                    ));
                }
                ("<stdin>".to_string(), read_stdin().unwrap_or_default())
            }
        };
        return match codex_lang::parse(&source) {
            Ok(_) => ExitCode::SUCCESS,
            Err(error) => {
                let _ = label;
                fail(1, &error)
            }
        };
    }

    // one evaluand: `-e <expr>`, a file, or `-` (stdin)
    if inv.expr.is_some() || inv.stdin || inv.file.is_some() {
        let mut script: Option<PathBuf> = None;
        let source = match (&inv.expr, &inv.file, inv.stdin) {
            (Some(expr), _, _) => expr.clone(),
            (_, Some(file), _) => {
                let Some(path) = resolve_program(file) else {
                    return usage_fail(&usage(format!("`{file}` is not a file")));
                };
                let shebang = std::fs::read_to_string(&path)
                    .map(|text| text.starts_with("#!"))
                    .unwrap_or(false);
                if shebang || file.ends_with(".codex") {
                    script = Some(path.clone());
                }
                match read_program(&path) {
                    Ok(source) => source,
                    Err(error) => return fail(1, &error),
                }
            }
            _ => match read_stdin() {
                Ok(source) => source,
                Err(error) => return fail(1, &error),
            },
        };
        // `--inspect`: the program runs in the session, then the REPL keeps that session
        if inv.inspect {
            return inspect_session(&opts, &inv.args, &source);
        }
        let result = match &script {
            Some(path) => run::run_script_grant(
                &path.display().to_string(),
                &inv.args,
                inv.json,
                false,
                false,
            ),
            None => run::evaluate_source_grant(&source, &inv.args, inv.json, false, false),
        };
        return emit(result);
    }
    // no evaluand: the bare invocation (the REPL on a TTY, the root help on a pipe)
    crate::eval_cmd::bare_default_with(&opts)
}

/// `--inspect`: evaluate the program in one session, print its result, then keep that session
/// interactive (Python's `-i`, renamed per 2-R101 §9.4). A pipe instead of a TTY exits with the
/// program's own code.
fn inspect_session(opts: &ReplOptions, args: &[String], source: &str) -> ExitCode {
    let mut session = match Session::new(args, opts.json, false) {
        Ok(session) => session,
        Err(error) => return fail(1, &error),
    };
    let program_ok = match session.eval(source) {
        Ok(text) => {
            let mut stdout = std::io::stdout().lock();
            let _ = stdout.write_all(text.as_bytes());
            let _ = stdout.flush();
            true
        }
        Err(error) => {
            let mut stderr = std::io::stderr().lock();
            let _ = stderr.write_all(report(&error).as_bytes());
            false
        }
    };
    if !(std::io::stdin().is_terminal() && std::io::stdout().is_terminal()) {
        return ExitCode::from(u8::from(!program_ok));
    }
    let code = match run_repl_with(session, opts) {
        Ok(_) => ExitCode::SUCCESS,
        Err(error) => fail(1, &error),
    };
    if !program_ok {
        return ExitCode::from(1);
    }
    code
}

fn read_stdin() -> Result<String, CodexError> {
    let mut source = String::new();
    std::io::stdin()
        .read_to_string(&mut source)
        .map_err(|error| usage(format!("cannot read the program from stdin: {error}")))?;
    Ok(source)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(items: &[&str]) -> Vec<String> {
        items.iter().map(|item| (*item).to_string()).collect()
    }

    #[test]
    fn parse_root_reads_the_pythonic_forms() {
        let inv = parse_root(&args(&["-e", "1 + 1"])).expect("eval");
        assert_eq!(inv.expr.as_deref(), Some("1 + 1"));
        let inv = parse_root(&args(&["--eval=2"])).expect("eval=");
        assert_eq!(inv.expr.as_deref(), Some("2"));
        let inv = parse_root(&args(&["prog.codex", "--", "a", "b"])).expect("file args");
        assert_eq!(inv.file.as_deref(), Some("prog.codex"));
        assert_eq!(inv.args, args(&["a", "b"]));
        let inv = parse_root(&args(&["-"])).expect("stdin");
        assert!(inv.stdin);
        let inv = parse_root(&args(&["--check", "prog.codex"])).expect("check");
        assert!(inv.check);
        assert_eq!(inv.file.as_deref(), Some("prog.codex"));
        let inv = parse_root(&args(&["prog.codex", "--inspect", "-q"])).expect("inspect");
        assert!(inv.inspect && inv.quiet);
        let inv = parse_root(&args(&["-i", "prog.codex"])).expect("-i alias");
        assert!(inv.inspect);
        let inv = parse_root(&args(&["--prompt", ">>>", "--workspace", "/tmp"])).expect("opts");
        assert_eq!(inv.prompt.as_deref(), Some(">>>"));
        assert_eq!(inv.workspace.as_deref(), Some("/tmp"));
        let inv = parse_root(&args(&["--prompt", ""])).expect("empty prompt");
        assert_eq!(inv.prompt.as_deref(), Some(""));
    }

    #[test]
    fn parse_root_rejects_bad_usage() {
        assert!(parse_root(&args(&["--nope"])).is_err());
        assert!(parse_root(&args(&["-e"])).is_err());
        assert!(parse_root(&args(&["-e", "1", "prog.codex"])).is_err());
        assert!(parse_root(&args(&["-", "prog.codex"])).is_err());
        assert!(parse_root(&args(&["--inspect"])).is_err());
    }

    #[test]
    fn prompt_text_follows_the_flag() {
        let opts = ReplOptions::default();
        assert_eq!(prompt_text(&opts), "codex> ");
        let opts = ReplOptions {
            prompt: Some(">>>".to_string()),
            ..ReplOptions::default()
        };
        assert_eq!(prompt_text(&opts), ">>> ");
        let opts = ReplOptions {
            prompt: Some("".to_string()),
            ..ReplOptions::default()
        };
        assert_eq!(prompt_text(&opts), "");
        let opts = ReplOptions {
            prompt: Some("codex> ".to_string()),
            ..ReplOptions::default()
        };
        assert_eq!(prompt_text(&opts), "codex> ");
    }
}
