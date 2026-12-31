//! The write verbs: `codex set <addr> (=|+=|-=) <value>` and `codex rollback` (§24.1, §24.6).
//!
//! Flow for `set`: resolve the address ([`crate::addr`]) → parse the value ([`crate::literal`]) →
//! `plan_write` (the gate: §24.8 refusals, W1–W7) → `--dry-run` prints the T104 rendering
//! (`render_plan` / `WritePlan::to_json`) and writes nothing → else `commit_plan`. **One re-plan
//! on `E_CONFLICT`** (§9.4's default for `mutate`): a CAS conflict re-reads the file and re-plans
//! once; a second conflict, or a post-rename `overwritten_by_other`, is surfaced as the error.
//!
//! Flow for `rollback <addr> [-n N]`: `rollback_cell_intent` (the re-application plan, D20) →
//! `--dry-run` renders the plan with a `dry-run (rollback):` header → else commits it through the
//! shared `commit_request` path with `op = "rollback"`. `rollback --file <path>@<hash>`:
//! `rollback_file_preview` for `--dry-run` (a merged/bytes report) or `rollback_file` to commit.
//!
//! Outputs (pinned by `tests/write.rs`):
//!
//! * text — `committed: <addr> on <file> (epoch N, <old16> -> <new16>)` + `  warning: <Warning>`
//!   lines; `unchanged: <addr> on <file> — nothing to write`; `rollback: <addr> restored to
//!   <value> (epoch N, <old16> -> <new16>)`; `rollback: <file> restored (epoch N, …)`;
//!   `nothing to revert: <file>`; `--dry-run` as T104 renders it (`dry-run (rollback): <addr>`
//!   header for a cell rollback; `dry-run (rollback --file): <file>` + a bytes line for a file
//!   restore).
//! * `--json` — sorted keys, two-space pretty + newline: `{cell, epoch, file, (file_restore),
//!   new_hash, old_hash, op, status, warnings}` (`status`: `committed` | `unchanged` | `dry-run`;
//!   `cell` is the address as given, `null` for a file restore; warnings `[{kind, message}]`).
//!   A dry-run of `set`/`rollback <addr>` reuses T104's `WritePlan::to_json()` shape.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use codex_proto::{CodexError, DataValue, ErrorCode, ErrorPayload};
use codex_write::{
    CommitOptions, CommitOutcome, CommitRecord, Op, PlanOptions, StateDir, Warning, WriteTarget,
    commit_plan, plan_write, render_plan, rollback_cell, rollback_cell_intent, rollback_file,
    rollback_file_preview,
};
use serde_json::Value;

use crate::addr::Address;
use crate::addr::{AddressEnv, resolve};
use crate::literal::parse_value;

fn usage_error(message: impl Into<String>, hint: impl Into<String>) -> CodexError {
    CodexError::Coded(ErrorPayload::new(ErrorCode::Parse, message).with_hint(hint))
}

fn commit_options() -> Result<CommitOptions, CodexError> {
    let state = StateDir::discover()?;
    let agent = std::env::var("CODEX_AGENT").unwrap_or_else(|_| "codex-cli".to_string());
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    Ok(CommitOptions::new(state, agent, ts))
}

fn short_hex(hash: &[u8; 32]) -> String {
    hex(hash).chars().take(16).collect()
}

fn hex(hash: &[u8; 32]) -> String {
    hash.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn warning_kind(warning: &Warning) -> &'static str {
    match warning {
        Warning::MultiWriter { .. } => "multi-writer",
        Warning::NoOp { .. } => "no-op",
        _ => "warning",
    }
}

fn warnings_array(warnings: &[Warning], record_warnings: &[String]) -> Value {
    let mut out = Vec::new();
    for warning in warnings {
        let mut entry = BTreeMap::new();
        entry.insert(
            "kind".to_string(),
            Value::String(warning_kind(warning).to_string()),
        );
        entry.insert("message".to_string(), Value::String(warning.to_string()));
        out.push(Value::Object(entry.into_iter().collect()));
    }
    for warning in record_warnings {
        let mut entry = BTreeMap::new();
        entry.insert("kind".to_string(), Value::String("metadata".to_string()));
        entry.insert("message".to_string(), Value::String(warning.clone()));
        out.push(Value::Object(entry.into_iter().collect()));
    }
    Value::Array(out)
}

fn warning_lines(warnings: &[Warning], record_warnings: &[String]) -> String {
    let mut out = String::new();
    for warning in warnings {
        out.push_str(&format!("  warning: {warning}\n"));
    }
    for warning in record_warnings {
        out.push_str(&format!("  warning: {warning}\n"));
    }
    out
}

fn pretty(map: BTreeMap<String, Value>) -> String {
    let mut text = serde_json::to_string_pretty(&map).unwrap_or_else(|_| "{}".to_string());
    text.push('\n');
    text
}

fn committed_json(
    cell: Option<&str>,
    record: &CommitRecord,
    warnings: &[Warning],
    file_restore: bool,
) -> String {
    let mut map = BTreeMap::new();
    map.insert(
        "cell".to_string(),
        cell.map(|c| Value::String(c.to_string()))
            .unwrap_or(Value::Null),
    );
    map.insert("epoch".to_string(), Value::Number(record.epoch.into()));
    map.insert(
        "file".to_string(),
        Value::String(record.canonical_path.display().to_string()),
    );
    if file_restore {
        map.insert("file_restore".to_string(), Value::Bool(true));
    }
    map.insert("new_hash".to_string(), Value::String(hex(&record.new_hash)));
    map.insert("old_hash".to_string(), Value::String(hex(&record.old_hash)));
    map.insert("op".to_string(), Value::String(record.op.to_string()));
    map.insert("status".to_string(), Value::String("committed".to_string()));
    map.insert(
        "warnings".to_string(),
        warnings_array(warnings, &record.warnings),
    );
    pretty(map)
}

fn unchanged_json(cell: Option<&str>, file: &Path, op: &str, file_restore: bool) -> String {
    let mut map = BTreeMap::new();
    map.insert(
        "cell".to_string(),
        cell.map(|c| Value::String(c.to_string()))
            .unwrap_or(Value::Null),
    );
    map.insert("epoch".to_string(), Value::Null);
    map.insert(
        "file".to_string(),
        Value::String(file.display().to_string()),
    );
    if file_restore {
        map.insert("file_restore".to_string(), Value::Bool(true));
    }
    map.insert("new_hash".to_string(), Value::Null);
    map.insert("old_hash".to_string(), Value::Null);
    map.insert("op".to_string(), Value::String(op.to_string()));
    map.insert("status".to_string(), Value::String("unchanged".to_string()));
    map.insert("warnings".to_string(), Value::Array(Vec::new()));
    pretty(map)
}

fn dry_run_file_json(
    file: &Path,
    disk_bytes: u64,
    merged_bytes: u64,
    base_hash: &[u8; 32],
    result_hash: &[u8; 32],
) -> String {
    let mut map = BTreeMap::new();
    map.insert("base_hash".to_string(), Value::String(hex(base_hash)));
    map.insert(
        "file".to_string(),
        Value::String(file.display().to_string()),
    );
    map.insert("file_restore".to_string(), Value::Bool(true));
    map.insert(
        "merged_bytes".to_string(),
        Value::Number(merged_bytes.into()),
    );
    map.insert("old_bytes".to_string(), Value::Number(disk_bytes.into()));
    map.insert("result_hash".to_string(), Value::String(hex(result_hash)));
    map.insert("status".to_string(), Value::String("dry-run".to_string()));
    pretty(map)
}

fn value_summary(value: &DataValue) -> String {
    match value {
        DataValue::Str(text) => text.clone(),
        other => other.to_json().to_string(),
    }
}

/// The result of one `set` cell operation through the gate (T116: also used by `codex run`).
pub(crate) enum SetOutcome {
    /// A commit was recorded; `warnings` are the plan's warnings.
    Committed {
        /// The commit record.
        record: CommitRecord,
        /// The plan's warnings (rendered with the record's warnings by the CLI).
        warnings: Vec<Warning>,
    },
    /// The plan was a no-op (`INV1`).
    Unchanged {
        /// The resolved file.
        file: PathBuf,
    },
    /// `--dry-run`: the plan, not committed.
    DryRun {
        /// The planned write.
        plan: codex_write::WritePlan,
    },
    /// A write through the shared `Adapter` path (zsh / bash rc files and the ENV surfaces, T170),
    /// planned and committed through the write gate (T179: the adapters are registered, so the
    /// commit records a `.codex-state` history entry and `rollback` restores it).
    Adapter {
        /// The planned write.
        plan: codex_formats::AdapterPlan,
        /// Whether the plan was committed.
        committed: bool,
    },
}

/// The root the ENV configuration surfaces are written against: the codex config home, so a
/// real `/etc/environment` (or any temp fixture elsewhere) is outside it and needs the explicit
/// outside-roots consent (`--allow-outside-state`).
pub(crate) fn env_surface_root() -> PathBuf {
    if let Some(dirs) = std::env::var_os("CODEX_CONFIG_HOME").filter(|value| !value.is_empty()) {
        return PathBuf::from(dirs);
    }
    if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home).join(".config/codex");
    }
    PathBuf::from(".")
}

/// Plan + (unless dry-run) commit one write through the gate for a shell / env adapter file
/// (`codex_formats::adapter_for_path` names zsh, bash and env surfaces; T179 registers them in
/// `codex_write::select::all()`, so the commit goes through the gate's history and rollback).
/// `None` when the file is not one of those (the gate handles it).
fn adapter_set_cell(
    address: &Address,
    op: Op,
    value: &DataValue,
    dry_run: bool,
    break_link: bool,
    allow_outside: bool,
) -> Option<Result<SetOutcome, CodexError>> {
    codex_formats::adapter_for_path(&address.file)?;
    let root = if codex_formats::is_env_surface(&address.file) {
        env_surface_root()
    } else {
        address.root.clone()
    };
    let target = WriteTarget::new(&address.file, address.cell.clone());
    Some(set_target_cell(
        &target,
        &root,
        op,
        value,
        dry_run,
        break_link,
        allow_outside,
    ))
}

fn adapter_plan_of(plan: &codex_write::WritePlan) -> codex_formats::AdapterPlan {
    codex_formats::AdapterPlan {
        adapter: plan.adapter.to_string(),
        file: plan.file.clone(),
        cell: plan.cell.clone(),
        base_hash: plan.old_bytes_hash,
        new_bytes: plan.new_bytes.clone(),
        new_hash: plan.new_bytes_hash,
        patch: plan.patch.clone(),
    }
}

/// The consent hint the shell / env adapter path has always carried: an outside-root refusal
/// names `--allow-outside-state` (convergence A tests pin the wording).
fn consent_hint(error: CodexError, allow_outside: bool) -> CodexError {
    if allow_outside {
        return error;
    }
    match error {
        CodexError::Coded(mut payload) if payload.code == ErrorCode::UnsafePath => {
            if !payload.message.contains("--allow-outside-state") {
                payload.message = format!(
                    "{} (consent: re-run with --allow-outside-state)",
                    payload.message
                );
            }
            CodexError::Coded(payload)
        }
        other => other,
    }
}

/// Plan and (unless dry-run) commit one target through the gate, with the §9.4 one re-plan on a
/// CAS `E_CONFLICT`. The outcome for a shell / env adapter target is rendered as before.
fn set_target_cell(
    target: &WriteTarget,
    root: &Path,
    op: Op,
    value: &DataValue,
    dry_run: bool,
    break_link: bool,
    allow_outside: bool,
) -> Result<SetOutcome, CodexError> {
    let plan_opts = PlanOptions::new(root)
        .with_break_link(break_link)
        .with_allow_outside_state(allow_outside);
    let mut replanned = false;
    loop {
        let plan = plan_write(target, op, value, &plan_opts)
            .map_err(|error| consent_hint(error, allow_outside))?;
        if dry_run {
            return Ok(SetOutcome::Adapter {
                plan: adapter_plan_of(&plan),
                committed: false,
            });
        }
        let opts = commit_options()?;
        match commit_plan(&plan, &opts) {
            Ok(CommitOutcome::Committed(_record)) => {
                return Ok(SetOutcome::Adapter {
                    plan: adapter_plan_of(&plan),
                    committed: true,
                });
            }
            Ok(CommitOutcome::Unchanged) => {
                return Ok(SetOutcome::Unchanged {
                    file: plan.file.clone(),
                });
            }
            Err(err) if should_replan(&err, replanned) => {
                replanned = true;
            }
            Err(err) => return Err(consent_hint(err, allow_outside)),
        }
    }
}

/// Remove a variable from a shell rc file or env surface through the gate (`config env unset`).
pub(crate) fn unset_file_cell(
    file: &Path,
    cell: &codex_proto::CellPath,
    root: &Path,
    dry_run: bool,
    allow_outside: bool,
) -> Result<SetOutcome, CodexError> {
    let target = WriteTarget::new(file, cell.clone());
    set_target_cell(
        &target,
        root,
        Op::SetRemove,
        &DataValue::Str(String::new()),
        dry_run,
        false,
        allow_outside,
    )
}

/// Resolve one address, plan it through the write gate, commit it (one re-plan on the §9.4 CAS
/// `E_CONFLICT`), or return the plan on `dry_run`. Shared by `codex set` and `codex run` `set`.
pub(crate) fn set_cell(
    addr: &str,
    op: Op,
    value: DataValue,
    dry_run: bool,
    break_link: bool,
    allow_outside: bool,
) -> Result<SetOutcome, CodexError> {
    let env = AddressEnv::from_env();
    let address = resolve(addr, &env)?;
    // the zsh / bash rc adapters and the ENV surfaces are registered in the gate's registry
    // (T179) and commit through the gate too; their outcomes keep the adapter rendering
    if let Some(outcome) =
        adapter_set_cell(&address, op, &value, dry_run, break_link, allow_outside)
    {
        return outcome;
    }
    let target = WriteTarget::new(&address.file, address.cell.clone());
    let plan_opts = PlanOptions::new(&address.root)
        .with_break_link(break_link)
        .with_allow_outside_state(allow_outside);
    let mut replanned = false;
    loop {
        let plan = plan_write(&target, op, &value, &plan_opts)?;
        if dry_run {
            return Ok(SetOutcome::DryRun { plan });
        }
        let opts = commit_options()?;
        match commit_plan(&plan, &opts) {
            Ok(CommitOutcome::Committed(record)) => {
                return Ok(SetOutcome::Committed {
                    record,
                    warnings: plan.warnings.clone(),
                });
            }
            Ok(CommitOutcome::Unchanged) => {
                return Ok(SetOutcome::Unchanged {
                    file: plan.file.clone(),
                });
            }
            Err(err) if should_replan(&err, replanned) => {
                replanned = true;
            }
            Err(err) => return Err(err),
        }
    }
}

/// Run `codex set <addr> (=|+=|-=) <value>`.
pub(crate) fn run_set(
    addr: &str,
    op_text: &str,
    value_text: &str,
    dry_run: bool,
    json: bool,
    break_link: bool,
    allow_outside: bool,
) -> Result<String, CodexError> {
    let op = match op_text {
        "=" => Op::Set,
        "+=" => Op::SetAppend,
        "-=" => Op::SetRemove,
        other => {
            return Err(usage_error(
                format!("the operator must be `=`, `+=` or `-=`, not `{other}`"),
                "codex set <addr> (=|+=|-=) <value>",
            ));
        }
    };
    let value = parse_value(value_text)?;
    let outcome = set_cell(addr, op, value, dry_run, break_link, allow_outside)?;
    render_outcome(addr, op, &outcome, json)
}

/// Render one `set` outcome (text or `--json`); shared by `codex set` and `config env unset`.
pub(crate) fn render_outcome(
    addr: &str,
    op: Op,
    outcome: &SetOutcome,
    json: bool,
) -> Result<String, CodexError> {
    match outcome {
        SetOutcome::DryRun { plan } => Ok(if json {
            plan.to_json()
        } else {
            render_plan(plan)
        }),
        SetOutcome::Committed { record, warnings } => Ok(if json {
            committed_json(Some(addr), record, warnings, false)
        } else {
            format!(
                "committed: {addr} on {} (epoch {}, {} -> {})\n{}",
                record.file.display(),
                record.epoch,
                short_hex(&record.old_hash),
                short_hex(&record.new_hash),
                warning_lines(warnings, &record.warnings)
            )
        }),
        SetOutcome::Unchanged { file } => Ok(if json {
            unchanged_json(Some(addr), file, record_op(op), false)
        } else {
            format!(
                "unchanged: {addr} on {} — nothing to write\n",
                file.display()
            )
        }),
        SetOutcome::Adapter { plan, committed } => {
            if !committed {
                Ok(if json {
                    serde_json::json!({
                        "dry_run": true,
                        "adapter": plan.adapter,
                        "file": plan.file.display().to_string(),
                        "cell": plan.cell,
                        "replacement": plan.patch.replacement,
                        "anchor": plan.patch.anchor.kind.as_str(),
                        "selector": plan.patch.anchor.selector,
                    })
                    .to_string()
                } else {
                    codex_formats::render_adapter_plan(plan)
                })
            } else {
                Ok(if json {
                    serde_json::json!({
                        "committed": true,
                        "adapter": plan.adapter,
                        "file": plan.file.display().to_string(),
                        "cell": plan.cell,
                        "old_hash": short_hex(&plan.base_hash),
                        "new_hash": short_hex(&plan.new_hash),
                    })
                    .to_string()
                } else {
                    format!(
                        "committed: {addr} on {} (adapter {}, anchor {} `{}`, {} -> {})\n",
                        plan.file.display(),
                        plan.adapter,
                        plan.patch.anchor.kind.as_str(),
                        plan.patch.anchor.selector,
                        short_hex(&plan.base_hash),
                        short_hex(&plan.new_hash),
                    )
                })
            }
        }
    }
}

fn record_op(op: Op) -> &'static str {
    match op {
        Op::Set => "set",
        Op::SetAppend => "append",
        Op::SetRemove => "remove",
        Op::Rollback => "rollback",
    }
}

/// §9.4's one re-plan: a CAS `E_CONFLICT` before the rename is retried once against fresh bytes;
/// a post-rename `overwritten_by_other` or a second conflict is surfaced.
fn should_replan(err: &CodexError, replanned: bool) -> bool {
    err.code() == ErrorCode::Conflict
        && !replanned
        && !err.to_payload().message.starts_with("overwritten_by_other")
}

/// Run `codex rollback <addr> [-n N]` or `codex rollback --file <path>@<hash>`.
pub(crate) fn run_rollback(
    addr: Option<&str>,
    file_spec: Option<&str>,
    steps: u32,
    dry_run: bool,
    json: bool,
) -> Result<String, CodexError> {
    match (addr, file_spec) {
        (Some(addr), None) => rollback_cell_cmd(addr, steps, dry_run, json),
        (None, Some(spec)) => rollback_file_cmd(spec, dry_run, json),
        _ => Err(usage_error(
            "give either a cell address or `--file <path>@<hash>`",
            "codex rollback <addr> [-n N] | codex rollback --file <path>@<hash>",
        )),
    }
}

fn rollback_cell_cmd(
    addr: &str,
    steps: u32,
    dry_run: bool,
    json: bool,
) -> Result<String, CodexError> {
    let env = AddressEnv::from_env();
    let address = resolve(addr, &env)?;
    let target = WriteTarget::new(&address.file, address.cell.clone());
    let opts = commit_options()?;
    let intent = rollback_cell_intent(&target, steps, &opts)?;
    if dry_run {
        return Ok(if json {
            intent.plan.to_json()
        } else {
            format!("dry-run (rollback): {addr}\n{}", render_plan(&intent.plan))
        });
    }
    // The intent gives the target value and the dry-run/first-op plan; the real commit is
    // `rollback_cell`, which applies the whole inverse-delta op sequence (each through the gate,
    // each committed with `op = "rollback"`).
    let warnings = intent.plan.warnings.clone();
    match rollback_cell(&target, steps, &opts)? {
        CommitOutcome::Committed(record) => Ok(if json {
            committed_json(Some(addr), &record, &warnings, false)
        } else {
            format!(
                "rollback: {addr} restored to {} (epoch {}, {} -> {})\n{}",
                value_summary(&intent.value),
                record.epoch,
                short_hex(&record.old_hash),
                short_hex(&record.new_hash),
                warning_lines(&warnings, &record.warnings)
            )
        }),
        CommitOutcome::Unchanged => Ok(if json {
            unchanged_json(Some(addr), &intent.file, "rollback", false)
        } else {
            format!(
                "unchanged: {addr} on {} — nothing to write\n",
                intent.file.display()
            )
        }),
    }
}

fn rollback_file_cmd(spec: &str, dry_run: bool, json: bool) -> Result<String, CodexError> {
    let Some((path_text, hash)) = spec.rsplit_once('@') else {
        return Err(usage_error(
            format!("`{spec}` is not `<path>@<hash>`"),
            "codex rollback --file <path>@<hash>; the hash is the blake3 of a snapshot (64 hex) \
             or its 16-hex prefix",
        ));
    };
    if path_text.is_empty() || hash.is_empty() {
        return Err(usage_error(
            format!("`{spec}` is not `<path>@<hash>`"),
            "codex rollback --file <path>@<hash>; the hash is the blake3 of a snapshot (64 hex) \
             or its 16-hex prefix",
        ));
    }
    let path = PathBuf::from(path_text);
    let opts = commit_options()?;
    if dry_run {
        match rollback_file_preview(&path, hash, &opts)? {
            codex_write::RollbackPreview::NothingToRevert { file } => Ok(if json {
                unchanged_json(None, &file, "rollback", true)
            } else {
                format!("nothing to revert: {}\n", file.display())
            }),
            codex_write::RollbackPreview::Merged {
                file,
                disk_bytes,
                merged_bytes,
                base_hash,
                result_hash,
                ..
            } => Ok(if json {
                dry_run_file_json(&file, disk_bytes, merged_bytes, &base_hash, &result_hash)
            } else {
                format!(
                    "dry-run (rollback --file): {}\n  merged: {disk_bytes} -> {merged_bytes} \
                     bytes ({} -> {})\n  nothing written (dry-run)\n",
                    file.display(),
                    short_hex(&base_hash),
                    short_hex(&result_hash)
                )
            }),
        }
    } else {
        match rollback_file(&path, hash, &opts)? {
            CommitOutcome::Committed(record) => Ok(if json {
                committed_json(None, &record, &[], true)
            } else {
                format!(
                    "rollback: {} restored (epoch {}, {} -> {})\n{}",
                    record.file.display(),
                    record.epoch,
                    short_hex(&record.old_hash),
                    short_hex(&record.new_hash),
                    warning_lines(&[], &record.warnings)
                )
            }),
            CommitOutcome::Unchanged => {
                let canonical = std::fs::canonicalize(&path).unwrap_or(path);
                Ok(if json {
                    unchanged_json(None, &canonical, "rollback", true)
                } else {
                    format!("nothing to revert: {}\n", canonical.display())
                })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use codex_proto::ErrorCode;

    fn coded(code: ErrorCode, message: &str) -> CodexError {
        CodexError::Coded(ErrorPayload::new(code, message))
    }

    #[test]
    fn replan_rule() {
        // A CAS conflict (before the rename) is retried once.
        let cas = coded(
            ErrorCode::Conflict,
            "conflict: the file changed since the plan",
        );
        assert!(should_replan(&cas, false));
        // A second conflict is surfaced.
        assert!(!should_replan(&cas, true));
        // A post-rename overwrite is never re-planned.
        let overwritten = coded(
            ErrorCode::Conflict,
            "overwritten_by_other: post-rename verification failed",
        );
        assert!(!should_replan(&overwritten, false));
        // Other codes are not re-planned.
        assert!(!should_replan(&coded(ErrorCode::Validation, "x"), false));
        assert!(!should_replan(&coded(ErrorCode::Busy, "x"), false));
    }
}
