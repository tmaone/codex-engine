//! `codex run <script.codex> [args…]` (T115): parse + evaluate a script with the stdlib and the
//! T113 registry; `bin.<name>` external calls (argv only, never a shell); L1 line-stream pipelines;
//! cmd statements and boolean status chains; `<`, `>`, `>>` redirects; `--json`; `--dry-run`.
//!
//! Decisions are recorded in ORD-115 RESULT. In short: a leading `#!` shebang line is blanked
//! (newline kept, so spans keep their line numbers); `args` is a `List<Str>`; text output prints
//! `Null` as nothing, a `Str` verbatim (with a newline only when it does not end in one), a
//! `List<Str>` as lines joined by `\n` + trailing newline, and any other value via `to_text()`;
//! `--json` maps units/paths/regex to their text string; `--dry-run` plans each invocation
//! (`dry-run: bin.<name> argv=[…] cwd=… stdin=…`) and returns a zero-status, empty-output
//! placeholder so the script can finish.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::fs::OpenOptions;
use std::io::{Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::process::ExitStatusExt;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::rc::Rc;

use codex_lang::{
    AssignOp, Ctx, EvalError, EvalErrorCode, EvalValue, ExternalOutput, Host, SwitchSpec,
    SwitchTable, SwitchType, WriteOutcome, evaluate_program, parse,
};
use codex_proto::{CodexError, DataValue, ErrorCode, ErrorPayload};
use codex_write::{FileMeta, Op, RefusalRequest, Refusals, StateDir, render_plan};
use serde_json::Value as JsonValue;

use codex_graph::{SwitchStore, SwitchValueType as GraphSwitchType};

/// Stdout capture cap (bytes): 8 MiB → `E_TOO_LARGE` (T115 decision).
pub(crate) const STDOUT_CAP: usize = 8 * 1024 * 1024;
/// Stderr cap (bytes): 8 MiB, keeping the tail for the non-zero-exit message.
pub(crate) const STDERR_CAP: usize = 8 * 1024 * 1024;

pub(crate) type Plans = Rc<RefCell<Vec<String>>>;

struct CliHost {
    dry_run: bool,
    grant: bool,
    stdout_cap: usize,
    stderr_cap: usize,
    plans: Plans,
    switch_store: Option<SwitchStore>,
}

impl CliHost {
    fn new(dry_run: bool, grant: bool, plans: Plans) -> Self {
        Self {
            dry_run,
            grant,
            stdout_cap: STDOUT_CAP,
            stderr_cap: STDERR_CAP,
            plans,
            switch_store: Some(SwitchStore::discover()),
        }
    }

    #[cfg(test)]
    fn with_limits(dry_run: bool, stdout_cap: usize, stderr_cap: usize, plans: Plans) -> Self {
        Self {
            dry_run,
            grant: !dry_run,
            stdout_cap,
            stderr_cap,
            plans,
            switch_store: None,
        }
    }

    fn plan(&self, line: String) {
        self.plans.borrow_mut().push(line);
    }
}

fn convert_switch_type(value_type: GraphSwitchType) -> SwitchType {
    match value_type {
        GraphSwitchType::Bool => SwitchType::Bool,
        GraphSwitchType::Int => SwitchType::Int,
        GraphSwitchType::Path => SwitchType::Path,
        GraphSwitchType::Glob => SwitchType::Glob,
        GraphSwitchType::Regex => SwitchType::Regex,
        GraphSwitchType::Enum { values } => SwitchType::Enum { values },
        GraphSwitchType::Any => SwitchType::Any,
    }
}

fn eval_error(code: EvalErrorCode, message: impl Into<String>) -> EvalError {
    EvalError::new(code, message)
}

fn expand_redirect_path(path: &str) -> Result<PathBuf, EvalError> {
    let expanded = if path == "~" {
        return Err(eval_error(
            EvalErrorCode::UnsafePath,
            "`~` alone is not a redirect path: name a file under it",
        ));
    } else if let Some(rest) = path.strip_prefix("~/") {
        let home = std::env::var_os("HOME").ok_or_else(|| {
            eval_error(
                EvalErrorCode::UnsafePath,
                "cannot expand `~` in a redirect path: HOME is not set",
            )
        })?;
        PathBuf::from(home).join(rest)
    } else if path.starts_with('~') {
        return Err(eval_error(
            EvalErrorCode::UnsafePath,
            format!("`{path}`: `~user` redirect paths are not supported"),
        ));
    } else {
        PathBuf::from(path)
    };
    let absolute = if expanded.is_absolute() {
        expanded
    } else {
        std::env::current_dir()
            .map_err(|error| {
                eval_error(
                    EvalErrorCode::Validation,
                    format!("cannot resolve redirect path `{path}`: {error}"),
                )
            })?
            .join(expanded)
    };
    for component in absolute.components() {
        if matches!(component, Component::ParentDir) {
            return Err(eval_error(
                EvalErrorCode::UnsafePath,
                format!("the redirect path `{path}` contains a `..` component: refused (V45)"),
            ));
        }
    }
    Ok(absolute)
}

fn resolve_with_parent(path: &Path) -> PathBuf {
    if let Ok(canonical) = std::fs::canonicalize(path) {
        return canonical;
    }
    if let (Some(parent), Some(name)) = (path.parent(), path.file_name())
        && let Ok(canonical_parent) = std::fs::canonicalize(parent)
    {
        return canonical_parent.join(name);
    }
    path.to_path_buf()
}

fn state_root() -> Option<PathBuf> {
    let env_state = std::env::var("CODEX_STATE_DIR").ok();
    let xdg = std::env::var("XDG_STATE_HOME").ok();
    let home = std::env::var_os("HOME").map(PathBuf::from);
    StateDir::resolve(env_state.as_deref(), xdg.as_deref(), home.as_deref())
}

fn refusal_to_eval(error: CodexError) -> EvalError {
    let payload = error.to_payload();
    let mut message = payload.message;
    if let Some(hint) = payload.hint {
        message.push_str("; hint: ");
        message.push_str(&hint);
    }
    EvalError::new(EvalErrorCode::from_wire(payload.code), message)
}

fn check_redirect_write(path: &Path) -> Result<PathBuf, EvalError> {
    let resolved = resolve_with_parent(path);
    if let Some(root) = state_root() {
        let root = resolve_with_parent(&root);
        if resolved.starts_with(&root) {
            return Err(eval_error(
                EvalErrorCode::Forbidden,
                format!(
                    "`{}` is inside the codex state directory `{}`: refused redirect",
                    resolved.display(),
                    root.display()
                ),
            ));
        }
    }
    let meta = match std::fs::metadata(&resolved) {
        Ok(metadata) => FileMeta::from_metadata(&metadata),
        Err(_) => FileMeta::new(0o600, 0, 1, true),
    };
    let cell = codex_proto::parse_path("run.redirect").map_err(|error| {
        eval_error(
            EvalErrorCode::Validation,
            format!("cannot build a redirect refusal request: {error:?}"),
        )
    })?;
    let value = DataValue::Str(String::new());
    let request = RefusalRequest {
        requested: path,
        resolved: &resolved,
        meta: &meta,
        cell: &cell,
        op: Op::Set,
        value: &value,
        break_link: false,
    };
    if let Some(refusal) = Refusals::classify(&request) {
        return Err(refusal_to_eval(refusal));
    }
    Ok(resolved)
}

fn read_stdout_capped<R: Read>(mut reader: R, cap: usize) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let mut buffer = [0u8; 16 * 1024];
    loop {
        match reader.read(&mut buffer) {
            Ok(0) => return Ok(out),
            Ok(read) => {
                if out.len().saturating_add(read) > cap {
                    return Err(format!(
                        "external command stdout exceeded the {cap}-byte cap (E_TOO_LARGE)"
                    ));
                }
                out.extend_from_slice(&buffer[..read]);
            }
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
            Err(error) => return Err(format!("cannot read external command stdout: {error}")),
        }
    }
}

fn read_stderr_tail<R: Read>(mut reader: R, cap: usize) -> Vec<u8> {
    let mut tail: VecDeque<u8> = VecDeque::new();
    let mut buffer = [0u8; 16 * 1024];
    loop {
        match reader.read(&mut buffer) {
            Ok(0) => break,
            Ok(read) => {
                for byte in &buffer[..read] {
                    if tail.len() == cap {
                        tail.pop_front();
                    }
                    tail.push_back(*byte);
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
            Err(_) => break,
        }
    }
    tail.into_iter().collect()
}

impl Host for CliHost {
    fn switch_table(&self, bin: &str) -> Option<SwitchTable> {
        let table = self.switch_store.as_ref()?.table(bin)?;
        Some(SwitchTable {
            bin: table.bin,
            switches: table
                .switches
                .into_iter()
                .map(|record| SwitchSpec {
                    long: record.long,
                    short: record.short,
                    takes_value: record.takes_value,
                    value_type: convert_switch_type(record.value_type),
                    metavar: record.metavar,
                    help: record.help,
                    negatable: record.negatable,
                })
                .collect(),
        })
    }

    fn run_external(
        &mut self,
        bin: &str,
        argv: &[String],
        stdin: Option<&[u8]>,
    ) -> Result<ExternalOutput, EvalError> {
        let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        if self.dry_run {
            let argv_json = serde_json::to_string(argv).unwrap_or_else(|_| "[]".to_string());
            let stdin_desc = match stdin {
                Some(bytes) => format!("{} bytes", bytes.len()),
                None => "none".to_string(),
            };
            self.plan(format!(
                "dry-run: bin.{bin} argv={argv_json} cwd={} stdin={stdin_desc}",
                cwd.display()
            ));
            return Ok(ExternalOutput {
                status: 0,
                stdout: Vec::new(),
                stderr: Vec::new(),
            });
        }
        let mut command = Command::new(bin);
        command
            .args(argv)
            .current_dir(&cwd)
            .stdin(if stdin.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = command.spawn().map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                eval_error(
                    EvalErrorCode::NotFound,
                    format!("external binary `{bin}` not found: {error}"),
                )
            } else {
                eval_error(
                    EvalErrorCode::Validation,
                    format!("cannot start external binary `{bin}`: {error}"),
                )
            }
        })?;
        if let Some(bytes) = stdin
            && let Some(mut pipe) = child.stdin.take()
        {
            let _ = pipe.write_all(bytes);
        }
        drop(child.stdin.take());
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();
        let stdout_cap = self.stdout_cap;
        let stderr_cap = self.stderr_cap;
        let stdout_handle =
            stdout.map(|stream| std::thread::spawn(move || read_stdout_capped(stream, stdout_cap)));
        let stderr_handle =
            stderr.map(|stream| std::thread::spawn(move || read_stderr_tail(stream, stderr_cap)));
        let status = child.wait().map_err(|error| {
            eval_error(
                EvalErrorCode::Validation,
                format!("cannot wait for external binary `{bin}`: {error}"),
            )
        })?;
        let stderr_bytes = match stderr_handle {
            Some(handle) => handle.join().unwrap_or_else(|_| Vec::new()),
            None => Vec::new(),
        };
        let stdout_bytes = match stdout_handle {
            Some(handle) => match handle.join() {
                Ok(Ok(bytes)) => bytes,
                Ok(Err(message)) => {
                    return Err(eval_error(EvalErrorCode::TooLarge, message));
                }
                Err(_) => {
                    return Err(eval_error(
                        EvalErrorCode::Validation,
                        format!("stdout reader for `{bin}` panicked"),
                    ));
                }
            },
            None => Vec::new(),
        };
        let code = status
            .code()
            .or_else(|| status.signal().map(|signal| 128 + signal))
            .unwrap_or(1);
        Ok(ExternalOutput {
            status: code,
            stdout: stdout_bytes,
            stderr: stderr_bytes,
        })
    }

    fn read_redirect(&mut self, path: &str) -> Result<Vec<u8>, EvalError> {
        let resolved = expand_redirect_path(path)?;
        if self.dry_run {
            self.plan(format!("dry-run: stdin < {}", resolved.display()));
            return Ok(Vec::new());
        }
        let bytes = std::fs::read(&resolved).map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                eval_error(
                    EvalErrorCode::NotFound,
                    format!(
                        "cannot read stdin redirect `{}`: {error}",
                        resolved.display()
                    ),
                )
            } else {
                eval_error(
                    EvalErrorCode::Validation,
                    format!(
                        "cannot read stdin redirect `{}`: {error}",
                        resolved.display()
                    ),
                )
            }
        })?;
        if bytes.len() > self.stdout_cap {
            return Err(eval_error(
                EvalErrorCode::TooLarge,
                format!(
                    "stdin redirect `{}` is {} bytes; the cap is {} bytes (E_TOO_LARGE)",
                    resolved.display(),
                    bytes.len(),
                    self.stdout_cap
                ),
            ));
        }
        Ok(bytes)
    }

    fn write_redirect(&mut self, path: &str, append: bool, bytes: &[u8]) -> Result<(), EvalError> {
        let requested = expand_redirect_path(path)?;
        let resolved = check_redirect_write(&requested)?;
        if self.dry_run {
            let operator = if append { ">>" } else { ">" };
            self.plan(format!("dry-run: stdout {operator} {}", resolved.display()));
            return Ok(());
        }
        let mut options = OpenOptions::new();
        options
            .write(true)
            .create(true)
            .mode(0o600)
            .append(append)
            .truncate(!append);
        let mut file = options.open(&resolved).map_err(|error| {
            let code = if error.kind() == std::io::ErrorKind::NotFound {
                EvalErrorCode::NotFound
            } else if error.kind() == std::io::ErrorKind::PermissionDenied {
                EvalErrorCode::NotWritable
            } else {
                EvalErrorCode::Validation
            };
            eval_error(
                code,
                format!(
                    "cannot open redirect target `{}`: {error}",
                    resolved.display()
                ),
            )
        })?;
        file.write_all(bytes).map_err(|error| {
            eval_error(
                EvalErrorCode::NotWritable,
                format!(
                    "cannot write redirect target `{}`: {error}",
                    resolved.display()
                ),
            )
        })
    }

    fn write_cell(
        &mut self,
        addr: &str,
        op: AssignOp,
        value: &DataValue,
    ) -> Result<WriteOutcome, EvalError> {
        let wire_op = match op {
            AssignOp::Set => Op::Set,
            AssignOp::Append => Op::SetAppend,
            AssignOp::Remove => Op::SetRemove,
        };
        match crate::write::set_cell(addr, wire_op, value.clone(), self.dry_run, false, false) {
            Ok(crate::write::SetOutcome::DryRun { plan }) => {
                let rendered = render_plan(&plan);
                let mut plans = self.plans.borrow_mut();
                for line in rendered.trim_end_matches('\n').lines() {
                    plans.push(line.to_string());
                }
                Ok(WriteOutcome::DryRun)
            }
            Ok(crate::write::SetOutcome::Committed { .. }) => Ok(WriteOutcome::Committed),
            Ok(crate::write::SetOutcome::Unchanged { .. }) => Ok(WriteOutcome::Unchanged),
            Ok(crate::write::SetOutcome::Adapter { plan, committed }) => {
                if committed {
                    Ok(WriteOutcome::Committed)
                } else {
                    let rendered = codex_formats::render_adapter_plan(&plan);
                    let mut plans = self.plans.borrow_mut();
                    for line in rendered.trim_end_matches('\n').lines() {
                        plans.push(line.to_string());
                    }
                    Ok(WriteOutcome::DryRun)
                }
            }
            Err(failure) => {
                let payload = failure.to_payload();
                Err(EvalError::new(
                    EvalErrorCode::from_wire(payload.code),
                    payload.message,
                ))
            }
        }
    }

    /// T170/T184: the write grant — a dry-run host is read-only and an eval/run without
    /// `--grant` has no grant either, so `intent.run` is refused with the typed grant error.
    fn write_grant(&self) -> bool {
        self.grant && !self.dry_run
    }

    /// T184: the graph-read builtin `get(cell)` — read one cell through the host's graph.
    /// An absent cell is `Ok(None)` (the typed absence); a decode failure is `E_VALIDATION`.
    fn read_cell(&mut self, path: &str) -> Result<Option<DataValue>, EvalError> {
        let graph = crate::host_graph();
        match graph.resolve_str(path) {
            Ok(cell) => Ok(Some(cell.value.clone())),
            Err(error) => match error.to_payload().code {
                ErrorCode::NotFound => Ok(None),
                code => Err(EvalError::new(
                    EvalErrorCode::from_wire(code),
                    error.to_payload().message,
                )),
            },
        }
    }

    /// T170: the §8 / §15 intent verbs from a program (`intent.plan`, `intent.run`,
    /// `intent.verify`). `run` executes through the contract executor (the same path the CLI
    /// `codex intent run` takes) and is refused without the write grant.
    fn intent_call(
        &mut self,
        call: &codex_lang::IntentCall,
    ) -> Result<codex_lang::IntentReply, EvalError> {
        let engine = codex_intent::Engine::from_env();
        let record = match call.verb.as_str() {
            "plan" => {
                let graph = crate::host_graph();
                let epoch = graph.epoch().get();
                engine.plan(&call.arg, "lang", epoch)
            }
            "run" => {
                if !self.write_grant() {
                    return Err(EvalError::new(
                        EvalErrorCode::Validation,
                        "intent.run needs the write grant: this host is read-only",
                    ));
                }
                let graph = crate::host_graph();
                // the host's grant is the write grant for on-demand runner steps (T184): with
                // `--grant` the run passes it on, without it the engine refuses typed
                let options = codex_intent::RunOptions {
                    allow_runners: self.grant && !self.dry_run,
                    dry_run: self.dry_run,
                };
                engine.run_with(&call.arg, &graph, options)
            }
            "verify" => engine.verify(&call.arg),
            other => {
                return Err(EvalError::new(
                    EvalErrorCode::Validation,
                    format!("unknown intent verb `intent.{other}` (expected plan, run or verify)"),
                ));
            }
        };
        match record {
            Ok(record) => {
                let json = serde_json::to_string(&record).map_err(|error| {
                    EvalError::new(
                        EvalErrorCode::Validation,
                        format!("cannot serialize the intent record: {error}"),
                    )
                })?;
                Ok(codex_lang::IntentReply { ok: true, json })
            }
            Err(failure) => {
                let payload = failure.to_payload();
                Err(EvalError::new(
                    EvalErrorCode::from_wire(payload.code),
                    payload.message,
                ))
            }
        }
    }
}

fn eval_error_to_codex(error: EvalError) -> CodexError {
    match EvalValue::Error(error).into_result() {
        Err(error) => error,
        Ok(_) => CodexError::Coded(ErrorPayload::new(
            ErrorCode::Validation,
            "cannot render the evaluation error",
        )),
    }
}

fn json_value(value: &EvalValue) -> JsonValue {
    match value {
        EvalValue::Null => JsonValue::Null,
        EvalValue::Bool(flag) => JsonValue::Bool(*flag),
        EvalValue::Int(number) => JsonValue::Number((*number).into()),
        EvalValue::Float(number) => serde_json::Number::from_f64(*number)
            .map(JsonValue::Number)
            .unwrap_or_else(|| JsonValue::String(EvalValue::Float(*number).to_text())),
        EvalValue::Str(text) => JsonValue::String(text.clone()),
        EvalValue::List(items) => JsonValue::Array(items.iter().map(json_value).collect()),
        EvalValue::Map(map) => {
            let mut object = serde_json::Map::new();
            for (key, item) in map.iter() {
                object.insert(key.to_string(), json_value(item));
            }
            JsonValue::Object(object)
        }
        EvalValue::Error(error) => JsonValue::String(error.to_string()),
        other => JsonValue::String(other.to_text()),
    }
}

fn render_json(value: &EvalValue) -> String {
    let mut text = serde_json::to_string(&json_value(value)).unwrap_or_else(|_| "null".to_string());
    text.push('\n');
    text
}

fn render_text(value: &EvalValue) -> String {
    match value {
        EvalValue::Null => String::new(),
        EvalValue::Str(text) => {
            if text.is_empty() {
                String::new()
            } else if text.ends_with('\n') {
                text.clone()
            } else {
                format!("{text}\n")
            }
        }
        EvalValue::List(items)
            if !items.is_empty() && items.iter().all(|item| matches!(item, EvalValue::Str(_))) =>
        {
            let mut out = String::new();
            for item in items {
                if let EvalValue::Str(text) = item {
                    out.push_str(text);
                }
                out.push('\n');
            }
            out
        }
        other => format!("{}\n", other.to_text()),
    }
}

fn strip_shebang(source: &str) -> String {
    if let Some(rest) = source.strip_prefix("#!") {
        match rest.find('\n') {
            Some(end) => format!("\n{}", &rest[end + 1..]),
            None => String::new(),
        }
    } else {
        source.to_string()
    }
}

fn read_script(path: &str) -> Result<String, CodexError> {
    let bytes = std::fs::read(path).map_err(|error| {
        let code = if error.kind() == std::io::ErrorKind::NotFound {
            ErrorCode::NotFound
        } else {
            ErrorCode::Validation
        };
        CodexError::Coded(ErrorPayload::new(
            code,
            format!("cannot read script `{path}`: {error}"),
        ))
    })?;
    let text = String::from_utf8(bytes).map_err(|_| {
        CodexError::Coded(ErrorPayload::new(
            ErrorCode::Encoding,
            format!("script `{path}` is not valid UTF-8"),
        ))
    })?;
    Ok(strip_shebang(&text))
}

/// Run a script and return the stdout text (plans + final value in text or `--json` form).
pub(crate) fn run_script(
    script: &str,
    args: &[String],
    json: bool,
    dry_run: bool,
) -> Result<String, CodexError> {
    run_script_grant(script, args, json, dry_run, false)
}

/// As [`run_script`], with the write grant (`--grant`).
pub(crate) fn run_script_grant(
    script: &str,
    args: &[String],
    json: bool,
    dry_run: bool,
    grant: bool,
) -> Result<String, CodexError> {
    let source = read_script(script)?;
    evaluate_source_grant(&source, args, json, dry_run, grant)
}

/// Run a verb-sequence job body (R23/T171): each verb is a codex-lang statement; the sequence is
/// one program evaluated through the same resolver `codex run` uses, the last value the result.
pub(crate) fn run_verbs(verbs: &[String], json: bool, dry_run: bool) -> Result<String, CodexError> {
    let source = strip_shebang(&verbs.join("\n"));
    evaluate_source(&source, &[], json, dry_run)
}

/// Evaluate one codex-lang source string and return the stdout text (plans + final value).
pub(crate) fn evaluate_source(
    source: &str,
    args: &[String],
    json: bool,
    dry_run: bool,
) -> Result<String, CodexError> {
    evaluate_source_grant(source, args, json, dry_run, false)
}

/// Build the evaluator context the CLI host runs in: the host, the `env` bindings (`env.<NAME>`,
/// the bare `ALL_CAPS` flat form, `PATH` as a list), and the script arguments — `args` and, as
/// `codex.args`, the same list (T202: "args after `--` land in `codex.args`").
pub(crate) fn session_ctx(
    args: &[String],
    dry_run: bool,
    grant: bool,
    plans: &Plans,
) -> Result<Ctx, CodexError> {
    let mut ctx = Ctx::new();
    ctx.set_host(Box::new(CliHost::new(dry_run, grant, Rc::clone(plans))));
    // T174: the language's env read — the bare ALL_CAPS literal (`HOME`, SR-06) resolves through
    // the flat `env.<NAME>` binding, and `env.NAME` reads the same value through the `env` map.
    // `PATH` is the list split on `:` (§10), everything else is a Str.
    let mut env_map = codex_lang::EvalMap::new();
    for (name, value) in std::env::vars() {
        let typed = if name == "PATH" {
            EvalValue::List(
                value
                    .split(':')
                    .filter(|part| !part.is_empty())
                    .map(|part| EvalValue::Str(part.to_string()))
                    .collect(),
            )
        } else {
            EvalValue::Str(value)
        };
        ctx.bind(&format!("env.{name}"), typed.clone());
        env_map.insert(name, typed);
    }
    ctx.bind("env", EvalValue::Map(env_map));
    if let Err(error) = ctx.set_script_args(args) {
        return Err(eval_error_to_codex(error));
    }
    let listed = EvalValue::List(args.iter().map(|arg| EvalValue::Str(arg.clone())).collect());
    ctx.bind("codex.args", listed.clone());
    // the `codex` map: `codex.args` is the script arguments (`codex.args[0]`, `codex.args == args`)
    let mut codex_map = codex_lang::EvalMap::new();
    codex_map.insert("args", listed);
    ctx.bind("codex", EvalValue::Map(codex_map));
    Ok(ctx)
}

/// Evaluate one source string in `ctx` and return its value (no output).
pub(crate) fn eval_value_on(ctx: &mut Ctx, source: &str) -> Result<EvalValue, CodexError> {
    ctx.set_source(source);
    let program = parse(source)?;
    let outcome = evaluate_program(&program, ctx);
    if let Some(error) = outcome.error {
        return Err(eval_error_to_codex(error));
    }
    if let EvalValue::Error(error) = outcome.value {
        return Err(eval_error_to_codex(error));
    }
    Ok(outcome.value)
}

/// Evaluate one source string in `ctx` (a fresh or a long-lived REPL session context) and return
/// the stdout text: plan lines, then the value in text or `--json` form.
pub(crate) fn eval_on(
    ctx: &mut Ctx,
    source: &str,
    json: bool,
    plans: &Plans,
) -> Result<String, CodexError> {
    let value = eval_value_on(ctx, source)?;
    let mut output = String::new();
    for line in plans.borrow().iter() {
        output.push_str(line);
        output.push('\n');
    }
    if json {
        output.push_str(&render_json(&value));
    } else {
        output.push_str(&render_text(&value));
    }
    Ok(output)
}

/// As [`evaluate_source`], with the write grant: `grant` lets `intent.run` execute through the
/// gate (the eval `--grant` flag, T184); without it the host is read-only for intent runs.
pub(crate) fn evaluate_source_grant(
    source: &str,
    args: &[String],
    json: bool,
    dry_run: bool,
    grant: bool,
) -> Result<String, CodexError> {
    let plans: Plans = Rc::new(RefCell::new(Vec::new()));
    let mut ctx = session_ctx(args, dry_run, grant, &plans)?;
    match eval_on(&mut ctx, source, json, &plans) {
        Ok(output) => Ok(output),
        Err(error) => {
            for line in plans.borrow().iter() {
                println!("{line}");
            }
            Err(error)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lowered_stdout_cap_is_too_large() {
        let plans: Plans = Rc::new(RefCell::new(Vec::new()));
        let mut host = CliHost::with_limits(false, 2, 1024, plans);
        let error = host
            .run_external("/bin/echo", &["hi".to_string()], None)
            .expect_err("stdout cap should trip");
        assert_eq!(error.code, EvalErrorCode::TooLarge);
        assert!(error.message.contains("E_TOO_LARGE"), "{}", error.message);
    }

    #[test]
    fn shebang_line_is_blanked_and_keeps_line_numbers() {
        let source = strip_shebang("#!/usr/bin/env codex-run\nlet x = 1\nx\n");
        assert!(source.starts_with("\nlet x"));
        assert_eq!(source.lines().count(), 3);
    }
}
