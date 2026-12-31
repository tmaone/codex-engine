//! The TOML adapter (`id = "toml"`): `toml_edit` parse, CST-lite spans, anchored plan, W1–W6.
//!
//! # What the adapter never does
//!
//! It never reformats and never re-serialises. [`Adapter::parse`] reads the bytes with
//! `toml_edit`'s span-preserving immutable document and builds the shared CST-lite (`Object` /
//! `Array` / `Member` / scalar nodes with byte spans) plus the [`DataValue`] view from the same
//! pass; comments, blank lines and spacing are never nodes and never touched. [`Adapter::plan`]
//! computes the exact bytes for one anchored range; the splice happens outside the adapter.
//!
//! # CST-lite shape
//!
//! The root `Object` spans the whole file. A `[table]` member is an `Object` whose span starts at
//! its `[header]` and ends at the end of its last value line (or at the end of its header when it
//! has no value members); a dotted-key table (`a.b = 1`) is an `Object` spanning its members; an
//! inline table is an `Object` spanning `{ … }`; an array of tables (`[[x]]`) is an `Array` whose
//! children are the per-entry table `Object`s. A `Member` spans from its key's first byte to the
//! end of its value; its `key` range covers the key including any quotes. Scalars are `String`
//! (including datetimes), `Number` or `Bool` nodes.
//!
//! # Datetimes
//!
//! TOML datetimes (offset date-time, local date-time, local date, local time) have no
//! [`DataValue`] type. They are read as **string scalars carrying the exact source text** (e.g.
//! `"1979-05-27T07:32:00Z"`), so resolution sees a [`DataValue::Str`] whose value is the
//! datetime's written form. `set` on such a cell follows the string rule of the requested value: a
//! string value is written as a TOML string and the cell stops being a datetime (no `DataValue`
//! can express a datetime yet; writing one back is recorded as an open point in the order's
//! `## RESULT`).
//!
//! # Re-render rules for `set`
//!
//! * Existing **string** scalar: the new string keeps the cell's quote style when TOML has one —
//!   `"basic"` stays basic (escapes `"` `\` `\b` `\t` `\n` `\f` `\r`, other control characters as
//!   `\uXXXX`), `'literal'` stays literal when the new text has no `'`, no line break and no
//!   control characters other than tab (else basic), `"""…"""` stays multi-line basic only when
//!   the new text contains a line break, no `"""` and does not end with `"` (written
//!   `"""\n<text>"""` with `\` escaped; else basic), `'''…'''` stays multi-line literal only
//!   when the new text contains a line break, no `'''`, no control characters other than `\n`
//!   and `\t` and does not end with `'` (else basic). Multi-line delimiters are followed by a
//!   newline, which TOML trims.
//! * Every other value, and every value written into a non-string cell: canonical TOML — integers
//!   in decimal (hex/octal/underscore styles are not preserved for new values), floats via Rust's
//!   float formatting (always with `.` or an exponent; `inf`, `-inf`, `nan`), booleans `true` /
//!   `false`, arrays `[a, b]`, maps as inline tables `{ a = 1, b = "x" }`. Values with no TOML
//!   form (`Null`, `Bytes`, `Path`, `Table`, …) are `E_UNSUPPORTED`.
//!
//! # Missing-key and missing-table creation rule
//!
//! One function ([`table_insert_point`]) decides where a new line goes; the replacement bytes are
//! built from it, and [`crate::resolve_range`] recomputes the same point for `table_insert`.
//!
//! * **A missing key in an existing table** (the root's leading section, or a `[table]` body):
//!   inserted as one line `{indent}{key} = {value}{ending}` after the table's last value line —
//!   after any trailing comment on it — using that line's indentation and the file's line ending.
//!   A table with no value lines takes the line right after its header line. The root's leading
//!   section puts a new key after its last value line, or before the first `[table]` header when
//!   it has only tables, or at end of file when it is empty. When the file does not end with a
//!   newline, the rule creates one (a newline is written before the new line as well as after).
//! * **A missing table** (creating `a.b.key`, or setting a key to a table value): appended at end
//!   of file as `[path]` sections — `[path]` then its scalar lines, then `[path.sub]` for nested
//!   maps, depth first in entry order. A blank line is kept before the first new section when the
//!   file does not already end with one, and a missing final newline is created.
//! * **Inside an inline table** (`t = { a = 1 }`): `, key = value` before the closing `}` (the
//!   sibling separator style `, ` is copied); `+=` on an inline table adds its entries the same
//!   way, nested maps as nested inline tables.
//!
//! # `+=` and `-=` (§24.1)
//!
//! * `+=` on a **list** appends the value, keeping the array's layout: a single-line array takes
//!   the sibling separator (`, ` or `,`; with a trailing comma the new element keeps one), a
//!   multi-line array keeps one element per line with the last element's indentation and line
//!   ending, adding a trailing comma when the source uses them and adding the comma after the last
//!   element when it does not. A multi-line array whose last element line carries a `#` comment
//!   and no trailing comma is refused (`E_VALIDATION` + hint) — the comma cannot be placed
//!   without moving the comment. A duplicate value is a warning, no write.
//! * `+=` on a **table** (or the root) adds keys: the value must be an object of value entries
//!   (maps inside it are refused — create tables with `=`); an existing key is `E_VALIDATION`
//!   ("map: use `=`"); a non-object value is `E_UNSUPPORTED`. `+=` on an **inline table** adds
//!   entries inside its braces.
//! * `-=` on a **list** removes the first equal element with its comma; `-=` on an **object**
//!   deletes the key the value names (a string): a table member's line is removed whole — the
//!   line must hold only that member (indentation before the key, whitespace or a trailing comment
//!   after the value), else `E_VALIDATION` + hint; an inline table deletes the member with its
//!   comma. Removing a whole `[table]` or array of tables is `E_UNSUPPORTED`. Absent keys and
//!   elements are warnings, no write.
//! * `+=` / `-=` on a scalar, and non-object values where an object is needed, are `E_UNSUPPORTED`
//!   with the op and the target in the message.
//!
//! # V19 caveats made explicit (`E_VALIDATION` + hint)
//!
//! * **Dotted-key tables**: adding a key to, or deleting, a dotted-key table would reorder or
//!   split dotted keys — refused with a hint naming the dotted line (set the existing key, or edit
//!   the line directly).
//! * **Table re-serialisation**: `set` on a `[table]` or `[[]]` target, and deleting a `[table]`,
//!   are refused; the adapter never rewrites a section from values.
//! * **Trailing newline normalisation**: never done silently — the creation rules write the file's
//!   own line ending and create a final newline only as part of the planned replacement (W3 pins
//!   every other byte).
//!
//! # `sniff`
//!
//! Extension hint `.toml` (or `toml`) → `Weak`. Content: a document that parses as TOML **and**
//! carries a TOML signature — a `[table]` / `[[array]]` header, or a value that is a quoted
//! string, boolean, float, array or inline table — is `Strong`; bytes with a line that looks like
//! a header or a top-level `key = value` assignment (even when they do not parse) are `Weak`;
//! anything else is `No`. Plain `name = 1` lines stay `Weak` so `.env`-like files are not claimed.

use std::path::PathBuf;

use codex_proto::{CellPath, CodexError, DataValue, ErrorCode, Map, Span};
use toml_edit::{Document as TomlDocument, InlineTable, Item, Table, Value};

use crate::adapter::Adapter;
use crate::anchor::{
    Anchor, AnchorKind, PathStep, SelectorStep, format_selector, parse_selector, path_steps,
};
use crate::bytes::{
    content_hash, has_bom, indent_before, line_end_after, line_start_of, span_at, splice,
    text_slice,
};
use crate::caps::{Caps, Confidence};
use crate::document::{Cst, Document, Node, NodeKind, not_found, validation};
use crate::op::Op;
use crate::patch::{ByteRange, Patch, Warning};
use crate::range::{append_array_replacement, array_append_site, resolve_range, walk};
use crate::resolve::{
    Resolved, resolve_target, unsupported_with_hint, validation_with_hint, with_index, with_key,
};
use crate::validate::validate_common;
use crate::{Result, error, parse_error};

/// The TOML adapter's parse cap (W6): the shared 4 MB default.
pub const TOML_PARSE_CAP: usize = crate::json::PARSE_CAP;

/// The TOML adapter (§7.3 `id = "toml"`; §24.3 anchors; §24.4 W1–W6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TomlAdapter {
    parse_cap: usize,
}

impl Default for TomlAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl TomlAdapter {
    /// The adapter with the default 4 MB parse cap ([`TOML_PARSE_CAP`]).
    pub fn new() -> Self {
        Self {
            parse_cap: TOML_PARSE_CAP,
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

impl Adapter for TomlAdapter {
    fn id(&self) -> &str {
        "toml"
    }

    fn sniff(&self, bytes: &[u8], hint: Option<&str>) -> Confidence {
        let base = if has_bom(bytes) { 3 } else { 0 };
        let body = bytes.get(base..).unwrap_or(&[]);
        let text = std::str::from_utf8(body).ok();
        if let Some(text) = text
            && !text.trim().is_empty()
            && let Ok(doc) = TomlDocument::parse(text)
            && document_has_signature(doc.as_table())
        {
            return Confidence::Strong;
        }
        let hinted = hint.is_some_and(|h| {
            h.trim_start_matches('.').eq_ignore_ascii_case("toml")
                || h.to_ascii_lowercase().ends_with(".toml")
        });
        if hinted || text.is_some_and(looks_like_toml) {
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
                    "the file is {} bytes; the TOML parse cap is {} bytes (W6)",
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
        let parsed = match TomlDocument::parse(text) {
            Ok(doc) => doc,
            Err(err) => return Err(toml_parse_error(&err, text, base)),
        };
        let builder = Builder { src: text, base };
        let (root, value) = builder.root(parsed.as_table())?;
        Ok(Document::new(
            PathBuf::new(),
            bytes.to_vec(),
            base,
            value,
            Cst { root },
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
            resolve_target(doc.root(), &steps, &target_text, true)?
        };
        let plan = match op {
            Op::Set | Op::Rollback => plan_set(doc, &resolved, value, &target_text)?,
            Op::SetAppend => plan_append(doc, &resolved, value, &target_text)?,
            Op::SetRemove => plan_remove(doc, &resolved, value, &target_text)?,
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
            validation_with_span_toml(
                format!(
                    "W1 reparse of the planned result failed: {}",
                    e.to_payload().message
                ),
                e.to_payload().span,
            )
        })?;
        self.check_planned_result(&new_doc, &anchor, &replacement)?;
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
        validate_common(&parse, self.parse_cap, old, new, patch, true, |new_doc| {
            self.check_semantic(new_doc, patch)
        })
    }

    fn capabilities(&self) -> Caps {
        Caps {
            writable: true,
            comment_preserving: true,
            block_granular: false,
            needs_cst: true,
        }
    }
}

impl TomlAdapter {
    /// W2 for the patch's own replacement: read the value (or entries) the replacement carries
    /// back out of the new document, type-strictly.
    fn check_semantic(&self, new_doc: &Document, patch: &Patch) -> Result<()> {
        let anchor = &patch.anchor;
        match anchor.kind {
            AnchorKind::ShellStatement
            | AnchorKind::ShellStatementRemove
            | AnchorKind::ShellAppendLine
            | AnchorKind::EnvValue
            | AnchorKind::EnvAppendLine
            | AnchorKind::EnvLine => Err(validation(format!(
                "W2: `{}` is not a TOML anchor",
                anchor.kind.as_str()
            ))),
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
            AnchorKind::ObjectMember | AnchorKind::ArrayElement => {
                if patch.replacement.is_empty() {
                    return Ok(());
                }
                let expected = self.parse_value_snippet(&patch.replacement)?;
                let actual = new_doc.value_at_selector(&anchor.selector).map_err(|e| {
                    validation(format!(
                        "W2 semantic: `{}` is gone from the new document: {}",
                        anchor.selector,
                        e.to_payload().message
                    ))
                })?;
                if !same_value(actual, &expected) {
                    return Err(validation(format!(
                        "W2 semantic (type-strict): the anchored value in the new document is {} \
                         but the replacement carries {}",
                        actual.type_name(),
                        expected.type_name()
                    )));
                }
                Ok(())
            }
            AnchorKind::TableInsert | AnchorKind::ObjectInsert => {
                if patch.replacement.is_empty() {
                    return Ok(());
                }
                let entries = if anchor.kind == AnchorKind::TableInsert {
                    self.parse_doc_snippet(&patch.replacement)?
                } else {
                    self.parse_inline_entries(&patch.replacement)?
                };
                check_entries_in(new_doc, &anchor.selector, &entries)
            }
            AnchorKind::TableAppend => {
                if patch.replacement.is_empty() {
                    return Ok(());
                }
                let snippet = self.parse(replacement_body(&patch.replacement).as_bytes())?;
                let expected = snippet.value_at_selector(&anchor.selector).map_err(|e| {
                    validation(format!(
                        "W2 semantic: the appended text has no `{}`: {}",
                        anchor.selector,
                        e.to_payload().message
                    ))
                })?;
                let actual = new_doc.value_at_selector(&anchor.selector).map_err(|e| {
                    validation(format!(
                        "W2 semantic: `{}` is gone from the new document: {}",
                        anchor.selector,
                        e.to_payload().message
                    ))
                })?;
                if !same_value(actual, expected) {
                    return Err(validation(format!(
                        "W2 semantic (type-strict): the value at `{}` is {} but the appended \
                         section carries {}",
                        anchor.selector,
                        actual.type_name(),
                        expected.type_name()
                    )));
                }
                Ok(())
            }
            AnchorKind::ArrayAppend => {
                if patch.replacement.is_empty() {
                    return Ok(());
                }
                let expected = self.parse_append_snippet(&patch.replacement)?;
                let actual = new_doc.value_at_selector(&anchor.selector).map_err(|e| {
                    validation(format!(
                        "W2 semantic: `{}` is gone from the new document: {}",
                        anchor.selector,
                        e.to_payload().message
                    ))
                })?;
                let ok = matches!(actual, DataValue::List(items) if items.last().is_some_and(|last| same_value(last, &expected)));
                if !ok {
                    return Err(validation(format!(
                        "W2 semantic (type-strict): the appended element at `{}` is not the value \
                         the replacement carries",
                        anchor.selector
                    )));
                }
                Ok(())
            }
            AnchorKind::FishSetValues
            | AnchorKind::FishPathArgs
            | AnchorKind::FishFunctionBlock
            | AnchorKind::FishAbbrBlock
            | AnchorKind::FishAppendLine => Ok(()),
        }
    }

    /// W2 self-check of a plan: the planned result holds what the replacement inserted.
    fn check_planned_result(
        &self,
        new_doc: &Document,
        anchor: &Anchor,
        replacement: &str,
    ) -> Result<()> {
        if replacement.is_empty() {
            return Ok(());
        }
        match anchor.kind {
            AnchorKind::ObjectMember | AnchorKind::ArrayElement => {
                let expected = self.parse_value_snippet(replacement)?;
                let actual = new_doc.value_at_selector(&anchor.selector).map_err(|e| {
                    validation(format!(
                        "W2 semantic: the planned result does not resolve `{}`: {}",
                        anchor.selector,
                        e.to_payload().message
                    ))
                })?;
                if !same_value(actual, &expected) {
                    return Err(validation(format!(
                        "W2 semantic (type-strict): the planned result reads {} at `{}` but the \
                         replacement carries {}",
                        actual.type_name(),
                        anchor.selector,
                        expected.type_name()
                    )));
                }
                Ok(())
            }
            AnchorKind::TableInsert | AnchorKind::ObjectInsert => {
                let entries = if anchor.kind == AnchorKind::TableInsert {
                    self.parse_doc_snippet(replacement)?
                } else {
                    self.parse_inline_entries(replacement)?
                };
                check_entries_in(new_doc, &anchor.selector, &entries)
            }
            AnchorKind::TableAppend => {
                let snippet = self.parse(replacement_body(replacement).as_bytes())?;
                let expected = snippet.value_at_selector(&anchor.selector).map_err(|e| {
                    validation(format!(
                        "W2 semantic: the appended text has no `{}`: {}",
                        anchor.selector,
                        e.to_payload().message
                    ))
                })?;
                let actual = new_doc.value_at_selector(&anchor.selector).map_err(|e| {
                    validation(format!(
                        "W2 semantic: the planned result does not resolve `{}`: {}",
                        anchor.selector,
                        e.to_payload().message
                    ))
                })?;
                if !same_value(actual, expected) {
                    return Err(validation(format!(
                        "W2 semantic (type-strict): the planned result reads {} at `{}` but the \
                         appended section carries {}",
                        actual.type_name(),
                        anchor.selector,
                        expected.type_name()
                    )));
                }
                Ok(())
            }
            AnchorKind::ArrayAppend => {
                let expected = self.parse_append_snippet(replacement)?;
                let actual = new_doc.value_at_selector(&anchor.selector).map_err(|e| {
                    validation(format!(
                        "W2 semantic: the planned result does not resolve `{}`: {}",
                        anchor.selector,
                        e.to_payload().message
                    ))
                })?;
                let ok = matches!(actual, DataValue::List(items) if items.last().is_some_and(|last| same_value(last, &expected)));
                if !ok {
                    return Err(validation(format!(
                        "W2 semantic (type-strict): the appended element at `{}` is not the value \
                         the replacement carries",
                        anchor.selector
                    )));
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    /// Parse `v = <replacement>` as a one-key TOML document and return the value.
    fn parse_value_snippet(&self, replacement: &str) -> Result<DataValue> {
        let src = format!("v = {replacement}\n");
        let doc = self.parse(src.as_bytes()).map_err(|e| {
            validation(format!(
                "W2 semantic: the replacement is not a TOML value: {}",
                e.to_payload().message
            ))
        })?;
        doc.value_at_selector("v")
            .cloned()
            .map_err(|_| validation("W2 semantic: the replacement carries no value"))
    }

    /// Parse the entries of a table-line insertion: the replacement text itself is a TOML document.
    fn parse_doc_snippet(&self, replacement: &str) -> Result<Vec<(String, DataValue)>> {
        let doc = self
            .parse(replacement_body(replacement).as_bytes())
            .map_err(|e| {
                validation(format!(
                    "W2 semantic: the inserted lines do not parse as TOML: {}",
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
                "W2 semantic: the inserted lines carry {}, not entries",
                other.type_name()
            ))),
        }
    }

    /// Parse the entries of an inline-table insertion (`, key = value, …`).
    fn parse_inline_entries(&self, replacement: &str) -> Result<Vec<(String, DataValue)>> {
        let trimmed = replacement.trim_start_matches([',', ' ', '\t', '\n']);
        let trimmed = trimmed.trim_end_matches([',', ' ', '\t', '\n']);
        let src = format!("x = {{ {trimmed} }}\n");
        let doc = self.parse(src.as_bytes()).map_err(|e| {
            validation(format!(
                "W2 semantic: the inserted entries are not a single inline table: {}",
                e.to_payload().message
            ))
        })?;
        match doc.value_at_selector("x") {
            Ok(DataValue::Map(map)) => Ok(map
                .entries()
                .iter()
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect()),
            _ => Err(validation(
                "W2 semantic: the inserted entries are not a single inline table",
            )),
        }
    }

    /// Parse the value text an array-append replacement carries around its separator.
    fn parse_append_snippet(&self, replacement: &str) -> Result<DataValue> {
        let mut text = replacement.trim();
        if let Some(rest) = text.strip_prefix(',') {
            text = rest.trim_start();
        }
        if let Some(rest) = text.strip_suffix(',') {
            text = rest.trim_end();
        }
        if text.is_empty() {
            return Err(validation(
                "W2 semantic: the array append replacement carries no value",
            ));
        }
        self.parse_value_snippet(text)
    }
}

/// The replacement text without leading newlines (a TOML document may start with a blank line,
/// but stripping them keeps the snippet parse small).
fn replacement_body(replacement: &str) -> &str {
    replacement.trim_start_matches(['\n', '\r'])
}

/// What a CST-lite node is, in TOML terms (decided from its first byte for objects).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shape {
    Scalar,
    Array,
    ArrayOfTables,
    InlineTable,
    HeaderTable,
    DottedTable,
}

fn shape_of(doc: &Document, node: &Node) -> Shape {
    let bytes = doc.bytes();
    // The document root is always a table (whatever its first byte is).
    if std::ptr::eq(node, doc.root()) {
        return Shape::HeaderTable;
    }
    match node.kind {
        NodeKind::Array => {
            let aot = node.children.first().is_some_and(|child| {
                child.kind == NodeKind::Object && bytes.get(child.span.start) == Some(&b'[')
            });
            if aot {
                Shape::ArrayOfTables
            } else {
                Shape::Array
            }
        }
        NodeKind::Object => match bytes.get(node.span.start) {
            Some(b'{') => Shape::InlineTable,
            Some(b'[') => Shape::HeaderTable,
            _ => Shape::DottedTable,
        },
        _ => Shape::Scalar,
    }
}

/// A value entry of a table (not a sub-table and not an array of tables).
fn is_value_member(doc: &Document, member: &Node) -> bool {
    match member.member_value() {
        Some(value) => matches!(
            shape_of(doc, value),
            Shape::Scalar | Shape::Array | Shape::InlineTable
        ),
        None => false,
    }
}

/// Where a new line is inserted into a table, and how its bytes must be shaped.
#[derive(Debug, Clone)]
pub(crate) struct TableInsertPoint {
    /// The zero-length insertion point.
    pub point: usize,
    /// The point is at end of file without a line ending, so the replacement starts with one.
    pub newline_before: bool,
    /// The line ending for the new line.
    pub ending: &'static str,
    /// The indentation of the new line.
    pub indent: String,
}

/// The line ending in effect in the file (CRLF when the file uses it, else LF).
fn file_ending(bytes: &[u8]) -> &'static str {
    if bytes.windows(2).any(|pair| pair == b"\r\n") {
        "\r\n"
    } else {
        "\n"
    }
}

/// The insertion point for a new line in `object` (a table; `is_root` for the document root).
pub(crate) fn table_insert_point(
    doc: &Document,
    object: &Node,
    is_root: bool,
) -> Result<TableInsertPoint> {
    let bytes = doc.bytes();
    let ending = file_ending(bytes);
    let value_member = object
        .children
        .iter()
        .rev()
        .find(|member| is_value_member(doc, member));
    if is_root {
        if let Some(member) = value_member {
            let (point, had_newline, ending) = line_end_after(bytes, member.span.end);
            return Ok(TableInsertPoint {
                point,
                newline_before: !had_newline,
                ending,
                indent: indent_before(bytes, member.span.start).to_string(),
            });
        }
        if let Some(first_table) = object
            .children
            .iter()
            .find(|member| !is_value_member(doc, member))
            && let Some(value) = first_table.member_value()
        {
            let line_start = line_start_of(bytes, value.span.start);
            return Ok(TableInsertPoint {
                point: line_start,
                newline_before: false,
                ending,
                indent: String::new(),
            });
        }
        let len = bytes.len();
        return Ok(TableInsertPoint {
            point: len,
            newline_before: !bytes.is_empty() && bytes.get(len - 1) != Some(&b'\n'),
            ending,
            indent: String::new(),
        });
    }
    // A [table]: after its last value line, or after its header line when it has none.
    if let Some(member) = value_member {
        let (point, had_newline, ending) = line_end_after(bytes, member.span.end);
        return Ok(TableInsertPoint {
            point,
            newline_before: !had_newline,
            ending,
            indent: indent_before(bytes, member.span.start).to_string(),
        });
    }
    let header_end = header_close(bytes, object.span.start).unwrap_or(object.span.end);
    let (point, had_newline, ending) = line_end_after(bytes, header_end);
    Ok(TableInsertPoint {
        point,
        newline_before: !had_newline,
        ending,
        indent: String::new(),
    })
}

/// The position just after the closing bracket of the header that starts at `start` (`[a]` or
/// `[[a]]`), on the same line.
fn header_close(bytes: &[u8], start: usize) -> Option<usize> {
    let rest = bytes.get(start..)?;
    let mut pos = 0;
    while matches!(rest.get(pos), Some(b'[')) {
        pos += 1;
    }
    while pos < rest.len() {
        match rest.get(pos) {
            Some(b']') => return Some(start + pos + 1),
            Some(b'\n' | b'\r') => return None,
            _ => pos += 1,
        }
    }
    None
}

/// `resolve_range` for `table_insert`: the point [`table_insert_point`] gives for the table the
/// selector names.
pub(crate) fn resolve_table_insert(doc: &Document, anchor: &Anchor) -> Result<ByteRange> {
    let steps = parse_selector(&anchor.selector)?;
    let root = doc.root();
    let node = walk(root, &steps).ok_or_else(|| anchor_gone_toml(anchor))?;
    if node.kind != NodeKind::Object || shape_of(doc, node) == Shape::InlineTable {
        return Err(anchor_gone_toml(anchor));
    }
    let point = table_insert_point(doc, node, steps.is_empty())?;
    Ok(ByteRange::new(point.point, point.point))
}

fn anchor_gone_toml(anchor: &Anchor) -> CodexError {
    error(
        ErrorCode::AnchorGone,
        format!(
            "anchor {} `{}` no longer resolves in this document (E_ANCHOR_GONE: re-plan against \
             the current file)",
            anchor.kind.as_str(),
            anchor.selector
        ),
    )
}

/// A planned change before hashing: anchor, replacement bytes and warnings.
struct Plan {
    anchor: Anchor,
    replacement: String,
    warnings: Vec<Warning>,
}

fn plan_set(
    doc: &Document,
    resolved: &Resolved<'_>,
    value: &DataValue,
    target_text: &str,
) -> Result<Plan> {
    match resolved {
        Resolved::Member {
            prefix, key, node, ..
        } => {
            let selector = format_selector(&with_key(prefix, key.clone()));
            match shape_of(doc, node) {
                Shape::Scalar | Shape::Array | Shape::InlineTable => Ok(Plan {
                    anchor: Anchor::new(AnchorKind::ObjectMember, selector),
                    replacement: render_for_cell(doc, node, value)?,
                    warnings: Vec::new(),
                }),
                Shape::HeaderTable | Shape::DottedTable | Shape::ArrayOfTables => {
                    Err(table_replace_refusal(&selector))
                }
            }
        }
        Resolved::Element {
            prefix,
            index,
            node,
        } => {
            let selector = format_selector(&with_index(prefix, *index));
            Ok(Plan {
                anchor: Anchor::new(AnchorKind::ArrayElement, selector),
                replacement: render_for_cell(doc, node, value)?,
                warnings: Vec::new(),
            })
        }
        Resolved::MissingKey {
            parent,
            prefix,
            key,
        } => plan_create(doc, parent, prefix, key, value),
        Resolved::MissingChain {
            parent,
            prefix,
            missing,
        } => plan_create_chain(doc, parent, prefix, missing, value),
        Resolved::MissingIndex { index, len, .. } => Err(not_found(
            &format!("index [{index}] (the list has {len} elements)"),
            Vec::new(),
        )),
        Resolved::Root { .. } => Err(error(
            ErrorCode::Unsupported,
            format!(
                "the document root `{target_text}` is not a `set` target: whole-file writes are \
                 out of scope in v1"
            ),
        )),
    }
}

fn table_replace_refusal(selector: &str) -> CodexError {
    validation_with_hint(
        format!(
            "`set` refused at `{selector}`: a TOML table is never re-serialised from values (V19 \
             table re-serialisation)"
        ),
        "address the keys inside the table, or add entries with `+=`",
    )
}

/// Create `key` inside the existing object `parent` (`prefix` is its path).
fn plan_create(
    doc: &Document,
    parent: &Node,
    prefix: &[SelectorStep],
    key: &str,
    value: &DataValue,
) -> Result<Plan> {
    let parent_selector = format_selector(prefix);
    let shape = shape_of(doc, parent);
    if shape == Shape::InlineTable {
        let value_text = render_value(value)?;
        let replacement = inline_member_insert(doc, parent, &[(key.to_string(), value_text)])?;
        return Ok(Plan {
            anchor: Anchor::new(AnchorKind::ObjectInsert, parent_selector),
            replacement,
            warnings: Vec::new(),
        });
    }
    if shape == Shape::DottedTable {
        return Err(dotted_refusal(&parent_selector));
    }
    if let DataValue::Map(map) = value {
        let path = with_key(prefix, key.to_string());
        let replacement = sections_replacement(doc, &path, map)?;
        return Ok(Plan {
            anchor: Anchor::new(AnchorKind::TableAppend, format_selector(&path)),
            replacement,
            warnings: Vec::new(),
        });
    }
    let value_text = render_value(value)?;
    let insert = table_insert_point(doc, parent, prefix.is_empty())?;
    let replacement = table_line_replacement(&insert, &[(key.to_string(), value_text)])?;
    Ok(Plan {
        anchor: Anchor::new(AnchorKind::TableInsert, parent_selector),
        replacement,
        warnings: Vec::new(),
    })
}

/// Create a chain of missing keys: `parent` is the existing object at `prefix`, `missing` the
/// remaining key steps.
fn plan_create_chain(
    doc: &Document,
    parent: &Node,
    prefix: &[SelectorStep],
    missing: &[PathStep],
    value: &DataValue,
) -> Result<Plan> {
    let shape = shape_of(doc, parent);
    let parent_selector = format_selector(prefix);
    if shape == Shape::InlineTable {
        return Err(unsupported_with_hint(
            format!("cannot create `{parent_selector}` keys: it is an inline table"),
            "write the whole inline table with `=`, or create a top-level [table] instead",
        ));
    }
    if shape == Shape::DottedTable {
        return Err(dotted_refusal(&parent_selector));
    }
    let mut keys: Vec<String> = Vec::with_capacity(missing.len());
    for step in missing {
        match step {
            PathStep::Key(key) => keys.push(key.clone()),
            PathStep::Index(_) => {
                return Err(error(
                    ErrorCode::NotFound,
                    "cannot create an array element by path: address an existing index",
                ));
            }
        }
    }
    let Some((last_key, parents)) = keys.split_last() else {
        return Err(error(ErrorCode::NotFound, "empty creation chain"));
    };
    let mut table_path = prefix.to_vec();
    for key in parents {
        table_path.push(SelectorStep::Key(key.clone()));
    }
    let mut member_path = table_path.clone();
    member_path.push(SelectorStep::Key(last_key.clone()));
    let replacement = if let DataValue::Map(map) = value {
        sections_replacement(doc, &member_path, map)?
    } else {
        let mut map = Map::new();
        map.insert(last_key.clone(), value.clone());
        sections_replacement(doc, &table_path, &map)?
    };
    Ok(Plan {
        anchor: Anchor::new(AnchorKind::TableAppend, format_selector(&member_path)),
        replacement,
        warnings: Vec::new(),
    })
}

fn dotted_refusal(selector: &str) -> CodexError {
    validation_with_hint(
        format!(
            "refused at `{selector}`: it is a dotted-key table; a new key or section would \
             reorder or split its dotted lines (V19 dotted-key reorder)"
        ),
        "set the existing dotted key directly, or edit the dotted line in the file",
    )
}

fn unsupported_op(op: &str, shape: Shape, selector: &str) -> CodexError {
    let display = if selector.is_empty() {
        "(document root)"
    } else {
        selector
    };
    let kind = match shape {
        Shape::Scalar => "a scalar",
        Shape::Array => "an array",
        Shape::ArrayOfTables => "an array of tables",
        Shape::InlineTable | Shape::HeaderTable | Shape::DottedTable => "a table",
    };
    error(
        ErrorCode::Unsupported,
        format!(
            "`{op}` is not supported on `{display}`: the target is {kind}, not a list or a table \
             (§24.1); use `=` to replace the value"
        ),
    )
}

fn plan_append(
    doc: &Document,
    resolved: &Resolved<'_>,
    value: &DataValue,
    target_text: &str,
) -> Result<Plan> {
    match resolved {
        Resolved::Member {
            prefix, key, node, ..
        } => append_to_value(doc, node, &with_key(prefix, key.clone()), value),
        Resolved::Element {
            prefix,
            index,
            node,
        } => append_to_value(doc, node, &with_index(prefix, *index), value),
        Resolved::Root { node } => append_to_value(doc, node, &[], value),
        Resolved::MissingKey { .. }
        | Resolved::MissingChain { .. }
        | Resolved::MissingIndex { .. } => Err(not_found(
            &format!(
                "{target_text} (`+=` needs an existing list or table; use `=` to create a member)"
            ),
            Vec::new(),
        )),
    }
}

/// `+=` on the value at `steps`: a list appends the value, a table adds the value's entries.
fn append_to_value(
    doc: &Document,
    node: &Node,
    steps: &[SelectorStep],
    value: &DataValue,
) -> Result<Plan> {
    let selector = format_selector(steps);
    let shape = shape_of(doc, node);
    match shape {
        Shape::Array => {
            if let Ok(DataValue::List(items)) = doc.value_at_steps(steps)
                && items.iter().any(|item| same_value(item, value))
            {
                return Ok(Plan {
                    anchor: Anchor::new(AnchorKind::ArrayAppend, selector),
                    replacement: String::new(),
                    warnings: vec![Warning::NoOp {
                        reason: "the value is already present in the list (§24.1: duplicate \
                                 element, warning, no write)"
                            .to_string(),
                    }],
                });
            }
            let site = array_append_site(doc, node)?;
            if site.multiline && !site.trailing_comma && site.comment_after_last {
                return Err(validation_with_hint(
                    format!(
                        "cannot append to `{selector}`: its last element line has a trailing \
                         comment and no trailing comma, so the comma cannot be placed without \
                         moving the comment"
                    ),
                    "add a trailing comma to the last element, or move the comment to its own line",
                ));
            }
            let replacement = append_array_replacement(doc, node, &render_value(value)?)?;
            Ok(Plan {
                anchor: Anchor::new(AnchorKind::ArrayAppend, selector),
                replacement,
                warnings: Vec::new(),
            })
        }
        Shape::InlineTable => {
            let DataValue::Map(entries) = value else {
                return Err(error(
                    ErrorCode::Unsupported,
                    format!(
                        "`+=` on the inline table `{selector}` adds keys: the value must be an \
                         object of entries, not a {} (§24.1: value not a list/map)",
                        value.type_name()
                    ),
                ));
            };
            check_absent_entries(node, &selector, entries)?;
            let mut pairs = Vec::with_capacity(entries.len());
            for (key, entry_value) in entries.entries() {
                pairs.push((key.clone(), render_value(entry_value)?));
            }
            let replacement = inline_member_insert(doc, node, &pairs)?;
            Ok(Plan {
                anchor: Anchor::new(AnchorKind::ObjectInsert, selector),
                replacement,
                warnings: Vec::new(),
            })
        }
        Shape::DottedTable => Err(dotted_refusal(&selector)),
        Shape::HeaderTable => {
            let DataValue::Map(entries) = value else {
                return Err(error(
                    ErrorCode::Unsupported,
                    format!(
                        "`+=` on the table `{selector}` adds keys: the value must be an object of \
                         entries, not a {} (§24.1: value not a list/map)",
                        value.type_name()
                    ),
                ));
            };
            if entries.is_empty() {
                return Err(validation(format!(
                    "`+=` on `{selector}`: the value object is empty, so no key would be added"
                )));
            }
            if let Some((key, _)) = entries
                .entries()
                .iter()
                .find(|(_, entry_value)| matches!(entry_value, DataValue::Map(_)))
            {
                return Err(unsupported_with_hint(
                    format!("`+=` on the table `{selector}` refused: the entry `{key}` is a table"),
                    "create a table with `=` at its path (`set path.<key> = { … }` appends a \
                     [table] section at end of file)",
                ));
            }
            check_absent_entries(node, &selector, entries)?;
            let insert = table_insert_point(doc, node, steps.is_empty())?;
            let mut pairs = Vec::with_capacity(entries.len());
            for (key, entry_value) in entries.entries() {
                pairs.push((key.clone(), render_value(entry_value)?));
            }
            let replacement = table_line_replacement(&insert, &pairs)?;
            Ok(Plan {
                anchor: Anchor::new(AnchorKind::TableInsert, selector),
                replacement,
                warnings: Vec::new(),
            })
        }
        Shape::ArrayOfTables => Err(unsupported_with_hint(
            format!("`+=` on `{selector}` refused: it is an array of tables"),
            "address one of its entries by index, or edit the [[…]] sections directly",
        )),
        Shape::Scalar => Err(unsupported_op("+=", Shape::Scalar, &selector)),
    }
}

fn plan_remove(
    doc: &Document,
    resolved: &Resolved<'_>,
    value: &DataValue,
    target_text: &str,
) -> Result<Plan> {
    match resolved {
        Resolved::Member {
            prefix, key, node, ..
        } => remove_from_value(doc, node, &with_key(prefix, key.clone()), value),
        Resolved::Element {
            prefix,
            index,
            node,
        } => remove_from_value(doc, node, &with_index(prefix, *index), value),
        Resolved::Root { node } => remove_from_value(doc, node, &[], value),
        Resolved::MissingKey { parent, prefix, .. } => {
            let anchor = match shape_of(doc, parent) {
                Shape::InlineTable => {
                    Anchor::new(AnchorKind::ObjectInsert, format_selector(prefix))
                }
                _ => Anchor::new(AnchorKind::TableInsert, format_selector(prefix)),
            };
            Ok(Plan {
                anchor,
                replacement: String::new(),
                warnings: vec![Warning::NoOp {
                    reason: format!(
                        "there is no such table `{target_text}` (§24.1: absent, warning, no write)"
                    ),
                }],
            })
        }
        Resolved::MissingChain { .. } => Ok(Plan {
            anchor: Anchor::new(AnchorKind::TableAppend, String::new()),
            replacement: String::new(),
            warnings: vec![Warning::NoOp {
                reason: format!(
                    "there is no such cell `{target_text}` (§24.1: absent, warning, no write)"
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
    }
}

fn remove_from_value(
    doc: &Document,
    node: &Node,
    steps: &[SelectorStep],
    value: &DataValue,
) -> Result<Plan> {
    let selector = format_selector(steps);
    match shape_of(doc, node) {
        Shape::Array => {
            let found = match doc.value_at_steps(steps) {
                Ok(DataValue::List(items)) => items.iter().position(|item| same_value(item, value)),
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
                    anchor: Anchor::new(AnchorKind::ArrayAppend, selector.clone()),
                    replacement: String::new(),
                    warnings: vec![Warning::NoOp {
                        reason: "the value is not present in the list (§24.1: element absent, \
                                 warning, no write)"
                            .to_string(),
                    }],
                }),
            }
        }
        Shape::InlineTable => delete_key(doc, node, steps, value, true),
        Shape::HeaderTable => delete_key(doc, node, steps, value, false),
        Shape::DottedTable => Err(dotted_refusal(&selector)),
        Shape::ArrayOfTables => Err(unsupported_with_hint(
            format!("`-=` on `{selector}` refused: it is an array of tables"),
            "removing a `[[table]]` entry is not supported; edit the file directly",
        )),
        Shape::Scalar => Err(unsupported_op("-=", Shape::Scalar, &selector)),
    }
}

/// `-=` on an object: delete the key the string value names.
fn delete_key(
    doc: &Document,
    object: &Node,
    steps: &[SelectorStep],
    value: &DataValue,
    inline: bool,
) -> Result<Plan> {
    let selector = format_selector(steps);
    let DataValue::Str(key) = value else {
        return Err(error(
            ErrorCode::Unsupported,
            format!(
                "`-=` on the table `{selector}` deletes the key named by a string value, not a {} \
                 (§24.1: value not a list/map)",
                value.type_name()
            ),
        ));
    };
    let found = object
        .children
        .iter()
        .rposition(|member| member.name.as_deref() == Some(key.as_str()));
    let Some(index) = found else {
        let anchor = if inline {
            Anchor::new(AnchorKind::ObjectInsert, selector)
        } else {
            Anchor::new(AnchorKind::TableInsert, selector)
        };
        return Ok(Plan {
            anchor,
            replacement: String::new(),
            warnings: vec![Warning::NoOp {
                reason: format!(
                    "the key `{key}` is not present (§24.1: absent, warning, no write)"
                ),
            }],
        });
    };
    let Some(member) = object.children.get(index) else {
        return Err(error(ErrorCode::NotFound, "no such member"));
    };
    let Some(value_node) = member.member_value() else {
        return Err(error(ErrorCode::NotFound, "no such member"));
    };
    match shape_of(doc, value_node) {
        Shape::HeaderTable | Shape::ArrayOfTables => Err(unsupported_with_hint(
            format!(
                "`-=` refused at `{}`: removing a whole [table] is not supported",
                format_selector(&with_key(steps, key.clone()))
            ),
            "delete its keys one by one, or edit the file directly",
        )),
        Shape::DottedTable => Err(dotted_refusal(&format_selector(&with_key(
            steps,
            key.clone(),
        )))),
        _ => {
            if !inline && !owns_its_line(doc, member) {
                return Err(validation_with_hint(
                    format!(
                        "`-=` refused at `{selector}`: the key `{key}` shares its line with other \
                         content, so deleting it would remove more than the key"
                    ),
                    "a dotted key or an inline expression cannot be deleted by line; edit the \
                     line directly",
                ));
            }
            Ok(Plan {
                anchor: Anchor::new(
                    AnchorKind::ObjectMemberRemove,
                    format_selector(&with_key(steps, key.clone())),
                ),
                replacement: String::new(),
                warnings: Vec::new(),
            })
        }
    }
}

/// The member starts its line (only indentation before it) and nothing follows it on the line but
/// whitespace or a `#` comment.
fn owns_its_line(doc: &Document, member: &Node) -> bool {
    let bytes = doc.bytes();
    let start = line_start_of(bytes, member.span.start);
    let at_line_start = start == 0 || bytes.get(start - 1) == Some(&b'\n');
    if !at_line_start {
        return false;
    }
    let mut pos = member.span.end;
    while matches!(bytes.get(pos), Some(b' ' | b'\t')) {
        pos += 1;
    }
    if bytes.get(pos) == Some(&b'#') {
        while !matches!(bytes.get(pos), None | Some(b'\n' | b'\r')) {
            pos += 1;
        }
    }
    matches!(bytes.get(pos), None | Some(b'\n' | b'\r'))
}

fn check_absent_entries(object: &Node, selector: &str, entries: &Map) -> Result<()> {
    for (key, _) in entries.entries() {
        if object
            .children
            .iter()
            .any(|member| member.name.as_deref() == Some(key.as_str()))
        {
            return Err(validation(format!(
                "`+=` refused at `{selector}`: the key `{key}` already exists (map: use `=` to \
                 replace it)"
            )));
        }
    }
    Ok(())
}

/// The exact bytes of new `key = value` lines for a table insertion.
fn table_line_replacement(
    insert: &TableInsertPoint,
    entries: &[(String, String)],
) -> Result<String> {
    let mut out = String::new();
    if insert.newline_before {
        out.push_str(insert.ending);
    }
    for (key, value_text) in entries {
        out.push_str(&format!(
            "{}{} = {}{}",
            insert.indent,
            key_text(key)?,
            value_text,
            insert.ending
        ));
    }
    Ok(out)
}

/// The exact bytes of a member (or entries) inserted into an inline table: `, key = value`.
fn inline_member_insert(
    doc: &Document,
    object: &Node,
    entries: &[(String, String)],
) -> Result<String> {
    let bytes = doc.bytes();
    let sep = if object.children.len() >= 2 {
        match (
            object.children.get(object.children.len() - 2),
            object.children.last(),
        ) {
            (Some(previous), Some(last)) => {
                match text_slice(bytes, ByteRange::new(previous.span.end, last.span.start)) {
                    Ok(sep) if sep.starts_with(',') => sep.to_string(),
                    _ => ", ".to_string(),
                }
            }
            _ => ", ".to_string(),
        }
    } else {
        ", ".to_string()
    };
    let mut out = String::new();
    for (key, value_text) in entries {
        out.push_str(&format!("{sep}{} = {value_text}", key_text(key)?));
    }
    Ok(out)
}

/// The exact bytes of new `[table]` sections appended at end of file for the entries of `map` at
/// `path`.
fn sections_replacement(doc: &Document, path: &[SelectorStep], map: &Map) -> Result<String> {
    let bytes = doc.bytes();
    let ending = file_ending(bytes);
    let mut out = String::new();
    if !bytes.is_empty() {
        if bytes.ends_with(b"\n\n") || bytes.ends_with(b"\r\n\r\n") {
            // already a blank line before the new section
        } else if bytes.ends_with(b"\n") {
            out.push_str(ending);
        } else {
            out.push_str(ending);
            out.push_str(ending);
        }
    }
    render_sections(&mut out, path, map, ending)?;
    Ok(out)
}

fn render_sections(out: &mut String, path: &[SelectorStep], map: &Map, ending: &str) -> Result<()> {
    out.push('[');
    out.push_str(&render_dotted_path(path)?);
    out.push(']');
    out.push_str(ending);
    for (key, value) in map.entries() {
        if matches!(value, DataValue::Map(_)) {
            continue;
        }
        out.push_str(&format!(
            "{} = {}{}",
            key_text(key)?,
            render_value(value)?,
            ending
        ));
    }
    for (key, value) in map.entries() {
        if let DataValue::Map(sub) = value {
            let mut subpath = path.to_vec();
            subpath.push(SelectorStep::Key(key.clone()));
            render_sections(out, &subpath, sub, ending)?;
        }
    }
    Ok(())
}

/// A dotted path of keys (`a.b."c d"`).
fn render_dotted_path(path: &[SelectorStep]) -> Result<String> {
    let mut parts = Vec::with_capacity(path.len());
    for step in path {
        match step {
            SelectorStep::Key(key) => parts.push(key_text(key)?),
            SelectorStep::Index(index) => parts.push(format!("[{index}]")),
        }
    }
    Ok(parts.join("."))
}

/// A TOML key: bare when it can be, else a basic string.
fn key_text(key: &str) -> Result<String> {
    let bare = !key.is_empty()
        && key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    if bare {
        Ok(key.to_string())
    } else {
        Ok(basic_string(key))
    }
}

/// The TOML bytes for the requested value written into the cell at `node`: string cells keep
/// their quote style (see the module docs), everything else is canonical TOML.
fn render_for_cell(doc: &Document, node: &Node, value: &DataValue) -> Result<String> {
    if let DataValue::Str(text) = value
        && let Ok(source) = text_slice(doc.bytes(), node.span)
        && let Some(style) = detect_string_style(source)
    {
        return Ok(render_string_with_style(style, text));
    }
    render_value(value)
}

/// The quote style a TOML string scalar is written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StringStyle {
    Basic,
    Literal,
    MultiBasic,
    MultiLiteral,
}

fn detect_string_style(source: &str) -> Option<StringStyle> {
    if source.starts_with("\"\"\"") {
        Some(StringStyle::MultiBasic)
    } else if source.starts_with("'''") {
        Some(StringStyle::MultiLiteral)
    } else if source.starts_with('"') {
        Some(StringStyle::Basic)
    } else if source.starts_with('\'') {
        Some(StringStyle::Literal)
    } else {
        None
    }
}

fn render_string_with_style(style: StringStyle, text: &str) -> String {
    match style {
        StringStyle::Basic => basic_string(text),
        StringStyle::Literal => {
            let allowed = text
                .chars()
                .all(|c| c != '\'' && c != '\n' && c != '\r' && (c == '\t' || !c.is_control()));
            if allowed {
                format!("'{text}'")
            } else {
                basic_string(text)
            }
        }
        StringStyle::MultiBasic => {
            if text.contains('\n') && !text.contains("\"\"\"") && !text.ends_with('"') {
                let mut escaped = String::new();
                for c in text.chars() {
                    match c {
                        '\\' => escaped.push_str("\\\\"),
                        '\r' => escaped.push_str("\\r"),
                        '\n' | '\t' => escaped.push(c),
                        c if c.is_control() => escaped.push_str(&format!("\\u{:04X}", c as u32)),
                        c => escaped.push(c),
                    }
                }
                format!("\"\"\"\n{escaped}\"\"\"")
            } else {
                basic_string(text)
            }
        }
        StringStyle::MultiLiteral => {
            let allowed = text.contains('\n')
                && !text.contains("'''")
                && !text.ends_with('\'')
                && text
                    .chars()
                    .all(|c| c == '\n' || c == '\t' || !c.is_control());
            if allowed {
                format!("'''\n{text}'''")
            } else {
                basic_string(text)
            }
        }
    }
}

/// A TOML basic string (`"…"`): quotes, backslash and control characters escaped.
fn basic_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{0008}' => out.push_str("\\b"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\u{000C}' => out.push_str("\\f"),
            '\r' => out.push_str("\\r"),
            c if c.is_control() => out.push_str(&format!("\\u{:04X}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The canonical TOML rendering of a value (see the module docs).
fn render_value(value: &DataValue) -> Result<String> {
    match value {
        DataValue::Bool(b) => Ok(if *b { "true" } else { "false" }.to_string()),
        DataValue::Int(i) => Ok(i.to_string()),
        DataValue::Float(f) => Ok(render_float(*f)),
        DataValue::Str(text) => Ok(basic_string(text)),
        DataValue::List(items) => {
            let mut parts = Vec::with_capacity(items.len());
            for item in items {
                parts.push(render_value(item)?);
            }
            Ok(format!("[{}]", parts.join(", ")))
        }
        DataValue::Map(map) => {
            if map.is_empty() {
                return Ok("{}".to_string());
            }
            let mut parts = Vec::with_capacity(map.len());
            for (key, item) in map.entries() {
                parts.push(format!("{} = {}", key_text(key)?, render_value(item)?));
            }
            Ok(format!("{{ {} }}", parts.join(", ")))
        }
        other => Err(error(
            ErrorCode::Unsupported,
            format!(
                "a value of type {} has no TOML form (TOML has no null; only strings, integers, \
                 floats, booleans, arrays and tables can be written)",
                other.type_name()
            ),
        )),
    }
}

fn render_float(value: f64) -> String {
    if value.is_nan() {
        "nan".to_string()
    } else if value == f64::INFINITY {
        "inf".to_string()
    } else if value == f64::NEG_INFINITY {
        "-inf".to_string()
    } else {
        // Rust's Debug for f64 always carries a `.` or an exponent for finite values.
        format!("{value:?}")
    }
}

/// Type-strict equality with `NaN == NaN` (a TOML float can be `nan`; §24.4 W2 is about the
/// written value, and two `nan` cells are the same written value).
fn same_value(a: &DataValue, b: &DataValue) -> bool {
    match (a, b) {
        (DataValue::Float(x), DataValue::Float(y)) => x == y || (x.is_nan() && y.is_nan()),
        _ => a == b,
    }
}

/// Every `(key, value)` the snippets carry must be present, type-strict, in the object at
/// `selector` of `new_doc`.
fn check_entries_in(
    new_doc: &Document,
    selector: &str,
    entries: &[(String, DataValue)],
) -> Result<()> {
    let actual = new_doc.value_at_selector(selector).map_err(|e| {
        validation(format!(
            "W2 semantic: `{selector}` is gone from the new document: {}",
            e.to_payload().message
        ))
    })?;
    let DataValue::Map(map) = actual else {
        return Err(validation(format!(
            "W2 semantic: `{selector}` is {}, not a table",
            actual.type_name()
        )));
    };
    for (key, expected) in entries {
        match map.get(key) {
            Some(found) if same_value(found, expected) => {}
            Some(found) => {
                return Err(validation(format!(
                    "W2 semantic (type-strict): `{key}` at `{selector}` is {} but the replacement \
                     carries {}",
                    found.type_name(),
                    expected.type_name()
                )));
            }
            None => {
                return Err(validation(format!(
                    "W2 semantic: the inserted key `{key}` is missing at `{selector}`"
                )));
            }
        }
    }
    Ok(())
}

fn validation_with_span_toml(message: String, span: Option<Span>) -> CodexError {
    match span {
        Some(span) => CodexError::Coded(
            codex_proto::ErrorPayload::new(ErrorCode::Validation, message).with_span(span),
        ),
        None => error(ErrorCode::Validation, message),
    }
}

fn toml_parse_error(err: &toml_edit::TomlError, text: &str, base: usize) -> CodexError {
    let message = err.message().to_string();
    let (start, end) = match err.span() {
        Some(range) => {
            let start = range.start.min(text.len());
            (start, range.end.min(text.len()).max(start))
        }
        None => (text.len(), text.len()),
    };
    parse_error(message, span_at(text, base, start, end))
}

fn encoding_error(body: &[u8], base: usize) -> CodexError {
    match std::str::from_utf8(body) {
        Err(err) => {
            let at = err.valid_up_to();
            let prefix = String::from_utf8_lossy(body.get(..at).unwrap_or(&[]));
            let (line, col) = codex_proto::span::line_col(&prefix, at);
            let absolute = base + at;
            let start = u32::try_from(absolute).unwrap_or(u32::MAX);
            crate::error_at(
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

/// Does a parsed document carry a TOML signature (a table header, or a quoted/array/inline/bool/
/// float value)? Used by `sniff`.
fn document_has_signature(table: &Table) -> bool {
    for (_, item) in table.iter() {
        match item {
            Item::Table(sub) => {
                if !sub.is_dotted() || document_has_signature(sub) {
                    return true;
                }
            }
            Item::ArrayOfTables(array) => {
                if !array.is_empty() || array.iter().any(document_has_signature) {
                    return true;
                }
            }
            Item::Value(value) => {
                if value_is_signature(value) {
                    return true;
                }
            }
            Item::None => {}
        }
    }
    false
}

fn value_is_signature(value: &Value) -> bool {
    value.is_str()
        || value.is_float()
        || value.is_bool()
        || value.is_array()
        || value.is_inline_table()
}

/// A cheap content heuristic for `sniff`: a line starting with `[` and ending with `]` (a table
/// header) or a top-level `key = value` assignment.
fn looks_like_toml(text: &str) -> bool {
    text.lines().any(|line| {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') && trimmed.len() > 2 {
            return true;
        }
        if trimmed.starts_with('#') || trimmed.is_empty() {
            return false;
        }
        match trimmed.split_once('=') {
            Some((key, value)) => {
                let key = key.trim();
                let value = value.trim();
                !key.is_empty()
                    && !value.is_empty()
                    && key
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '.')
            }
            None => false,
        }
    })
}

// ---------------------------------------------------------------------------
// CST-lite construction from toml_edit's span-preserving document
// ---------------------------------------------------------------------------

struct Builder<'a> {
    src: &'a str,
    base: usize,
}

impl Builder<'_> {
    fn abs(&self, span: Option<std::ops::Range<usize>>) -> Option<ByteRange> {
        span.map(|range| ByteRange::new(self.base + range.start, self.base + range.end))
    }

    fn missing_span(&self, what: &str) -> CodexError {
        validation(format!(
            "the parsed document has no span for {what} (internal invariant)"
        ))
    }

    /// The byte at an absolute offset inside the parsed text (after the BOM).
    fn byte_at(&self, absolute: usize) -> Option<u8> {
        absolute
            .checked_sub(self.base)
            .and_then(|rel| self.src.as_bytes().get(rel).copied())
    }

    /// The position just after the line containing `absolute` (when the line has an ending).
    fn line_end_absolute(&self, absolute: usize) -> (usize, bool) {
        let rel = absolute.saturating_sub(self.base).min(self.src.len());
        let (point, had_newline, _) = line_end_after(self.src.as_bytes(), rel);
        (self.base + point, had_newline)
    }

    /// The root object: spans the whole file.
    fn root(&self, table: &Table) -> Result<(Node, DataValue)> {
        let children = self.members(table)?;
        let map = self.table_map(table)?;
        let root = Node {
            kind: NodeKind::Object,
            span: ByteRange::new(0, self.base + self.src.len()),
            key: None,
            name: None,
            children,
        };
        Ok((root, DataValue::Map(map)))
    }

    fn table_map(&self, table: &Table) -> Result<Map> {
        let mut map = Map::new();
        for (name, item) in table.iter() {
            let value = match item {
                Item::Value(value) => self.value_value(value)?,
                Item::Table(sub) => DataValue::Map(self.table_map(sub)?),
                Item::ArrayOfTables(array) => {
                    let mut items = Vec::new();
                    for index in 0..array.len() {
                        let Some(entry) = array.get(index) else {
                            continue;
                        };
                        items.push(DataValue::Map(self.table_map(entry)?));
                    }
                    DataValue::List(items)
                }
                Item::None => continue,
            };
            map.insert(name.to_string(), value);
        }
        Ok(map)
    }

    fn members(&self, table: &Table) -> Result<Vec<Node>> {
        let mut children = Vec::new();
        for (name, item) in table.iter() {
            let key_span = self
                .abs(table.key(name).and_then(|k| k.span()))
                .ok_or_else(|| self.missing_span(&format!("the key `{name}`")))?;
            match item {
                Item::Value(value) => {
                    let (value_node, _) = self.value_node(value)?;
                    children.push(Node {
                        kind: NodeKind::Member,
                        span: ByteRange::new(key_span.start, value_node.span.end),
                        key: Some(key_span),
                        name: Some(name.to_string()),
                        children: vec![value_node],
                    });
                }
                Item::Table(sub) => {
                    let object = self.table_object(sub, key_span)?;
                    children.push(Node {
                        kind: NodeKind::Member,
                        span: ByteRange::new(key_span.start, object.span.end),
                        key: Some(key_span),
                        name: Some(name.to_string()),
                        children: vec![object],
                    });
                }
                Item::ArrayOfTables(array) => {
                    let kids = self.aot_objects(array)?;
                    let span = match (kids.first(), kids.last()) {
                        (Some(first), Some(last)) => {
                            ByteRange::new(first.span.start, last.span.end)
                        }
                        _ => key_span,
                    };
                    children.push(Node {
                        kind: NodeKind::Member,
                        span: ByteRange::new(key_span.start, span.end),
                        key: Some(key_span),
                        name: Some(name.to_string()),
                        children: vec![Node {
                            kind: NodeKind::Array,
                            span,
                            key: None,
                            name: None,
                            children: kids,
                        }],
                    });
                }
                Item::None => {}
            }
        }
        Ok(children)
    }

    /// The table object node for a table member (dotted-key table or `[header]` table) or an
    /// array-of-tables entry.
    fn table_object(&self, table: &Table, key_span: ByteRange) -> Result<Node> {
        let children = self.members(table)?;
        let span = if table.is_dotted() {
            match (children.first(), children.last()) {
                (Some(first), Some(last)) => ByteRange::new(first.span.start, last.span.end),
                _ => key_span,
            }
        } else {
            let header = self.abs(table.span()).unwrap_or(key_span);
            let start = if table.span().is_some() {
                header.start
            } else {
                children
                    .first()
                    .map(|c| c.span.start)
                    .unwrap_or(header.start)
            };
            let mut end = header.end;
            if let Some(last) = children.iter().rev().find(|m| self.node_is_value_member(m)) {
                let (line_end, had_newline) = self.line_end_absolute(last.span.end);
                let candidate = if had_newline { line_end } else { last.span.end };
                end = end.max(candidate);
            }
            ByteRange::new(start, end)
        };
        Ok(Node {
            kind: NodeKind::Object,
            span,
            key: None,
            name: None,
            children,
        })
    }

    fn node_is_value_member(&self, member: &Node) -> bool {
        let Some(value) = member.member_value() else {
            return false;
        };
        match value.kind {
            NodeKind::Object => self.byte_at(value.span.start) == Some(b'{'),
            NodeKind::Array => {
                let aot = value.children.first().is_some_and(|child| {
                    child.kind == NodeKind::Object && self.byte_at(child.span.start) == Some(b'[')
                });
                !aot
            }
            _ => true,
        }
    }

    fn aot_objects(&self, array: &toml_edit::ArrayOfTables) -> Result<Vec<Node>> {
        let mut kids = Vec::new();
        for index in 0..array.len() {
            let Some(entry) = array.get(index) else {
                continue;
            };
            let header = self
                .abs(entry.span())
                .ok_or_else(|| self.missing_span("an array-of-tables header"))?;
            let key_span = ByteRange::new(header.start, header.start);
            kids.push(self.table_object(entry, key_span)?);
        }
        Ok(kids)
    }

    fn value_node(&self, value: &Value) -> Result<(Node, DataValue)> {
        let span = self
            .abs(value.span())
            .ok_or_else(|| self.missing_span("a value"))?;
        if let Some(array) = value.as_array() {
            let mut children = Vec::new();
            let mut items = Vec::new();
            for element in array.iter() {
                let (node, element_value) = self.value_node(element)?;
                children.push(node);
                items.push(element_value);
            }
            return Ok((
                Node {
                    kind: NodeKind::Array,
                    span,
                    key: None,
                    name: None,
                    children,
                },
                DataValue::List(items),
            ));
        }
        if let Some(inline) = value.as_inline_table() {
            let children = self.inline_members(inline)?;
            let map = self.inline_map(inline)?;
            return Ok((
                Node {
                    kind: NodeKind::Object,
                    span,
                    key: None,
                    name: None,
                    children,
                },
                DataValue::Map(map),
            ));
        }
        let data = self.scalar_value(value, span)?;
        let kind = match &data {
            DataValue::Bool(_) => NodeKind::Bool,
            DataValue::Int(_) | DataValue::Float(_) => NodeKind::Number,
            _ => NodeKind::String,
        };
        Ok((Node::new(kind, span), data))
    }

    fn scalar_value(&self, value: &Value, span: ByteRange) -> Result<DataValue> {
        if let Some(text) = value.as_str() {
            return Ok(DataValue::Str(text.to_string()));
        }
        if let Some(integer) = value.as_integer() {
            return Ok(DataValue::Int(integer));
        }
        if let Some(float) = value.as_float() {
            return Ok(DataValue::Float(float));
        }
        if let Some(flag) = value.as_bool() {
            return Ok(DataValue::Bool(flag));
        }
        if value.is_datetime() {
            // Datetimes are string scalars carrying the exact source text (see the module docs).
            let source = self
                .src
                .get(span.start.saturating_sub(self.base)..span.end.saturating_sub(self.base))
                .unwrap_or("");
            return Ok(DataValue::Str(source.to_string()));
        }
        Err(validation(format!(
            "unsupported TOML value of type {} (internal invariant)",
            value.type_name()
        )))
    }

    fn value_value(&self, value: &Value) -> Result<DataValue> {
        let span = self
            .abs(value.span())
            .ok_or_else(|| self.missing_span("a value"))?;
        if let Some(array) = value.as_array() {
            let mut items = Vec::new();
            for element in array.iter() {
                items.push(self.value_value(element)?);
            }
            return Ok(DataValue::List(items));
        }
        if let Some(inline) = value.as_inline_table() {
            return Ok(DataValue::Map(self.inline_map(inline)?));
        }
        self.scalar_value(value, span)
    }

    fn inline_members(&self, table: &InlineTable) -> Result<Vec<Node>> {
        let mut children = Vec::new();
        for (name, value) in table.iter() {
            let key_span = self
                .abs(table.key(name).and_then(|k| k.span()))
                .ok_or_else(|| self.missing_span(&format!("the inline key `{name}`")))?;
            let child = if let Some(nested) = value.as_inline_table()
                && nested.is_dotted()
            {
                // A dotted key inside an inline table (`{ a.b = 1 }`): a nested inline table
                // without its own braces; its span runs from its first key to its last value.
                let kids = self.inline_members(nested)?;
                let span = match (kids.first(), kids.last()) {
                    (Some(first), Some(last)) => ByteRange::new(first.span.start, last.span.end),
                    _ => key_span,
                };
                Node {
                    kind: NodeKind::Object,
                    span,
                    key: None,
                    name: None,
                    children: kids,
                }
            } else {
                self.value_node(value)?.0
            };
            children.push(Node {
                kind: NodeKind::Member,
                span: ByteRange::new(key_span.start, child.span.end),
                key: Some(key_span),
                name: Some(name.to_string()),
                children: vec![child],
            });
        }
        Ok(children)
    }

    fn inline_map(&self, table: &InlineTable) -> Result<Map> {
        let mut map = Map::new();
        for (name, value) in table.iter() {
            map.insert(name.to_string(), self.value_value(value)?);
        }
        Ok(map)
    }
}
