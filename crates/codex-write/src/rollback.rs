//! Rollback (§24.6, §24.1's `rollback path`, D20): a cell rollback is a **re-application intent**
//! planned against the current content, and `rollback --file path@hash` is a **three-way restore**
//! through the same §24.4 validation and §24.5 commit sequence.
//!
//! Side effects are **not** undone: a rollback restores configuration bytes; it never undoes a
//! `brew` install or an `exec` (§24.6 says so in the CLI help; that text is T107's).
//!
//! # Cell rollback (D20)
//!
//! `rollback <cell> [steps]` reads the cell's history ([`crate::history`]), takes the value from
//! `steps` commits back (the `prev` of that entry), and runs the full gate — `plan_write` with
//! `Op::Set` and that value against the file **as it is now** — then commits the plan with the
//! history op `"rollback"`. The old value is therefore re-applied into the current file: comments,
//! reordering and any third-party edits elsewhere stay intact, and if the value no longer fits
//! the current shape the gate's `E_VALIDATION` (or `E_CONFLICT` for a vanished/anchor-gone
//! cell) refuses the write and the file is untouched.
//!
//! # Whole-file rollback (three-way, round-14)
//!
//! `rollback --file path@hash` resolves `hash` (a full 64-hex hash, or a prefix — 16 hex is the
//! usual handle) to a history entry of the file and builds the three inputs of the merge:
//!
//! * `ancestor` = the entry's **post-commit** snapshot (`new_hash`),
//! * `ours` = the entry's **pre-commit** snapshot (`old_hash`) — the bytes we want back,
//! * `theirs` = the file on disk now.
//!
//! `diff3(ancestor, ours, theirs)` keeps edits made by anyone else since our write and reverts
//! ours. A hunk conflict stops with `E_CONFLICT` and shows the hunk; a clean merge that no longer
//! re-parses through the adapter is `E_VALIDATION` with the adapter's span (structural
//! corruption without a text conflict). The merged bytes then go through the W1–W7 checks and
//! are committed as a [`CommitRequest`] with `op = "rollback"` — the same lock / CAS / temp /
//! metadata / durability / snapshot / rename / verify / publish path as a `set`.
//!
//! When the result equals the bytes already on disk (`theirs == ours`, or the merge reconstructs
//! disk) there is nothing to revert: the outcome is [`CommitOutcome::Unchanged`] — nothing is
//! written and nothing is published; the CLI (T107) prints "nothing to revert".

use std::path::{Path, PathBuf};

use codex_formats::{Op, PARSE_CAP, content_hash};
use codex_proto::{CodexError, DataValue, ErrorCode, ErrorPayload};

use crate::commit::{CommitOptions, CommitOutcome, CommitRequest, commit_request};
use crate::gate::{PlanOptions, WriteTarget, plan_write};
use crate::history::{commits_for, history};
use crate::refusals::expand_and_check;
use crate::{bytes_hex, coded_payload, error, error_hint};

/// The intent of a cell rollback: the gate's plan for re-applying the previous value, the value
/// itself and the epoch it came from. `rollback_cell` commits this; the CLI's `--dry-run` renders
/// the plan without committing.
#[derive(Debug, Clone, PartialEq)]
pub struct RollbackIntent {
    /// The canonical file.
    pub file: PathBuf,
    /// The gate's plan (`Op::Set` of the previous value against the current bytes).
    pub plan: crate::gate::WritePlan,
    /// The previous value being re-applied.
    pub value: DataValue,
    /// The epoch of the commit the value is taken from.
    pub epoch: u64,
}

/// The preview of a three-way file restore: the merged bytes (validated) or the fact that there
/// is nothing to revert.
#[derive(Debug, Clone, PartialEq)]
pub enum RollbackPreview {
    /// The merge produced new bytes ready to commit.
    Merged {
        /// The canonical file.
        file: PathBuf,
        /// Byte count on disk (`theirs`).
        disk_bytes: u64,
        /// Byte count of the merged result.
        merged_bytes: u64,
        /// `blake3` of the bytes on disk (the CAS base).
        base_hash: [u8; 32],
        /// `blake3` of the merged bytes.
        result_hash: [u8; 32],
        /// The merged bytes.
        merged: Vec<u8>,
    },
    /// The file already equals the restore target (or the merge reconstructs disk): nothing to
    /// revert.
    NothingToRevert {
        /// The canonical file.
        file: PathBuf,
    },
}

/// The resolved inverse plan of a cell rollback: the target value, the epoch it came from and the
/// ordered inverse ops to apply (one or more `SetRemove`/`SetAppend`, or a single `Set`).
struct CellRollbackPlan {
    file: PathBuf,
    target: DataValue,
    ops: Vec<(Op, DataValue)>,
    epoch: u64,
}

/// Compute the inverse ops for `rollback <cell> [steps]` (D20 made exact — re-application by
/// inverse delta):
///
/// * target = the value `steps` touching commits back (`history[steps-1].prev`).
/// * `current` = the cell's value in the file on disk now.
/// * **delta-inverse**: when restoring `target` from `current` is a pure list removal
///   (`current` minus elements → `target`), each removed element becomes `Op::SetRemove`; a pure
///   list addition (appending elements to `current` → `target`, in order) becomes one
///   `Op::SetAppend` per element; a pure map key removal/addition becomes `Op::SetRemove` of the
///   key string / `Op::SetAppend` of the single-entry map. Applicable at `steps = 1` only when the
///   entry's op is `"append"` or `"remove"` (a delta commit); at `steps > 1` for any entry.
/// * **anything else** (mixed add + remove, a changed map value, reordering, a non-list/map
///   value, an `op = "set"` commit at `steps = 1`) → the single old `Op::Set(target)`.
fn cell_rollback_plan(
    target: &WriteTarget,
    steps: u32,
    opts: &CommitOptions,
) -> Result<CellRollbackPlan, CodexError> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let expanded = expand_and_check(&target.file, home.as_deref())?;
    let file = std::fs::canonicalize(&expanded).map_err(|err| {
        error(
            ErrorCode::NotFound,
            format!(
                "the target `{}` does not exist: {err} (E_NOT_FOUND)",
                expanded.display()
            ),
        )
    })?;
    let entries = history(&file, &target.cell, opts)?;
    let steps = steps.max(1) as usize;
    let Some(entry) = entries.get(steps - 1) else {
        return Err(error_hint(
            ErrorCode::NotFound,
            format!(
                "no previous value for `{}` in `{}` (steps = {steps}, {} touching commit(s) in \
                 history)",
                target.cell,
                file.display(),
                entries.len()
            ),
            format!(
                "the cell has no older committed value; `@history` shows the {} commit(s) that \
                 touched it",
                entries.len()
            ),
        ));
    };
    let epoch = entry.epoch;
    let Some(previous) = entry.prev.clone() else {
        return Err(error_hint(
            ErrorCode::NotFound,
            format!(
                "the cell `{}` did not exist before epoch {epoch} in `{}`: there is no previous \
                 value to re-apply",
                target.cell,
                file.display()
            ),
            "rollback re-applies a previous value; the cell was created by that commit",
        ));
    };
    let allow_delta = steps > 1 || entry.op == "append" || entry.op == "remove";
    let current = current_cell_value(&file, &target.cell);
    let ops = inverse_ops(current.as_ref(), &previous, allow_delta);
    Ok(CellRollbackPlan {
        file,
        target: previous,
        ops,
        epoch,
    })
}

/// The cell's value in the file as it is on disk now (None when unreadable, unparseable or absent).
fn current_cell_value(file: &Path, cell: &codex_proto::CellPath) -> Option<DataValue> {
    let bytes = std::fs::read(file).ok()?;
    let adapter = crate::select::adapter_for(file, &bytes).ok()?;
    let doc = adapter.parse(&bytes).ok()?;
    let selector = crate::gate::selector_for(cell).ok()?;
    doc.value_at_selector(&selector).ok().cloned()
}

/// The ordered inverse ops restoring `target` from `current` (see [`cell_rollback_plan`]).
fn inverse_ops(
    current: Option<&DataValue>,
    target: &DataValue,
    allow_delta: bool,
) -> Vec<(Op, DataValue)> {
    if allow_delta
        && let Some(current) = current
        && let Some(ops) = delta_ops(current, target)
        && !ops.is_empty()
    {
        return ops;
    }
    vec![(Op::Set, target.clone())]
}

/// Pure delta from `current` to `target`: removals (`SetRemove`), or ordered additions
/// (`SetAppend`), for lists and maps; `None` for anything else (mixed, reordered, type change,
/// equal multiset with a different order, equal values).
fn delta_ops(current: &DataValue, target: &DataValue) -> Option<Vec<(Op, DataValue)>> {
    match (current, target) {
        (DataValue::List(cur), DataValue::List(tgt)) => {
            let mut tgt_left: Vec<DataValue> = tgt.clone();
            let mut removed: Vec<DataValue> = Vec::new();
            for item in cur {
                if let Some(index) = tgt_left.iter().position(|candidate| candidate == item) {
                    tgt_left.remove(index);
                } else {
                    removed.push(item.clone());
                }
            }
            let added = tgt_left;
            if removed.is_empty() && added.is_empty() {
                // Same multiset: only identical when the order matches; `=` handles the rest.
                return None;
            }
            if added.is_empty() {
                // Removing `removed` from `cur` (first occurrence each) must yield `tgt`.
                let mut sim = cur.clone();
                for item in &removed {
                    let index = sim.iter().position(|candidate| candidate == item)?;
                    sim.remove(index);
                }
                if sim != *tgt {
                    return None;
                }
                return Some(
                    removed
                        .into_iter()
                        .map(|item| (Op::SetRemove, item))
                        .collect(),
                );
            }
            if removed.is_empty() {
                // Appending only hits the end: `tgt` must be `cur` followed by `added`.
                if tgt.len() != cur.len() + added.len() || &tgt[..cur.len()] != cur.as_slice() {
                    return None;
                }
                return Some(
                    added
                        .into_iter()
                        .map(|item| (Op::SetAppend, item))
                        .collect(),
                );
            }
            None
        }
        (DataValue::Map(cur), DataValue::Map(tgt)) => {
            for (key, value) in cur.iter() {
                if let Some(other) = tgt.get(key)
                    && other != value
                {
                    return None;
                }
            }
            let removed: Vec<&str> = cur.keys().filter(|key| !tgt.contains_key(key)).collect();
            let added: Vec<(&str, &DataValue)> = tgt
                .iter()
                .filter(|(key, _)| !cur.contains_key(key))
                .collect();
            if removed.is_empty() && added.is_empty() {
                return None;
            }
            if added.is_empty() {
                return Some(
                    removed
                        .into_iter()
                        .map(|key| (Op::SetRemove, DataValue::Str(key.to_string())))
                        .collect(),
                );
            }
            if removed.is_empty() {
                return Some(
                    added
                        .into_iter()
                        .map(|(key, value)| {
                            let mut map = codex_proto::Map::new();
                            map.insert(key.to_string(), value.clone());
                            (Op::SetAppend, DataValue::Map(map))
                        })
                        .collect(),
                );
            }
            None
        }
        _ => None,
    }
}

/// `rollback <cell> [steps]` — compute the re-application intent without committing (D20): the
/// gate's plan for the first inverse op against the current bytes, the target value and the epoch
/// it came from. Errors are those of [`rollback_cell`] before the commit.
pub fn rollback_cell_intent(
    target: &WriteTarget,
    steps: u32,
    opts: &CommitOptions,
) -> Result<RollbackIntent, CodexError> {
    let plan = cell_rollback_plan(target, steps, opts)?;
    let root = plan
        .file
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("/"));
    let plan_opts = PlanOptions::new(root);
    let retarget = WriteTarget {
        file: plan.file.clone(),
        cell: target.cell.clone(),
        secret: target.secret,
    };
    let (op, value) = &plan.ops[0];
    let gate_plan = match plan_write(&retarget, *op, value, &plan_opts) {
        Ok(gate_plan) => gate_plan,
        Err(err) => return Err(reapply_error(err, &target.cell.to_string(), plan.epoch)),
    };
    Ok(RollbackIntent {
        file: plan.file,
        plan: gate_plan,
        value: plan.target,
        epoch: plan.epoch,
    })
}

/// `rollback <cell> [steps]` — apply the inverse-delta plan(s) through the full gate and commit
/// each with `op = "rollback"`. Returns `Committed` with the last commit when at least one op
/// changed bytes, `Unchanged` when every op was a no-op.
pub fn rollback_cell(
    target: &WriteTarget,
    steps: u32,
    opts: &CommitOptions,
) -> Result<CommitOutcome, CodexError> {
    let plan = cell_rollback_plan(target, steps, opts)?;
    let root = plan
        .file
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("/"));
    let plan_opts = PlanOptions::new(root);
    let retarget = WriteTarget {
        file: plan.file.clone(),
        cell: target.cell.clone(),
        secret: target.secret,
    };
    let mut last: Option<crate::CommitRecord> = None;
    for (op, value) in &plan.ops {
        let gate_plan = match plan_write(&retarget, *op, value, &plan_opts) {
            Ok(gate_plan) => gate_plan,
            Err(err) => return Err(reapply_error(err, &target.cell.to_string(), plan.epoch)),
        };
        let request = CommitRequest::from_plan(&gate_plan, "rollback");
        if let CommitOutcome::Committed(record) = commit_request(&request, opts)? {
            last = Some(record);
        }
    }
    Ok(match last {
        Some(record) => CommitOutcome::Committed(record),
        None => CommitOutcome::Unchanged,
    })
}

/// Map a gate refusal of the re-application: the value no longer fits the current shape is
/// `E_CONFLICT` (a vanished cell / anchor gone) or the gate's own `E_VALIDATION` (type-strict);
/// everything else (unreadable file, unsupported format, …) surfaces unchanged.
fn reapply_error(err: CodexError, cell: &str, epoch: u64) -> CodexError {
    let payload = err.to_payload();
    match payload.code {
        ErrorCode::Validation => err,
        ErrorCode::AnchorGone | ErrorCode::NotFound | ErrorCode::Type => {
            let mut mapped = ErrorPayload::new(
                ErrorCode::Conflict,
                format!(
                    "rollback cannot re-apply the value of `{cell}` from epoch {epoch} to the \
                     file's current shape: {}",
                    payload.message
                ),
            );
            if let Some(span) = payload.span {
                mapped = mapped.with_span(span);
            }
            mapped = mapped.with_hint(
                "the file no longer has this cell in a shape that accepts the previous value; \
                 the file was not modified",
            );
            coded_payload(mapped)
        }
        _ => err,
    }
}

/// `rollback --file <path>@<hash>` — the three-way restore (§24.6 round-14).
///
/// `hash` is the full 64-hex blake3 of a snapshot, or a prefix (16 hex is the usual handle). A
/// matched entry's post-commit snapshot is the merge ancestor, its pre-commit snapshot is `ours`
/// (the bytes we want back), the file on disk is `theirs`. A clean merge is validated (W1–W7)
/// and committed through the shared §24.5 path with `op = "rollback"`.
///
/// Errors: `E_NOT_FOUND` (no history, no matching commit, or a snapshot is missing — the hint
/// lists the snapshots the file's history references), `E_AMBIGUOUS` (a prefix matches more than
/// one commit; the candidates are listed), `E_CONFLICT` (a hunk conflict — the hint shows the
/// hunk with both sides and context, ≤ 14 lines — or a commit CAS conflict), `E_VALIDATION`
/// (the merged bytes do not re-parse through the adapter (with its span), or break W4),
/// `E_TOO_LARGE` (the merged bytes exceed the parse cap, W6).
///
/// `CommitOutcome::Unchanged` means there was nothing to revert (the result equals the bytes on
/// disk).
pub fn rollback_file(
    file: &Path,
    hash: &str,
    opts: &CommitOptions,
) -> Result<CommitOutcome, CodexError> {
    match rollback_file_preview(file, hash, opts)? {
        RollbackPreview::NothingToRevert { .. } => Ok(CommitOutcome::Unchanged),
        RollbackPreview::Merged {
            file,
            base_hash,
            result_hash,
            merged,
            ..
        } => {
            let meta = std::fs::metadata(&file)
                .ok()
                .map(|metadata| crate::FileMeta::from_metadata(&metadata));
            let request = CommitRequest {
                file,
                base_hash,
                result_hash,
                new_bytes: merged,
                op: "rollback",
                cell: None,
                meta,
            };
            commit_request(&request, opts)
        }
    }
}

/// The preview of `rollback --file <path>@<hash>`: the validated merged bytes (or that there is
/// nothing to revert), without committing. `--dry-run` renders this; every error is the error
/// [`rollback_file`] would return before the commit.
pub fn rollback_file_preview(
    file: &Path,
    hash: &str,
    opts: &CommitOptions,
) -> Result<RollbackPreview, CodexError> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let expanded = expand_and_check(file, home.as_deref())?;
    let file = std::fs::canonicalize(&expanded).map_err(|err| {
        error(
            ErrorCode::NotFound,
            format!(
                "the target `{}` does not exist: {err} (E_NOT_FOUND)",
                expanded.display()
            ),
        )
    })?;
    let log = commits_for(&file, opts)?;
    if log.is_empty() {
        return Err(error_hint(
            ErrorCode::NotFound,
            format!(
                "no commit in the history of `{}` matches `{hash}`",
                file.display()
            ),
            format!("no history for `{}`", file.display()),
        ));
    }
    let handle = hash.trim().to_ascii_lowercase();
    if handle.is_empty() || handle.len() > 64 || !handle.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(error_hint(
            ErrorCode::Validation,
            format!("`{hash}` is not a blake3 hash or a hex prefix of one"),
            "give the 64-hex blake3 of a snapshot, or its 16-hex prefix",
        ));
    }
    let entry = resolve_entry(&log, &handle, &file, opts)?;
    let ancestor = require_snapshot(opts, &entry.new_hash, entry.epoch, &file)?;
    let ours = require_snapshot(opts, &entry.old_hash, entry.epoch, &file)?;
    let theirs = std::fs::read(&file).map_err(|err| {
        error(
            ErrorCode::NotFound,
            format!("cannot read `{}`: {err}", file.display()),
        )
    })?;
    if theirs == ours {
        return Ok(RollbackPreview::NothingToRevert { file });
    }
    let merged = merge_three(&ancestor, &ours, &theirs, &file)?;
    if merged.as_bytes() == theirs.as_slice() {
        return Ok(RollbackPreview::NothingToRevert { file });
    }
    validate_merged(&file, &merged, &theirs)?;
    Ok(RollbackPreview::Merged {
        disk_bytes: theirs.len() as u64,
        merged_bytes: merged.len() as u64,
        base_hash: content_hash(&theirs),
        result_hash: content_hash(merged.as_bytes()),
        merged: merged.into_bytes(),
        file,
    })
}

/// Resolve `handle` against the file's history (newest first): an exact 64-hex takes the newest
/// matching entry (an exact snapshot hash is unambiguous by construction — it is a snapshot
/// identity); a shorter prefix collects every matching entry and refuses with `E_AMBIGUOUS` when
/// more than one commit matches.
fn resolve_entry<'a>(
    log: &'a [crate::history::CommitLogEntry],
    handle: &str,
    file: &Path,
    opts: &CommitOptions,
) -> Result<&'a crate::history::CommitLogEntry, CodexError> {
    let exact = handle.len() == 64;
    let mut matches: Vec<&crate::history::CommitLogEntry> = Vec::new();
    for entry in log {
        let old = bytes_hex(&entry.old_hash);
        let new = bytes_hex(&entry.new_hash);
        let hit = if exact {
            old == handle || new == handle
        } else {
            old.starts_with(handle) || new.starts_with(handle)
        };
        if hit {
            matches.push(entry);
        }
    }
    let not_found = || {
        error_hint(
            ErrorCode::NotFound,
            format!(
                "no commit in the history of `{}` matches `{handle}`",
                file.display()
            ),
            crate::history::snapshot_listing(file, opts)
                .unwrap_or_else(|_| "the file's history could not be listed".to_string()),
        )
    };
    if exact {
        return matches.first().copied().ok_or_else(not_found);
    }
    match matches.as_slice() {
        [] => Err(not_found()),
        [only] => Ok(*only),
        many => {
            let candidates: Vec<String> = many
                .iter()
                .take(5)
                .map(|entry| {
                    format!(
                        "epoch {}: old {} new {}",
                        entry.epoch,
                        &bytes_hex(&entry.old_hash)[..16],
                        &bytes_hex(&entry.new_hash)[..16]
                    )
                })
                .collect();
            let mut payload = ErrorPayload::new(
                ErrorCode::Ambiguous,
                format!(
                    "`{handle}` matches {} commits in the history of `{}`",
                    many.len(),
                    file.display()
                ),
            )
            .with_hint("use more hex digits, or the full 64-hex hash of the snapshot");
            payload = payload.with_candidates(candidates);
            Err(coded_payload(payload))
        }
    }
}

fn require_snapshot(
    opts: &CommitOptions,
    hash: &[u8; 32],
    epoch: u64,
    file: &Path,
) -> Result<Vec<u8>, CodexError> {
    let hex = bytes_hex(hash);
    opts.state.snapshot(&hex).ok_or_else(|| {
        error_hint(
            ErrorCode::NotFound,
            format!(
                "the snapshot `{hex}` referenced by epoch {epoch} is not stored in `{}`",
                opts.state.snapshots().display()
            ),
            crate::history::snapshot_listing(file, opts)
                .unwrap_or_else(|_| "the file's history could not be listed".to_string()),
        )
    })
}

/// `diff3(ancestor, ours, theirs)` over UTF-8 config text; a conflict is `E_CONFLICT` whose hint
/// shows the first conflicting hunk (both sides + context, at most 14 lines).
fn merge_three(
    ancestor: &[u8],
    ours: &[u8],
    theirs: &[u8],
    file: &Path,
) -> Result<String, CodexError> {
    let ancestor = text(ancestor, "the post-commit snapshot", file)?;
    let ours = text(ours, "the pre-commit snapshot", file)?;
    let theirs_text = text(theirs, "the current file", file)?;
    match diffy::merge(&ancestor, &ours, &theirs_text) {
        Ok(merged) => Ok(merged),
        Err(conflict_text) => Err(conflict_error(&conflict_text, file)),
    }
}

fn text(bytes: &[u8], what: &str, file: &Path) -> Result<String, CodexError> {
    String::from_utf8(bytes.to_vec()).map_err(|err| {
        error(
            ErrorCode::Validation,
            format!("{what} of `{}` is not UTF-8: {err}", file.display()),
        )
    })
}

fn conflict_error(conflict_text: &str, file: &Path) -> CodexError {
    let lines: Vec<&str> = conflict_text.lines().collect();
    let hunks = lines
        .iter()
        .filter(|line| line.starts_with("<<<<<<<"))
        .count()
        .max(1);
    let shown = conflict_hunk(&lines);
    error_hint(
        ErrorCode::Conflict,
        format!(
            "rollback --file conflict: diff3 found {hunks} conflicting hunk(s) in `{}` (ours = \
             the pre-commit snapshot, theirs = the file now); nothing was written",
            file.display()
        ),
        format!("conflicting hunk:\n{shown}"),
    )
}

/// The first conflicting hunk: two lines of context either side, the `<<<<<<<`/`=======`/
/// `>>>>>>>` markers, and at most two lines of each side (the rest trimmed) — at most 14 lines.
fn conflict_hunk(lines: &[&str]) -> String {
    let Some(start_marker) = lines.iter().position(|line| line.starts_with("<<<<<<<")) else {
        return lines
            .iter()
            .take(14)
            .map(|line| format!("  {line}"))
            .collect::<Vec<_>>()
            .join("\n");
    };
    let mut sep_marker = start_marker;
    while sep_marker < lines.len() && !lines[sep_marker].starts_with("=======") {
        sep_marker += 1;
    }
    let mut end_marker = sep_marker;
    while end_marker < lines.len() && !lines[end_marker].starts_with(">>>>>>>") {
        end_marker += 1;
    }
    let mut out: Vec<String> = Vec::new();
    for line in lines[start_marker.saturating_sub(2)..start_marker].iter() {
        out.push(format!("  {line}"));
    }
    out.push(format!("  {}", lines[start_marker]));
    let ours = &lines[(start_marker + 1).min(lines.len())..sep_marker.min(lines.len())];
    for line in ours.iter().take(2) {
        out.push(format!("  {line}"));
    }
    if ours.len() > 2 {
        out.push(format!("  … (ours trimmed: {} of {} lines)", 2, ours.len()));
    }
    if sep_marker < lines.len() {
        out.push(format!("  {}", lines[sep_marker]));
    }
    let theirs_start = (sep_marker + 1).min(lines.len());
    let theirs = &lines[theirs_start..end_marker.min(lines.len())];
    for line in theirs.iter().take(2) {
        out.push(format!("  {line}"));
    }
    if theirs.len() > 2 {
        out.push(format!(
            "  … (theirs trimmed: {} of {} lines)",
            2,
            theirs.len()
        ));
    }
    if end_marker < lines.len() {
        out.push(format!("  {}", lines[end_marker]));
    }
    let after_start = (end_marker + 1).min(lines.len());
    let after_end = (end_marker + 3).min(lines.len());
    for line in &lines[after_start..after_end] {
        out.push(format!("  {line}"));
    }
    out.join("\n")
}

/// W1–W7 on the merged bytes: UTF-8 (W5), the parse cap (W6), line endings (W4), and a re-parse
/// through the adapter (W1) — a clean text merge that no longer parses is `E_VALIDATION` with the
/// adapter's span.
fn validate_merged(file: &Path, merged: &str, theirs: &[u8]) -> Result<(), CodexError> {
    let bytes = merged.as_bytes();
    if bytes.len() > PARSE_CAP {
        return Err(error_hint(
            ErrorCode::TooLarge,
            format!(
                "the merged bytes are {} bytes; the parse cap is {PARSE_CAP} bytes (W6)",
                bytes.len()
            ),
            format!("cap {PARSE_CAP} bytes; actual {} bytes", bytes.len()),
        ));
    }
    let theirs_text = String::from_utf8_lossy(theirs);
    let mixed = |text: &str| text.contains("\r\n") && text.replace("\r\n", "").contains('\n');
    if mixed(merged) && !mixed(&theirs_text) {
        return Err(error_hint(
            ErrorCode::Validation,
            "W4: the merged bytes mix LF and CRLF line endings (the file on disk did not)",
            "the three-way merge joined lines of different line-ending styles; fix the endings \
             and retry",
        ));
    }
    let adapter = crate::select::adapter_for(file, bytes)?;
    match adapter.parse(bytes) {
        Ok(_) => Ok(()),
        Err(CodexError::Parse(parse)) => Err(structural(parse.message, Some(parse.span))),
        Err(err) => {
            let payload = err.to_payload();
            if payload.code == ErrorCode::Validation {
                return Err(err);
            }
            Err(structural(payload.message, payload.span))
        }
    }
}

fn structural(message: String, span: Option<codex_proto::Span>) -> CodexError {
    let mut payload = ErrorPayload::new(
        ErrorCode::Validation,
        format!(
            "structural corruption after the three-way merge: the merged bytes do not re-parse \
             through the adapter: {message}"
        ),
    )
    .with_hint("a clean text merge can still break the syntax; the file was not modified");
    if let Some(span) = span {
        payload = payload.with_span(span);
    }
    coded_payload(payload)
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conflict_hunk_is_bounded_and_marked() {
        let mut text = String::new();
        for index in 0..30 {
            text.push_str(&format!("line {index}\n"));
        }
        text.push_str("<<<<<<< ours\n");
        for index in 0..20 {
            text.push_str(&format!("our change {index}\n"));
        }
        text.push_str("=======\ntheir change\n>>>>>>> theirs\n");
        for index in 0..30 {
            text.push_str(&format!("tail {index}\n"));
        }
        let lines: Vec<&str> = text.lines().collect();
        let hunk = conflict_hunk(&lines);
        assert!(hunk.contains("<<<<<<< ours"));
        assert!(hunk.contains("our change"));
        assert!(hunk.contains("======="));
        assert!(hunk.contains("their change"));
        assert!(hunk.contains(">>>>>>> theirs"));
        assert!(hunk.lines().count() <= 14, "{hunk}");
        assert!(hunk.contains("ours trimmed"), "{hunk}");
    }

    #[test]
    fn diff3_clean_keeps_both_sides() {
        let ancestor = "a\nb\nc\n";
        let ours = "A\nb\nc\n";
        let theirs = "a\nb\nC\n";
        let merged = diffy::merge(ancestor, ours, theirs).expect("clean");
        assert_eq!(merged, "A\nb\nC\n");
    }
}
