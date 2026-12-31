//! The planning half of the write gate (§24.2 steps 1–5): resolve → recognize → plan →
//! validate (W1–W7), plus the §24.8 refusals — **read-only**: nothing is written, no lock, no
//! temp file, no snapshot (the commit is T105).

use std::fs;
use std::path::PathBuf;

use codex_formats::{
    ByteRange, Document, PARSE_CAP, Patch, PathStep, SelectorStep, Warning, content_hash,
    format_selector, path_steps, resolve_range, splice,
};
use codex_proto::{CellPath, CodexError, DataValue, ErrorCode, ErrorPayload};

use crate::meta::FileMeta;
use crate::refusals::{RefusalRequest, Refusals, dir_not_writable, expand_and_check};
use crate::render;
use crate::select::adapter_for;
use crate::{Op, coded_payload, error, error_hint};

/// A write target: the file, the cell inside it, and whether the cell is `@secret`.
#[derive(Debug, Clone, PartialEq)]
pub struct WriteTarget {
    /// The file to edit (absolute, or `~`-rooted; symlinks are followed inside the root).
    pub file: PathBuf,
    /// The cell to set inside that file.
    pub cell: CellPath,
    /// The `@secret` flag: the cell holds a credential; the gate refuses it unless
    /// [`PlanOptions::allow_secret`] is set (the TUI's `--reveal`).
    pub secret: bool,
}

impl WriteTarget {
    /// A plain (non-secret) target.
    pub fn new(file: impl Into<PathBuf>, cell: CellPath) -> Self {
        Self {
            file: file.into(),
            cell,
            secret: false,
        }
    }

    /// Mark the target `@secret`.
    pub fn with_secret(mut self, secret: bool) -> Self {
        self.secret = secret;
        self
    }
}

/// How `plan_write` resolves the target and what it allows.
#[derive(Debug, Clone, PartialEq)]
pub struct PlanOptions {
    /// The allowed tree for this target (e.g. `~/.config/fish`): the canonical resolved target
    /// must lie inside the canonical root.
    pub root: PathBuf,
    /// `--break-link`: allow a target with `nlink > 1` (replacing a hard link breaks it).
    pub break_link: bool,
    /// `--allow-outside-state`: allow a target whose resolved path is outside [`PlanOptions::root`]
    /// (the CLI's explicit escape hatch; the refusal table still applies).
    pub allow_outside_state: bool,
    /// The TUI's `--reveal`: allow a `@secret` cell to be planned in plaintext.
    pub allow_secret: bool,
}

impl PlanOptions {
    /// Options rooted at `root` (no `--break-link`, no `--allow-outside-state`, no `--reveal`).
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            break_link: false,
            allow_outside_state: false,
            allow_secret: false,
        }
    }

    /// Allow replacing a hard-linked target.
    pub fn with_break_link(mut self, break_link: bool) -> Self {
        self.break_link = break_link;
        self
    }

    /// Allow a target outside the root.
    pub fn with_allow_outside_state(mut self, allow: bool) -> Self {
        self.allow_outside_state = allow;
        self
    }

    /// Allow a `@secret` target in plaintext.
    pub fn with_allow_secret(mut self, allow: bool) -> Self {
        self.allow_secret = allow;
        self
    }
}

/// The result of a dry-run plan: everything the commit would write, and nothing written yet.
#[derive(Debug, Clone, PartialEq)]
pub struct WritePlan {
    /// The resolved (canonical) file the plan targets.
    pub file: PathBuf,
    /// The adapter that planned it (`"fish"`, `"toml"`, `"json"`).
    pub adapter: &'static str,
    /// The anchored patch (`base_hash`, anchor, replacement, warnings, `result_hash`).
    pub patch: Patch,
    /// `blake3` of the old bytes.
    pub old_bytes_hash: [u8; 32],
    /// The exact bytes the commit would write.
    pub new_bytes: Vec<u8>,
    /// `blake3` of `new_bytes`.
    pub new_bytes_hash: [u8; 32],
    /// The patch warnings (multi-writer, no-op).
    pub warnings: Vec<Warning>,
    /// The target's metadata at planning time.
    pub meta: FileMeta,
    /// The target cell as written (`root.PATH`, `shell.fish.config.paths`).
    pub cell: String,
    /// The requested operation.
    pub op: Op,
    /// The old bytes (for the dry-run diff; the file itself is untouched).
    pub old_bytes: Vec<u8>,
    /// The byte range in `old_bytes` the patch splices ([`resolve_range`] of [`Patch::anchor`]).
    pub range: ByteRange,
}

impl WritePlan {
    /// The dry-run text (`--dry-run`): [`render::render_plan`].
    pub fn render(&self) -> String {
        render::render_plan(self)
    }

    /// The dry-run JSON (sorted keys, pretty-printed, trailing newline).
    pub fn to_json(&self) -> String {
        render::plan_json(self)
    }
}

/// Canonicalise a gate root even when its leaf does not exist yet (a fresh config home): the
/// longest existing ancestor is canonicalised and the remaining components appended, so the
/// containment check stays a lexical prefix test on the resolved target.
fn canonicalize_root(root: &std::path::Path) -> std::io::Result<std::path::PathBuf> {
    if let Ok(canonical) = fs::canonicalize(root) {
        return Ok(canonical);
    }
    let mut missing: Vec<std::ffi::OsString> = Vec::new();
    let mut cursor = root.to_path_buf();
    loop {
        match cursor.parent() {
            Some(parent) if !parent.as_os_str().is_empty() => {
                if let Some(name) = cursor.file_name() {
                    missing.push(name.to_os_string());
                }
                cursor = parent.to_path_buf();
            }
            _ => break,
        }
        if let Ok(mut canonical) = fs::canonicalize(&cursor) {
            for component in missing.iter().rev() {
                canonical.push(component);
            }
            return Ok(canonical);
        }
    }
    fs::canonicalize(root)
}

/// Plan a write to `target` with `op` and `value` — **read-only** (§24.2 steps 1–5).
///
/// 1. **resolve**: `~` expansion, absolute path, no `..`; the file must exist (`E_NOT_FOUND` — M1
///    never creates files); the path is canonicalized (an in-root symlink is followed and the
///    resolved file is the target; a symlink that resolves outside `opts.root` is `E_UNSAFE_PATH`
///    (V45) unless `opts.allow_outside_state`); W7 and the §24.8 table are classified on the
///    metadata.
/// 2. **recognize**: the adapter from the extension, else a unique `Strong` sniff
///    (`E_UNSUPPORTED_FORMAT` names the format and says it is read-only); the bytes are parsed
///    (a file the adapter refuses is refused `E_PARSE` with its span and the V56 hint).
/// 3. **plan**: `adapter.plan`.
/// 4. **validate**: splice the replacement at the freshly resolved anchor; `adapter.validate`
///    (W1, W3, W4, W5, W6, the adapter's W2); then the gate's request-level W2 (the new read-back
///    is type-strict equal to the request and keeps the cell's current type), the W7 length cap
///    and the `blake3` result hash.
pub fn plan_write(
    target: &WriteTarget,
    op: Op,
    value: &DataValue,
    opts: &PlanOptions,
) -> Result<WritePlan, CodexError> {
    // 0. `@secret` stub (M1).
    if target.secret && !opts.allow_secret {
        return Err(error(
            ErrorCode::SecretMasked,
            format!(
                "`{}` is @secret: value is a credential; plaintext read/write requires an \
                 explicit `--reveal` in the TUI",
                target.cell
            ),
        ));
    }
    // 1. resolve + containment + W7 + the §24.8 table.
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let requested = expand_and_check(&target.file, home.as_deref())?;
    // A `/nix/store` path is refused on its shape alone (it need not exist on this host): the
    // table's first row, V33.
    if let Some(store) = crate::refusals::nix_store_path(&requested) {
        return Err(crate::refusals::nix_refusal(&requested, &store));
    }
    let resolved = fs::canonicalize(&requested).map_err(|err| {
        if err.kind() == std::io::ErrorKind::NotFound {
            error(
                ErrorCode::NotFound,
                format!(
                    "the target `{}` does not exist: M1 never creates files (E_NOT_FOUND)",
                    requested.display()
                ),
            )
        } else {
            error(
                ErrorCode::UnsafePath,
                format!(
                    "the target `{}` cannot be resolved: {err}",
                    requested.display()
                ),
            )
        }
    })?;
    let root_canonical = canonicalize_root(&opts.root).map_err(|err| {
        error(
            ErrorCode::UnsafePath,
            format!(
                "the configured root `{}` is not usable: {err}",
                opts.root.display()
            ),
        )
    })?;
    if !opts.allow_outside_state && !resolved.starts_with(&root_canonical) {
        return Err(error(
            ErrorCode::UnsafePath,
            format!(
                "the target resolves outside its root: resolved target `{}`; root `{}` (V45)",
                resolved.display(),
                root_canonical.display()
            ),
        ));
    }
    let metadata = fs::metadata(&resolved).map_err(|err| {
        error(
            ErrorCode::UnsafePath,
            format!(
                "the target `{}` cannot be stat'ed: {err}",
                resolved.display()
            ),
        )
    })?;
    let meta = FileMeta::from_metadata(&metadata);
    let request = RefusalRequest {
        requested: &requested,
        resolved: &resolved,
        meta: &meta,
        cell: &target.cell,
        op,
        value,
        break_link: opts.break_link,
    };
    if let Some(err) = Refusals::classify(&request) {
        return Err(err);
    }
    let parent = resolved
        .parent()
        .ok_or_else(|| error(ErrorCode::UnsafePath, "the target has no parent directory"))?;
    if let Ok(dir_metadata) = fs::metadata(parent) {
        let dir_meta = FileMeta::from_metadata(&dir_metadata);
        if let Some(err) = dir_not_writable(parent, &dir_meta) {
            return Err(err);
        }
    }
    if metadata.len() > PARSE_CAP as u64 {
        return Err(size_error(metadata.len() as usize));
    }
    let bytes = fs::read(&resolved).map_err(|err| {
        error(
            ErrorCode::NotWritable,
            format!("the target `{}` cannot be read: {err}", resolved.display()),
        )
    })?;
    if bytes.len() > PARSE_CAP {
        return Err(size_error(bytes.len()));
    }
    // 2. recognize + parse.
    let adapter = adapter_for(&resolved, &bytes)?;
    let document = match adapter.parse(&bytes) {
        Ok(doc) => doc.with_file(resolved.clone()),
        Err(CodexError::Parse(parse)) => {
            return Err(coded_payload(
                ErrorPayload::new(ErrorCode::Parse, parse.message)
                    .with_span(parse.span)
                    .with_hint(
                        "refusing to edit a file that does not parse; quoting this range would \
                         lose text (V56)",
                    ),
            ));
        }
        Err(other) => return Err(other),
    };
    let selector = selector_for(&target.cell)?;
    let old_value = document.value_at_selector(&selector).ok().cloned();
    // 3. plan.
    let mut patch = adapter
        .plan(&document, &target.cell, op, value)
        .map_err(remap_type)?;
    // INV1 (§J.1): setting a cell to its current value changes no bytes — even when the adapter
    // would render the same value with different quoting (e.g. fish `"…"` → `'…'`). The plan is
    // the old bytes unchanged, with a `NoOp` warning; a commit of it is `Unchanged`.
    let identical = op == Op::Set && old_value.as_ref() == Some(value);
    let (range, new_bytes) = if identical {
        patch.replacement.clear();
        patch.result_hash = content_hash(&bytes);
        patch.warnings.push(crate::Warning::NoOp {
            reason: "the value equals the current value (§J.1 INV1): no bytes change".to_string(),
        });
        (ByteRange { start: 0, end: 0 }, bytes.clone())
    } else {
        // 4. validate: splice, adapter W1–W6 + its W2, the gate's request-level W2, W7 length,
        // hash.
        let range = resolve_range(&document, &patch.anchor)?;
        let new_bytes = splice(&bytes, range, &patch.replacement)?;
        adapter.validate(&bytes, &new_bytes, &patch)?;
        (range, new_bytes)
    };
    let new_doc = match adapter.parse(&new_bytes) {
        Ok(doc) => doc.with_file(resolved.clone()),
        Err(err) => {
            return Err(validation_with_payload(
                format!(
                    "W1 reparse: the planned result does not parse: {}",
                    err.to_payload().message
                ),
                err.to_payload().span,
            ));
        }
    };
    check_request_w2(
        &new_doc,
        &selector,
        &target.cell,
        op,
        value,
        old_value.as_ref(),
    )?;
    if new_bytes.len() > PARSE_CAP {
        return Err(size_error(new_bytes.len()));
    }
    let old_hash = content_hash(&bytes);
    let new_hash = content_hash(&new_bytes);
    if patch.base_hash != old_hash {
        return Err(validation_with_payload(
            "the plan's base_hash does not match the bytes it was made against".to_string(),
            None,
        ));
    }
    if patch.result_hash != new_hash {
        return Err(validation_with_payload(
            "the plan's result_hash does not match the resulting bytes".to_string(),
            None,
        ));
    }
    Ok(WritePlan {
        file: resolved,
        adapter: adapter.id(),
        warnings: patch.warnings.clone(),
        patch,
        old_bytes_hash: old_hash,
        new_bytes,
        new_bytes_hash: new_hash,
        meta,
        cell: target.cell.to_string(),
        op,
        old_bytes: bytes,
        range,
    })
}

fn size_error(size: usize) -> CodexError {
    error_hint(
        ErrorCode::TooLarge,
        format!("the file is {size} bytes; the parse cap is {PARSE_CAP} bytes (W6)"),
        format!("cap {PARSE_CAP} bytes; actual {size} bytes"),
    )
}

fn validation_with_payload(message: String, span: Option<codex_proto::Span>) -> CodexError {
    let mut payload = ErrorPayload::new(ErrorCode::Validation, message);
    if let Some(span) = span {
        payload = payload.with_span(span);
    }
    coded_payload(payload)
}

/// The gate's type mapping: an adapter's `E_TYPE` (the request does not fit the cell) is the
/// §24.8 "value fails the node's declared type" row, reported as `E_VALIDATION` with what was
/// expected (in M1 the declared type is the cell's current value; there is no schema layer yet).
fn remap_type(err: CodexError) -> CodexError {
    let payload = err.to_payload();
    if payload.code != ErrorCode::Type {
        return err;
    }
    let mut mapped = ErrorPayload::new(
        ErrorCode::Validation,
        format!(
            "the value fails the cell's declared type (in M1 the declared type is the cell's \
             current value type — no schema layer yet): {}",
            payload.message
        ),
    );
    if let Some(span) = payload.span {
        mapped = mapped.with_span(span);
    }
    if let Some(hint) = payload.hint {
        mapped = mapped.with_hint(hint);
    }
    coded_payload(mapped)
}

/// The cell's selector string (the adapter selector: keys and non-negative indices).
pub(crate) fn selector_for(cell: &CellPath) -> Result<String, CodexError> {
    let steps = path_steps(cell)?;
    let mut selector_steps = Vec::with_capacity(steps.len());
    for step in steps {
        match step {
            PathStep::Key(key) => selector_steps.push(SelectorStep::Key(key)),
            PathStep::Index(index) if index >= 0 => {
                selector_steps.push(SelectorStep::Index(index as usize));
            }
            PathStep::Index(_) => {
                return Err(error(
                    ErrorCode::Unsupported,
                    format!(
                        "negative array indices are not supported by the gate's read-back in M1: \
                         `{cell}`"
                    ),
                ));
            }
        }
    }
    Ok(format_selector(&selector_steps))
}

/// The class name of a value for the type-strict comparisons (`number` distinguishes integer and
/// float, matching the adapters' W2).
fn type_class(value: &DataValue) -> &'static str {
    match value {
        DataValue::Null => "null",
        DataValue::Bool(_) => "bool",
        DataValue::Int(_) => "integer",
        DataValue::Float(_) => "float",
        DataValue::Str(_) => "string",
        DataValue::List(_) => "list",
        DataValue::Map(_) => "map",
        other => other.type_name(),
    }
}

/// The gate's request-level W2 (the adapters cannot see the request):
///
/// * the new read-back exists and is type-strict equal to `value` for `Set`/`Rollback`;
///   `SetAppend` requires the appended entries to be present; `SetRemove` requires the removed
///   key/element to be absent;
/// * when the cell existed before, its type class is unchanged (the cell's current type is the
///   only "declared type" M1 has: `"4"` for an integer cell is `E_VALIDATION`).
fn check_request_w2(
    new_doc: &Document,
    selector: &str,
    cell: &CellPath,
    op: Op,
    value: &DataValue,
    old_value: Option<&DataValue>,
) -> Result<(), CodexError> {
    let new_value = match new_doc.value_at_selector(selector) {
        Ok(value) => value,
        // a remove op's success IS the cell being absent afterwards (shell rc / env lines)
        Err(_) if op == Op::SetRemove => return Ok(()),
        Err(err) => {
            return Err(validation_with_payload(
                format!(
                    "W2 semantic: the cell `{cell}` cannot be read back from the planned result: {}",
                    err.to_payload().message
                ),
                err.to_payload().span,
            ));
        }
    };
    if let Some(old) = old_value
        && !old.is_null()
    {
        let expected = type_class(old);
        let actual = type_class(new_value);
        if expected != actual {
            return Err(validation_with_payload(
                format!(
                    "W2 type-strict: the cell `{cell}` holds a {expected} (its declared type in \
                     M1: the current value type; no schema layer); the planned result is a \
                     {actual}"
                ),
                None,
            ));
        }
    }
    let ok = match op {
        Op::Set | Op::Rollback => new_value == value,
        Op::SetAppend => appended_present(new_value, value),
        Op::SetRemove => removed_absent(new_value, value),
    };
    if ok {
        Ok(())
    } else {
        Err(validation_with_payload(
            format!(
                "W2 semantic: the cell `{cell}` reads back {} after `{op}`, not what the request \
                 asked for",
                describe_value(new_value)
            ),
            None,
        ))
    }
}

/// `+=`: object entries all present and equal, or the element present in a list.
fn appended_present(actual: &DataValue, value: &DataValue) -> bool {
    match (actual, value) {
        (DataValue::Map(map), DataValue::Map(entries)) => entries
            .iter()
            .all(|(key, expected)| map.get(key) == Some(expected)),
        (DataValue::List(items), expected) => items.iter().any(|item| item == expected),
        // shell rc `+=` on a string variable appends `:addition` to the value
        (DataValue::Str(actual), DataValue::Str(appended)) => {
            !appended.is_empty() && actual.contains(appended.as_str())
        }
        _ => false,
    }
}

/// `-=`: the removed key absent from a map, or the element absent from a list.
fn removed_absent(actual: &DataValue, value: &DataValue) -> bool {
    match (actual, value) {
        (DataValue::Map(map), DataValue::Str(key)) => !map.contains_key(key),
        (DataValue::List(items), expected) => !items.iter().any(|item| item == expected),
        _ => false,
    }
}

fn describe_value(value: &DataValue) -> String {
    match value {
        DataValue::Str(text) => format!("the string {text:?}"),
        other => format!("a {} ({})", type_class(other), other.to_json()),
    }
}
