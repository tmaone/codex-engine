//! [`resolve_range`]: the anchor + the CST-lite give the byte range to splice (§24.3).

use crate::Result;
use crate::anchor::{Anchor, AnchorKind, SelectorStep, parse_selector};
use crate::bytes::{indent_before, line_end_after, line_start_of, text_slice};
use crate::document::{Document, Node, NodeKind, anchor_gone};
use crate::patch::ByteRange;

/// Resolve an anchor against `doc`, returning the absolute byte range its kind names.
///
/// | kind | range |
/// |---|---|
/// | `object_member` | the member's value |
/// | `object_insert` | the object selector names: zero-length point after its last member (or after `{`) |
/// | `object_member_remove` | the member plus its separator (and its line, when it is alone on one) |
/// | `array_element` | the element |
/// | `array_append` | zero-length point after the array's last element (or after `[`) |
/// | `array_element_remove` | the element plus its separator (and its line, when it is alone on one) |
///
/// The range is recomputed from `doc`'s CST every time: no offset is ever stored in an anchor.
/// When the named structure is not there (a key vanished, an index moved past the end, a
/// container changed kind) the answer is `E_ANCHOR_GONE`; when the selector itself is malformed
/// it is also `E_ANCHOR_GONE` (it can only come from a corrupt record).
pub fn resolve_range(doc: &Document, anchor: &Anchor) -> Result<ByteRange> {
    let steps = parse_selector(&anchor.selector)?;
    let root = doc.root();
    match anchor.kind {
        AnchorKind::ObjectMember => {
            let (parent_steps, key) = split_last_key(anchor)?;
            let object = walk(root, &parent_steps).ok_or_else(|| gone(anchor))?;
            if object.kind != NodeKind::Object {
                return Err(anchor_gone(format!(
                    "anchor {} `{}`: the enclosing node is {}, not an object",
                    anchor.kind.as_str(),
                    anchor.selector,
                    object.kind.as_str()
                )));
            }
            let index = find_member_index(object, &key).ok_or_else(|| gone(anchor))?;
            let member = object.children.get(index).ok_or_else(|| gone(anchor))?;
            let value = member.member_value().ok_or_else(|| gone(anchor))?;
            Ok(value.span)
        }
        AnchorKind::ArrayElement => {
            let (parent_steps, index) = split_last_index(anchor)?;
            let array = walk(root, &parent_steps).ok_or_else(|| gone(anchor))?;
            if array.kind != NodeKind::Array {
                return Err(anchor_gone(format!(
                    "anchor {} `{}`: the enclosing node is {}, not an array",
                    anchor.kind.as_str(),
                    anchor.selector,
                    array.kind.as_str()
                )));
            }
            let element = array.children.get(index).ok_or_else(|| gone(anchor))?;
            Ok(element.span)
        }
        AnchorKind::ObjectInsert => {
            // The selector names the enclosing object; the range is its end (see the module docs).
            let object = walk(root, &steps).ok_or_else(|| gone(anchor))?;
            if object.kind != NodeKind::Object {
                return Err(anchor_gone(format!(
                    "anchor {} `{}`: the node is {}, not an object",
                    anchor.kind.as_str(),
                    anchor.selector,
                    object.kind.as_str()
                )));
            }
            Ok(insert_point(object))
        }
        AnchorKind::ObjectMemberRemove => {
            let (parent_steps, key) = split_last_key(anchor)?;
            let object = walk(root, &parent_steps).ok_or_else(|| gone(anchor))?;
            if object.kind != NodeKind::Object {
                return Err(anchor_gone(format!(
                    "anchor {} `{}`: the enclosing node is {}, not an object",
                    anchor.kind.as_str(),
                    anchor.selector,
                    object.kind.as_str()
                )));
            }
            let index = find_member_index(object, &key).ok_or_else(|| gone(anchor))?;
            Ok(deletion_range(doc, object, index))
        }
        AnchorKind::ArrayAppend => {
            let array = walk(root, &steps).ok_or_else(|| gone(anchor))?;
            if array.kind != NodeKind::Array {
                return Err(anchor_gone(format!(
                    "anchor {} `{}`: the node is {}, not an array",
                    anchor.kind.as_str(),
                    anchor.selector,
                    array.kind.as_str()
                )));
            }
            let site = array_append_site(doc, array)?;
            Ok(ByteRange::new(site.point, site.point))
        }
        AnchorKind::ArrayElementRemove => {
            let (parent_steps, index) = split_last_index(anchor)?;
            let array = walk(root, &parent_steps).ok_or_else(|| gone(anchor))?;
            if array.kind != NodeKind::Array {
                return Err(anchor_gone(format!(
                    "anchor {} `{}`: the enclosing node is {}, not an array",
                    anchor.kind.as_str(),
                    anchor.selector,
                    array.kind.as_str()
                )));
            }
            if index >= array.children.len() {
                return Err(gone(anchor));
            }
            Ok(deletion_range(doc, array, index))
        }
        AnchorKind::TableInsert => crate::toml::resolve_table_insert(doc, anchor),
        AnchorKind::FishSetValues
        | AnchorKind::FishPathArgs
        | AnchorKind::FishFunctionBlock
        | AnchorKind::FishAbbrBlock
        | AnchorKind::FishAppendLine => crate::fish::resolve_fish_range(doc, anchor),
        AnchorKind::TableAppend => {
            let len = doc.bytes().len();
            Ok(ByteRange::new(len, len))
        }
        AnchorKind::ShellStatement
        | AnchorKind::ShellStatementRemove
        | AnchorKind::ShellAppendLine => crate::shell_adapter::resolve_shell_range(doc, anchor),
        AnchorKind::EnvValue | AnchorKind::EnvAppendLine | AnchorKind::EnvLine => {
            crate::shell_adapter::resolve_env_range(doc, anchor)
        }
    }
}

fn gone(anchor: &Anchor) -> crate::Error {
    anchor_gone(format!(
        "anchor {} `{}` no longer resolves in this document (E_ANCHOR_GONE: re-plan against the \
         current file)",
        anchor.kind.as_str(),
        anchor.selector
    ))
}

fn split_last_key(anchor: &Anchor) -> Result<(Vec<SelectorStep>, String)> {
    let steps = parse_selector(&anchor.selector)?;
    match steps.split_last() {
        Some((SelectorStep::Key(key), rest)) => Ok((rest.to_vec(), key.clone())),
        _ => Err(anchor_gone(format!(
            "anchor {} `{}`: the selector does not end in an object key",
            anchor.kind.as_str(),
            anchor.selector
        ))),
    }
}

fn split_last_index(anchor: &Anchor) -> Result<(Vec<SelectorStep>, usize)> {
    let steps = parse_selector(&anchor.selector)?;
    match steps.split_last() {
        Some((SelectorStep::Index(index), rest)) => Ok((rest.to_vec(), *index)),
        _ => Err(anchor_gone(format!(
            "anchor {} `{}`: the selector does not end in an array index",
            anchor.kind.as_str(),
            anchor.selector
        ))),
    }
}

/// Walk CST-lite steps from a node. A key step descends into the **value** of the last member
/// with that name (JSON's duplicate-key rule: the last one wins in the value view); an index step
/// into the child at `index`.
pub(crate) fn walk<'a>(root: &'a Node, steps: &[SelectorStep]) -> Option<&'a Node> {
    let mut current = root;
    for step in steps {
        current = match step {
            SelectorStep::Key(key) => {
                if current.kind != NodeKind::Object {
                    return None;
                }
                let index = find_member_index(current, key)?;
                let member = current.children.get(index)?;
                member.member_value()?
            }
            SelectorStep::Index(index) => {
                if current.kind != NodeKind::Array {
                    return None;
                }
                current.children.get(*index)?
            }
        };
    }
    Some(current)
}

/// The index of the last member named `key` in an object node.
pub(crate) fn find_member_index(object: &Node, key: &str) -> Option<usize> {
    if object.kind != NodeKind::Object {
        return None;
    }
    object
        .children
        .iter()
        .rposition(|member| member.name.as_deref() == Some(key))
}

/// The zero-length insertion point at the end of an object or array: after the last child's
/// span, or just after the opening bracket when the container is empty.
fn insert_point(container: &Node) -> ByteRange {
    let point = match container.children.last() {
        Some(last) => last.span.end,
        None => container.span.start.saturating_add(1),
    };
    ByteRange::new(point, point)
}

/// The deletion range of `children[index]` in a container: in a comma-separated container (JSON
/// objects and arrays, TOML inline tables and arrays) the child plus one comma — the comma and
/// spacing up to the next child when there is one after it, otherwise from the previous child's
/// end; a lone child is deleted with its own line when it sits alone on one (and with its
/// trailing comma when it carries one), and with just its span on a single-line container. In a
/// line-separated container (TOML tables and array-of-tables sections) the child's whole line.
fn deletion_range(doc: &Document, container: &Node, index: usize) -> ByteRange {
    let children = &container.children;
    let count = children.len();
    let Some(child) = children.get(index) else {
        return match children.last() {
            Some(last) => last.span,
            None => insert_point(container),
        };
    };
    if count == 1 {
        return lone_child_deletion_range(doc.bytes(), child.span);
    }
    if separator_is_comma(doc.bytes(), children, index) {
        if index + 1 < count
            && let Some(next) = children.get(index + 1)
        {
            return ByteRange::new(child.span.start, next.span.start);
        }
        if let Some(previous) = index.checked_sub(1).and_then(|p| children.get(p)) {
            // The last child owns its own line (with its trailing comma) when the children sit
            // one per line and it carries that comma itself (TOML multi-line arrays).
            let separator = text_slice(
                doc.bytes(),
                ByteRange::new(previous.span.end, child.span.start),
            )
            .unwrap_or("");
            if separator.contains('\n')
                && let Some(line_range) = own_line_deletion_range(doc.bytes(), child.span)
            {
                return line_range;
            }
            return ByteRange::new(previous.span.end, child.span.end);
        }
        return child.span;
    }
    // Line-separated: the child owns its line.
    let bytes = doc.bytes();
    let start = line_start_of(bytes, child.span.start);
    if start == child.span.start && start > 0 && bytes.get(start - 1) != Some(&b'\n') {
        // Not at the start of a line after all (should not happen): fall back to the span.
        return child.span;
    }
    let (end, _, _) = line_end_after(bytes, child.span.end);
    ByteRange::new(start, end.max(child.span.end))
}

/// A child that owns a whole line (its own indentation, its trailing comma and comment, and the
/// line ending): the whole line, or `None` when the line holds anything else.
fn own_line_deletion_range(bytes: &[u8], span: ByteRange) -> Option<ByteRange> {
    let start = line_start_of(bytes, span.start);
    if !(start == 0 || bytes.get(start - 1) == Some(&b'\n')) {
        return None;
    }
    let mut pos = span.end;
    while matches!(bytes.get(pos), Some(b' ' | b'\t')) {
        pos += 1;
    }
    if bytes.get(pos) != Some(&b',') {
        return None;
    }
    pos += 1;
    while matches!(bytes.get(pos), Some(b' ' | b'\t')) {
        pos += 1;
    }
    if bytes.get(pos) == Some(&b'#') {
        while !matches!(bytes.get(pos), None | Some(b'\n' | b'\r')) {
            pos += 1;
        }
    }
    match (bytes.get(pos), bytes.get(pos + 1)) {
        (Some(b'\r'), Some(b'\n')) => Some(ByteRange::new(start, pos + 2)),
        (Some(b'\n'), _) => Some(ByteRange::new(start, pos + 1)),
        _ => None,
    }
}

/// Is the separator around `children[index]` a comma (true) or a line break (false)?
fn separator_is_comma(bytes: &[u8], children: &[Node], index: usize) -> bool {
    let count = children.len();
    let (from, to) = if index + 1 < count {
        match (children.get(index), children.get(index + 1)) {
            (Some(child), Some(next)) => (child.span.end, next.span.start),
            _ => return false,
        }
    } else {
        match (
            index.checked_sub(1).and_then(|p| children.get(p)),
            children.get(index),
        ) {
            (Some(previous), Some(child)) => (previous.span.end, child.span.start),
            _ => return false,
        }
    };
    let mut pos = from.min(bytes.len());
    let to = to.min(bytes.len());
    while pos < to {
        match bytes.get(pos) {
            Some(b' ' | b'\t' | b'\r') => pos += 1,
            Some(b'\n') => return false,
            Some(b',') => return true,
            _ => return false,
        }
    }
    false
}

/// A child that is the only one in its container: remove the whole line when the child sits
/// alone on one (leading whitespace, then its line ending), otherwise just its span; a trailing
/// comma belongs to the child (`[1,]` → `[]`).
fn lone_child_deletion_range(bytes: &[u8], span: ByteRange) -> ByteRange {
    let mut effective_end = span.end;
    let mut probe = span.end;
    while matches!(bytes.get(probe), Some(b' ' | b'\t')) {
        probe += 1;
    }
    if bytes.get(probe) == Some(&b',') {
        effective_end = probe + 1;
    }
    let mut line_start = span.start;
    while line_start > 0 && matches!(bytes.get(line_start - 1), Some(b' ' | b'\t')) {
        line_start -= 1;
    }
    let alone_on_line = line_start == 0 || bytes.get(line_start - 1) == Some(&b'\n');
    if !alone_on_line {
        return ByteRange::new(span.start, effective_end);
    }
    let mut end = effective_end;
    if bytes.get(end) == Some(&b'\r') && bytes.get(end + 1) == Some(&b'\n') {
        end += 2;
    } else if bytes.get(end) == Some(&b'\n') {
        end += 1;
    }
    if end > effective_end || effective_end > span.end {
        ByteRange::new(line_start, end)
    } else {
        span
    }
}

/// Where an array append lands, and the layout the replacement must follow (shared by the JSON
/// and TOML adapters).
#[derive(Debug, Clone)]
pub(crate) struct ArrayAppendSite {
    /// The zero-length insertion point.
    pub point: usize,
    /// The array spans more than one line.
    pub multiline: bool,
    /// The last element carries a trailing comma.
    pub trailing_comma: bool,
    /// A `#` comment follows the last element (or its trailing comma) on the same line.
    pub comment_after_last: bool,
    /// The indentation of the last element's line (`multiline` arrays; for a multi-line empty
    /// array, the closing bracket's indent plus two spaces).
    pub indent: String,
    /// The line ending in effect after the last element (`multiline` arrays).
    pub ending: &'static str,
}

/// Compute the append site for `array` from its bytes (deterministic; the plan and
/// [`resolve_range`] both call it, so the replacement always lands where the range says).
pub(crate) fn array_append_site(doc: &Document, array: &Node) -> Result<ArrayAppendSite> {
    let bytes = doc.bytes();
    let text = text_slice(
        bytes,
        ByteRange::new(array.span.start, array.span.end.min(bytes.len())),
    )?;
    let multiline = text.contains('\n');
    let Some(last) = array.children.last() else {
        let inner = text_slice(
            bytes,
            ByteRange::new(
                array.span.start + 1,
                array.span.end.saturating_sub(1).min(bytes.len()),
            ),
        )?;
        let ending = if inner.contains("\r\n") { "\r\n" } else { "\n" };
        let indent = if multiline {
            format!("{}  ", indent_before(bytes, array.span.end - 1))
        } else {
            String::new()
        };
        return Ok(ArrayAppendSite {
            point: array.span.start + 1,
            multiline,
            trailing_comma: false,
            comment_after_last: false,
            indent,
            ending,
        });
    };
    let mut probe = last.span.end;
    while matches!(bytes.get(probe), Some(b' ' | b'\t')) {
        probe += 1;
    }
    let trailing_comma = bytes.get(probe) == Some(&b',');
    let after_comma = if trailing_comma {
        probe + 1
    } else {
        last.span.end
    };
    let mut comment_probe = after_comma;
    while matches!(bytes.get(comment_probe), Some(b' ' | b'\t')) {
        comment_probe += 1;
    }
    let comment_after_last = bytes.get(comment_probe) == Some(&b'#');
    if !multiline {
        return Ok(ArrayAppendSite {
            point: if trailing_comma {
                probe + 1
            } else {
                last.span.end
            },
            multiline,
            trailing_comma,
            comment_after_last,
            indent: String::new(),
            ending: "\n",
        });
    }
    let indent = indent_before(bytes, last.span.start).to_string();
    let (line_end, had_newline, ending) = line_end_after(bytes, after_comma);
    let point = if trailing_comma {
        if had_newline { line_end } else { bytes.len() }
    } else {
        last.span.end
    };
    Ok(ArrayAppendSite {
        point,
        multiline,
        trailing_comma,
        comment_after_last,
        indent,
        ending,
    })
}

/// The separator for an append into a single-line array: the bytes between the last two elements
/// when there are two of them (the comma and its spacing), else `, ` when the array inner text
/// contains a space, else `,`.
pub(crate) fn inline_append_separator(doc: &Document, array: &Node) -> String {
    let bytes = doc.bytes();
    let children = &array.children;
    if children.len() >= 2
        && let (Some(previous), Some(last)) = (children.get(children.len() - 2), children.last())
        && let Ok(sep) = text_slice(bytes, ByteRange::new(previous.span.end, last.span.start))
        && sep.starts_with(',')
    {
        return sep.to_string();
    }
    let inner = array
        .span
        .start
        .checked_add(1)
        .zip(array.span.end.checked_sub(1))
        .and_then(|(start, end)| text_slice(bytes, ByteRange::new(start, end)).ok())
        .unwrap_or("");
    if inner.contains(' ') {
        ", ".to_string()
    } else {
        ",".to_string()
    }
}

/// The replacement bytes of an array append for the site [`array_append_site`] found: the
/// separator and layout follow the array's own style (single-line vs one element per line,
/// trailing comma or not, the last element's indentation and line ending).
pub(crate) fn append_array_replacement(
    doc: &Document,
    array: &Node,
    value_text: &str,
) -> Result<String> {
    let site = array_append_site(doc, array)?;
    if array.children.is_empty() {
        return Ok(if site.multiline {
            format!("{}{}{}", site.ending, site.indent, value_text)
        } else {
            value_text.to_string()
        });
    }
    if !site.multiline {
        let sep = inline_append_separator(doc, array);
        return Ok(if site.trailing_comma {
            // The array already ends with a comma: insert the spacer, the value and a comma.
            let spacer = sep.strip_prefix(',').unwrap_or("");
            format!("{spacer}{value_text},")
        } else {
            format!("{sep}{value_text}")
        });
    }
    Ok(if site.trailing_comma {
        format!("{}{value_text},{}", site.indent, site.ending)
    } else {
        format!(",{}{}{value_text}", site.ending, site.indent)
    })
}
