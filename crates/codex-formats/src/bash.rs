//! POSIX-sh / bash shell rc adapter (§7.3, SR-12 §1, R15–R16): parse an rc file into statements
//! with byte ranges, plan a byte-exact splice (set a variable, set an alias, remove a statement),
//! resolve the anchor range and validate the result (W1 reparse, W3 untouched region, hash).
//!
//! The adapter never rewrites the file: a statement is replaced inside its own byte range, so
//! comments, blank lines and every other statement stay byte-identical. The same engine backs the
//! zsh dialect ([`crate::zsh`]); the dialect only changes the id, the sniff hints and the load
//! order.

/// The statement kinds an rc file is parsed into.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatementKind {
    /// A `#` comment line.
    Comment,
    /// A blank line.
    Blank,
    /// `NAME=value`.
    Assignment,
    /// `export NAME=value`.
    Export,
    /// `alias name='value'`.
    Alias,
    /// `name() { … }` (a function definition, brace to brace).
    Function,
    /// `source path` / `. path`.
    Source,
    /// Anything else, kept verbatim.
    Other,
}

/// One parsed statement with its byte range and its extracted name/value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellStatement {
    /// The statement kind.
    pub kind: StatementKind,
    /// Start byte (inclusive).
    pub start: usize,
    /// End byte (exclusive).
    pub end: usize,
    /// The statement text, without its trailing newline.
    pub text: String,
    /// The variable / alias / function name when the statement has one.
    pub name: Option<String>,
    /// The raw value text (quotes kept) for an assignment or alias.
    pub value: Option<String>,
    /// Start byte of the value (assignments only).
    pub value_start: Option<usize>,
    /// End byte of the value (exclusive, before the newline).
    pub value_end: Option<usize>,
}

/// A parsed shell rc document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellDocument {
    file: String,
    bytes: Vec<u8>,
    statements: Vec<ShellStatement>,
}

impl ShellDocument {
    /// The file name the document was parsed from (empty when from bytes).
    pub fn file(&self) -> &str {
        &self.file
    }

    /// The original bytes.
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// The original text (UTF-8; parsing required UTF-8).
    pub fn text(&self) -> &str {
        std::str::from_utf8(&self.bytes).unwrap_or("")
    }

    /// The parsed statements in file order.
    pub fn statements(&self) -> &[ShellStatement] {
        &self.statements
    }

    /// The first statement with `name` (assignment, export, alias or function).
    pub fn find(&self, name: &str) -> Option<&ShellStatement> {
        self.statements
            .iter()
            .find(|statement| statement.name.as_deref() == Some(name))
    }

    /// The raw value text of a variable or alias.
    pub fn value_of(&self, name: &str) -> Option<&str> {
        self.find(name)
            .and_then(|statement| statement.value.as_deref())
    }

    /// Whether the document sets `name`.
    pub fn has(&self, name: &str) -> bool {
        self.find(name).is_some()
    }

    /// Parse bytes (UTF-8 required; a leading BOM is kept as part of the first statement).
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        let text = std::str::from_utf8(bytes).map_err(|error| format!("not UTF-8: {error}"))?;
        let mut statements = Vec::new();
        let mut offset = 0usize;
        let lines: Vec<&str> = text.split_inclusive('\n').collect();
        let mut index = 0usize;
        while index < lines.len() {
            let line = lines[index];
            let line_start = offset;
            let line_end = offset + line.len();
            let bare = line
                .strip_suffix('\n')
                .map(|l| l.strip_suffix('\r').unwrap_or(l))
                .unwrap_or(line);
            let trimmed = bare.trim();
            let kind_and = classify(trimmed, line_start, line_end, bare);
            offset = line_end;
            index += 1;
            // A function statement swallows lines until the brace that closes it.
            if kind_and.kind == StatementKind::Function {
                let mut depth = brace_delta(bare);
                let mut end = line_end;
                while depth > 0 && index < lines.len() {
                    let next = lines[index];
                    depth += brace_delta(next);
                    end += next.len();
                    index += 1;
                }
                let text = String::from_utf8_lossy(&bytes[line_start..end])
                    .trim_end_matches('\n')
                    .to_string();
                statements.push(ShellStatement {
                    kind: StatementKind::Function,
                    start: line_start,
                    end,
                    text,
                    ..kind_and
                });
                offset = end;
                continue;
            }
            statements.push(kind_and);
        }
        Ok(ShellDocument {
            file: String::new(),
            bytes: bytes.to_vec(),
            statements,
        })
    }

    /// Attach a file name.
    pub fn with_file(mut self, file: impl Into<String>) -> Self {
        self.file = file.into();
        self
    }
}

fn brace_delta(line: &str) -> i32 {
    let open = line.matches('{').count() as i32;
    let close = line.matches('}').count() as i32;
    open - close
}

fn classify(trimmed: &str, start: usize, end: usize, bare: &str) -> ShellStatement {
    if trimmed.is_empty() {
        return ShellStatement {
            kind: StatementKind::Blank,
            start,
            end,
            text: bare.to_string(),
            name: None,
            value: None,
            value_start: None,
            value_end: None,
        };
    }
    if trimmed.starts_with('#') {
        return ShellStatement {
            kind: StatementKind::Comment,
            start,
            end,
            text: bare.to_string(),
            name: None,
            value: None,
            value_start: None,
            value_end: None,
        };
    }
    if let Some(rest) = trimmed.strip_prefix("alias ")
        && let Some((name, value)) = rest.split_once('=')
    {
        let value_trimmed = value.trim();
        return ShellStatement {
            kind: StatementKind::Alias,
            start,
            end,
            text: bare.to_string(),
            name: Some(name.trim().to_string()),
            // strip surrounding quotes for the value view
            value: Some(unquote(value_trimmed).to_string()),
            value_start: Some(start + bare.find(value_trimmed).unwrap_or(bare.len())),
            value_end: Some(start + bare.len()),
        };
    }
    let (kind, body) = if let Some(rest) = trimmed.strip_prefix("export ") {
        (StatementKind::Export, rest)
    } else if trimmed.starts_with("source ") || trimmed.starts_with(". ") {
        return ShellStatement {
            kind: StatementKind::Source,
            start,
            end,
            text: bare.to_string(),
            name: None,
            value: Some(trimmed.to_string()),
            value_start: None,
            value_end: None,
        };
    } else {
        (StatementKind::Assignment, trimmed)
    };
    if let Some((name, value)) = body.split_once('=') {
        let name = name.trim();
        if is_name(name) {
            let value_start_in_bare = bare.find('=').map(|p| p + 1).unwrap_or(bare.len());
            return ShellStatement {
                kind,
                start,
                end,
                text: bare.to_string(),
                name: Some(name.to_string()),
                value: Some(value.to_string()),
                value_start: Some(start + value_start_in_bare),
                value_end: Some(start + bare.len()),
            };
        }
    }
    if let Some(head) = trimmed.split("()").next()
        && trimmed.contains("()")
        && is_name(head.trim())
    {
        return ShellStatement {
            kind: StatementKind::Function,
            start,
            end,
            text: bare.to_string(),
            name: Some(head.trim().to_string()),
            value: None,
            value_start: None,
            value_end: None,
        };
    }
    ShellStatement {
        kind: StatementKind::Other,
        start,
        end,
        text: bare.to_string(),
        name: None,
        value: None,
        value_start: None,
        value_end: None,
    }
}

fn is_name(text: &str) -> bool {
    !text.is_empty()
        && text.chars().enumerate().all(|(index, c)| {
            c == '_' || c.is_ascii_alphanumeric() && !(index == 0 && c.is_ascii_digit())
        })
        && text
            .chars()
            .next()
            .is_some_and(|c| c == '_' || c.is_ascii_alphabetic())
}

fn unquote(text: &str) -> &str {
    for quote in ['\'', '"'] {
        if text.len() >= 2 && text.starts_with(quote) && text.ends_with(quote) {
            return &text[1..text.len() - 1];
        }
    }
    text
}

/// The anchor of a planned splice: what op was planned for which name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellAnchor {
    /// `set` (update the value or append a new line), `alias`, or `remove`.
    pub op: String,
    /// The variable / alias / function name.
    pub name: String,
}

/// A planned byte-exact splice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellSplice {
    /// The anchor (resolved again at commit time by [`resolve_range`]).
    pub anchor: ShellAnchor,
    /// The byte range `[start, end)` the replacement goes into.
    pub start: usize,
    /// End byte (exclusive).
    pub end: usize,
    /// The exact bytes spliced in.
    pub replacement: String,
    /// blake3 of the bytes the plan was made against (16 hex chars).
    pub base_hash: String,
    /// blake3 of the expected result bytes (16 hex chars).
    pub result_hash: String,
    /// Non-fatal notices.
    pub warnings: Vec<String>,
}

/// The 16-hex blake3 of some bytes.
pub fn hash16(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex()[..16].to_string()
}

/// Splice `replacement` into `bytes[start..end]`.
pub fn splice(
    bytes: &[u8],
    start: usize,
    end: usize,
    replacement: &str,
) -> Result<Vec<u8>, String> {
    if start > end || end > bytes.len() {
        return Err(format!(
            "range {start}..{end} is out of bounds for {} bytes",
            bytes.len()
        ));
    }
    let mut out = Vec::with_capacity(bytes.len() + replacement.len());
    out.extend_from_slice(&bytes[..start]);
    out.extend_from_slice(replacement.as_bytes());
    out.extend_from_slice(&bytes[end..]);
    Ok(out)
}

fn statements_of(doc: &ShellDocument) -> &[ShellStatement] {
    doc.statements()
}

/// Resolve an anchor to its byte range in `doc`.
pub fn resolve_range(doc: &ShellDocument, anchor: &ShellAnchor) -> Option<(usize, usize)> {
    match anchor.op.as_str() {
        "remove" | "alias" => {
            let statement = statements_of(doc)
                .iter()
                .find(|s| s.name.as_deref() == Some(&anchor.name))?;
            Some((statement.start, statement.end))
        }
        _ => {
            let statement = statements_of(doc)
                .iter()
                .find(|s| s.name.as_deref() == Some(&anchor.name))?;
            match (statement.value_start, statement.value_end) {
                (Some(start), Some(end)) => Some((start, end)),
                _ => Some((statement.start, statement.end)),
            }
        }
    }
}

/// Plan `NAME=value` (or `export NAME=value`): update the existing statement's value in place, or
/// append a line when the variable is absent.
pub fn plan_set(
    doc: &ShellDocument,
    name: &str,
    value: &str,
    export: bool,
) -> Result<ShellSplice, String> {
    if !is_name(name) {
        return Err(format!("`{name}` is not a shell variable name"));
    }
    if value.contains('\n') {
        return Err("a value may not contain a newline".to_string());
    }
    let bytes = doc.bytes();
    let (start, end, replacement) = match doc.find(name) {
        Some(statement)
            if statement.kind == StatementKind::Alias
                || statement.kind == StatementKind::Function =>
        {
            return Err(format!(
                "`{name}` is a {}",
                if statement.kind == StatementKind::Alias {
                    "alias"
                } else {
                    "function"
                }
            ));
        }
        Some(statement) => match (statement.value_start, statement.value_end) {
            (Some(start), Some(end)) => (start, end, value.to_string()),
            _ => (statement.start, statement.end, format!("{name}={value}")),
        },
        None => {
            let end = bytes.len();
            let newline = if bytes.is_empty() || bytes.ends_with(b"\n") {
                ""
            } else {
                "\n"
            };
            let line = if export {
                format!("{newline}export {name}={value}\n")
            } else {
                format!("{newline}{name}={value}\n")
            };
            (end, end, line)
        }
    };
    finish(
        doc,
        ShellAnchor {
            op: "set".to_string(),
            name: name.to_string(),
        },
        start,
        end,
        replacement,
    )
}

/// Plan `alias name='value'`: replace the alias statement or append one.
pub fn plan_alias(doc: &ShellDocument, name: &str, value: &str) -> Result<ShellSplice, String> {
    if value.contains('\n') {
        return Err("an alias value may not contain a newline".to_string());
    }
    let bytes = doc.bytes();
    let quoted = if value.starts_with('\'') && value.ends_with('\'')
        || value.starts_with('"') && value.ends_with('"')
    {
        value.to_string()
    } else {
        format!("'{value}'")
    };
    let (start, end, replacement) = match doc.find(name) {
        Some(statement) if statement.kind == StatementKind::Alias => {
            let trailing = if bytes[statement.start..statement.end].ends_with(b"\n") {
                "\n"
            } else {
                ""
            };
            (
                statement.start,
                statement.end,
                format!("alias {name}={quoted}{trailing}"),
            )
        }
        Some(_) => return Err(format!("`{name}` is not an alias")),
        None => {
            let end = bytes.len();
            let newline = if bytes.is_empty() || bytes.ends_with(b"\n") {
                ""
            } else {
                "\n"
            };
            (end, end, format!("{newline}alias {name}={quoted}\n"))
        }
    };
    finish(
        doc,
        ShellAnchor {
            op: "alias".to_string(),
            name: name.to_string(),
        },
        start,
        end,
        replacement,
    )
}

/// Plan the removal of the statement that defines `name` (variable, alias or function), including
/// its trailing newline.
pub fn plan_remove(doc: &ShellDocument, name: &str) -> Result<ShellSplice, String> {
    let Some(statement) = doc.find(name) else {
        return Err(format!("`{name}` is not defined in the document"));
    };
    finish(
        doc,
        ShellAnchor {
            op: "remove".to_string(),
            name: name.to_string(),
        },
        statement.start,
        statement.end,
        String::new(),
    )
}

fn finish(
    doc: &ShellDocument,
    anchor: ShellAnchor,
    start: usize,
    end: usize,
    replacement: String,
) -> Result<ShellSplice, String> {
    let new_bytes = splice(doc.bytes(), start, end, &replacement)?;
    // W1: the result must parse.
    ShellDocument::parse(&new_bytes)?;
    let base_hash = hash16(doc.bytes());
    let result_hash = hash16(&new_bytes);
    Ok(ShellSplice {
        anchor,
        start,
        end,
        replacement,
        base_hash,
        result_hash,
        warnings: Vec::new(),
    })
}

/// Validate a planned splice against the bytes about to be written (W3 + hash).
///
/// * W3 — `new` must equal `old` with `splice.replacement` spliced into the range
///   [`resolve_range`] finds for the anchor (or the recorded range when the anchor was an append).
/// * W1 — `new` must parse.
/// * the result hash must equal `splice.result_hash`.
pub fn validate(old: &[u8], new: &[u8], planned: &ShellSplice) -> Result<(), String> {
    let old_doc = ShellDocument::parse(old)?;
    let (start, end) = match resolve_range(&old_doc, &planned.anchor) {
        Some(range) => range,
        None => (planned.start, planned.end),
    };
    if hash16(old) != planned.base_hash {
        return Err("base hash mismatch: the file changed since the plan".to_string());
    }
    let expected = splice(old, start, end, &planned.replacement)?;
    if expected != new {
        return Err("W3: bytes outside the anchored range differ from the splice".to_string());
    }
    ShellDocument::parse(new)?;
    if hash16(new) != planned.result_hash {
        return Err("result hash mismatch".to_string());
    }
    Ok(())
}

/// The load order of bash rc files (§SR-12), for a home directory: `/etc/profile`,
/// `~/.bash_profile` | `~/.bash_login` | `~/.profile`, then `~/.bashrc` (interactive).
pub fn bash_load_order(home: &str) -> Vec<LoadFile> {
    vec![
        LoadFile::new("/etc/profile", Some(true), true, "login: system profile"),
        LoadFile::new(
            &format!("{home}/.bash_profile"),
            Some(false),
            true,
            "login: first of the user files found",
        ),
        LoadFile::new(
            &format!("{home}/.bash_login"),
            Some(false),
            true,
            "login: only when .bash_profile is absent",
        ),
        LoadFile::new(
            &format!("{home}/.profile"),
            Some(false),
            false,
            "login: only when neither of the above exists",
        ),
        LoadFile::new(
            &format!("{home}/.bashrc"),
            Some(false),
            false,
            "interactive non-login: sourced by .bash_profile",
        ),
    ]
}

/// One file in a shell's load order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadFile {
    /// The path.
    pub path: String,
    /// Whether the file is user-owned (`~`) or a system file.
    pub user: Option<bool>,
    /// Whether the file is read for a login shell.
    pub login: bool,
    /// The role of the file in the load order.
    pub role: String,
}

impl LoadFile {
    fn new(path: &str, user: Option<bool>, login: bool, role: &str) -> Self {
        Self {
            path: path.to_string(),
            user,
            login,
            role: role.to_string(),
        }
    }
}
