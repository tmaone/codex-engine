//! T129 `mutate`: the MCP write path through the codex-write gate, dry-run diff,
//! one-shot confirm tokens and `expect_hash` optimistic concurrency.

use std::fs;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use codex_formats::{PathStep, SelectorStep, format_selector, path_steps};
use codex_proto::{CellPath, CodexError, DataValue, ErrorCode, SegmentKind};
use codex_write::{
    CommitOptions, CommitOutcome, Op, PlanOptions, StateDir, WritePlan, WriteTarget, adapter_for,
    commit_plan, plan_write, rollback_cell, rollback_cell_intent,
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::agents::{ConfirmPolicy, Identity, generate_token_hex};
use crate::audit::canonical_json;
use crate::server::{ToolError, ToolResult};
use crate::session::Session;

/// Confirm token lifetime (seconds); spec §17.2 caps it at ten minutes.
pub(crate) const CONFIRM_TTL_S: i64 = 600;
const CONFIRM_DIR: &str = "confirm";
static CONFIRM_LOCK: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ConfirmRecord {
    version: u32,
    id: String,
    agent_id: String,
    path: String,
    base_hash: String,
    patch_hash: String,
    created_at: i64,
    expires_at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MutateOp {
    Set,
    Append,
    Remove,
    Rollback,
}

impl MutateOp {
    fn parse(text: &str) -> Option<Self> {
        match text {
            "set" => Some(Self::Set),
            "append" => Some(Self::Append),
            "remove" => Some(Self::Remove),
            "rollback" => Some(Self::Rollback),
            _ => None,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Set => "set",
            Self::Append => "append",
            Self::Remove => "remove",
            Self::Rollback => "rollback",
        }
    }
}

#[derive(Debug, Clone)]
struct MutateRequest {
    path_text: String,
    op: MutateOp,
    value: Option<DataValue>,
    expect_hash: Option<String>,
    dry_run: bool,
    confirm_token: Option<String>,
}

#[derive(Debug, Clone)]
struct ResolvedTarget {
    canonical_path: String,
    file: PathBuf,
    cell: CellPath,
    selector: String,
    root: PathBuf,
}

#[derive(Debug, Clone)]
struct Prepared {
    target: ResolvedTarget,
    op: MutateOp,
    base_hash: String,
    new_hash: String,
    plan: WritePlan,
    patch_hash: String,
}

/// Canonical content hash of a cell value (same hash the index and resolve `@meta.hash` carry).
pub(crate) fn value_hash(value: &DataValue) -> String {
    let canonical = canonical_json(&value.to_json());
    codex_index::hash_bytes(canonical.as_bytes())
}

fn hex32(bytes: &[u8; 32]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn grant_hint(identity: &Identity) -> Option<String> {
    if identity.config_hint.as_os_str().is_empty() {
        return None;
    }
    let verb = if identity.is_unknown() {
        "create"
    } else {
        "update"
    };
    Some(format!("{verb} {}", identity.config_hint.display()))
}

fn denied(identity: &Identity, detail: &str) -> ToolError {
    let hint = grant_hint(identity);
    if identity.is_unknown() {
        let path = identity.config_hint.display();
        ToolError::grant_denied(format!("unknown agent: {detail}; create `{path}`"), hint)
    } else {
        ToolError::grant_denied(format!("agent `{}`: {detail}", identity.id), hint)
    }
}

fn parse_request(args: &Map<String, Value>) -> Result<MutateRequest, ToolError> {
    let path_text = match args.get("path") {
        Some(Value::String(text)) => text.clone(),
        Some(_) => return Err(ToolError::validation("argument `path` must be a string")),
        None => return Err(ToolError::validation("missing required argument `path`")),
    };
    let op_text = match args.get("op") {
        Some(Value::String(text)) => text.as_str(),
        Some(_) => return Err(ToolError::validation("argument `op` must be a string")),
        None => return Err(ToolError::validation("missing required argument `op`")),
    };
    let Some(op) = MutateOp::parse(op_text) else {
        return Err(ToolError::validation(format!(
            "unknown op `{op_text}`: expected set, append, remove or rollback"
        )));
    };
    let value = match args.get("value") {
        Some(raw) => Some(DataValue::from_json(raw.clone()).map_err(|reason| {
            ToolError::validation(format!("argument `value` is not a data value: {reason}"))
        })?),
        None => None,
    };
    if op == MutateOp::Rollback && value.is_some() {
        return Err(ToolError::validation("rollback takes no `value`"));
    }
    if op != MutateOp::Rollback && value.is_none() {
        return Err(ToolError::validation(format!(
            "op `{}` requires a `value` argument",
            op.as_str()
        )));
    }
    let expect_hash = match args.get("expect_hash") {
        None | Some(Value::Null) => None,
        Some(Value::String(text)) => Some(text.clone()),
        Some(_) => {
            return Err(ToolError::validation(
                "argument `expect_hash` must be a string",
            ));
        }
    };
    let dry_run = match args.get("dry_run") {
        None | Some(Value::Null) => false,
        Some(Value::Bool(value)) => *value,
        Some(_) => {
            return Err(ToolError::validation(
                "argument `dry_run` must be a boolean",
            ));
        }
    };
    let confirm_token = match args.get("confirm_token") {
        None | Some(Value::Null) => None,
        Some(Value::String(text)) if text.is_empty() => None,
        Some(Value::String(text)) => Some(text.clone()),
        Some(_) => {
            return Err(ToolError::validation(
                "argument `confirm_token` must be a string",
            ));
        }
    };
    Ok(MutateRequest {
        path_text,
        op,
        value,
        expect_hash,
        dry_run,
        confirm_token,
    })
}

fn resolve_target(session: &Session, path_text: &str) -> Result<ResolvedTarget, ToolError> {
    let parsed = session
        .resolve_input_path(path_text)
        .map_err(ToolError::from_codex)?;
    if parsed.root != "config" {
        return Err(ToolError::validation(format!(
            "`{path_text}` is not a writable cell: the root `{}` is read-only for mutate",
            parsed.root
        )));
    }
    let Some(first) = parsed.segments.first() else {
        return Err(ToolError::validation(format!(
            "`{path_text}`: a config address needs a quoted file and a cell path"
        )));
    };
    let raw_file = match &first.kind {
        SegmentKind::Key(key) => key.clone(),
        _ => {
            return Err(ToolError::validation(format!(
                "`{path_text}`: `config` needs a quoted file path"
            )));
        }
    };
    let file = expand_file(&raw_file, session.home(), path_text)?;
    let rest = &parsed.segments[1..];
    if rest.is_empty() {
        return Err(ToolError::validation(format!(
            "`{path_text}`: a config address needs a cell path inside the file"
        )));
    }
    let cell = CellPath {
        root: "root".to_string(),
        segments: rest.to_vec(),
    };
    let selector = selector_for(&cell)?;
    let root = file
        .parent()
        .map(Path::to_path_buf)
        .ok_or_else(|| ToolError::validation(format!("`{path_text}`: the file has no parent")))?;
    Ok(ResolvedTarget {
        canonical_path: parsed.to_string(),
        file,
        cell,
        selector,
        root,
    })
}

fn expand_file(raw: &str, home: &Path, path_text: &str) -> Result<PathBuf, ToolError> {
    if raw == "~" || raw == "$HOME" {
        return Err(ToolError::validation(format!(
            "`{path_text}`: `{raw}` is a directory, not a file path"
        )));
    }
    if let Some(rest) = raw
        .strip_prefix("~/")
        .or_else(|| raw.strip_prefix("$HOME/"))
    {
        let expanded = home.join(rest);
        if !expanded.is_absolute() {
            return Err(ToolError::validation(format!(
                "`{path_text}`: HOME is not an absolute path"
            )));
        }
        return Ok(expanded);
    }
    if raw.starts_with('~') || raw.starts_with('$') {
        return Err(ToolError::validation(format!(
            "`{path_text}`: only `~/…` and `$HOME/…` are expanded"
        )));
    }
    let file = PathBuf::from(raw);
    if !file.is_absolute() {
        return Err(ToolError::validation(format!(
            "`{path_text}`: the file path `{raw}` is not absolute"
        )));
    }
    Ok(file)
}

fn selector_for(cell: &CellPath) -> Result<String, ToolError> {
    let steps = path_steps(cell).map_err(|error| match error.code() {
        ErrorCode::Unsupported => {
            ToolError::validation("the path is not a writable concrete cell path")
        }
        _ => ToolError::from_codex(error),
    })?;
    let mut selector_steps = Vec::with_capacity(steps.len());
    for step in steps {
        match step {
            PathStep::Key(key) => selector_steps.push(SelectorStep::Key(key)),
            PathStep::Index(index) if index >= 0 => {
                selector_steps.push(SelectorStep::Index(index as usize));
            }
            PathStep::Index(_) => {
                return Err(ToolError::validation(
                    "negative array indices are not writable",
                ));
            }
        }
    }
    Ok(format_selector(&selector_steps))
}

fn read_value_bytes(file: &Path, bytes: &[u8], selector: &str) -> Result<DataValue, ToolError> {
    let adapter = adapter_for(file, bytes).map_err(ToolError::from_codex)?;
    let doc = adapter.parse(bytes).map_err(ToolError::from_codex)?;
    doc.value_at_selector(selector).cloned().map_err(|error| {
        if matches!(error.code(), ErrorCode::NotFound | ErrorCode::AnchorGone) {
            ToolError::coded(
                ErrorCode::NotFound,
                format!(
                    "the cell `{selector}` was not found in `{}`",
                    file.display()
                ),
                Some("only existing cells are writable in this milestone".to_string()),
            )
        } else {
            ToolError::from_codex(error)
        }
    })
}

fn read_current_value(target: &ResolvedTarget) -> Result<DataValue, ToolError> {
    let bytes = fs::read(&target.file).map_err(|error| {
        let code = if error.kind() == std::io::ErrorKind::NotFound {
            ErrorCode::NotFound
        } else {
            ErrorCode::NotWritable
        };
        ToolError::coded(
            code,
            format!("cannot read `{}`: {error}", target.file.display()),
            None,
        )
    })?;
    read_value_bytes(&target.file, &bytes, &target.selector)
}

fn effective_operation(
    op: MutateOp,
    old_value: &DataValue,
    value: &DataValue,
) -> Result<(Op, DataValue), ToolError> {
    match op {
        MutateOp::Set => Ok((Op::Set, value.clone())),
        MutateOp::Rollback => Err(ToolError::validation("rollback has no direct operation")),
        MutateOp::Append => {
            let items = match value {
                DataValue::List(items) => {
                    if items.is_empty() {
                        return Err(ToolError::validation("append value list must not be empty"));
                    }
                    items.clone()
                }
                other => vec![other.clone()],
            };
            if items.len() == 1 {
                return Ok((Op::SetAppend, items[0].clone()));
            }
            let DataValue::List(old_items) = old_value else {
                return Err(ToolError::validation(
                    "append with a list value requires a list cell",
                ));
            };
            let mut result = old_items.clone();
            for item in items {
                if !result.iter().any(|existing| existing == &item) {
                    result.push(item);
                }
            }
            Ok((Op::Set, DataValue::List(result)))
        }
        MutateOp::Remove => {
            let items = match value {
                DataValue::List(items) => {
                    if items.is_empty() {
                        return Err(ToolError::validation("remove value list must not be empty"));
                    }
                    items.clone()
                }
                other => vec![other.clone()],
            };
            if items.len() == 1 {
                return Ok((Op::SetRemove, items[0].clone()));
            }
            match old_value {
                DataValue::List(old_items) => {
                    let result: Vec<DataValue> = old_items
                        .iter()
                        .filter(|existing| !items.iter().any(|item| item == *existing))
                        .cloned()
                        .collect();
                    Ok((Op::Set, DataValue::List(result)))
                }
                DataValue::Map(old_map) => {
                    let mut result = old_map.clone();
                    for item in items {
                        let DataValue::Str(key) = item else {
                            return Err(ToolError::validation(
                                "remove from a map requires string keys",
                            ));
                        };
                        result.remove(&key);
                    }
                    Ok((Op::Set, DataValue::Map(result)))
                }
                _ => Err(ToolError::validation(
                    "remove with a list value requires a list or map cell",
                )),
            }
        }
    }
}

fn patch_hash(
    target: &ResolvedTarget,
    op: MutateOp,
    base_hash: &str,
    new_hash: &str,
    plan: &WritePlan,
) -> String {
    let payload = json!({
        "path": target.canonical_path,
        "op": op.as_str(),
        "base_hash": base_hash,
        "new_hash": new_hash,
        "replacement": plan.patch.replacement,
        "result_hash": hex32(&plan.patch.result_hash),
    });
    let canonical = canonical_json(&payload);
    codex_index::hash_bytes(canonical.as_bytes())
}

fn prepare(
    target: &ResolvedTarget,
    req: &MutateRequest,
    opts: &CommitOptions,
) -> Result<Prepared, ToolError> {
    let old_value = read_current_value(target)?;
    let base_hash = value_hash(&old_value);
    let write_target = WriteTarget::new(&target.file, target.cell.clone());
    let (plan, new_hash) = match req.op {
        MutateOp::Rollback => {
            let intent =
                rollback_cell_intent(&write_target, 1, opts).map_err(ToolError::from_codex)?;
            let new_hash = value_hash(&intent.value);
            (intent.plan, new_hash)
        }
        _ => {
            let value = req
                .value
                .as_ref()
                .ok_or_else(|| ToolError::validation("a value is required for this op"))?;
            let (gate_op, gate_value) = effective_operation(req.op, &old_value, value)?;
            let plan_opts = PlanOptions::new(&target.root);
            let plan = plan_write(&write_target, gate_op, &gate_value, &plan_opts)
                .map_err(ToolError::from_codex)?;
            let new_value = read_value_bytes(&target.file, &plan.new_bytes, &target.selector)
                .unwrap_or_else(|_| gate_value.clone());
            let new_hash = value_hash(&new_value);
            (plan, new_hash)
        }
    };
    let patch_hash = patch_hash(target, req.op, &base_hash, &new_hash, &plan);
    Ok(Prepared {
        target: target.clone(),
        op: req.op,
        base_hash,
        new_hash,
        plan,
        patch_hash,
    })
}

fn ensure_confirm_dir(state_root: &Path) -> Result<PathBuf, ToolError> {
    let root = state_root;
    fs::create_dir_all(root).map_err(|error| {
        ToolError::coded(
            ErrorCode::Unavailable,
            format!(
                "cannot create state directory `{}`: {error}",
                root.display()
            ),
            None,
        )
    })?;
    let _ = fs::set_permissions(root, fs::Permissions::from_mode(0o700));
    let dir = root.join(CONFIRM_DIR);
    if let Ok(meta) = fs::symlink_metadata(&dir)
        && meta.file_type().is_symlink()
    {
        return Err(ToolError::coded(
            ErrorCode::UnsafePath,
            format!("confirm-token directory `{}` is a symlink", dir.display()),
            None,
        ));
    }
    fs::create_dir_all(&dir).map_err(|error| {
        ToolError::coded(
            ErrorCode::Unavailable,
            format!(
                "cannot create confirm-token directory `{}`: {error}",
                dir.display()
            ),
            None,
        )
    })?;
    let _ = fs::set_permissions(&dir, fs::Permissions::from_mode(0o700));
    Ok(dir)
}

fn create_confirm_token(
    state_root: &Path,
    identity: &Identity,
    prepared: &Prepared,
    now_unix: i64,
) -> Result<(String, i64), ToolError> {
    let _guard = CONFIRM_LOCK
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    let dir = ensure_confirm_dir(state_root)?;
    let token = generate_token_hex().map_err(ToolError::from_codex)?;
    let expires_at = now_unix.saturating_add(CONFIRM_TTL_S);
    let record = ConfirmRecord {
        version: 1,
        id: token.clone(),
        agent_id: identity.id.clone(),
        path: prepared.target.canonical_path.clone(),
        base_hash: prepared.base_hash.clone(),
        patch_hash: prepared.patch_hash.clone(),
        created_at: now_unix,
        expires_at,
    };
    let text = serde_json::to_string_pretty(&record).map_err(|error| {
        ToolError::validation(format!("cannot serialize confirm token: {error}"))
    })?;
    let path = dir.join(format!("{token}.json"));
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true).mode(0o600);
    let mut file = options.open(&path).map_err(|error| {
        ToolError::coded(
            ErrorCode::Unavailable,
            format!("cannot write confirm token `{}`: {error}", path.display()),
            None,
        )
    })?;
    use std::io::Write;
    file.write_all(text.as_bytes()).map_err(|error| {
        ToolError::coded(
            ErrorCode::Unavailable,
            format!("cannot write confirm token `{}`: {error}", path.display()),
            None,
        )
    })?;
    let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
    Ok((token, CONFIRM_TTL_S))
}

fn token_is_hex(token: &str) -> bool {
    token.len() == 64 && token.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn token_denied(message: impl Into<String>) -> ToolError {
    ToolError::grant_denied(
        message,
        Some("call mutate with `dry_run: true` to obtain a confirm_token".to_string()),
    )
}

fn verify_and_consume_token(
    state_root: &Path,
    identity: &Identity,
    prepared: &Prepared,
    token: &str,
    now_unix: i64,
) -> Result<(), ToolError> {
    let _guard = CONFIRM_LOCK
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    if !token_is_hex(token) {
        return Err(token_denied("unknown confirm token (malformed token)"));
    }
    let dir = ensure_confirm_dir(state_root)?;
    let path = dir.join(format!("{token}.json"));
    let used_path = dir.join(format!("{token}.used"));
    if !path.is_file() {
        if used_path.exists() {
            return Err(token_denied("confirm token was already used (one-shot)"));
        }
        return Err(token_denied(
            "unknown confirm token: no dry run issued this token",
        ));
    }
    let text = fs::read_to_string(&path).map_err(|error| {
        ToolError::coded(
            ErrorCode::Unavailable,
            format!("cannot read confirm token `{}`: {error}", path.display()),
            None,
        )
    })?;
    let record: ConfirmRecord = serde_json::from_str(&text)
        .map_err(|error| token_denied(format!("malformed confirm token state: {error}")))?;
    if record.agent_id != identity.id {
        return Err(token_denied(format!(
            "confirm token belongs to agent `{}`, not `{}`",
            record.agent_id, identity.id
        )));
    }
    if record.path != prepared.target.canonical_path {
        return Err(token_denied(format!(
            "confirm token is bound to `{}`, not `{}`",
            record.path, prepared.target.canonical_path
        )));
    }
    if now_unix >= record.expires_at {
        return Err(token_denied(format!(
            "confirm token expired at {} (now {now_unix})",
            record.expires_at
        )));
    }
    if record.base_hash != prepared.base_hash {
        return Err(ToolError::coded(
            ErrorCode::Conflict,
            format!(
                "base_hash mismatch: token expects {}, current base is {}",
                record.base_hash, prepared.base_hash
            ),
            Some("the file changed since the dry run; dry-run again".to_string()),
        )
        .with_extra("base_hash", Value::String(prepared.base_hash.clone()))
        .with_extra("expected_hash", Value::String(record.base_hash.clone())));
    }
    if record.patch_hash != prepared.patch_hash {
        return Err(token_denied(
            "confirm token does not match these mutate arguments (patch_hash changed)",
        ));
    }
    fs::rename(&path, &used_path).map_err(|error| {
        token_denied(format!(
            "confirm token could not be consumed (already used?): {error}"
        ))
    })?;
    let _ = fs::set_permissions(&used_path, fs::Permissions::from_mode(0o600));
    Ok(())
}

fn action_lines(plan: &WritePlan) -> Vec<Value> {
    plan.render()
        .lines()
        .map(|line| Value::String(line.to_string()))
        .collect()
}

fn plan_warning_strings(plan: &WritePlan) -> Vec<String> {
    plan.warnings
        .iter()
        .map(|warning| warning.to_string())
        .collect()
}

fn render_mutate_text(structured: &Value) -> String {
    let path = structured["path"].as_str().unwrap_or("");
    let op = structured["op"].as_str().unwrap_or("");
    let base_hash = structured["base_hash"].as_str().unwrap_or("");
    let new_hash = structured["new_hash"].as_str().unwrap_or("-");
    let mut out = format!("mutate: {op} {path}\n");
    out.push_str(&format!("base_hash: {base_hash}\n"));
    out.push_str(&format!("new_hash: {new_hash}\n"));
    if structured["dry_run"].as_bool().unwrap_or(false) {
        out.push_str("status: dry_run (nothing written)\n");
    } else if structured["committed"].as_bool().unwrap_or(false) {
        out.push_str("status: committed\n");
    } else {
        out.push_str("status: unchanged\n");
    }
    if let Some(plan) = structured["plan"].as_array() {
        out.push_str("plan:\n");
        for line in plan {
            if let Some(text) = line.as_str() {
                out.push_str("  ");
                out.push_str(text);
                out.push('\n');
            }
        }
    }
    if let Some(token) = structured["confirm_token"].as_str() {
        out.push_str(&format!("confirm_token: {token}\n"));
        if let Some(expires) = structured["expires_in_s"].as_i64() {
            out.push_str(&format!("expires_in_s: {expires}\n"));
        }
    }
    if let Some(warnings) = structured["warnings"].as_array() {
        for warning in warnings {
            if let Some(text) = warning.as_str() {
                out.push_str(&format!("warning: {text}\n"));
            }
        }
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn build_result(
    prepared: &Prepared,
    committed: bool,
    dry_run: bool,
    needs_confirm: bool,
    plan_lines: Option<Vec<Value>>,
    confirm_token: Option<(&str, i64)>,
    warnings: Vec<String>,
    new_hash: &str,
) -> ToolResult {
    let mut object = Map::new();
    object.insert("ok".to_string(), Value::Bool(true));
    object.insert(
        "path".to_string(),
        Value::String(prepared.target.canonical_path.clone()),
    );
    object.insert(
        "op".to_string(),
        Value::String(prepared.op.as_str().to_string()),
    );
    object.insert(
        "base_hash".to_string(),
        Value::String(prepared.base_hash.clone()),
    );
    object.insert("new_hash".to_string(), Value::String(new_hash.to_string()));
    object.insert(
        "patch_hash".to_string(),
        Value::String(prepared.patch_hash.clone()),
    );
    object.insert("committed".to_string(), Value::Bool(committed));
    object.insert("dry_run".to_string(), Value::Bool(dry_run));
    object.insert("needs_confirm".to_string(), Value::Bool(needs_confirm));
    if let Some(lines) = plan_lines {
        object.insert("plan".to_string(), Value::Array(lines));
    }
    if let Some((token, expires_in_s)) = confirm_token {
        object.insert(
            "confirm_token".to_string(),
            Value::String(token.to_string()),
        );
        object.insert("expires_in_s".to_string(), Value::from(expires_in_s));
    }
    object.insert(
        "warnings".to_string(),
        Value::Array(warnings.into_iter().map(Value::String).collect()),
    );
    object.insert("ttlMs".to_string(), Value::from(0));
    object.insert(
        "cacheScope".to_string(),
        Value::String("private".to_string()),
    );
    let structured = Value::Object(object);
    let text = render_mutate_text(&structured);
    ToolResult::ok(structured, text)
}

fn should_replan(error: &CodexError, replanned: bool) -> bool {
    error.code() == ErrorCode::Conflict
        && !replanned
        && !error
            .to_payload()
            .message
            .starts_with("overwritten_by_other")
}

/// Execute one `mutate` tool call.
pub(crate) fn execute(
    session: &Session,
    identity: &Identity,
    args: &Map<String, Value>,
    now_unix: i64,
) -> Result<ToolResult, ToolError> {
    let request = parse_request(args)?;
    let target = resolve_target(session, &request.path_text)?;
    let inside = identity.operator || identity.target_allowed(&target.file);
    let policy = identity
        .agent
        .as_ref()
        .map(|agent| agent.confirm)
        .unwrap_or(ConfirmPolicy::Always);
    if !identity.operator {
        if !identity.write_granted() {
            return Err(denied(identity, "write access is not granted"));
        }
        if !inside && policy == ConfirmPolicy::Never {
            return Err(denied(
                identity,
                &format!(
                    "write access to `{}` outside roots is not granted (confirm = never)",
                    target.canonical_path
                ),
            ));
        }
    }
    let needs_confirm = !identity.operator
        && (policy == ConfirmPolicy::Always || (!inside && policy == ConfirmPolicy::OutsideRoots));
    let state_root = session.state_root();
    let state = StateDir::at(&state_root).map_err(|error| {
        ToolError::coded(
            ErrorCode::Unavailable,
            format!(
                "cannot open state directory `{}`: {error}",
                state_root.display()
            ),
            None,
        )
    })?;
    let opts = CommitOptions::new(state.clone(), identity.id.clone(), now_millis(now_unix));
    let mut prepared = prepare(&target, &request, &opts)?;

    if let Some(expected) = &request.expect_hash
        && !expected.eq_ignore_ascii_case(&prepared.base_hash)
    {
        return Err(ToolError::coded(
            ErrorCode::Conflict,
            format!(
                "expect_hash mismatch: expected {expected}, current base hash is {}",
                prepared.base_hash
            ),
            Some("re-read the cell or dry-run; nothing was written".to_string()),
        )
        .with_extra("base_hash", Value::String(prepared.base_hash.clone()))
        .with_extra("expected_hash", Value::String(expected.clone())));
    }

    if request.dry_run {
        let mut warnings = plan_warning_strings(&prepared.plan);
        let mut token_out: Option<(String, i64)> = None;
        if needs_confirm {
            let (token, expires_in_s) =
                create_confirm_token(&state_root, identity, &prepared, now_unix)?;
            warnings.push(format!("confirm_token={token}"));
            token_out = Some((token, expires_in_s));
        }
        let token_pair = token_out
            .as_ref()
            .map(|(token, expires)| (token.as_str(), *expires));
        return Ok(build_result(
            &prepared,
            false,
            true,
            needs_confirm,
            Some(action_lines(&prepared.plan)),
            token_pair,
            warnings,
            &prepared.new_hash,
        ));
    }

    if needs_confirm && request.confirm_token.is_none() {
        return Err(ToolError::coded(
            ErrorCode::NeedsConfirm,
            format!(
                "write to `{}` requires confirmation (confirm = {})",
                prepared.target.canonical_path,
                policy.as_str()
            ),
            Some(
                "call mutate with `dry_run: true` first to obtain a confirm_token, then retry with the same arguments and `dry_run: false`; nothing was written"
                    .to_string(),
            ),
        )
        .with_extra("path", Value::String(prepared.target.canonical_path.clone()))
        .with_extra("op", Value::String(prepared.op.as_str().to_string()))
        .with_extra("base_hash", Value::String(prepared.base_hash.clone()))
        .with_extra("patch_hash", Value::String(prepared.patch_hash.clone()))
        .with_extra("expires_in_s", Value::from(CONFIRM_TTL_S))
        .with_extra("needs_confirm", Value::Bool(true)));
    }

    let mut warnings = plan_warning_strings(&prepared.plan);
    if let Some(token) = &request.confirm_token {
        verify_and_consume_token(&state_root, identity, &prepared, token, now_unix)?;
        warnings.push(format!("confirm_token={token}"));
    }

    let write_target = WriteTarget::new(&target.file, target.cell.clone());
    let bound = request.expect_hash.is_some() || request.confirm_token.is_some();
    let mut replanned = false;
    let (committed, new_hash) = loop {
        let outcome_result = if request.op == MutateOp::Rollback {
            rollback_cell(&write_target, 1, &opts)
        } else {
            commit_plan(&prepared.plan, &opts)
        };
        match outcome_result {
            Ok(CommitOutcome::Committed(_record)) => {
                let fresh = read_current_value(&prepared.target)
                    .map(|value| value_hash(&value))
                    .unwrap_or_else(|_| prepared.new_hash.clone());
                break (true, fresh);
            }
            Ok(CommitOutcome::Unchanged) => {
                break (false, prepared.base_hash.clone());
            }
            Err(error) if !bound && should_replan(&error, replanned) => {
                replanned = true;
                prepared = prepare(&prepared.target, &request, &opts)?;
                warnings = plan_warning_strings(&prepared.plan);
            }
            Err(error) => return Err(ToolError::from_codex(error)),
        }
    };
    let new_hash = if committed {
        new_hash
    } else {
        prepared.new_hash.clone()
    };
    Ok(build_result(
        &prepared, committed, false, false, None, None, warnings, &new_hash,
    ))
}

fn now_millis(now_unix: i64) -> u64 {
    u64::try_from(now_unix)
        .ok()
        .and_then(|seconds| seconds.checked_mul(1000))
        .unwrap_or_else(|| {
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|duration| duration.as_millis() as u64)
                .unwrap_or(0)
        })
}
