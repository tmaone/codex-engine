//! [`resolve_range`]: the anchor + the CST-lite give the byte range to splice (§24.3).

use crate::Result;
use crate::anchor::{Anchor, AnchorKind, SelectorStep, parse_selector};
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
            Ok(insert_point(array))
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
fn walk<'a>(root: &'a Node, steps: &[SelectorStep]) -> Option<&'a Node> {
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
fn find_member_index(object: &Node, key: &str) -> Option<usize> {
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

/// The deletion range of `children[index]` in a container: the child plus one comma — the comma
/// and spacing up to the next child when there is one after it, otherwise from the previous
/// child's end; a lone child is deleted with its own line (indent and line ending) when it sits
/// alone on one, and with just its span on a single-line container.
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
    if index + 1 < count
        && let Some(next) = children.get(index + 1)
    {
        return ByteRange::new(child.span.start, next.span.start);
    }
    match index
        .checked_sub(1)
        .and_then(|previous| children.get(previous))
    {
        Some(previous) => ByteRange::new(previous.span.end, child.span.end),
        None => child.span,
    }
}

/// A child that is the only one in its container: remove the whole line when the child sits
/// alone on one (leading whitespace, then its line ending), otherwise just its span.
fn lone_child_deletion_range(bytes: &[u8], span: ByteRange) -> ByteRange {
    let mut line_start = span.start;
    while line_start > 0 && matches!(bytes.get(line_start - 1), Some(b' ' | b'\t')) {
        line_start -= 1;
    }
    let alone_on_line = line_start == 0 || bytes.get(line_start - 1) == Some(&b'\n');
    if !alone_on_line {
        return span;
    }
    let mut end = span.end;
    if bytes.get(end) == Some(&b'\r') && bytes.get(end + 1) == Some(&b'\n') {
        end += 2;
    } else if bytes.get(end) == Some(&b'\n') {
        end += 1;
    }
    if end > span.end {
        ByteRange::new(line_start, end)
    } else {
        span
    }
}
