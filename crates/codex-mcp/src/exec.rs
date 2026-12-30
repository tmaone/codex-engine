//! T130 `exec`: run an allowlisted binary argv-only (never a shell) with the grant's caps.

use std::fs;
use std::io::{ErrorKind, Read};
use std::os::unix::fs::PermissionsExt;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use codex_proto::ErrorCode;
use serde_json::{Map, Value, json};

use crate::agents::{
    DEFAULT_MAX_OUTPUT, DEFAULT_TIMEOUT_MS, Identity, expand_tilde, parse_byte_size,
};
use crate::server::{ToolError, ToolResult};
use crate::session::Session;

/// Maximum stderr tail kept in an exec result or error.
pub(crate) const STDERR_TAIL_BYTES: usize = 4096;
/// The custom envelope code for a non-zero exit (recorded in ORD-130 RESULT).
pub(crate) const EXEC_FAILED_CODE: &str = "E_EXEC_FAILED";

struct StdoutCapture {
    prefix: Vec<u8>,
    total: usize,
}

struct StderrCapture {
    tail: Vec<u8>,
}

fn grant_file(identity: &Identity) -> String {
    identity
        .agent
        .as_ref()
        .map(|agent| agent.path.display().to_string())
        .unwrap_or_else(|| identity.config_hint.display().to_string())
}

fn binary_denied(identity: &Identity, binary: &str, detail: &str) -> ToolError {
    let file = grant_file(identity);
    ToolError::grant_denied(
        format!(
            "agent `{}`: binary `{binary}` {detail} (exec.allow in `{file}`)",
            identity.id
        ),
        Some(format!("allowlist `{binary}` in {file}")),
    )
}

fn parse_argv(args: &Map<String, Value>) -> Result<Vec<String>, ToolError> {
    match args.get("argv") {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Array(items)) => {
            let mut argv = Vec::with_capacity(items.len());
            for item in items {
                let Some(text) = item.as_str() else {
                    return Err(ToolError::validation(
                        "argument `argv` must be an array of strings",
                    ));
                };
                if text.contains('\0') {
                    return Err(ToolError::validation(
                        "argument `argv` must not contain NUL bytes",
                    ));
                }
                argv.push(text.to_string());
            }
            Ok(argv)
        }
        Some(_) => Err(ToolError::validation(
            "argument `argv` must be an array of strings",
        )),
    }
}

fn parse_timeout(args: &Map<String, Value>, grant_timeout_ms: u64) -> Result<u64, ToolError> {
    let requested = match args.get("timeout_ms") {
        None | Some(Value::Null) => grant_timeout_ms,
        Some(value) => {
            let Some(millis) = value.as_u64() else {
                return Err(ToolError::validation(
                    "argument `timeout_ms` must be a positive integer",
                ));
            };
            if millis == 0 {
                return Err(ToolError::validation(
                    "argument `timeout_ms` must be at least 1",
                ));
            }
            millis
        }
    };
    Ok(requested.min(grant_timeout_ms).max(1))
}

fn parse_stdin_path(args: &Map<String, Value>) -> Result<Option<String>, ToolError> {
    match args.get("stdin_path") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(text)) if text.is_empty() => Err(ToolError::validation(
            "argument `stdin_path` must not be empty",
        )),
        Some(Value::String(text)) => Ok(Some(text.clone())),
        Some(_) => Err(ToolError::validation(
            "argument `stdin_path` must be a string",
        )),
    }
}

fn is_executable_file(path: &Path) -> bool {
    let Ok(metadata) = fs::metadata(path) else {
        return false;
    };
    metadata.is_file() && metadata.permissions().mode() & 0o111 != 0
}

fn resolve_binary(identity: &Identity, binary: &str) -> Result<PathBuf, ToolError> {
    if binary.is_empty() {
        return Err(ToolError::validation("argument `binary` must not be empty"));
    }
    if binary.contains('\0') {
        return Err(ToolError::validation(
            "argument `binary` must not contain NUL bytes",
        ));
    }
    let raw = Path::new(binary);
    if raw
        .components()
        .any(|component| matches!(component, Component::ParentDir))
    {
        return Err(binary_denied(
            identity,
            binary,
            "contains `..` (path traversal is refused)",
        ));
    }
    if raw.is_absolute() {
        if !identity.operator && !identity.exec_allows(binary) {
            return Err(binary_denied(
                identity,
                binary,
                "is an absolute path that is not itself listed in exec.allow",
            ));
        }
        if !is_executable_file(raw) {
            return Err(ToolError::coded(
                ErrorCode::NotFound,
                format!("binary `{binary}` was not found or is not executable"),
                Some("use a binary name on PATH or an allowlisted absolute path".to_string()),
            ));
        }
        return Ok(raw.to_path_buf());
    }
    if binary.contains('/') {
        return Err(binary_denied(
            identity,
            binary,
            "is a relative path with a separator; only bare names or allowlisted absolute paths are accepted",
        ));
    }
    if !identity.exec_allows(binary) {
        return Err(binary_denied(identity, binary, "is not in exec.allow"));
    }
    let Some(path_env) = std::env::var_os("PATH") else {
        return Err(ToolError::coded(
            ErrorCode::NotFound,
            format!("binary `{binary}` was not found: PATH is not set"),
            None,
        ));
    };
    for dir in std::env::split_paths(&path_env) {
        let candidate = dir.join(binary);
        if is_executable_file(&candidate) {
            return Ok(candidate);
        }
    }
    Err(ToolError::coded(
        ErrorCode::NotFound,
        format!("binary `{binary}` was not found on PATH"),
        Some("check PATH or use an allowlisted absolute path".to_string()),
    ))
}

fn grant_caps(identity: &Identity) -> (usize, u64) {
    let fallback_max = parse_byte_size(DEFAULT_MAX_OUTPUT)
        .and_then(|bytes| usize::try_from(bytes).ok())
        .unwrap_or(1024 * 1024);
    let fallback_timeout = DEFAULT_TIMEOUT_MS;
    match identity
        .agent
        .as_ref()
        .and_then(|agent| agent.exec.as_ref())
    {
        Some(grant) => {
            let max_output = parse_byte_size(&grant.max_output)
                .and_then(|bytes| usize::try_from(bytes).ok())
                .unwrap_or(fallback_max);
            (max_output, grant.timeout_ms)
        }
        None => (fallback_max, fallback_timeout),
    }
}

fn read_stdout<R: Read>(mut reader: R, limit: usize) -> StdoutCapture {
    let mut prefix = Vec::with_capacity(limit.min(8192));
    let mut total = 0usize;
    let mut buffer = [0u8; 8192];
    loop {
        match reader.read(&mut buffer) {
            Ok(0) => break,
            Ok(count) => {
                total = total.saturating_add(count);
                if prefix.len() < limit {
                    let room = limit - prefix.len();
                    let take = count.min(room);
                    prefix.extend_from_slice(&buffer[..take]);
                }
            }
            Err(error) if error.kind() == ErrorKind::Interrupted => continue,
            Err(_) => break,
        }
    }
    StdoutCapture { prefix, total }
}

fn read_stderr<R: Read>(mut reader: R, tail_limit: usize) -> StderrCapture {
    let mut tail = Vec::with_capacity(tail_limit);
    let mut buffer = [0u8; 4096];
    loop {
        match reader.read(&mut buffer) {
            Ok(0) => break,
            Ok(count) => {
                if count >= tail_limit {
                    tail.clear();
                    tail.extend_from_slice(&buffer[count - tail_limit..count]);
                } else {
                    tail.extend_from_slice(&buffer[..count]);
                    if tail.len() > tail_limit {
                        let excess = tail.len() - tail_limit;
                        tail.drain(0..excess);
                    }
                }
            }
            Err(error) if error.kind() == ErrorKind::Interrupted => continue,
            Err(_) => break,
        }
    }
    StderrCapture { tail }
}

fn stdout_string(capture: &StdoutCapture) -> String {
    String::from_utf8_lossy(&capture.prefix).into_owned()
}

fn stderr_string(capture: &StderrCapture) -> String {
    String::from_utf8_lossy(&capture.tail).into_owned()
}

fn argv_values(argv: &[String]) -> Value {
    Value::Array(
        argv.iter()
            .map(|item| Value::String(item.clone()))
            .collect(),
    )
}

fn render_exec_text(structured: &Value) -> String {
    let binary = structured["binary"].as_str().unwrap_or("");
    let argv = structured["argv"]
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(" ")
        })
        .unwrap_or_default();
    let status = structured
        .get("status")
        .map(|value| match value {
            Value::Null => "null".to_string(),
            other => other.to_string(),
        })
        .unwrap_or_else(|| "null".to_string());
    let stdout = structured["stdout"].as_str().unwrap_or("");
    let stderr_tail = structured["stderr_tail"].as_str().unwrap_or("");
    let duration = structured["duration_ms"].as_u64().unwrap_or(0);
    let ttl = structured["ttlMs"].as_u64().unwrap_or(0);
    let scope = structured["cacheScope"].as_str().unwrap_or("private");
    let mut out = format!("exec: {binary} argv=[{argv}]\n");
    out.push_str(&format!("status: {status}\n"));
    out.push_str("stdout:\n");
    out.push_str(stdout);
    if !stdout.ends_with('\n') {
        out.push('\n');
    }
    out.push_str("stderr_tail:\n");
    out.push_str(stderr_tail);
    if !stderr_tail.ends_with('\n') {
        out.push('\n');
    }
    out.push_str(&format!(
        "duration_ms={duration} ttlMs={ttl} cacheScope={scope}\n"
    ));
    out
}

fn success_result(
    status: i32,
    stdout: String,
    stderr_tail: String,
    binary: &str,
    argv: &[String],
    duration_ms: u64,
) -> ToolResult {
    let structured = json!({
        "status": status,
        "stdout": stdout,
        "stderr_tail": stderr_tail,
        "binary": binary,
        "argv": argv_values(argv),
        "duration_ms": duration_ms,
        "ttlMs": 0,
        "cacheScope": "private",
    });
    let text = render_exec_text(&structured);
    ToolResult::ok(structured, text)
}

#[allow(clippy::too_many_arguments)]
fn failed_result(
    message: String,
    status: Option<i32>,
    stdout: String,
    stderr_tail: String,
    binary: &str,
    argv: &[String],
    duration_ms: u64,
) -> ToolResult {
    let struct_status = status.map(Value::from).unwrap_or(Value::Null);
    let mut object = Map::new();
    object.insert(
        "code".to_string(),
        Value::String(EXEC_FAILED_CODE.to_string()),
    );
    object.insert("message".to_string(), Value::String(message.clone()));
    object.insert("status".to_string(), struct_status);
    object.insert("stdout".to_string(), Value::String(stdout.clone()));
    object.insert(
        "stderr_tail".to_string(),
        Value::String(stderr_tail.clone()),
    );
    object.insert("binary".to_string(), Value::String(binary.to_string()));
    object.insert("argv".to_string(), argv_values(argv));
    object.insert("duration_ms".to_string(), Value::from(duration_ms));
    object.insert("ttlMs".to_string(), Value::from(0));
    object.insert(
        "cacheScope".to_string(),
        Value::String("private".to_string()),
    );
    let structured = Value::Object(object);
    let mut text = format!("{EXEC_FAILED_CODE}: {message}\n");
    text.push_str(&render_exec_text(&structured));
    ToolResult {
        structured,
        text,
        is_error: true,
    }
}

fn open_stdin(session: &Session, identity: &Identity, raw: &str) -> Result<fs::File, ToolError> {
    let path = expand_tilde(raw, session.home());
    if !path.is_absolute() {
        return Err(ToolError::validation(
            "argument `stdin_path` must be absolute or `~/…`",
        ));
    }
    if !identity.target_allowed(&path) {
        let file = grant_file(identity);
        return Err(ToolError::grant_denied(
            format!(
                "agent `{}`: stdin_path `{}` is outside the agent roots (grant `{file}`)",
                identity.id,
                path.display()
            ),
            Some(format!(
                "add the root to `{file}` or move the file inside roots"
            )),
        ));
    }
    match fs::File::open(&path) {
        Ok(file) => Ok(file),
        Err(error) if error.kind() == ErrorKind::NotFound => Err(ToolError::coded(
            ErrorCode::NotFound,
            format!("stdin_path `{}` was not found", path.display()),
            None,
        )),
        Err(error) => Err(ToolError::coded(
            ErrorCode::Unavailable,
            format!("cannot open stdin_path `{}`: {error}", path.display()),
            None,
        )),
    }
}

/// Execute one `exec` tool call.
pub(crate) fn execute(
    session: &Session,
    identity: &Identity,
    args: &Map<String, Value>,
) -> Result<ToolResult, ToolError> {
    let binary = match args.get("binary") {
        Some(Value::String(text)) => text.clone(),
        Some(_) => return Err(ToolError::validation("argument `binary` must be a string")),
        None => return Err(ToolError::validation("missing required argument `binary`")),
    };
    let argv = parse_argv(args)?;
    let stdin_raw = parse_stdin_path(args)?;
    let (max_output, grant_timeout_ms) = grant_caps(identity);
    let timeout_ms = parse_timeout(args, grant_timeout_ms)?;
    let resolved = resolve_binary(identity, &binary)?;

    let stdin_file = match stdin_raw.as_deref() {
        Some(raw) => Some(open_stdin(session, identity, raw)?),
        None => None,
    };

    let start = Instant::now();
    let mut command = Command::new(&resolved);
    command
        .args(&argv)
        .stdin(stdin_file.map_or_else(Stdio::null, Stdio::from))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command.spawn().map_err(|error| {
        let code = if error.kind() == ErrorKind::NotFound {
            ErrorCode::NotFound
        } else {
            ErrorCode::Unavailable
        };
        ToolError::coded(code, format!("cannot start `{binary}`: {error}"), None)
    })?;
    let stdout_pipe = child.stdout.take();
    let stderr_pipe = child.stderr.take();
    let stdout_thread =
        stdout_pipe.map(|pipe| std::thread::spawn(move || read_stdout(pipe, max_output)));
    let stderr_thread =
        stderr_pipe.map(|pipe| std::thread::spawn(move || read_stderr(pipe, STDERR_TAIL_BYTES)));

    let deadline = start + Duration::from_millis(timeout_ms);
    let mut timed_out = false;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) => {
                if Instant::now() >= deadline {
                    timed_out = true;
                    let _ = child.kill();
                    let _ = child.wait();
                    break None;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(ToolError::coded(
                    ErrorCode::Unavailable,
                    format!("cannot wait for `{binary}`: {error}"),
                    None,
                ));
            }
        }
    };
    let stdout_capture = match stdout_thread {
        Some(handle) => match handle.join() {
            Ok(capture) => capture,
            Err(_) => StdoutCapture {
                prefix: Vec::new(),
                total: 0,
            },
        },
        None => StdoutCapture {
            prefix: Vec::new(),
            total: 0,
        },
    };
    let stderr_capture = match stderr_thread {
        Some(handle) => match handle.join() {
            Ok(capture) => capture,
            Err(_) => StderrCapture { tail: Vec::new() },
        },
        None => StderrCapture { tail: Vec::new() },
    };
    let duration_ms = u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX);
    let stdout = stdout_string(&stdout_capture);
    let stderr_tail = stderr_string(&stderr_capture);
    let exit_code = status.and_then(|status| status.code());
    let too_large = stdout_capture.total > max_output;

    if timed_out {
        return Err(ToolError::coded(
            ErrorCode::Timeout,
            format!("binary `{binary}` timed out after {timeout_ms} ms"),
            Some("raise timeout_ms within the grant limit or shorten the work".to_string()),
        )
        .with_extra("timed_out", Value::Bool(true))
        .with_extra("status", Value::Null)
        .with_extra("stdout", Value::String(stdout))
        .with_extra("stderr_tail", Value::String(stderr_tail))
        .with_extra("binary", Value::String(binary))
        .with_extra("argv", argv_values(&argv))
        .with_extra("timeout_ms", Value::from(timeout_ms))
        .with_extra("duration_ms", Value::from(duration_ms)));
    }
    if too_large {
        return Err(ToolError::coded(
            ErrorCode::TooLarge,
            format!(
                "binary `{binary}` wrote {} bytes to stdout, over the {max_output}-byte max_output cap",
                stdout_capture.total
            ),
            Some("raise exec.max_output in the agent grant or reduce the output".to_string()),
        )
        .with_extra("partial_bytes", Value::from(stdout_capture.total))
        .with_extra("limit_bytes", Value::from(max_output))
        .with_extra("stdout", Value::String(stdout))
        .with_extra("stderr_tail", Value::String(stderr_tail))
        .with_extra("binary", Value::String(binary))
        .with_extra("argv", argv_values(&argv))
        .with_extra(
            "status",
            exit_code.map(Value::from).unwrap_or(Value::Null),
        )
        .with_extra("duration_ms", Value::from(duration_ms)));
    }
    match exit_code {
        Some(0) => Ok(success_result(
            0,
            stdout,
            stderr_tail,
            &binary,
            &argv,
            duration_ms,
        )),
        Some(code) => Ok(failed_result(
            format!("binary `{binary}` exited with status {code}"),
            Some(code),
            stdout,
            stderr_tail,
            &binary,
            &argv,
            duration_ms,
        )),
        None => Ok(failed_result(
            format!("binary `{binary}` terminated without an exit status"),
            None,
            stdout,
            stderr_tail,
            &binary,
            &argv,
            duration_ms,
        )),
    }
}
