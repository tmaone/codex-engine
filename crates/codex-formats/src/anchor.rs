//! Anchors: structural selectors that name a region of a document without storing offsets.

use codex_proto::{CellPath, ErrorCode, SegmentKind};

use crate::{Result, error};

/// The structural kind of a region an [`Anchor`] names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum AnchorKind {
    /// An existing object member: the range is the member's **value** (replaced by `set`).
    ObjectMember,
    /// New member(s) inserted at the end of an object: the selector names the **enclosing
    /// object** (the replacement carries the keys and separators) and the range is the insertion
    /// point after its last member (or just after `{` when it is empty).
    ObjectInsert,
    /// A member to be deleted: the range covers the member and its attached separator.
    ObjectMemberRemove,
    /// An existing array element: the range is the element's value.
    ArrayElement,
    /// An element to be appended: the range is the insertion point at the end of the array
    /// (after its last element, or just after `[` when it is empty).
    ArrayAppend,
    /// An element to be deleted: the range covers the element and its attached separator.
    ArrayElementRemove,
    /// A new key/line inserted into an existing TOML table: the selector names the **table**
    /// (empty for the document root) and the range is the insertion point for a new line —
    /// after the table's last value line (or after its header line, or at the end of the
    /// root's leading section).
    TableInsert,
    /// A new TOML `[table]` section appended at end of file: the selector names the target
    /// path of the new table/member and the range is the end of the document.
    TableAppend,
    /// A fish `set` statement's value argv: the selector names the variable; the range runs
    /// from the end of the variable name to the end of the last value word (zero-length at the
    /// name's end when the statement has no values). The replacement is the whole new argv text
    /// (a leading space included when values follow).
    FishSetValues,
    /// A fish `fish_add_path` line's path arguments: the selector names the variable it writes
    /// (`PATH` by default, or the `-P`/`--path` name); the range spans the arguments, or sits
    /// right after the last option when there are none.
    FishPathArgs,
    /// A fish `function NAME … end` block: the selector names the function; the range is the
    /// whole block, header through `end`.
    FishFunctionBlock,
    /// A fish `abbr` declaration statement: the selector names the abbreviation; the range is
    /// the whole statement.
    FishAbbrBlock,
    /// A fish line appended at end of file (creating a missing variable): the selector names
    /// the variable; the range is a zero-length point at end of file.
    FishAppendLine,
    /// A zsh/bash `NAME=value` statement's value range: the selector names the variable; the
    /// range is the value text (or the whole statement when it has no value).
    ShellStatement,
    /// A zsh/bash statement to be deleted: the selector names the variable; the range is the
    /// whole statement.
    ShellStatementRemove,
    /// A shell line appended at end of file: the selector names the variable; the range is a
    /// zero-length point at end of file.
    ShellAppendLine,
    /// An env surface (`environment`, `environment.d/*.conf`) entry's value range: the selector
    /// names the variable; the range runs from after `=` to the end of the line.
    EnvValue,
    /// An env surface line appended at end of file: the selector names the variable; the range
    /// is a zero-length point at end of file.
    EnvAppendLine,
    /// A whole env surface line to delete (the entry and its trailing newline): the selector
    /// names the variable.
    EnvLine,
}

impl AnchorKind {
    /// The wire name recorded in selectors and diagnostics (`object_member`, `array_append`, …).
    pub const fn as_str(self) -> &'static str {
        match self {
            AnchorKind::ObjectMember => "object_member",
            AnchorKind::ObjectInsert => "object_insert",
            AnchorKind::ObjectMemberRemove => "object_member_remove",
            AnchorKind::ArrayElement => "array_element",
            AnchorKind::ArrayAppend => "array_append",
            AnchorKind::ArrayElementRemove => "array_element_remove",
            AnchorKind::TableInsert => "table_insert",
            AnchorKind::TableAppend => "table_append",
            AnchorKind::FishSetValues => "fish_set_values",
            AnchorKind::FishPathArgs => "fish_path_args",
            AnchorKind::FishFunctionBlock => "fish_function_block",
            AnchorKind::FishAbbrBlock => "fish_abbr_block",
            AnchorKind::FishAppendLine => "fish_append_line",
            AnchorKind::ShellStatement => "shell_statement",
            AnchorKind::ShellStatementRemove => "shell_statement_remove",
            AnchorKind::ShellAppendLine => "shell_append_line",
            AnchorKind::EnvValue => "env_value",
            AnchorKind::EnvAppendLine => "env_append_line",
            AnchorKind::EnvLine => "env_line",
        }
    }
}

/// A structural anchor (§24.3): a kind and a selector such as `daemon.workers` or `a[2].b`.
///
/// Offsets are never stored across calls: the range is recomputed from a fresh parse by
/// [`crate::resolve_range`], and a missing structure is `E_ANCHOR_GONE`.
///
/// # Selector notation
///
/// The selector is the canonical path notation of the target inside the document: object keys
/// joined by `.` (`daemon.workers`), array indices in brackets (`a[2].b`). A key that is not a
/// plain identifier (`[A-Za-z_][A-Za-z0-9_-]*`) is written as a JSON string (`"a.b"`, `"x y"`).
/// An empty selector is the document root. Array indices in a selector are always canonical and
/// non-negative (a negative index is resolved against the array before the anchor is built).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Anchor {
    /// The structural kind of the anchored region.
    pub kind: AnchorKind,
    /// The canonical selector path (see the type docs).
    pub selector: String,
}

impl Anchor {
    /// Build an anchor from a kind and a selector.
    pub fn new(kind: AnchorKind, selector: impl Into<String>) -> Self {
        Self {
            kind,
            selector: selector.into(),
        }
    }
}

/// One concrete step of a target path: an object key or an array index (negative counts from the
/// end of the array, per §7.2).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum PathStep {
    /// An object key.
    Key(String),
    /// An array index; a negative index counts from the end (`-1` is the last element).
    Index(i64),
}

/// One canonical step of an anchor selector: an object key or a non-negative array index.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum SelectorStep {
    /// An object key.
    Key(String),
    /// A non-negative array index.
    Index(usize),
}

/// Turn a target [`CellPath`] into concrete [`PathStep`]s.
///
/// The path's `root` ident names the file's cell in the graph and is not looked up inside the
/// document; the path's segments address nodes inside the document. A segment that is not a
/// concrete key or index (a wildcard, a range, a call, `~`) is refused with `E_UNSUPPORTED`:
/// writes need one concrete target. An empty result means the document root itself.
pub fn path_steps(path: &CellPath) -> Result<Vec<PathStep>> {
    let mut steps = Vec::with_capacity(path.segments.len());
    for segment in &path.segments {
        match &segment.kind {
            SegmentKind::Key(name) => steps.push(PathStep::Key(name.clone())),
            SegmentKind::Index(index) => steps.push(PathStep::Index(*index)),
            SegmentKind::Wildcard => return Err(non_concrete(path, "wildcard `*`")),
            SegmentKind::Range { .. } => return Err(non_concrete(path, "range `[lo..hi]`")),
            SegmentKind::Home => return Err(non_concrete(path, "`~`")),
            SegmentKind::Call => return Err(non_concrete(path, "call `.(args)`")),
        }
    }
    Ok(steps)
}

fn non_concrete(path: &CellPath, what: &str) -> crate::Error {
    error(
        ErrorCode::Unsupported,
        format!(
            "the target path `{path}` is not concrete: {what} cannot be written (writes need \
             object keys and array indices)"
        ),
    )
}

/// Is this key safe to write bare in a selector (no quoting needed)?
fn is_plain_key(key: &str) -> bool {
    let mut chars = key.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// Format steps as the canonical selector (see [`Anchor`]).
pub fn format_selector(steps: &[SelectorStep]) -> String {
    let mut out = String::new();
    for (index, step) in steps.iter().enumerate() {
        match step {
            SelectorStep::Key(key) => {
                if index > 0 {
                    out.push('.');
                }
                if is_plain_key(key) {
                    out.push_str(key);
                } else {
                    out.push_str(&quote_key(key));
                }
            }
            SelectorStep::Index(i) => {
                out.push('[');
                out.push_str(&i.to_string());
                out.push(']');
            }
        }
    }
    out
}

fn quote_key(key: &str) -> String {
    serde_json::to_string(key).unwrap_or_else(|_| String::from("\"\""))
}

/// Parse a canonical selector back into steps. An empty selector is the document root.
pub fn parse_selector(selector: &str) -> Result<Vec<SelectorStep>> {
    let bytes = selector.as_bytes();
    let mut steps = Vec::new();
    let mut pos = 0;
    if bytes.is_empty() {
        return Ok(steps);
    }
    loop {
        if pos >= bytes.len() {
            break;
        }
        match bytes[pos] {
            b'[' => {
                let close = selector[pos + 1..]
                    .find(']')
                    .map(|rel| pos + 1 + rel)
                    .ok_or_else(|| selector_error(selector, "unterminated `[` index"))?;
                let digits = &selector[pos + 1..close];
                if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
                    return Err(selector_error(selector, "invalid array index in selector"));
                }
                let index: usize = digits.parse().map_err(|_| {
                    selector_error(selector, "array index out of range in selector")
                })?;
                steps.push(SelectorStep::Index(index));
                pos = close + 1;
            }
            b'"' => {
                let mut end = pos + 1;
                let mut escaped = false;
                while end < bytes.len() {
                    let byte = bytes[end];
                    if escaped {
                        escaped = false;
                        end += 1;
                    } else if byte == b'\\' {
                        escaped = true;
                        end += 1;
                    } else if byte == b'"' {
                        break;
                    } else {
                        end += 1;
                    }
                }
                if end >= bytes.len() || bytes[end] != b'"' {
                    return Err(selector_error(
                        selector,
                        "unterminated quoted key in selector",
                    ));
                }
                let key: String = serde_json::from_str(&selector[pos..=end])
                    .map_err(|_| selector_error(selector, "invalid quoted key in selector"))?;
                steps.push(SelectorStep::Key(key));
                pos = end + 1;
            }
            _ => {
                let start = pos;
                while pos < bytes.len() && bytes[pos] != b'.' && bytes[pos] != b'[' {
                    pos += 1;
                }
                let key = &selector[start..pos];
                if key.is_empty() {
                    return Err(selector_error(selector, "empty key in selector"));
                }
                steps.push(SelectorStep::Key(key.to_string()));
            }
        }
        if pos < bytes.len() {
            match bytes[pos] {
                b'.' => {
                    pos += 1;
                    if pos >= bytes.len() {
                        return Err(selector_error(selector, "trailing `.` in selector"));
                    }
                }
                b'[' => {}
                _ => return Err(selector_error(selector, "unexpected character in selector")),
            }
        }
    }
    Ok(steps)
}

fn selector_error(selector: &str, message: &str) -> crate::Error {
    error(ErrorCode::AnchorGone, format!("{message}: `{selector}`"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selector_round_trips_plain_and_quoted_keys() {
        let steps = vec![
            SelectorStep::Key("daemon".into()),
            SelectorStep::Key("workers".into()),
            SelectorStep::Index(2),
            SelectorStep::Key("a.b".into()),
            SelectorStep::Key("x y".into()),
            SelectorStep::Key("1st".into()),
        ];
        let selector = format_selector(&steps);
        assert_eq!(selector, "daemon.workers[2].\"a.b\".\"x y\".\"1st\"");
        assert_eq!(parse_selector(&selector).unwrap(), steps);
    }

    #[test]
    fn empty_selector_is_the_root() {
        assert_eq!(parse_selector("").unwrap(), vec![]);
        assert_eq!(format_selector(&[]), "");
    }

    #[test]
    fn bad_selectors_are_anchor_gone() {
        for bad in ["a..b", "a[", "a[x]", "a[1", "\"open", "a."] {
            let err = parse_selector(bad).unwrap_err();
            assert_eq!(err.code(), ErrorCode::AnchorGone, "{bad}");
        }
    }

    #[test]
    fn root_selector_with_leading_index_formats() {
        let steps = vec![SelectorStep::Index(0), SelectorStep::Key("name".into())];
        let selector = format_selector(&steps);
        assert_eq!(selector, "[0].name");
        assert_eq!(parse_selector(&selector).unwrap(), steps);
    }
}
