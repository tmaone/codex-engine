//! The JSON adapter (`id = "json"`): CST-lite scanner, anchored plan, W1–W6 validate.
//!
//! # What the adapter never does
//!
//! It never reformats. [`Adapter::parse`] scans the bytes once for the CST-lite (spans of every
//! object, array, member and scalar) and builds the [`DataValue`] view from the same pass;
//! [`Adapter::plan`] produces the exact bytes for one anchored range and nothing else; the splice
//! happens outside the adapter. Bytes outside the range are the file's own, escapes and all.
//!
//! # JSONC is refused, never fixed (V56)
//!
//! A `//` or `/* … */` comment anywhere outside a string, or a trailing comma before `}` or `]`,
//! is `E_UNSUPPORTED_FORMAT` with the comment's (or comma's) `line:col` span — the file is not
//! rewritten into JSON. Strict JSON only: double-quoted keys, no leading zeros, no lone
//! surrogates, no raw control characters in strings, finite numbers.
//!
//! # Anchors and spans
//!
//! A member's CST span runs from the opening quote of its key to the end of its value; its
//! `key` range covers the key with quotes and its one child is the value node. The value view
//! follows JSON's duplicate-key rule (the last member with that name wins) and anchor resolution
//! picks the last such member. All spans are absolute byte offsets into [`Document::bytes`]
//! (a UTF-8 BOM, when present, is bytes `0..3` and is parsed around, never stripped).
//!
//! # The missing-key creation rule (JSON)
//!
//! `set a.b = v` where `b` is not a member of the object at `a` creates the member. The rule,
//! defined here once and pinned byte-for-byte by tests:
//!
//! 1. **The object already has members.** Let `M` be the last member.
//!    * *Multi-line object* (the whitespace between `M`'s end and the closing `}` contains a
//!      line break): the replacement is
//!      `,` + line ending + indentation of `M`'s line + `"key"` + the separator between `M`'s
//!      key and its value (e.g. `": "`, copied verbatim) + the value. The line ending is the one
//!      found in that trailing whitespace (`\r\n` if it is CRLF, else `\n`); the indentation is
//!      the run of spaces/tabs between the previous line break and `M`'s key. Inserted right
//!      after `M`'s value, so `{\n  "a": 1\n}` becomes `{\n  "a": 1,\n  "b": 2\n}`.
//!    * *Single-line object* (no line break in that whitespace): the replacement is the
//!      separator between the last two members verbatim (`", "` or `","`), or — for a one-member
//!      object — `", "` when `M`'s key/value separator contains a space and `","` otherwise,
//!      then `"key"` + that separator + the value. `{"a":1}` becomes `{"a":1,"b":2}`;
//!      `{ "a": 1 }` becomes `{ "a": 1, "b": 2 }`.
//! 2. **The object is empty** (`{}`, `{ }`, `{\n}`, `{\n  }`). The replacement goes right after
//!    `{`:
//!    * if the whitespace inside the braces contains a line break: line ending + the closing
//!      brace's indent + two spaces + `"key": ` + value (the "two spaces for pretty" fallback —
//!      there is no sibling line to read an indentation from); `{\n}` becomes `{\n  "k": 1\n}`
//!      and a nested `{\n  }` becomes `{\n    "k": 1\n  }`;
//!    * otherwise `"key":` + value with no spaces: `{}` becomes `{"k":1}`.
//!
//! Several `(key, value)` entries inserted at once (`+=` on an object) repeat the same shape in
//! order: each entry carries its own leading comma (or newline + indent) in a non-empty object,
//! and `,` between entries in an empty one.
//!
//! The value is the compact JSON serialisation of the requested [`DataValue`]
//! (`serde_json::to_string`, map keys in value order, non-ASCII written as UTF-8, never as
//! `\u` escapes). The same rule, without keys, appends array elements: the separator style of
//! the last element and its indent and line ending, or (in an empty multi-line array) the
//! closing bracket's indent + two spaces.
//!
//! # `+=` and `-=` (§24.1)
//!
//! The target is the value the path names (the document root is a target for `+=`/`-=` too; a
//! `set` on the root is refused as a whole-file write):
//!
//! * `+=` on a **list** appends the value; a value already present in the list is a **warning,
//!   no write** (§24.1 duplicate element): replacement empty, `Warning::NoOp`.
//! * `+=` on an **object** adds keys: the value must be an object of entries, each inserted by
//!   the creation rule; a key already present is `E_VALIDATION` ("map: use `=`"), an empty
//!   object adds nothing (`E_VALIDATION`), a non-object value is `E_UNSUPPORTED`.
//! * `-=` on a **list** removes the first element equal to the value, with its separator
//!   (never a dangling comma); an absent value is a no-op warning.
//! * `-=` on an **object** deletes the key the value names: the value must be a string
//!   (`E_UNSUPPORTED` otherwise); an absent key is a no-op warning.
//! * `+=` / `-=` on anything else (a scalar) is `E_UNSUPPORTED` with the op and the target
//!   kind in the message — §17.3 has no `E_UNSUPPORTED_OP`; the code is `E_UNSUPPORTED`.
//! * `+=` / `-=` on a missing path is `E_NOT_FOUND` (`=` creates a missing member; `-=` of a
//!   missing member's own path is a no-op warning, §24.1 "absent").
//!
//! # Anchors
//!
//! `object_member`/`array_element` selectors name the target value; `object_insert` and
//! `array_append` selectors name the enclosing object or array (the replacement carries the
//! keys/separators); `object_member_remove`/`array_element_remove` name the member or element to
//! delete, whose range includes its separator.

use std::path::PathBuf;

use codex_proto::{CellPath, CodexError, DataValue, ErrorCode, Map, Span};

use crate::adapter::Adapter;
use crate::anchor::{Anchor, AnchorKind, SelectorStep, format_selector, path_steps};
use crate::bytes::{
    content_hash, has_bom, indent_before, span_at, splice, text_slice, validation_with_span,
};
use crate::caps::{Caps, Confidence};
use crate::document::{Cst, Document, Node, NodeKind, not_found, validation};
use crate::op::Op;
use crate::patch::{ByteRange, Patch, Warning};
use crate::range::resolve_range;
use crate::resolve::{Resolved, resolve_target, with_index, with_key};
use crate::validate::validate_common;
use crate::{Result, error, error_at, parse_error};

/// The default parse cap (W6): 4 MB.
pub const PARSE_CAP: usize = 4 * 1024 * 1024;

/// The JSON adapter's parse cap (W6); the same constant as [`PARSE_CAP`], named for the format.
pub const JSON_PARSE_CAP: usize = PARSE_CAP;

/// The deepest nesting the scanner follows; deeper input is `E_PARSE`, never a stack overflow.
const MAX_DEPTH: usize = 128;

/// The JSON adapter (§7.3 `id = "json"`; §24.3 anchors; §24.4 W1–W6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JsonAdapter {
    parse_cap: usize,
}

impl Default for JsonAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl JsonAdapter {
    /// The adapter with the default 4 MB parse cap ([`PARSE_CAP`]).
    pub fn new() -> Self {
        Self {
            parse_cap: PARSE_CAP,
        }
    }

    /// The adapter with a custom parse cap in bytes (W6; used by tests and by callers that
    /// budget a smaller file).
    pub fn with_parse_cap(parse_cap: usize) -> Self {
        Self { parse_cap }
    }

    /// The parse cap in bytes (W6).
    pub fn parse_cap(&self) -> usize {
        self.parse_cap
    }
}

impl Adapter for JsonAdapter {
    fn id(&self) -> &str {
        "json"
    }

    fn sniff(&self, bytes: &[u8], hint: Option<&str>) -> Confidence {
        let body = if has_bom(bytes) {
            bytes.get(3..).unwrap_or(&[])
        } else {
            bytes
        };
        let first = body
            .iter()
            .find(|b| !matches!(b, b' ' | b'\t' | b'\n' | b'\r'))
            .copied();
        if matches!(first, Some(b'{' | b'[')) {
            return Confidence::Strong;
        }
        let hinted = hint.is_some_and(|h| {
            h.trim_start_matches('.').eq_ignore_ascii_case("json")
                || h.to_ascii_lowercase().ends_with(".json")
        });
        if hinted {
            Confidence::Weak
        } else {
            Confidence::No
        }
    }

    fn parse(&self, bytes: &[u8]) -> Result<Document> {
        if bytes.len() > self.parse_cap {
            return Err(error(
                ErrorCode::TooLarge,
                format!(
                    "the file is {} bytes; the JSON parse cap is {} bytes (W6)",
                    bytes.len(),
                    self.parse_cap
                ),
            ));
        }
        if bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF]) {
            return Err(error(
                ErrorCode::Encoding,
                "a UTF-16 byte-order mark: only UTF-8 is supported (W5); the file is refused, not \
                 transcoded",
            ));
        }
        let base = if has_bom(bytes) { 3 } else { 0 };
        let body = bytes.get(base..).unwrap_or(&[]);
        let text = match std::str::from_utf8(body) {
            Ok(text) => text,
            Err(_) => return Err(encoding_error(body, base)),
        };
        let mut scanner = Scanner {
            src: text,
            bytes: text.as_bytes(),
            pos: 0,
            base,
            depth: 0,
        };
        let (node, value) = scanner.value()?;
        scanner.skip_ws()?;
        if scanner.pos < text.len() {
            let ch = scanner.current_char();
            return Err(scanner.parse_err(
                scanner.pos,
                scanner.pos + ch.len_utf8().max(1),
                format!(
                    "trailing characters after the JSON value (found {})",
                    describe_char(ch)
                ),
            ));
        }
        Ok(Document::new(
            PathBuf::new(),
            bytes.to_vec(),
            base,
            value,
            Cst { root: node },
        ))
    }

    fn plan(&self, doc: &Document, target: &CellPath, op: Op, value: &DataValue) -> Result<Patch> {
        let steps = path_steps(target)?;
        let target_text = target.to_string();
        let resolved = if steps.is_empty() {
            match op {
                Op::Set | Op::Rollback => {
                    return Err(error(
                        ErrorCode::Unsupported,
                        format!(
                            "the document root `{target}` is not a `set` target: whole-file writes \
                             are out of scope in v1"
                        ),
                    ));
                }
                Op::SetAppend | Op::SetRemove => Resolved::Root { node: doc.root() },
            }
        } else {
            resolve_target(doc.root(), &steps, &target_text, false)?
        };
        let value_text = serialize_value(value)?;
        let plan = match op {
            Op::Set | Op::Rollback => plan_set(doc, &resolved, value_text)?,
            Op::SetAppend => plan_append(doc, &resolved, value, value_text)?,
            Op::SetRemove => plan_remove(doc, &resolved, value)?,
        };
        let Plan {
            anchor,
            replacement,
            warnings,
        } = plan;
        let range = resolve_range(doc, &anchor)?;
        let old_bytes = doc.bytes();
        let new_bytes = splice(old_bytes, range, &replacement)?;
        let base_hash = content_hash(old_bytes);
        let result_hash = content_hash(&new_bytes);
        let new_doc = self.parse(&new_bytes).map_err(|e| {
            validation_with_span(
                format!(
                    "W1 reparse of the planned result failed: {}",
                    e.to_payload().message
                ),
                e.to_payload().span,
            )
        })?;
        self.check_planned_result(&new_doc, &anchor, value, &replacement, op == Op::SetAppend)?;
        Ok(Patch {
            file: doc.file.clone(),
            base_hash,
            anchor,
            replacement,
            warnings,
            result_hash,
        })
    }

    fn validate(&self, old: &[u8], new: &[u8], patch: &Patch) -> Result<()> {
        let parse = |bytes: &[u8]| self.parse(bytes);
        validate_common(&parse, self.parse_cap, old, new, patch, false, |new_doc| {
            self.check_semantic(new_doc, patch)
        })
    }

    fn capabilities(&self) -> Caps {
        Caps {
            writable: true,
            comment_preserving: false,
            block_granular: false,
            needs_cst: true,
        }
    }
}

impl JsonAdapter {
    /// W2 for the patch's own replacement: the value the replacement carries must be the value
    /// the anchor names in `new_doc`, compared type-strictly (`"4"` is not `4`).
    fn check_semantic(&self, new_doc: &Document, patch: &Patch) -> Result<()> {
        let anchor = &patch.anchor;
        match anchor.kind {
            AnchorKind::ObjectMemberRemove | AnchorKind::ArrayElementRemove => {
                if !patch.replacement.is_empty() {
                    return Err(validation(format!(
                        "W2: a `{}` patch must have an empty replacement",
                        anchor.kind.as_str()
                    )));
                }
                // A removed key must be gone; a removed list element is checked by W3 (indices
                // shift, so the selector may resolve to a neighbour afterwards).
                if anchor.kind == AnchorKind::ObjectMemberRemove
                    && new_doc.value_at_selector(&anchor.selector).is_ok()
                {
                    return Err(validation(format!(
                        "W2 removal: the key `{}` still resolves in the new document",
                        anchor.selector
                    )));
                }
                Ok(())
            }
            AnchorKind::ObjectInsert => {
                if patch.replacement.is_empty() {
                    return Ok(());
                }
                let entries = self.inserted_entries(&patch.replacement)?;
                let actual = new_doc.value_at_selector(&anchor.selector).map_err(|e| {
                    validation(format!(
                        "W2 semantic: `{}` is gone from the new document: {}",
                        anchor.selector,
                        e.to_payload().message
                    ))
                })?;
                let DataValue::Map(map) = actual else {
                    return Err(validation(format!(
                        "W2 semantic: `{}` is {}, not an object",
                        anchor.selector,
                        actual.type_name()
                    )));
                };
                for (key, expected) in entries {
                    match map.get(&key) {
                        Some(value) if value == &expected => {}
                        Some(value) => {
                            return Err(validation(format!(
                                "W2 semantic (type-strict): `{}` at `{}` is {} but the \
                                 replacement carries {}",
                                key,
                                anchor.selector,
                                value.type_name(),
                                expected.type_name()
                            )));
                        }
                        None => {
                            return Err(validation(format!(
                                "W2 semantic: the inserted key `{key}` is missing at `{}`",
                                anchor.selector
                            )));
                        }
                    }
                }
                Ok(())
            }
            _ => {
                if patch.replacement.is_empty() {
                    return Ok(());
                }
                let expected = self.expected_value(anchor, &patch.replacement)?;
                let actual = match anchor.kind {
                    AnchorKind::ObjectMember | AnchorKind::ArrayElement => new_doc
                        .value_at_selector(&anchor.selector)
                        .map_err(|e| {
                            validation(format!(
                                "W2 semantic: `{}` is gone from the new document: {}",
                                anchor.selector,
                                e.to_payload().message
                            ))
                        })?
                        .clone(),
                    AnchorKind::ArrayAppend => match new_doc.value_at_selector(&anchor.selector) {
                        Ok(DataValue::List(items)) => items.last().cloned().ok_or_else(|| {
                            validation(format!(
                                "W2 semantic: the list `{}` is still empty after the append",
                                anchor.selector
                            ))
                        })?,
                        Ok(other) => {
                            return Err(validation(format!(
                                "W2 semantic: `{}` is {}, not a list",
                                anchor.selector,
                                other.type_name()
                            )));
                        }
                        Err(e) => {
                            return Err(validation(format!(
                                "W2 semantic: `{}` is gone from the new document: {}",
                                anchor.selector,
                                e.to_payload().message
                            )));
                        }
                    },
                    _ => return Ok(()),
                };
                if actual != expected {
                    return Err(validation(format!(
                        "W2 semantic (type-strict): the anchored value in the new document is {} \
                         but the replacement carries {}",
                        actual.type_name(),
                        expected.type_name()
                    )));
                }
                Ok(())
            }
        }
    }

    /// The `(key, value)` entries a creation replacement inserts, parsed from its own bytes.
    fn inserted_entries(&self, replacement: &str) -> Result<Vec<(String, DataValue)>> {
        let trimmed = replacement.trim_start_matches(|c: char| c == ',' || c.is_whitespace());
        let wrapped = format!("{{{trimmed}}}");
        let doc = self.parse(wrapped.as_bytes()).map_err(|e| {
            validation(format!(
                "W2 semantic: the inserted entries are not a single JSON object: {}",
                e.to_payload().message
            ))
        })?;
        match doc.value() {
            DataValue::Map(map) => Ok(map
                .entries()
                .iter()
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect()),
            other => Err(validation(format!(
                "W2 semantic: the creation replacement carries {}, not an object of entries",
                other.type_name()
            ))),
        }
    }

    /// The value a replacement carries, parsed from the replacement text itself.
    fn expected_value(&self, anchor: &Anchor, replacement: &str) -> Result<DataValue> {
        let trimmed = replacement.trim_start_matches(|c: char| c == ',' || c.is_whitespace());
        let wrapped = match anchor.kind {
            AnchorKind::ObjectMember | AnchorKind::ArrayElement => format!("[{replacement}]"),
            AnchorKind::ArrayAppend => format!("[{trimmed}]"),
            _ => {
                return Err(validation(format!(
                    "W2: anchor kind `{}` carries no single value",
                    anchor.kind.as_str()
                )));
            }
        };
        let doc = self.parse(wrapped.as_bytes()).map_err(|e| {
            validation(format!(
                "W2 semantic: the replacement is not a single JSON value: {}",
                e.to_payload().message
            ))
        })?;
        let first = match doc.value() {
            DataValue::List(items) => items.first().cloned(),
            DataValue::Map(map) => map.values().next().cloned(),
            _ => None,
        };
        first.ok_or_else(|| validation("W2 semantic: the replacement carries no value"))
    }
}

/// A planned change before hashing: anchor, replacement bytes and warnings.
struct Plan {
    anchor: Anchor,
    replacement: String,
    warnings: Vec<Warning>,
}

fn plan_set(doc: &Document, resolved: &Resolved<'_>, value_text: String) -> Result<Plan> {
    match resolved {
        Resolved::Member { prefix, key, .. } => Ok(Plan {
            anchor: Anchor::new(
                AnchorKind::ObjectMember,
                format_selector(&with_key(prefix, key.clone())),
            ),
            replacement: value_text,
            warnings: Vec::new(),
        }),
        Resolved::Element { prefix, index, .. } => Ok(Plan {
            anchor: Anchor::new(
                AnchorKind::ArrayElement,
                format_selector(&with_index(prefix, *index)),
            ),
            replacement: value_text,
            warnings: Vec::new(),
        }),
        Resolved::MissingKey {
            parent,
            prefix,
            key,
        } => {
            let selector = format_selector(prefix);
            let replacement =
                insert_entries_replacement(doc, parent, &[(key.clone(), value_text)])?;
            Ok(Plan {
                anchor: Anchor::new(AnchorKind::ObjectInsert, selector),
                replacement,
                warnings: Vec::new(),
            })
        }
        Resolved::MissingIndex { index, len, .. } => Err(not_found(
            &format!("index [{index}] (the list has {len} elements)"),
            Vec::new(),
        )),
        Resolved::MissingChain { .. } => {
            Err(error(ErrorCode::NotFound, "no such cell in this document"))
        }
        Resolved::Root { .. } => Err(error(
            ErrorCode::Unsupported,
            "the document root is not a `set` target: whole-file writes are out of scope in v1",
        )),
    }
}

fn plan_append(
    doc: &Document,
    resolved: &Resolved<'_>,
    value: &DataValue,
    value_text: String,
) -> Result<Plan> {
    match resolved {
        Resolved::Member {
            prefix, key, node, ..
        } => plan_append_to_value(doc, node, &with_key(prefix, key.clone()), value, value_text),
        Resolved::Element {
            prefix,
            index,
            node,
            ..
        } => plan_append_to_value(doc, node, &with_index(prefix, *index), value, value_text),
        Resolved::MissingKey { prefix, key, .. } => Err(missing_target(
            &format_selector(&with_key(prefix, key.clone())),
            "+=",
        )),
        Resolved::MissingIndex { prefix, index, len } => Err(missing_target(
            &format!(
                "{}[{index}] (the list has {len} elements)",
                format_selector(prefix)
            ),
            "+=",
        )),
        Resolved::Root { node } => plan_append_to_value(doc, node, &[], value, value_text),
        Resolved::MissingChain { .. } => {
            Err(error(ErrorCode::NotFound, "no such cell in this document"))
        }
    }
}

/// The target of `+=` exists: it must be a list (append the value) or an object (add the value's
/// entries as keys, §24.1 "add a key to a map").
fn plan_append_to_value(
    doc: &Document,
    node: &Node,
    steps: &[SelectorStep],
    value: &DataValue,
    value_text: String,
) -> Result<Plan> {
    let selector = format_selector(steps);
    match node.kind {
        NodeKind::Array => append_anchor(doc, node, steps, value, value_text),
        NodeKind::Object => {
            let DataValue::Map(entries) = value else {
                return Err(error(
                    ErrorCode::Unsupported,
                    format!(
                        "`+=` on the object `{selector}` adds keys: the value must be an object \
                         of entries, not a {} (§24.1: value not a list/map)",
                        value.type_name()
                    ),
                ));
            };
            if entries.is_empty() {
                return Err(validation(format!(
                    "`+=` on `{selector}`: the value object is empty, so no key would be added"
                )));
            }
            for (key, _) in entries.entries() {
                if node
                    .children
                    .iter()
                    .any(|member| member.name.as_deref() == Some(key.as_str()))
                {
                    return Err(validation(format!(
                        "`+=` refused at `{selector}`: the key `{key}` already exists (map: use `=` \
                         to replace it)"
                    )));
                }
            }
            let mut pairs = Vec::with_capacity(entries.len());
            for (key, entry_value) in entries.entries() {
                pairs.push((key.clone(), serialize_value(entry_value)?));
            }
            let replacement = insert_entries_replacement(doc, node, &pairs)?;
            Ok(Plan {
                anchor: Anchor::new(AnchorKind::ObjectInsert, selector),
                replacement,
                warnings: Vec::new(),
            })
        }
        other => Err(unsupported_op("+=", other, &selector)),
    }
}

fn missing_target(selector: &str, op: &str) -> CodexError {
    not_found(
        &format!(
            "{selector} (`{op}` needs an existing list or object; use `=` to create a member)"
        ),
        Vec::new(),
    )
}

fn append_anchor(
    doc: &Document,
    array: &Node,
    steps: &[SelectorStep],
    value: &DataValue,
    value_text: String,
) -> Result<Plan> {
    let selector = format_selector(steps);
    if let Ok(DataValue::List(items)) = doc.value_at_steps(steps)
        && items.iter().any(|item| item == value)
    {
        return Ok(Plan {
            anchor: Anchor::new(AnchorKind::ArrayAppend, selector),
            replacement: String::new(),
            warnings: vec![Warning::NoOp {
                reason: "the value is already present in the list (§24.1: duplicate element, \
                         warning, no write)"
                    .to_string(),
            }],
        });
    }
    let replacement = crate::range::append_array_replacement(doc, array, &value_text)?;
    Ok(Plan {
        anchor: Anchor::new(AnchorKind::ArrayAppend, selector),
        replacement,
        warnings: Vec::new(),
    })
}

fn plan_remove(doc: &Document, resolved: &Resolved<'_>, value: &DataValue) -> Result<Plan> {
    match resolved {
        Resolved::Member {
            prefix, key, node, ..
        } => plan_remove_from_value(doc, node, &with_key(prefix, key.clone()), value),
        Resolved::Element {
            prefix,
            index,
            node,
            ..
        } => plan_remove_from_value(doc, node, &with_index(prefix, *index), value),
        Resolved::MissingKey { prefix, key, .. } => Ok(Plan {
            anchor: Anchor::new(AnchorKind::ObjectInsert, format_selector(prefix)),
            replacement: String::new(),
            warnings: vec![Warning::NoOp {
                reason: format!(
                    "the key `{key}` is not present (§24.1: absent, warning, no write)"
                ),
            }],
        }),
        Resolved::MissingIndex { prefix, index, len } => Ok(Plan {
            anchor: Anchor::new(AnchorKind::ArrayAppend, format_selector(prefix)),
            replacement: String::new(),
            warnings: vec![Warning::NoOp {
                reason: format!(
                    "index [{index}] is not present (the list has {len} elements; §24.1: absent, \
                     warning, no write)"
                ),
            }],
        }),
        Resolved::Root { node } => plan_remove_from_value(doc, node, &[], value),
        Resolved::MissingChain { .. } => {
            Err(error(ErrorCode::NotFound, "no such cell in this document"))
        }
    }
}

/// The target of `-=` exists: a list loses the element equal to the value; an object loses the
/// key named by the value (§24.1 "delete a key"); anything else is `E_UNSUPPORTED`.
fn plan_remove_from_value(
    doc: &Document,
    node: &Node,
    steps: &[SelectorStep],
    value: &DataValue,
) -> Result<Plan> {
    let selector = format_selector(steps);
    match node.kind {
        NodeKind::Array => remove_from_array(doc, steps, value),
        NodeKind::Object => {
            let DataValue::Str(key) = value else {
                return Err(error(
                    ErrorCode::Unsupported,
                    format!(
                        "`-=` on the object `{selector}` deletes the key named by a string value, \
                         not a {} (§24.1: value not a list/map)",
                        value.type_name()
                    ),
                ));
            };
            let exists = node
                .children
                .iter()
                .any(|member| member.name.as_deref() == Some(key.as_str()));
            if exists {
                Ok(Plan {
                    anchor: Anchor::new(
                        AnchorKind::ObjectMemberRemove,
                        format_selector(&with_key(steps, key.clone())),
                    ),
                    replacement: String::new(),
                    warnings: Vec::new(),
                })
            } else {
                Ok(Plan {
                    anchor: Anchor::new(AnchorKind::ObjectInsert, selector),
                    replacement: String::new(),
                    warnings: vec![Warning::NoOp {
                        reason: format!(
                            "the key `{key}` is not present (§24.1: absent, warning, no write)"
                        ),
                    }],
                })
            }
        }
        other => Err(unsupported_op("-=", other, &selector)),
    }
}

fn remove_from_array(doc: &Document, steps: &[SelectorStep], value: &DataValue) -> Result<Plan> {
    let selector = format_selector(steps);
    let found = match doc.value_at_steps(steps) {
        Ok(DataValue::List(items)) => items.iter().position(|item| item == value),
        _ => None,
    };
    match found {
        Some(index) => Ok(Plan {
            anchor: Anchor::new(
                AnchorKind::ArrayElementRemove,
                format_selector(&with_index(steps, index)),
            ),
            replacement: String::new(),
            warnings: Vec::new(),
        }),
        None => Ok(Plan {
            anchor: Anchor::new(AnchorKind::ArrayAppend, selector),
            replacement: String::new(),
            warnings: vec![Warning::NoOp {
                reason: "the value is not present in the list (§24.1: element absent, warning, no \
                         write)"
                    .to_string(),
            }],
        }),
    }
}

fn unsupported_op(op: &str, kind: NodeKind, selector: &str) -> CodexError {
    error(
        ErrorCode::Unsupported,
        format!(
            "`{op}` is not supported on `{selector}`: the target is a {}, not a list or an object \
             (§24.1); use `=` to replace the value",
            kind.as_str()
        ),
    )
}

/// The exact bytes for new entries at the end of an object (the creation rule, see the module
/// docs). `entries` are `(key, serialised value)` pairs in order.
fn insert_entries_replacement(
    doc: &Document,
    object: &Node,
    entries: &[(String, String)],
) -> Result<String> {
    let bytes = doc.bytes();
    let members = &object.children;
    if let Some(last) = members.last() {
        let value_span = last
            .member_value()
            .ok_or_else(|| validation("the last object member has no value node"))?
            .span;
        let key_span = last
            .key
            .ok_or_else(|| validation("the last object member has no key span"))?;
        let colon_sep = text_slice(bytes, ByteRange::new(key_span.end, value_span.start))?;
        let tail = text_slice(bytes, ByteRange::new(last.span.end, object.span.end - 1))?;
        if tail.contains('\n') {
            let ending = if tail.contains("\r\n") { "\r\n" } else { "\n" };
            let indent = indent_before(bytes, last.span.start);
            let mut out = String::new();
            for (key, value_text) in entries {
                out.push_str(&format!(
                    ",{ending}{indent}{}{colon_sep}{value_text}",
                    json_string(key)?
                ));
            }
            return Ok(out);
        }
        let comma_join = if members.len() >= 2 {
            match members.get(members.len() - 2) {
                Some(previous) => {
                    let sep =
                        text_slice(bytes, ByteRange::new(previous.span.end, last.span.start))?;
                    if sep.starts_with(',') {
                        sep.to_string()
                    } else {
                        ",".to_string()
                    }
                }
                None => ",".to_string(),
            }
        } else if colon_sep.contains(' ') {
            ", ".to_string()
        } else {
            ",".to_string()
        };
        let mut out = String::new();
        for (key, value_text) in entries {
            out.push_str(&format!(
                "{comma_join}{}{colon_sep}{value_text}",
                json_string(key)?
            ));
        }
        return Ok(out);
    }
    let inner = text_slice(
        bytes,
        ByteRange::new(object.span.start + 1, object.span.end - 1),
    )?;
    if inner.contains('\n') {
        let ending = if inner.contains("\r\n") { "\r\n" } else { "\n" };
        let elem_indent = format!("{}  ", indent_before(bytes, object.span.end - 1));
        let mut out = String::new();
        for (index, (key, value_text)) in entries.iter().enumerate() {
            let comma = if index == 0 { "" } else { "," };
            out.push_str(&format!(
                "{comma}{ending}{elem_indent}{}: {value_text}",
                json_string(key)?
            ));
        }
        return Ok(out);
    }
    let mut out = String::new();
    for (index, (key, value_text)) in entries.iter().enumerate() {
        let comma = if index == 0 { "" } else { "," };
        out.push_str(&format!("{comma}{}:{value_text}", json_string(key)?));
    }
    Ok(out)
}

/// The compact JSON serialisation of a value (the exact replacement bytes of `set`).
fn serialize_value(value: &DataValue) -> Result<String> {
    serde_json::to_string(&value.to_json())
        .map_err(|e| validation(format!("cannot serialise the requested value as JSON: {e}")))
}

fn json_string(text: &str) -> Result<String> {
    serde_json::to_string(text)
        .map_err(|e| validation(format!("cannot serialise the key as a JSON string: {e}")))
}

/// W2 self-check of a plan: re-parse the spliced bytes and read the target back, type-strict.
impl JsonAdapter {
    fn check_planned_result(
        &self,
        new_doc: &Document,
        anchor: &Anchor,
        value: &DataValue,
        replacement: &str,
        map_add: bool,
    ) -> Result<()> {
        if replacement.is_empty() {
            // A no-op warning patch (§24.1): W3 guarantees the bytes did not move.
            return Ok(());
        }
        match anchor.kind {
            AnchorKind::ObjectMember | AnchorKind::ArrayElement => {
                let actual = new_doc.value_at_selector(&anchor.selector).map_err(|e| {
                    validation(format!(
                        "W2 semantic: the planned result does not resolve `{}`: {}",
                        anchor.selector,
                        e.to_payload().message
                    ))
                })?;
                if actual != value {
                    return Err(validation(format!(
                        "W2 semantic (type-strict): the planned result reads {} at `{}`; the \
                         requested value is {}",
                        actual.type_name(),
                        anchor.selector,
                        value.type_name()
                    )));
                }
                Ok(())
            }
            AnchorKind::ObjectInsert => {
                let entries = self.inserted_entries(replacement)?;
                let actual = new_doc.value_at_selector(&anchor.selector).map_err(|e| {
                    validation(format!(
                        "W2 semantic: the planned result does not resolve `{}`: {}",
                        anchor.selector,
                        e.to_payload().message
                    ))
                })?;
                let DataValue::Map(map) = actual else {
                    return Err(validation(format!(
                        "W2 semantic: `{}` is {}, not an object",
                        anchor.selector,
                        actual.type_name()
                    )));
                };
                for (key, entry_value) in &entries {
                    match map.get(key) {
                        Some(found) if found == entry_value => {}
                        Some(found) => {
                            return Err(validation(format!(
                                "W2 semantic (type-strict): the planned result reads {} at \
                                 `{}.{key}`; the inserted entry is {}",
                                found.type_name(),
                                anchor.selector,
                                entry_value.type_name()
                            )));
                        }
                        None => {
                            return Err(validation(format!(
                                "W2 semantic: the planned result lacks the inserted key `{key}` \
                                 at `{}`",
                                anchor.selector
                            )));
                        }
                    }
                }
                // The inserted entries must be the requested value: the entry value for `set`,
                // or the entries of the object handed to `+=`.
                let expected_entries: Vec<(String, DataValue)> = match value {
                    DataValue::Map(requested) if map_add => requested
                        .entries()
                        .iter()
                        .map(|(key, item)| (key.clone(), item.clone()))
                        .collect(),
                    _ => {
                        if entries.len() != 1 {
                            return Err(validation(format!(
                                "W2 semantic: the planned result inserted {} entries for a single \
                                 requested value",
                                entries.len()
                            )));
                        }
                        entries.clone()
                    }
                };
                if expected_entries.len() != entries.len()
                    || entries.iter().any(|(key, entry_value)| {
                        !expected_entries
                            .iter()
                            .any(|(k, v)| k == key && v == entry_value)
                    })
                {
                    return Err(validation(
                        "W2 semantic: the planned result's inserted entries are not the \
                         requested value",
                    ));
                }
                if !map_add {
                    let entry_value = entries.first().map(|(_, entry_value)| entry_value);
                    if entry_value != Some(value) {
                        return Err(validation(format!(
                            "W2 semantic (type-strict): the planned result does not hold the \
                             requested {} at `{}`",
                            value.type_name(),
                            anchor.selector
                        )));
                    }
                }
                Ok(())
            }
            AnchorKind::ArrayAppend => {
                let actual = new_doc.value_at_selector(&anchor.selector).map_err(|e| {
                    validation(format!(
                        "W2 semantic: the planned result does not resolve `{}`: {}",
                        anchor.selector,
                        e.to_payload().message
                    ))
                })?;
                let ok = matches!(actual, DataValue::List(items) if items.last() == Some(value));
                if !ok {
                    return Err(validation(format!(
                        "W2 semantic (type-strict): the appended element at `{}` is not the \
                         requested value",
                        anchor.selector
                    )));
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }
}

fn encoding_error(body: &[u8], base: usize) -> CodexError {
    match std::str::from_utf8(body) {
        Err(err) => {
            let at = err.valid_up_to();
            let prefix = String::from_utf8_lossy(body.get(..at).unwrap_or(&[]));
            let (line, col) = codex_proto::span::line_col(&prefix, at);
            let absolute = base + at;
            let start = u32::try_from(absolute).unwrap_or(u32::MAX);
            error_at(
                ErrorCode::Encoding,
                format!(
                    "not valid UTF-8 at byte {absolute} (W5: only UTF-8 is supported; the file is \
                     refused, not transcoded)"
                ),
                Span::new(start, start, line, col),
            )
        }
        Ok(_) => error(ErrorCode::Encoding, "not valid UTF-8 (W5)"),
    }
}

/// Describe a character for an error message.
fn describe_char(ch: char) -> String {
    if ch.is_control() {
        format!("U+{:04X}", ch as u32)
    } else {
        format!("`{ch}`")
    }
}

/// The one-pass scanner: bytes → CST-lite + [`DataValue`].
struct Scanner<'a> {
    src: &'a str,
    bytes: &'a [u8],
    pos: usize,
    base: usize,
    depth: usize,
}

impl Scanner<'_> {
    fn range(&self, start: usize, end: usize) -> ByteRange {
        ByteRange::new(self.base + start, self.base + end)
    }

    fn span(&self, start: usize, end: usize) -> Span {
        span_at(self.src, self.base, start, end)
    }

    fn parse_err(&self, start: usize, end: usize, message: impl Into<String>) -> CodexError {
        parse_error(message, self.span(start, end))
    }

    fn jsonc_comment_err(&self, start: usize) -> CodexError {
        let block = self.bytes.get(start + 1) == Some(&b'*');
        let end = if block {
            self.src
                .get(start + 2..)
                .and_then(|rest| rest.find("*/"))
                .map(|rel| start + 2 + rel + 2)
                .unwrap_or(self.src.len())
        } else {
            self.src
                .get(start + 2..)
                .and_then(|rest| rest.find('\n'))
                .map(|rel| start + 2 + rel)
                .unwrap_or(self.src.len())
        };
        let (line, col) = codex_proto::span::line_col(self.src, start.min(self.src.len()));
        error_at(
            ErrorCode::UnsupportedFormat,
            format!("JSONC comment at {line}:{col}: a JSONC file is refused, not rewritten (V56)"),
            self.span(start, end),
        )
    }

    fn jsonc_trailing_comma_err(&self, comma: usize) -> CodexError {
        let (line, col) = codex_proto::span::line_col(self.src, comma.min(self.src.len()));
        let end = (comma + 1).min(self.src.len());
        error_at(
            ErrorCode::UnsupportedFormat,
            format!(
                "JSONC trailing comma at {line}:{col}: a JSONC file is refused, not rewritten (V56)"
            ),
            self.span(comma, end),
        )
    }

    fn current_char(&self) -> char {
        self.src
            .get(self.pos..)
            .and_then(|rest| rest.chars().next())
            .unwrap_or('\u{fffd}')
    }

    fn skip_ws(&mut self) -> Result<()> {
        loop {
            match self.bytes.get(self.pos).copied() {
                Some(b' ' | b'\t' | b'\n' | b'\r') => self.pos += 1,
                Some(b'/') => {
                    if matches!(self.bytes.get(self.pos + 1), Some(b'/' | b'*')) {
                        return Err(self.jsonc_comment_err(self.pos));
                    }
                    return Ok(());
                }
                _ => return Ok(()),
            }
        }
    }

    fn value(&mut self) -> Result<(Node, DataValue)> {
        self.skip_ws()?;
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            self.depth -= 1;
            return Err(self.parse_err(
                self.pos,
                self.pos,
                format!("nesting is deeper than {MAX_DEPTH} levels"),
            ));
        }
        let result = self.value_inner();
        self.depth -= 1;
        result
    }

    fn value_inner(&mut self) -> Result<(Node, DataValue)> {
        match self.bytes.get(self.pos).copied() {
            Some(b'{') => self.object(),
            Some(b'[') => self.array(),
            Some(b'"') => {
                let (span, text) = self.string_token()?;
                Ok((Node::new(NodeKind::String, span), DataValue::Str(text)))
            }
            Some(b't') => self.literal("true", NodeKind::Bool, DataValue::Bool(true)),
            Some(b'f') => self.literal("false", NodeKind::Bool, DataValue::Bool(false)),
            Some(b'n') => self.literal("null", NodeKind::Null, DataValue::Null),
            Some(b'-' | b'0'..=b'9') => self.number(),
            Some(_) => {
                let ch = self.current_char();
                Err(self.parse_err(
                    self.pos,
                    self.pos + ch.len_utf8().max(1),
                    format!("expected a JSON value (found {})", describe_char(ch)),
                ))
            }
            None => Err(self.parse_err(
                self.pos,
                self.pos,
                "expected a JSON value (found the end of input)",
            )),
        }
    }

    fn literal(
        &mut self,
        word: &str,
        kind: NodeKind,
        value: DataValue,
    ) -> Result<(Node, DataValue)> {
        let matches = self
            .src
            .get(self.pos..)
            .is_some_and(|rest| rest.starts_with(word));
        if matches {
            let start = self.pos;
            self.pos += word.len();
            Ok((Node::new(kind, self.range(start, self.pos)), value))
        } else {
            let end = (self.pos + word.len()).min(self.src.len());
            Err(self.parse_err(self.pos, end, format!("expected `{word}`")))
        }
    }

    fn number(&mut self) -> Result<(Node, DataValue)> {
        let start = self.pos;
        if self.bytes.get(self.pos) == Some(&b'-') {
            self.pos += 1;
        }
        match self.bytes.get(self.pos).copied() {
            Some(b'0') => {
                self.pos += 1;
                if matches!(self.bytes.get(self.pos), Some(b'0'..=b'9')) {
                    return Err(self.parse_err(
                        self.pos,
                        self.pos + 1,
                        "a number may not have a leading zero",
                    ));
                }
            }
            Some(b'1'..=b'9') => {
                self.pos += 1;
                while matches!(self.bytes.get(self.pos), Some(b'0'..=b'9')) {
                    self.pos += 1;
                }
            }
            _ => {
                return Err(self.parse_err(
                    self.pos,
                    (self.pos + 1).min(self.src.len()),
                    "expected a digit in a number",
                ));
            }
        }
        let mut is_float = false;
        if self.bytes.get(self.pos) == Some(&b'.') {
            is_float = true;
            self.pos += 1;
            if !matches!(self.bytes.get(self.pos), Some(b'0'..=b'9')) {
                return Err(self.parse_err(
                    self.pos,
                    (self.pos + 1).min(self.src.len()),
                    "expected a digit after the decimal point",
                ));
            }
            while matches!(self.bytes.get(self.pos), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        if matches!(self.bytes.get(self.pos), Some(b'e' | b'E')) {
            is_float = true;
            self.pos += 1;
            if matches!(self.bytes.get(self.pos), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            if !matches!(self.bytes.get(self.pos), Some(b'0'..=b'9')) {
                return Err(self.parse_err(
                    self.pos,
                    (self.pos + 1).min(self.src.len()),
                    "expected a digit in the exponent",
                ));
            }
            while matches!(self.bytes.get(self.pos), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        let text = self.src.get(start..self.pos).unwrap_or("");
        let value = if is_float {
            let number: f64 = text
                .parse()
                .map_err(|_| self.parse_err(start, self.pos, format!("invalid number `{text}`")))?;
            if !number.is_finite() {
                return Err(self.parse_err(
                    start,
                    self.pos,
                    format!("number `{text}` is out of range for f64"),
                ));
            }
            DataValue::Float(number)
        } else {
            match text.parse::<i64>() {
                Ok(integer) => DataValue::Int(integer),
                Err(_) => {
                    let number: f64 = text.parse().map_err(|_| {
                        self.parse_err(start, self.pos, format!("invalid number `{text}`"))
                    })?;
                    if !number.is_finite() {
                        return Err(self.parse_err(
                            start,
                            self.pos,
                            format!("number `{text}` is out of range for f64"),
                        ));
                    }
                    DataValue::Float(number)
                }
            }
        };
        Ok((
            Node::new(NodeKind::Number, self.range(start, self.pos)),
            value,
        ))
    }

    fn object(&mut self) -> Result<(Node, DataValue)> {
        let start = self.pos;
        self.pos += 1;
        let mut children: Vec<Node> = Vec::new();
        let mut map = Map::new();
        self.skip_ws()?;
        if self.bytes.get(self.pos) == Some(&b'}') {
            self.pos += 1;
            return Ok((
                Node {
                    kind: NodeKind::Object,
                    span: self.range(start, self.pos),
                    key: None,
                    name: None,
                    children,
                },
                DataValue::Map(map),
            ));
        }
        loop {
            self.skip_ws()?;
            if self.bytes.get(self.pos) != Some(&b'"') {
                let ch = self.current_char();
                return Err(self.parse_err(
                    self.pos,
                    self.pos + ch.len_utf8().max(1),
                    format!("expected a string key (found {})", describe_char(ch)),
                ));
            }
            let (key_span, name) = self.string_token()?;
            self.skip_ws()?;
            if self.bytes.get(self.pos) != Some(&b':') {
                let ch = self.current_char();
                return Err(self.parse_err(
                    self.pos,
                    self.pos + ch.len_utf8().max(1),
                    format!(
                        "expected `:` after the key `{name}` (found {})",
                        describe_char(ch)
                    ),
                ));
            }
            self.pos += 1;
            let (value_node, value) = self.value()?;
            let key_start = key_span.start.saturating_sub(self.base);
            let value_end = value_node.span.end.saturating_sub(self.base);
            children.push(Node {
                kind: NodeKind::Member,
                span: self.range(key_start, value_end),
                key: Some(key_span),
                name: Some(name.clone()),
                children: vec![value_node],
            });
            map.insert(name, value);
            self.skip_ws()?;
            match self.bytes.get(self.pos).copied() {
                Some(b',') => {
                    let comma = self.pos;
                    self.pos += 1;
                    self.skip_ws()?;
                    if self.bytes.get(self.pos) == Some(&b'}') {
                        return Err(self.jsonc_trailing_comma_err(comma));
                    }
                }
                Some(b'}') => {
                    self.pos += 1;
                    break;
                }
                Some(_) => {
                    let ch = self.current_char();
                    return Err(self.parse_err(
                        self.pos,
                        self.pos + ch.len_utf8().max(1),
                        format!("expected `,` or `}}` (found {})", describe_char(ch)),
                    ));
                }
                None => {
                    return Err(self.parse_err(
                        self.pos,
                        self.pos,
                        "unterminated object: expected `}`",
                    ));
                }
            }
        }
        Ok((
            Node {
                kind: NodeKind::Object,
                span: self.range(start, self.pos),
                key: None,
                name: None,
                children,
            },
            DataValue::Map(map),
        ))
    }

    fn array(&mut self) -> Result<(Node, DataValue)> {
        let start = self.pos;
        self.pos += 1;
        let mut children: Vec<Node> = Vec::new();
        let mut items: Vec<DataValue> = Vec::new();
        self.skip_ws()?;
        if self.bytes.get(self.pos) == Some(&b']') {
            self.pos += 1;
            return Ok((
                Node {
                    kind: NodeKind::Array,
                    span: self.range(start, self.pos),
                    key: None,
                    name: None,
                    children,
                },
                DataValue::List(items),
            ));
        }
        loop {
            let (node, value) = self.value()?;
            children.push(node);
            items.push(value);
            self.skip_ws()?;
            match self.bytes.get(self.pos).copied() {
                Some(b',') => {
                    let comma = self.pos;
                    self.pos += 1;
                    self.skip_ws()?;
                    if self.bytes.get(self.pos) == Some(&b']') {
                        return Err(self.jsonc_trailing_comma_err(comma));
                    }
                }
                Some(b']') => {
                    self.pos += 1;
                    break;
                }
                Some(_) => {
                    let ch = self.current_char();
                    return Err(self.parse_err(
                        self.pos,
                        self.pos + ch.len_utf8().max(1),
                        format!("expected `,` or `]` (found {})", describe_char(ch)),
                    ));
                }
                None => {
                    return Err(self.parse_err(
                        self.pos,
                        self.pos,
                        "unterminated array: expected `]`",
                    ));
                }
            }
        }
        Ok((
            Node {
                kind: NodeKind::Array,
                span: self.range(start, self.pos),
                key: None,
                name: None,
                children,
            },
            DataValue::List(items),
        ))
    }

    /// A string token at `pos` (which must be `"`): byte span (quotes included) and decoded text.
    fn string_token(&mut self) -> Result<(ByteRange, String)> {
        let start = self.pos;
        self.pos += 1;
        let mut out = String::new();
        loop {
            let Some(ch) = self
                .src
                .get(self.pos..)
                .and_then(|rest| rest.chars().next())
            else {
                return Err(self.parse_err(start, self.pos, "unterminated string"));
            };
            match ch {
                '"' => {
                    self.pos += 1;
                    return Ok((self.range(start, self.pos), out));
                }
                '\\' => {
                    self.pos += 1;
                    self.decode_escape(&mut out)?;
                }
                ch if (ch as u32) < 0x20 => {
                    return Err(self.parse_err(
                        self.pos,
                        self.pos + ch.len_utf8(),
                        format!(
                            "a raw control character ({}) in a string: use an escape",
                            describe_char(ch)
                        ),
                    ));
                }
                other => {
                    out.push(other);
                    self.pos += other.len_utf8();
                }
            }
        }
    }

    /// Decode one escape after a consumed `\` into `out`.
    fn decode_escape(&mut self, out: &mut String) -> Result<()> {
        let Some(esc) = self
            .src
            .get(self.pos..)
            .and_then(|rest| rest.chars().next())
        else {
            return Err(self.parse_err(self.pos, self.pos, "unterminated escape"));
        };
        match esc {
            '"' => {
                out.push('"');
                self.pos += 1;
            }
            '\\' => {
                out.push('\\');
                self.pos += 1;
            }
            '/' => {
                out.push('/');
                self.pos += 1;
            }
            'b' => {
                out.push('\u{0008}');
                self.pos += 1;
            }
            'f' => {
                out.push('\u{000C}');
                self.pos += 1;
            }
            'n' => {
                out.push('\n');
                self.pos += 1;
            }
            'r' => {
                out.push('\r');
                self.pos += 1;
            }
            't' => {
                out.push('\t');
                self.pos += 1;
            }
            'u' => {
                self.pos += 1;
                let code = self.hex4()?;
                if (0xD800..=0xDBFF).contains(&code) {
                    if self
                        .src
                        .get(self.pos..)
                        .is_some_and(|rest| rest.starts_with("\\u"))
                    {
                        self.pos += 2;
                        let low = self.hex4()?;
                        if (0xDC00..=0xDFFF).contains(&low) {
                            let combined = 0x10000 + ((code - 0xD800) << 10) + (low - 0xDC00);
                            let decoded = char::from_u32(combined).ok_or_else(|| {
                                self.parse_err(
                                    self.pos,
                                    self.pos,
                                    "invalid surrogate pair in a `\\u` escape",
                                )
                            })?;
                            out.push(decoded);
                        } else {
                            return Err(self.parse_err(
                                self.pos,
                                self.pos,
                                "an unpaired high surrogate in a `\\u` escape",
                            ));
                        }
                    } else {
                        return Err(self.parse_err(
                            self.pos,
                            self.pos,
                            "an unpaired high surrogate in a `\\u` escape",
                        ));
                    }
                } else if (0xDC00..=0xDFFF).contains(&code) {
                    return Err(self.parse_err(
                        self.pos,
                        self.pos,
                        "an unpaired low surrogate in a `\\u` escape",
                    ));
                } else {
                    let decoded = char::from_u32(code).ok_or_else(|| {
                        self.parse_err(self.pos, self.pos, "invalid code point in a `\\u` escape")
                    })?;
                    out.push(decoded);
                }
            }
            other => {
                return Err(self.parse_err(
                    self.pos,
                    self.pos + other.len_utf8(),
                    format!("invalid escape `\\{other}` in a string"),
                ));
            }
        }
        Ok(())
    }

    /// Four hex digits at `pos`.
    fn hex4(&mut self) -> Result<u32> {
        let start = self.pos;
        let mut value = 0u32;
        for _ in 0..4 {
            let Some(byte) = self.bytes.get(self.pos).copied() else {
                return Err(self.parse_err(start, self.pos, "incomplete `\\u` escape"));
            };
            let digit = match byte {
                b'0'..=b'9' => u32::from(byte - b'0'),
                b'a'..=b'f' => u32::from(byte - b'a') + 10,
                b'A'..=b'F' => u32::from(byte - b'A') + 10,
                _ => {
                    return Err(self.parse_err(
                        self.pos,
                        self.pos + 1,
                        "invalid hex digit in a `\\u` escape",
                    ));
                }
            };
            value = value * 16 + digit;
            self.pos += 1;
        }
        Ok(value)
    }
}
