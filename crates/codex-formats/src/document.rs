//! The parsed document: the value view plus the CST-lite shared by every adapter.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use codex_proto::{DataValue, ErrorCode, ErrorPayload, Map};

use crate::anchor::SelectorStep;
use crate::patch::ByteRange;
use crate::{Result, error};

/// The node kinds of the CST-lite (shared by the adapters; one vocabulary, one set of spans).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum NodeKind {
    /// `{ … }` — children are the members.
    Object,
    /// `[ … ]` — children are the elements.
    Array,
    /// `"key": value` — `key`/`name` hold the key, `children` is `[value]`.
    Member,
    /// A string scalar.
    String,
    /// A number scalar.
    Number,
    /// A boolean scalar.
    Bool,
    /// A null scalar.
    Null,
}

impl NodeKind {
    /// The wire name of the kind (`object`, `array`, `member`, `string`, `number`, `bool`, `null`).
    pub const fn as_str(self) -> &'static str {
        match self {
            NodeKind::Object => "object",
            NodeKind::Array => "array",
            NodeKind::Member => "member",
            NodeKind::String => "string",
            NodeKind::Number => "number",
            NodeKind::Bool => "bool",
            NodeKind::Null => "null",
        }
    }
}

/// One CST-lite node: its kind, its byte span and its children.
///
/// Spans are absolute byte offsets into [`Document::bytes`]. For a [`NodeKind::Object`] node the
/// span covers `{` through `}` and the children are its [`NodeKind::Member`] nodes in source
/// order. For a [`NodeKind::Array`] node the span covers `[` through `]` and the children are the
/// element nodes. A [`NodeKind::Member`] node's span runs from the opening quote of the key to
/// the end of its value; `key` is the key's byte range (quotes included), `name` its decoded
/// string, and `children` is exactly the value node. A scalar has no children. Enough to splice
/// one value's byte range (this is the whole of what `set`/`+=`/`-=` need) and to compare
/// untouched structure node by node (W3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    /// The node's kind.
    pub kind: NodeKind,
    /// The node's full byte range.
    pub span: ByteRange,
    /// For a member: the key's byte range, quotes included.
    pub key: Option<ByteRange>,
    /// For a member: the decoded key string.
    pub name: Option<String>,
    /// Object: members; array: elements; member: the value; scalar: empty.
    pub children: Vec<Node>,
}

impl Node {
    /// A leaf node without key or children.
    pub fn new(kind: NodeKind, span: ByteRange) -> Self {
        Self {
            kind,
            span,
            key: None,
            name: None,
            children: Vec::new(),
        }
    }

    /// The value node of a member, if this node is a member.
    pub fn member_value(&self) -> Option<&Node> {
        if self.kind == NodeKind::Member {
            self.children.first()
        } else {
            None
        }
    }
}

/// The CST-lite of a document: a tree of [`Node`]s rooted at the document's one value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cst {
    /// The root value node.
    pub root: Node,
}

/// An indexed value view (fish): the value map is held as an insertion-ordered `HashMap` so a
/// document with thousands of variables parses in linear time; `DataValue::Map` (a Vec in
/// `codex-proto`, linear `insert`) is only materialised if `Document::value()` is called.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct IndexedMap {
    pub(crate) map: HashMap<String, DataValue>,
    pub(crate) order: Vec<String>,
}

impl IndexedMap {
    /// Materialise the ordered `DataValue::Map`.
    fn to_value(&self) -> DataValue {
        let mut out = Map::with_capacity(self.order.len());
        for name in &self.order {
            if let Some(value) = self.map.get(name) {
                out.insert(name.clone(), value.clone());
            }
        }
        DataValue::Map(out)
    }
}

/// A parsed document: the original bytes, the [`DataValue`] view and the CST-lite.
///
/// `bytes()` is exactly what was parsed (including a leading BOM); `text()` is the UTF-8 view
/// after the BOM. All byte ranges in the CST are absolute offsets into `bytes()`.
#[derive(Debug, Clone)]
pub struct Document {
    /// The file this document was parsed from; empty when parsed from bytes with no path.
    pub file: PathBuf,
    bytes: Vec<u8>,
    bom_len: usize,
    /// The value view; built eagerly by json/toml, lazily (from `index`) for fish.
    value: OnceLock<DataValue>,
    /// Present for fish documents: single-key selectors resolve against the hash map.
    index: Option<IndexedMap>,
    /// Present for fish documents: the statement analysis of the parsed bytes, reused by plan,
    /// validate and anchor resolution instead of re-running tree-sitter on the same text.
    fish_analysis: Option<Arc<crate::fish::Analysis>>,
    cst: Cst,
}

impl PartialEq for Document {
    fn eq(&self, other: &Self) -> bool {
        self.file == other.file
            && self.bytes == other.bytes
            && self.bom_len == other.bom_len
            && self.value() == other.value()
            && self.cst == other.cst
    }
}

impl Document {
    /// Assemble a document. `bom_len` is 3 when a UTF-8 BOM was stripped before parsing.
    pub(crate) fn new(
        file: PathBuf,
        bytes: Vec<u8>,
        bom_len: usize,
        value: DataValue,
        cst: Cst,
    ) -> Self {
        let cell = OnceLock::new();
        let _ = cell.set(value);
        Self {
            file,
            bytes,
            bom_len,
            value: cell,
            index: None,
            fish_analysis: None,
            cst,
        }
    }

    /// Assemble a fish document whose top-level values live in a `HashMap` (the CST-lite is the
    /// same). `value()` materialises the ordered `DataValue::Map` on demand; the statement
    /// analysis from `parse` is kept for plan/validate/anchor resolution.
    pub(crate) fn indexed(
        file: PathBuf,
        bytes: Vec<u8>,
        bom_len: usize,
        index: IndexedMap,
        fish_analysis: Arc<crate::fish::Analysis>,
        cst: Cst,
    ) -> Self {
        Self {
            file,
            bytes,
            bom_len,
            value: OnceLock::new(),
            index: Some(index),
            fish_analysis: Some(fish_analysis),
            cst,
        }
    }

    /// The fish statement analysis computed by `parse`, when this is a fish document.
    pub(crate) fn fish_analysis(&self) -> Option<&Arc<crate::fish::Analysis>> {
        self.fish_analysis.as_ref()
    }

    /// The exact bytes of the file (a leading BOM is included).
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// The UTF-8 text after any byte-order mark.
    pub fn text(&self) -> &str {
        std::str::from_utf8(self.bytes.get(self.bom_len..).unwrap_or(&[])).unwrap_or("")
    }

    /// Does the file start with a UTF-8 byte-order mark?
    pub fn has_bom(&self) -> bool {
        self.bom_len == 3
    }

    /// The `DataValue` view of the document.
    pub fn value(&self) -> &DataValue {
        self.value.get_or_init(|| match &self.index {
            Some(index) => index.to_value(),
            None => DataValue::Map(Map::new()),
        })
    }

    /// The CST-lite.
    pub fn cst(&self) -> &Cst {
        &self.cst
    }

    /// The root CST node.
    pub fn root(&self) -> &Node {
        &self.cst.root
    }

    /// Attach the file path the document was read from (carried into [`crate::Patch::file`]).
    pub fn with_file(mut self, path: impl Into<PathBuf>) -> Self {
        self.file = path.into();
        self
    }

    /// The value at a canonical selector (as held by a [`crate::Anchor`]).
    pub fn value_at_selector(&self, selector: &str) -> Result<&DataValue> {
        let steps = crate::anchor::parse_selector(selector)?;
        self.value_at_steps(&steps)
    }

    /// The value at canonical selector steps.
    pub fn value_at_steps(&self, steps: &[SelectorStep]) -> Result<&DataValue> {
        // Fish documents hold their top-level values in a hash map (`index`); the first step is
        // always a single key, so the ordered `DataValue::Map` need never be materialised.
        if let Some(index) = &self.index
            && let Some(SelectorStep::Key(key)) = steps.first()
        {
            return match index.map.get(key) {
                Some(value) => Self::walk(value, &steps[1..], 1),
                None => Err(error(
                    ErrorCode::AnchorGone,
                    format!("the key `{key}` is gone at step 1"),
                )),
            };
        }
        Self::walk(self.value(), steps, 0)
    }

    /// Walk `steps` from `current`; `offset` is the number of steps already consumed.
    fn walk<'a>(
        mut current: &'a DataValue,
        steps: &[SelectorStep],
        offset: usize,
    ) -> Result<&'a DataValue> {
        for (index, step) in steps.iter().enumerate() {
            let index = index + offset;
            match step {
                SelectorStep::Key(key) => match current {
                    DataValue::Map(map) => match map.get(key) {
                        Some(value) => current = value,
                        None => {
                            return Err(error(
                                ErrorCode::AnchorGone,
                                format!("the key `{key}` is gone at step {}", index + 1),
                            ));
                        }
                    },
                    other => {
                        return Err(error(
                            ErrorCode::AnchorGone,
                            format!(
                                "step {} expects an object but the value is {}",
                                index + 1,
                                other.type_name()
                            ),
                        ));
                    }
                },
                SelectorStep::Index(i) => match current {
                    DataValue::List(items) => match items.get(*i) {
                        Some(value) => current = value,
                        None => {
                            return Err(error(
                                ErrorCode::AnchorGone,
                                format!(
                                    "the index [{i}] is gone (the list has {} elements)",
                                    items.len()
                                ),
                            ));
                        }
                    },
                    other => {
                        return Err(error(
                            ErrorCode::AnchorGone,
                            format!(
                                "step {} expects a list but the value is {}",
                                index + 1,
                                other.type_name()
                            ),
                        ));
                    }
                },
            }
        }
        Ok(current)
    }
}

/// Convenience: an `E_NOT_FOUND` error with candidates.
pub(crate) fn not_found(path: &str, candidates: Vec<String>) -> crate::Error {
    let mut payload = ErrorPayload::new(
        ErrorCode::NotFound,
        format!("no such cell `{path}` in this document"),
    );
    if !candidates.is_empty() {
        payload = payload.with_candidates(candidates);
    }
    crate::coded_payload(payload)
}

/// Convenience: an `E_ANCHOR_GONE` error.
pub(crate) fn anchor_gone(message: impl Into<String>) -> crate::Error {
    error(ErrorCode::AnchorGone, message)
}

/// Convenience: an `E_VALIDATION` error.
pub(crate) fn validation(message: impl Into<String>) -> crate::Error {
    error(ErrorCode::Validation, message)
}
