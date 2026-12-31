//! zsh, bash and ENV configuration surfaces as [`Adapter`] impls (T170, convergence A): the
//! shell rc adapters of §7.3 behind the same contract the fish adapter implements, the
//! `/etc/environment` and `environment.d/*.conf` `NAME=VALUE` surfaces (§10.4, M5 carried), and
//! the shared adapter write path (`plan_adapter_write` → `commit_adapter_write`) the CLI uses
//! for them.
//!
//! Anchors: a shell statement carries `ShellStatement` (its value range) or
//! `ShellStatementRemove` (the whole line) and `ShellAppendLine` (end of file); an env entry
//! carries `EnvValue` (after `=` to end of line) or `EnvAppendLine` (end of file).

use std::path::{Path, PathBuf};

use codex_proto::{CellPath, DataValue, ErrorCode, Map};

use crate::adapter::Adapter;
use crate::anchor::{Anchor, AnchorKind, PathStep, path_steps};
use crate::bash::{self, ShellDocument, ShellSplice};
use crate::bytes::splice;
use crate::caps::{Caps, Confidence};
use crate::document::{Cst, Document, Node, NodeKind};
use crate::op::Op;
use crate::patch::{ByteRange, Patch, Warning};
use crate::zsh::{BashAdapter, ZshAdapter};
use crate::{Result, error};

/// The shared validation every patch goes through: base hash, the anchor still resolves, the
/// splice is byte-identical to `new` (W3), the result parses, the result hash matches.
fn validate_patch(adapter: &dyn Adapter, old: &[u8], new: &[u8], patch: &Patch) -> Result<()> {
    if blake3::hash(old).as_bytes() != &patch.base_hash {
        return Err(error(
            ErrorCode::Validation,
            "base hash mismatch: the file changed since the plan",
        ));
    }
    let old_doc = adapter.parse(old)?;
    let range = crate::resolve_range(&old_doc, &patch.anchor)?;
    let expected = splice(old, range, &patch.replacement)?;
    if expected != new {
        return Err(error(
            ErrorCode::Validation,
            format!(
                "W3: the bytes outside the anchored range {}..{} differ from the splice",
                range.start, range.end
            ),
        ));
    }
    adapter.parse(new)?;
    if blake3::hash(new).as_bytes() != &patch.result_hash {
        return Err(error(ErrorCode::Validation, "result hash mismatch"));
    }
    Ok(())
}

/// The value text of a `DataValue` for a shell/env scalar: a `Str` as itself; a list joined with
/// `:` (a PATH value); an `Int`/`Bool` rendered; anything else is a validation refusal.
fn scalar_text(value: &DataValue, target: &CellPath) -> Result<String> {
    match value {
        DataValue::Str(text) => Ok(text.clone()),
        DataValue::List(items) => {
            let mut parts = Vec::with_capacity(items.len());
            for item in items {
                match item {
                    DataValue::Str(text) => parts.push(text.clone()),
                    other => {
                        return Err(error(
                            ErrorCode::Validation,
                            format!("`{target}`: list items must be strings, got {other:?}"),
                        ));
                    }
                }
            }
            Ok(parts.join(":"))
        }
        DataValue::Int(number) => Ok(number.to_string()),
        DataValue::Bool(flag) => Ok(flag.to_string()),
        other => Err(error(
            ErrorCode::Validation,
            format!("`{target}`: expected a string value, got {other:?}"),
        )),
    }
}

/// The single name step of a target (`root.NAME`), or the refusal.
fn target_name(target: &CellPath) -> Result<String> {
    let steps = path_steps(target)?;
    match steps.as_slice() {
        [PathStep::Key(name)] => Ok(name.clone()),
        [] => Err(error(
            ErrorCode::Unsupported,
            format!("the document root `{target}` is not a `set` target"),
        )),
        _ => Err(error(
            ErrorCode::NotFound,
            format!(
                "`{target}`: a shell rc / env surface has no nested cells (address `root.NAME`)"
            ),
        )),
    }
}

/// Build a document from a shell rc parse: the value view is the named statements, the CST-lite
/// is a single object node (ranges come from the statement analysis, not the CST).
fn shell_document(bytes: &[u8]) -> Result<Document> {
    let shell = ShellDocument::parse(bytes)
        .map_err(|message| error(ErrorCode::Parse, format!("shell rc parse: {message}")))?;
    let mut map = Map::new();
    for statement in shell.statements() {
        if let Some(name) = &statement.name
            && let Some(value) = &statement.value
        {
            map.insert(name.clone(), DataValue::Str(value.clone()));
        }
    }
    let cst = Cst {
        root: Node::new(NodeKind::Object, ByteRange::new(0, bytes.len())),
    };
    Ok(Document::new(
        PathBuf::new(),
        bytes.to_vec(),
        0,
        DataValue::Map(map),
        cst,
    ))
}

/// Resolve a shell anchor to its byte range in `doc`: `ShellStatement` is the statement's value
/// range (or the whole statement when it has no value), `ShellStatementRemove` the whole
/// statement, `ShellAppendLine` a zero-length point at end of file.
pub fn resolve_shell_range(doc: &Document, anchor: &Anchor) -> Result<ByteRange> {
    match anchor.kind {
        AnchorKind::ShellAppendLine => {
            let len = doc.bytes().len();
            Ok(ByteRange::new(len, len))
        }
        AnchorKind::ShellStatement | AnchorKind::ShellStatementRemove => {
            let shell = ShellDocument::parse(doc.bytes())
                .map_err(|message| error(ErrorCode::Parse, message))?;
            let statement = shell
                .statements()
                .iter()
                .find(|s| s.name.as_deref() == Some(anchor.selector.as_str()))
                .ok_or_else(|| {
                    error(
                        ErrorCode::AnchorGone,
                        format!(
                            "anchor {} `{}` no longer resolves in this rc file (E_ANCHOR_GONE)",
                            anchor.kind.as_str(),
                            anchor.selector
                        ),
                    )
                })?;
            if anchor.kind == AnchorKind::ShellStatementRemove {
                return Ok(ByteRange::new(statement.start, statement.end));
            }
            match (statement.value_start, statement.value_end) {
                (Some(start), Some(end)) => Ok(ByteRange::new(start, end)),
                _ => Ok(ByteRange::new(statement.start, statement.end)),
            }
        }
        _ => Err(error(
            ErrorCode::AnchorGone,
            format!("anchor kind {} is not a shell anchor", anchor.kind.as_str()),
        )),
    }
}

/// Plan a shell rc write: `set` updates the value or appends `export NAME=value`; `remove`
/// deletes the statement; `+=` on a list appends a path to the existing value.
fn shell_plan(doc: &Document, target: &CellPath, op: Op, value: &DataValue) -> Result<Patch> {
    let name = target_name(target)?;
    let shell = ShellDocument::parse(doc.bytes())
        .map_err(|message| error(ErrorCode::Parse, format!("shell rc parse: {message}")))?;
    let text = match op {
        Op::Set => scalar_text(value, target)?,
        Op::SetAppend => {
            let addition = scalar_text(value, target)?;
            match shell.value_of(&name) {
                Some(existing) if !existing.is_empty() => format!("{existing}:{addition}"),
                _ => addition,
            }
        }
        Op::SetRemove | Op::Rollback => String::new(),
    };
    let splice_out: ShellSplice = match op {
        Op::Set | Op::SetAppend => bash::plan_set(&shell, &name, &text, true),
        Op::SetRemove | Op::Rollback => bash::plan_remove(&shell, &name),
    }
    .map_err(|message| error(ErrorCode::Validation, format!("`{target}`: {message}")))?;
    let kind = match op {
        Op::SetRemove => AnchorKind::ShellStatementRemove,
        _ => {
            if shell.value_of(&name).is_some() {
                AnchorKind::ShellStatement
            } else {
                AnchorKind::ShellAppendLine
            }
        }
    };
    let replacement = splice_out.replacement.clone();
    // the splice is the anchor range with the replacement (empty for a removal: the statement's
    // whole line goes); the result hash is over the spliced bytes in every case
    let new_bytes = if replacement.is_empty() && !matches!(op, Op::SetRemove | Op::Rollback) {
        doc.bytes().to_vec()
    } else {
        let anchor = Anchor::new(kind, name.clone());
        let range = resolve_shell_range(doc, &anchor)?;
        splice(doc.bytes(), range, &replacement)?
    };
    let mut warnings = Vec::new();
    for warning in &splice_out.warnings {
        warnings.push(Warning::NoOp {
            reason: warning.clone(),
        });
    }
    Ok(Patch {
        file: doc.file.clone(),
        base_hash: *blake3::hash(doc.bytes()).as_bytes(),
        anchor: Anchor::new(kind, name),
        replacement,
        warnings,
        result_hash: *blake3::hash(&new_bytes).as_bytes(),
    })
}

/// The shared `Adapter` impl body for the two shell rc adapters (zsh / bash differ only in
/// `id` and the sniff hint).
fn shell_sniff(bytes: &[u8], hint: Option<&str>, zsh: bool) -> Confidence {
    let hinted = hint.is_some_and(|hint| {
        let lower = hint.to_ascii_lowercase();
        let file = lower.rsplit('/').next().unwrap_or(&lower);
        if zsh {
            matches!(
                file,
                ".zshrc" | ".zshenv" | ".zprofile" | ".zlogin" | ".zlogout"
            ) || file.ends_with(".zsh")
        } else {
            matches!(
                file,
                ".bashrc" | ".bash_profile" | ".bash_login" | ".bash_logout"
            ) || file.ends_with(".bash")
                || file == ".profile"
        }
    });
    let text = String::from_utf8_lossy(bytes);
    let signature = if zsh {
        text.contains("setopt ") || text.contains("autoload -Uz") || text.contains("zmodload")
    } else {
        text.contains("shopt ")
            || text.contains("PS1=")
            || text.contains("BASH_VERSION")
            || text.contains("PROMPT_COMMAND=")
    };
    if hinted && signature {
        Confidence::Strong
    } else if hinted || signature {
        Confidence::Weak
    } else {
        Confidence::No
    }
}

impl Adapter for ZshAdapter {
    fn id(&self) -> &str {
        "zsh"
    }

    fn sniff(&self, bytes: &[u8], hint: Option<&str>) -> Confidence {
        shell_sniff(bytes, hint, true)
    }

    fn parse(&self, bytes: &[u8]) -> Result<Document> {
        shell_document(bytes)
    }

    fn plan(&self, doc: &Document, target: &CellPath, op: Op, value: &DataValue) -> Result<Patch> {
        shell_plan(doc, target, op, value)
    }

    fn validate(&self, old: &[u8], new: &[u8], patch: &Patch) -> Result<()> {
        validate_patch(self, old, new, patch)
    }

    fn capabilities(&self) -> Caps {
        Caps {
            writable: true,
            comment_preserving: true,
            block_granular: false,
            needs_cst: false,
        }
    }
}

impl Adapter for BashAdapter {
    fn id(&self) -> &str {
        "bash"
    }

    fn sniff(&self, bytes: &[u8], hint: Option<&str>) -> Confidence {
        shell_sniff(bytes, hint, false)
    }

    fn parse(&self, bytes: &[u8]) -> Result<Document> {
        shell_document(bytes)
    }

    fn plan(&self, doc: &Document, target: &CellPath, op: Op, value: &DataValue) -> Result<Patch> {
        shell_plan(doc, target, op, value)
    }

    fn validate(&self, old: &[u8], new: &[u8], patch: &Patch) -> Result<()> {
        validate_patch(self, old, new, patch)
    }

    fn capabilities(&self) -> Caps {
        Caps {
            writable: true,
            comment_preserving: true,
            block_granular: false,
            needs_cst: false,
        }
    }
}

/// The ENV configuration surfaces adapter: `/etc/environment` and `environment.d/*.conf`
/// (`NAME=VALUE` lines, `#` comments, optional double-quoted values with backslash escapes).
#[derive(Debug, Clone, Copy, Default)]
pub struct EnvAdapter;

impl EnvAdapter {
    /// The adapter's stable id.
    pub fn id(&self) -> &'static str {
        "env"
    }
}

/// One `NAME=VALUE` entry of an env surface, with the byte range of its value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnvEntry {
    /// The variable name.
    pub name: String,
    /// The unescaped value.
    pub value: String,
    /// The byte range of the value text (not including the trailing newline).
    pub value_start: usize,
    /// One past the last byte of the value text.
    pub value_end: usize,
}

/// Parse an env surface into entries (comments and blank lines are skipped; a line without `=` or
/// a malformed name is a parse error — the surface is refused rather than guessed at).
pub fn parse_env_entries(bytes: &[u8]) -> Result<Vec<EnvEntry>> {
    let text = std::str::from_utf8(bytes)
        .map_err(|_| error(ErrorCode::Encoding, "the env surface is not UTF-8 (W5)"))?;
    let mut entries = Vec::new();
    let mut offset = 0usize;
    for line in text.split_inclusive('\n') {
        let line_start = offset;
        offset += line.len();
        let body = line.trim_end_matches(['\n', '\r']);
        let trimmed = body.trim_start();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let lead = body.len() - trimmed.len();
        let Some(eq) = trimmed.find('=') else {
            return Err(error(
                ErrorCode::Parse,
                format!("env surface line `{trimmed}` has no `=` (expected NAME=VALUE)"),
            ));
        };
        let name = trimmed[..eq].trim();
        if name.is_empty()
            || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            || name.starts_with(|c: char| c.is_ascii_digit())
        {
            return Err(error(
                ErrorCode::Parse,
                format!("env surface line `{trimmed}`: `{name}` is not a variable name"),
            ));
        }
        let raw_value = &trimmed[eq + 1..];
        let value_start = line_start + lead + eq + 1;
        let value_end = line_start + lead + trimmed.len();
        let value = env_decode(raw_value.trim())?;
        entries.push(EnvEntry {
            name: name.to_string(),
            value,
            value_start,
            value_end,
        });
    }
    Ok(entries)
}

/// Decode an env value: double-quoted with backslash escapes, or a plain word.
fn env_decode(raw: &str) -> Result<String> {
    if let Some(inner) = raw.strip_prefix('"') {
        let Some(inner) = inner.strip_suffix('"') else {
            return Err(error(
                ErrorCode::Parse,
                "unterminated double quote in an env value",
            ));
        };
        let mut out = String::new();
        let mut chars = inner.chars();
        while let Some(c) = chars.next() {
            if c == '\\' {
                match chars.next() {
                    Some('n') => out.push('\n'),
                    Some('t') => out.push('\t'),
                    Some(other) => out.push(other),
                    None => {
                        return Err(error(
                            ErrorCode::Parse,
                            "trailing backslash in an env value",
                        ));
                    }
                }
            } else {
                out.push(c);
            }
        }
        Ok(out)
    } else {
        Ok(raw.to_string())
    }
}

/// Encode an env value: plain when every character is surface-safe, otherwise double-quoted with
/// backslash escapes.
pub fn env_encode(value: &str) -> String {
    let safe = !value.is_empty()
        && value.chars().all(|c| {
            c.is_ascii_alphanumeric()
                || matches!(
                    c,
                    '/' | '.' | '_' | '-' | ':' | '+' | '=' | '@' | ',' | '~' | '%'
                )
        });
    if safe {
        value.to_string()
    } else {
        let mut out = String::from("\"");
        for c in value.chars() {
            match c {
                '\\' => out.push_str("\\\\"),
                '"' => out.push_str("\\\""),
                '\n' => out.push_str("\\n"),
                '\t' => out.push_str("\\t"),
                other => out.push(other),
            }
        }
        out.push('"');
        out
    }
}

fn env_document(bytes: &[u8]) -> Result<Document> {
    let entries = parse_env_entries(bytes)?;
    let mut map = Map::new();
    for entry in entries {
        map.insert(entry.name, DataValue::Str(entry.value));
    }
    let cst = Cst {
        root: Node::new(NodeKind::Object, ByteRange::new(0, bytes.len())),
    };
    Ok(Document::new(
        PathBuf::new(),
        bytes.to_vec(),
        0,
        DataValue::Map(map),
        cst,
    ))
}

/// Resolve an env anchor: `EnvValue` is the value range after `=`, `EnvAppendLine` a zero-length
/// point at end of file.
pub fn resolve_env_range(doc: &Document, anchor: &Anchor) -> Result<ByteRange> {
    match anchor.kind {
        AnchorKind::EnvAppendLine => {
            let len = doc.bytes().len();
            Ok(ByteRange::new(len, len))
        }
        AnchorKind::EnvLine => {
            let entries = parse_env_entries(doc.bytes())?;
            let entry = entries
                .iter()
                .find(|entry| entry.name == anchor.selector)
                .ok_or_else(|| {
                    error(
                        ErrorCode::AnchorGone,
                        format!(
                            "anchor env_line `{}` no longer resolves (E_ANCHOR_GONE)",
                            anchor.selector
                        ),
                    )
                })?;
            let bytes = doc.bytes();
            let mut start = entry.value_start;
            while start > 0 && bytes[start - 1] != b'\n' {
                start -= 1;
            }
            let mut end = entry.value_end;
            if bytes.get(end) == Some(&b'\n') {
                end += 1;
            }
            Ok(ByteRange::new(start, end))
        }
        AnchorKind::EnvValue => {
            let entries = parse_env_entries(doc.bytes())?;
            let entry = entries
                .iter()
                .find(|entry| entry.name == anchor.selector)
                .ok_or_else(|| {
                    error(
                        ErrorCode::AnchorGone,
                        format!(
                            "anchor env_value `{}` no longer resolves (E_ANCHOR_GONE)",
                            anchor.selector
                        ),
                    )
                })?;
            Ok(ByteRange::new(entry.value_start, entry.value_end))
        }
        _ => Err(error(
            ErrorCode::AnchorGone,
            format!("anchor kind {} is not an env anchor", anchor.kind.as_str()),
        )),
    }
}

/// Plan an env surface write: `set` replaces the value (or appends `NAME=VALUE`); `+=` appends
/// `:value` to the existing value; `-=` removes the line.
fn env_plan(doc: &Document, target: &CellPath, op: Op, value: &DataValue) -> Result<Patch> {
    let name = target_name(target)?;
    let entries = parse_env_entries(doc.bytes())?;
    let existing = entries.iter().find(|entry| entry.name == name);
    let (anchor, replacement, new_bytes) = match op {
        Op::Set => {
            let text = scalar_text(value, target)?;
            if existing.is_some() {
                let anchor = Anchor::new(AnchorKind::EnvValue, name.clone());
                let range = resolve_env_range(doc, &anchor)?;
                let replacement = env_encode(&text);
                let new_bytes = splice(doc.bytes(), range, &replacement)?;
                (anchor, replacement, new_bytes)
            } else {
                let anchor = Anchor::new(AnchorKind::EnvAppendLine, name.clone());
                let len = doc.bytes().len();
                let sep = if doc.bytes().is_empty() || doc.bytes().ends_with(b"\n") {
                    ""
                } else {
                    "\n"
                };
                let replacement = format!("{sep}{name}={}\n", env_encode(&text));
                let new_bytes = splice(doc.bytes(), ByteRange::new(len, len), &replacement)?;
                (anchor, replacement, new_bytes)
            }
        }
        Op::SetAppend => {
            let text = scalar_text(value, target)?;
            let combined = match existing {
                Some(entry) if !entry.value.is_empty() => format!("{}:{text}", entry.value),
                _ => text,
            };
            return env_plan(doc, target, Op::Set, &DataValue::Str(combined));
        }
        Op::SetRemove | Op::Rollback => {
            if existing.is_none() {
                return Err(error(
                    ErrorCode::Validation,
                    format!("`{name}` is not set in this env surface"),
                ));
            }
            // the whole line `NAME=VALUE\n` is the splice (anchor `env_line`): from the line
            // start to the next line
            let anchor = Anchor::new(AnchorKind::EnvLine, name);
            let range = resolve_env_range(doc, &anchor)?;
            let strip = crate::bytes::splice(doc.bytes(), range, "")?;
            return Ok(Patch {
                file: doc.file.clone(),
                base_hash: *blake3::hash(doc.bytes()).as_bytes(),
                anchor,
                replacement: String::new(),
                warnings: Vec::new(),
                result_hash: *blake3::hash(&strip).as_bytes(),
            });
        }
    };
    Ok(Patch {
        file: doc.file.clone(),
        base_hash: *blake3::hash(doc.bytes()).as_bytes(),
        anchor,
        replacement,
        warnings: Vec::new(),
        result_hash: *blake3::hash(&new_bytes).as_bytes(),
    })
}

impl Adapter for EnvAdapter {
    fn id(&self) -> &str {
        "env"
    }

    fn sniff(&self, bytes: &[u8], hint: Option<&str>) -> Confidence {
        let hinted = hint.is_some_and(|hint| {
            let lower = hint.to_ascii_lowercase();
            let file = lower.rsplit('/').next().unwrap_or(&lower);
            file == "environment" || (file.ends_with(".conf") && lower.contains("environment.d"))
        });
        let looks = match parse_env_entries(bytes) {
            Ok(entries) => !entries.is_empty(),
            Err(_) => false,
        };
        if hinted && looks {
            Confidence::Strong
        } else if hinted || looks {
            Confidence::Weak
        } else {
            Confidence::No
        }
    }

    fn parse(&self, bytes: &[u8]) -> Result<Document> {
        env_document(bytes)
    }

    fn plan(&self, doc: &Document, target: &CellPath, op: Op, value: &DataValue) -> Result<Patch> {
        env_plan(doc, target, op, value)
    }

    fn validate(&self, old: &[u8], new: &[u8], patch: &Patch) -> Result<()> {
        validate_patch(self, old, new, patch)
    }

    fn capabilities(&self) -> Caps {
        Caps {
            writable: true,
            comment_preserving: true,
            block_granular: false,
            needs_cst: false,
        }
    }
}

/// The static adapter instances for the shell / env surfaces.
static ZSH: ZshAdapter = ZshAdapter;
static BASH: BashAdapter = BashAdapter;
static ENV: EnvAdapter = EnvAdapter;

/// The adapter for a shell rc file or env surface, chosen by the file's name (`~/.zshrc`,
/// `~/.zshenv`, `~/.zprofile`, `~/.bashrc`, `~/.bash_profile`, `~/.profile`, `environment`, an
/// `environment.d/*.conf` file). `None` for any other file.
pub fn adapter_for_path(path: &Path) -> Option<&'static dyn Adapter> {
    let text = path.to_string_lossy().to_ascii_lowercase();
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    match name.as_str() {
        ".zshrc" | ".zshenv" | ".zprofile" | ".zlogin" | ".zlogout" => Some(&ZSH),
        ".bashrc" | ".bash_profile" | ".bash_login" | ".profile" | ".bash_logout" => Some(&BASH),
        "environment" => Some(&ENV),
        _ if name.ends_with(".conf") && text.contains("environment.d") => Some(&ENV),
        _ => None,
    }
}

/// Whether a path is an ENV configuration surface (`/etc/environment`, `environment.d/*.conf`):
/// these live outside the user's config roots and are written only with explicit consent.
pub fn is_env_surface(path: &Path) -> bool {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    name == "environment"
        || (name.ends_with(".conf") && path.to_string_lossy().contains("environment.d"))
}

/// A planned write through an [`Adapter`]: the splice-complete new bytes and the hashes.
#[derive(Debug, Clone, PartialEq)]
pub struct AdapterPlan {
    /// The adapter id (`zsh`, `bash`, `env`).
    pub adapter: String,
    /// The file the write targets.
    pub file: PathBuf,
    /// The cell written (`root.NAME`).
    pub cell: String,
    /// `blake3` of the bytes the plan was made against.
    pub base_hash: [u8; 32],
    /// The exact bytes the commit writes.
    pub new_bytes: Vec<u8>,
    /// `blake3` of `new_bytes`.
    pub new_hash: [u8; 32],
    /// The anchored patch.
    pub patch: Patch,
}

/// Plan one write through `adapter`: parse → plan → resolve → splice → validate (W1/W3) — the
/// shared adapter write path for the shell rc files and env surfaces (T170).
pub fn plan_adapter_write(
    adapter: &dyn Adapter,
    file: &Path,
    bytes: &[u8],
    target: &CellPath,
    op: Op,
    value: &DataValue,
) -> Result<AdapterPlan> {
    let mut doc = adapter.parse(bytes)?;
    doc.file = file.to_path_buf();
    let patch = adapter.plan(&doc, target, op, value)?;
    let range = crate::resolve_range(&doc, &patch.anchor)?;
    let new_bytes = splice(bytes, range, &patch.replacement)?;
    adapter.validate(bytes, &new_bytes, &patch)?;
    let new_hash = *blake3::hash(&new_bytes).as_bytes();
    Ok(AdapterPlan {
        adapter: adapter.id().to_string(),
        file: file.to_path_buf(),
        cell: target.to_string(),
        base_hash: *blake3::hash(bytes).as_bytes(),
        new_bytes,
        new_hash,
        patch,
    })
}

/// Render an [`AdapterPlan`] as the dry-run text (the same shape the gate's plan rendering uses:
/// anchor, replacement, hashes, `nothing written`).
pub fn render_adapter_plan(plan: &AdapterPlan) -> String {
    let short = |hash: &[u8; 32]| blake3::Hash::from_bytes(*hash).to_hex()[..12].to_string();
    format!(
        "dry-run: set {} on {} ({})\n  anchor: {} `{}`\n  replacement: {:?}\n  base blake3: {}  result blake3: {}\n  adapter: {} (shared Adapter write path)\n  nothing written (dry-run)\n",
        plan.cell,
        plan.file.display(),
        plan.adapter,
        plan.patch.anchor.kind.as_str(),
        plan.patch.anchor.selector,
        plan.patch.replacement,
        short(&plan.base_hash),
        short(&plan.new_hash),
        plan.adapter
    )
}

/// Commit an [`AdapterPlan`]: every target path must resolve inside `root` unless the caller
/// consented (`allow_outside` — the outside-roots confirmation, §10.6) — otherwise the refusal is
/// `E_UNSAFE_PATH` and nothing is written. The file is re-read and its `blake3` must equal the
/// plan's `base_hash` (the CAS rule), then the new bytes land atomically (a temp file in the same
/// directory renamed over the target, mode preserved). Returns the file path.
pub fn commit_adapter_write(
    root: &Path,
    plan: &AdapterPlan,
    allow_outside: bool,
) -> Result<PathBuf> {
    let canonical_root = std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let parent = plan
        .file
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    let canonical_parent = std::fs::canonicalize(&parent).unwrap_or(parent);
    let candidate =
        canonical_parent.join(plan.file.file_name().map(PathBuf::from).unwrap_or_default());
    if !candidate.starts_with(&canonical_root) && !allow_outside {
        return Err(error(
            ErrorCode::UnsafePath,
            format!(
                "{} is outside the root {} — a write outside the roots needs consent \
                 (`--allow-outside-state`); nothing was written",
                candidate.display(),
                canonical_root.display()
            ),
        ));
    }
    let current = std::fs::read(&plan.file).map_err(|failure| {
        error(
            ErrorCode::NotFound,
            format!("{}: {failure}", plan.file.display()),
        )
    })?;
    if *blake3::hash(&current).as_bytes() != plan.base_hash {
        return Err(error(
            ErrorCode::Conflict,
            format!(
                "{} changed since the plan (base hash mismatch)",
                plan.file.display()
            ),
        ));
    }
    let mode = std::fs::metadata(&plan.file)
        .map(|meta| {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                meta.permissions().mode()
            }
            #[cfg(not(unix))]
            {
                let _ = meta;
                0o644u32
            }
        })
        .unwrap_or(0o644);
    let tmp = canonical_parent.join(format!(
        ".{}.codex-tmp-{}",
        plan.file
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_default(),
        std::process::id()
    ));
    std::fs::write(&tmp, &plan.new_bytes).map_err(|failure| {
        error(
            ErrorCode::DirNotWritable,
            format!("{}: {failure}", tmp.display()),
        )
    })?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(mode));
    }
    std::fs::rename(&tmp, &plan.file).map_err(|failure| {
        let _ = std::fs::remove_file(&tmp);
        error(
            ErrorCode::DirNotWritable,
            format!("{}: {failure}", plan.file.display()),
        )
    })?;
    Ok(plan.file.clone())
}
