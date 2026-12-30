//! `codex audit` and `codex agents` CLI commands (T128).

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use codex_mcp::{
    agent_list_json, config_root_from_env, init_agent, list_agents, parse_rfc3339_utc, read_lines,
    verify_chain,
};
use codex_proto::{CodexError, ErrorCode, ErrorPayload};
use codex_write::StateDir;

fn home_dir() -> PathBuf {
    std::env::var_os("HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/"))
}

fn config_root() -> PathBuf {
    config_root_from_env().unwrap_or_else(|| home_dir().join(".config").join("codex"))
}

pub(crate) fn state_root() -> Result<PathBuf, CodexError> {
    StateDir::resolve(
        std::env::var_os("CODEX_STATE_DIR")
            .as_deref()
            .and_then(|value| value.to_str()),
        std::env::var_os("XDG_STATE_HOME")
            .as_deref()
            .and_then(|value| value.to_str()),
        Some(&home_dir()),
    )
    .ok_or_else(|| {
        CodexError::Coded(ErrorPayload::new(
            ErrorCode::Validation,
            "cannot locate the codex state directory: set CODEX_STATE_DIR or HOME",
        ))
    })
}

fn validation(message: impl Into<String>) -> CodexError {
    CodexError::Coded(ErrorPayload::new(ErrorCode::Validation, message))
}

/// `codex audit [--since <dur|timestamp>] [--path <prefix>] [--json] [--verify]`.
pub(crate) fn run_audit(
    since: Option<&str>,
    path: Option<&str>,
    json: bool,
    verify: bool,
) -> Result<String, CodexError> {
    let root = state_root()?;
    if verify {
        let report = verify_chain(&root)?;
        if report.ok {
            return Ok("ok\n".to_string());
        }
        let broken = report.broken.unwrap_or(codex_mcp::AuditBreak {
            file: codex_mcp::AUDIT_FILE.to_string(),
            line: 1,
            message: "unknown break".to_string(),
        });
        return Err(validation(format!(
            "audit chain broken at {}:{}: {}",
            broken.file, broken.line, broken.message
        )));
    }
    let since_epoch = match since {
        Some(spec) => Some(parse_since(spec)?),
        None => None,
    };
    let lines = read_lines(&root)?;
    let mut out = String::new();
    let mut rows: Vec<&codex_mcp::AuditLine> = Vec::new();
    for line in &lines {
        if let Some(threshold) = since_epoch {
            let Some(ts) = parse_rfc3339_utc(&line.record.ts) else {
                continue;
            };
            if ts < threshold {
                continue;
            }
        }
        if let Some(prefix) = path {
            let Some(record_path) = line.record.path.as_deref() else {
                continue;
            };
            if !record_path.starts_with(prefix) {
                continue;
            }
        }
        rows.push(line);
    }
    if json {
        for line in rows {
            out.push_str(&line.raw);
            out.push('\n');
        }
        return Ok(out);
    }
    if rows.is_empty() {
        return Ok(out);
    }
    out.push_str("timestamp  agent  op  path  result  code\n");
    for line in rows {
        let record = &line.record;
        out.push_str(&format!(
            "{}  {}  {}  {}  {}  {}\n",
            record.ts,
            record.agent,
            record.op,
            record.path.as_deref().unwrap_or("-"),
            record.result,
            record.code.as_deref().unwrap_or("-")
        ));
    }
    Ok(out)
}

fn parse_since(spec: &str) -> Result<i64, CodexError> {
    let trimmed = spec.trim();
    if let Some(epoch) = parse_rfc3339_utc(trimmed) {
        return Ok(epoch);
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0);
    let split = trimmed
        .find(|character: char| !character.is_ascii_digit())
        .unwrap_or(trimmed.len());
    if split == 0 {
        return Err(validation(format!(
            "invalid --since value `{spec}` (use RFC 3339 UTC or a duration like 15m/1h/2d)"
        )));
    }
    let number: i64 = trimmed[..split]
        .parse()
        .map_err(|_| validation(format!("invalid --since value `{spec}`")))?;
    let unit = trimmed[split..].trim().to_ascii_lowercase();
    let seconds = match unit.as_str() {
        "s" | "sec" | "secs" | "second" | "seconds" => number,
        "m" | "min" | "mins" | "minute" | "minutes" => number.saturating_mul(60),
        "h" | "hr" | "hrs" | "hour" | "hours" => number.saturating_mul(3600),
        "d" | "day" | "days" => number.saturating_mul(86_400),
        "w" | "week" | "weeks" => number.saturating_mul(604_800),
        _ => {
            return Err(validation(format!(
                "invalid --since value `{spec}` (use RFC 3339 UTC or a duration like 15m/1h/2d)"
            )));
        }
    };
    Ok(now.saturating_sub(seconds))
}

/// `codex agents init <id>`.
pub(crate) fn run_agents_init(id: &str) -> Result<String, CodexError> {
    let root = config_root();
    let outcome = init_agent(&root, &home_dir(), id)?;
    let mut out = format!("agent {id} ready\n");
    out.push_str(&format!(
        "config: {} ({})\n",
        outcome.config_path.display(),
        if outcome.config_created {
            "created"
        } else {
            "existing"
        }
    ));
    out.push_str(&format!(
        "token: {} ({})\n",
        outcome.token_path.display(),
        if outcome.token_created {
            "created"
        } else {
            "existing"
        }
    ));
    Ok(out)
}

/// `codex agents list [--json]`.
pub(crate) fn run_agents_list(json: bool) -> Result<String, CodexError> {
    let agents = list_agents(&config_root(), &home_dir())?;
    if json {
        let values: Vec<_> = agents.iter().map(agent_list_json).collect();
        let mut out = serde_json::to_string_pretty(&values).map_err(|error| {
            CodexError::Coded(ErrorPayload::new(
                ErrorCode::Validation,
                format!("cannot render agents JSON: {error}"),
            ))
        })?;
        out.push('\n');
        return Ok(out);
    }
    let mut out = String::from("id  roots  write  confirm\n");
    for agent in agents {
        let roots: Vec<String> = agent
            .roots
            .iter()
            .map(|root| root.display().to_string())
            .collect();
        let roots = if roots.is_empty() {
            "-".to_string()
        } else {
            roots.join(",")
        };
        out.push_str(&format!(
            "{}  {}  {}  {}\n",
            agent.id,
            roots,
            agent.write,
            agent.confirm.as_str()
        ));
    }
    Ok(out)
}
