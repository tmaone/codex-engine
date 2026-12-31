//! The Nix reader (`id = "nix"`; SR-13; §7.3 reader tier): `.nix` sources parsed with
//! `tree-sitter-nix` 0.3.0 (ABI 15) into a [`Document`] (value view + CST-lite) and a small
//! structure ([`NixStructure`]) for the parse step of §13.8.
//!
//! **Read-only tier.** [`NixAdapter::capabilities`] has `writable: false`: [`Adapter::plan`] and
//! [`Adapter::validate`] refuse with `E_UNSUPPORTED` (the store is immutable, V33; SR-13: never
//! write a `.nix` file or `/nix/store`). The writable adapter registry (`codex-write`) does not
//! register `.nix`; this reader feeds the `config."<file>.nix"` view, `@source`, cards, M2
//! chunking and the §13.8 option parse step.
//!
//! **Parse policy (T103 rule, measured in the tests).** tree-sitter-nix is error-tolerant: a file
//! with ERROR/MISSING nodes still yields the attribute set of its well-formed bindings and
//! [`NixStructure::has_error`] records the errors. `parse` fails only with `E_ENCODING` (not
//! UTF-8) or `E_TOO_LARGE` over [`NIX_PARSE_CAP`]: a tolerant-outer reader — the `config.` view
//! keeps the readable keys of a broken file instead of refusing the whole file.

use codex_proto::{DataValue, ErrorCode, Map, Span};
use tree_sitter::{Node as TsNode, Parser, Tree};

use crate::caps::{Caps, Confidence};
use crate::document::{Cst, Document, Node, NodeKind};
use crate::patch::{ByteRange, Patch};
use crate::{Adapter, Op, Result, coded, error_at};

/// The parse cap for `.nix` sources (4 MB, the same as the other adapters).
pub const NIX_PARSE_CAP: usize = 4 * 1024 * 1024;

/// A read-only structural reader for `.nix` files.
#[derive(Debug, Clone, Copy, Default)]
pub struct NixAdapter;

impl NixAdapter {
    /// A new reader (stateless).
    pub fn new() -> Self {
        Self
    }
}

/// The typed refusal of every write into a nix source (V33; SR-13 ruling 3).
pub fn read_only_refusal() -> codex_proto::CodexError {
    coded(
        ErrorCode::Unsupported,
        "Nix expressions are a read-only format in codex (SR-13, §7.3): no `.nix` file and nothing \
         in `/nix/store` is written — route changes through nix tooling (home-manager, \
         darwin-rebuild, nixos-rebuild, nix)",
    )
}

impl Adapter for NixAdapter {
    fn id(&self) -> &str {
        "nix"
    }

    fn sniff(&self, bytes: &[u8], hint: Option<&str>) -> Confidence {
        if hint == Some(".nix") {
            // the extension names the format; nix has no byte signature
            return if bytes.is_empty() {
                Confidence::Weak
            } else {
                Confidence::Strong
            };
        }
        Confidence::No
    }

    fn parse(&self, bytes: &[u8]) -> Result<Document> {
        let text = std::str::from_utf8(bytes).map_err(|error| {
            error_at(
                ErrorCode::Encoding,
                format!("the file is not UTF-8: {error}"),
                Span::zero(),
            )
        })?;
        if bytes.len() > NIX_PARSE_CAP {
            return Err(coded(
                ErrorCode::TooLarge,
                format!(
                    "the file is {} bytes; the nix parse cap is {NIX_PARSE_CAP}",
                    bytes.len()
                ),
            ));
        }
        let (bom_len, body) = match text.strip_prefix('\u{feff}') {
            Some(rest) => (3usize, rest),
            None => (0usize, text),
        };
        let tree = parse_tree(body)?;
        let root = tree.root_node();
        let (value, root_node) = match find_module_attrset(root) {
            Some(attrset) => build_attrset(&attrset, bytes),
            None => (
                DataValue::Str(root_text(root, bytes)),
                Node::new(NodeKind::String, range_of(&root)),
            ),
        };
        Ok(Document::new(
            std::path::PathBuf::new(),
            bytes.to_vec(),
            bom_len,
            value,
            Cst { root: root_node },
        ))
    }

    fn plan(
        &self,
        _doc: &Document,
        _target: &codex_proto::CellPath,
        _op: Op,
        _value: &DataValue,
    ) -> Result<Patch> {
        Err(read_only_refusal())
    }

    fn validate(&self, _old: &[u8], _new: &[u8], _patch: &Patch) -> Result<()> {
        Err(read_only_refusal())
    }

    fn capabilities(&self) -> Caps {
        Caps {
            writable: false,
            comment_preserving: false,
            block_granular: false,
            needs_cst: true,
        }
    }
}

fn parse_tree(text: &str) -> Result<Tree> {
    let mut parser = Parser::new();
    let language: tree_sitter::Language = tree_sitter_nix::LANGUAGE.into();
    parser.set_language(&language).map_err(|error| {
        coded(
            ErrorCode::Unavailable,
            format!("the nix grammar could not be loaded: {error}"),
        )
    })?;
    parser
        .parse(text, None)
        .ok_or_else(|| coded(ErrorCode::Unavailable, "the nix parser produced no tree"))
}

fn range_of(node: &TsNode<'_>) -> ByteRange {
    ByteRange {
        start: node.start_byte(),
        end: node.end_byte(),
    }
}

fn node_text(node: &TsNode<'_>, bytes: &[u8]) -> String {
    node.utf8_text(bytes).unwrap_or("").to_string()
}

fn root_text(root: TsNode<'_>, bytes: &[u8]) -> String {
    node_text(&root, bytes).trim().to_string()
}

// ───────────────────────────── the value view + CST-lite ─────────────────────────────

struct Built {
    value: DataValue,
    node: Node,
}

/// The module's attribute set: descend through `let … in`, `{ … }:`, `with`/`assert`,
/// parentheses.
fn find_module_attrset(root: TsNode<'_>) -> Option<TsNode<'_>> {
    let mut current = root.named_child(0)?;
    for _ in 0..32 {
        match current.kind() {
            "attrset_expression" | "rec_attrset_expression" => return Some(current),
            "let_expression" | "function_expression" | "with_expression" | "assert_expression" => {
                let last_index = u32::try_from(current.named_child_count().checked_sub(1)?).ok()?;
                current = current
                    .child_by_field_name("body")
                    .or_else(|| current.named_child(last_index))?;
            }
            "parenthesized_expression" => current = current.named_child(0)?,
            _ => return None,
        }
    }
    None
}

/// The `binding` nodes of an attribute set: the tree-sitter-nix grammar wraps them in a
/// `binding_set` node (`{` binding_set `}`).
fn bindings_of<'a>(attrset: &TsNode<'a>) -> Vec<TsNode<'a>> {
    let mut out = Vec::new();
    let mut cursor = attrset.walk();
    for child in attrset.named_children(&mut cursor) {
        match child.kind() {
            "binding" => out.push(child),
            "binding_set" => {
                let mut inner = child.walk();
                for binding in child.named_children(&mut inner) {
                    if binding.kind() == "binding" {
                        out.push(binding);
                    }
                }
            }
            _ => {}
        }
    }
    out
}

fn build_attrset(attrset: &TsNode<'_>, bytes: &[u8]) -> (DataValue, Node) {
    let mut map = Map::new();
    let mut object = Node::new(NodeKind::Object, range_of(attrset));
    for child in bindings_of(attrset) {
        let Some(path_node) = child.child_by_field_name("attrpath") else {
            continue;
        };
        let Some(expr) = child.child_by_field_name("expression") else {
            continue;
        };
        let parts = attrpath_parts(&path_node, bytes);
        if parts.is_empty() {
            continue;
        }
        let built = build_expr(&expr, bytes);
        insert_value(&mut map, &parts, built.value);
        insert_member(&mut object, &parts, built.node, range_of(&child));
    }
    (DataValue::Map(map), object)
}

fn insert_value(map: &mut Map, parts: &[String], value: DataValue) {
    if parts.len() == 1 {
        map.insert(parts[0].clone(), value);
        return;
    }
    let mut child = match map.get(&parts[0]) {
        Some(DataValue::Map(existing)) => existing.clone(),
        _ => Map::new(),
    };
    insert_value(&mut child, &parts[1..], value);
    map.insert(parts[0].clone(), DataValue::Map(child));
}

fn member(name: &str, span: ByteRange, value: Node) -> Node {
    Node {
        kind: NodeKind::Member,
        span,
        key: Some(span),
        name: Some(name.to_string()),
        children: vec![value],
    }
}

fn insert_member(object: &mut Node, parts: &[String], value_node: Node, binding: ByteRange) {
    let existing = object.children.iter().position(|child| {
        child.kind == NodeKind::Member && child.name.as_deref() == Some(&parts[0])
    });
    if parts.len() == 1 {
        let node = member(&parts[0], binding, value_node);
        match existing {
            Some(index) => object.children[index] = node,
            None => object.children.push(node),
        }
        return;
    }
    match existing {
        Some(index) => {
            object.children[index].span = binding;
            let inner = &mut object.children[index].children[0];
            if inner.kind != NodeKind::Object {
                *inner = Node::new(NodeKind::Object, binding);
            }
            insert_member(inner, &parts[1..], value_node, binding);
        }
        None => {
            let mut inner = Node::new(NodeKind::Object, binding);
            insert_member(&mut inner, &parts[1..], value_node, binding);
            object.children.push(member(&parts[0], binding, inner));
        }
    }
}

fn leaf(kind: NodeKind, span: ByteRange) -> Node {
    Node::new(kind, span)
}

fn build_expr(node: &TsNode<'_>, bytes: &[u8]) -> Built {
    let span = range_of(node);
    match node.kind() {
        "attrset_expression" | "rec_attrset_expression" => {
            let (value, cst) = build_attrset(node, bytes);
            Built { value, node: cst }
        }
        "list_expression" => {
            let mut items = Vec::new();
            let mut array = Node::new(NodeKind::Array, span);
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                let built = build_expr(&child, bytes);
                items.push(built.value);
                array.children.push(built.node);
            }
            Built {
                value: DataValue::List(items),
                node: array,
            }
        }
        "string_expression" | "indented_string_expression" => Built {
            value: DataValue::Str(string_value(node, bytes)),
            node: leaf(NodeKind::String, span),
        },
        "integer_expression" => {
            let text = node_text(node, bytes);
            let value = text
                .trim()
                .parse::<i64>()
                .map_or_else(|_| DataValue::Str(text.clone()), DataValue::Int);
            Built {
                value,
                node: leaf(NodeKind::Number, span),
            }
        }
        "float_expression" => {
            let text = node_text(node, bytes);
            let value = text
                .trim()
                .parse::<f64>()
                .map_or_else(|_| DataValue::Str(text.clone()), DataValue::Float);
            Built {
                value,
                node: leaf(NodeKind::Number, span),
            }
        }
        "variable_expression" => match node_text(node, bytes).as_str() {
            "true" => Built {
                value: DataValue::Bool(true),
                node: leaf(NodeKind::Bool, span),
            },
            "false" => Built {
                value: DataValue::Bool(false),
                node: leaf(NodeKind::Bool, span),
            },
            "null" => Built {
                value: DataValue::Null,
                node: leaf(NodeKind::Null, span),
            },
            other => Built {
                value: DataValue::Str(other.to_string()),
                node: leaf(NodeKind::String, span),
            },
        },
        "parenthesized_expression" => match node.named_child(0) {
            Some(inner) => build_expr(&inner, bytes),
            None => Built {
                value: DataValue::Null,
                node: leaf(NodeKind::Null, span),
            },
        },
        _ => Built {
            value: DataValue::Str(node_text(node, bytes).trim().to_string()),
            node: leaf(NodeKind::String, span),
        },
    }
}

fn attrpath_parts(node: &TsNode<'_>, bytes: &[u8]) -> Vec<String> {
    let mut parts = Vec::new();
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        match child.kind() {
            "identifier" => parts.push(node_text(&child, bytes)),
            "string_expression" => parts.push(decode_string(&child, bytes)),
            _ => {}
        }
    }
    parts
}

fn has_interpolation(node: &TsNode<'_>, bytes: &[u8]) -> bool {
    let mut cursor = node.walk();
    node.named_children(&mut cursor).any(|child| {
        matches!(
            child.kind(),
            "interpolation" | "string_expression" | "dollar_escape"
        ) && !node_text(&child, bytes).is_empty()
    })
}

fn decode_string(node: &TsNode<'_>, bytes: &[u8]) -> String {
    if has_interpolation(node, bytes) {
        return node_text(node, bytes).trim().trim_matches('"').to_string();
    }
    let mut out = String::new();
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        match child.kind() {
            "string_fragment" => out.push_str(&node_text(&child, bytes)),
            "escape_sequence" => out.push_str(&unescape(&node_text(&child, bytes))),
            _ => {}
        }
    }
    out
}

fn unescape(seq: &str) -> String {
    match seq {
        "\\n" => "\n".to_string(),
        "\\t" => "\t".to_string(),
        "\\r" => "\r".to_string(),
        "\\\"" => "\"".to_string(),
        "\\\\" => "\\".to_string(),
        "\\$" => "$".to_string(),
        other => other.to_string(),
    }
}

fn string_value(node: &TsNode<'_>, bytes: &[u8]) -> String {
    if node.kind() == "indented_string_expression" {
        let raw = node_text(node, bytes);
        let trimmed = raw.trim();
        let trimmed = trimmed.strip_prefix("''").unwrap_or(trimmed);
        let trimmed = trimmed.strip_suffix("''").unwrap_or(trimmed);
        return trimmed.to_string();
    }
    decode_string(node, bytes)
}

// ───────────────────────────── the §13.8 structure ─────────────────────────────

/// One option declared by a module: `options.<path> = mkOption { … }` (or `lib.mkOption`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NixOption {
    /// The option path relative to the module root (e.g. `programs.git.userName`).
    pub path: String,
    /// The declared type, normalised from `types.<name>` (`string`, `bool`, `int`, …) or the
    /// source text.
    pub option_type: String,
    /// The declared default as source text.
    pub default: Option<String>,
    /// The declared example as source text.
    pub example: Option<String>,
    /// The description (a string literal when simple).
    pub description: Option<String>,
    /// The byte range of the `mkOption` expression.
    pub span: ByteRange,
}

/// The structure of one `.nix` file needed by the §13.8 parse step and by cards.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NixStructure {
    /// The option declarations of the file.
    pub options: Vec<NixOption>,
    /// The `imports = [ … ]` paths (as written).
    pub imports: Vec<String>,
    /// Number of attribute bindings seen.
    pub bindings: usize,
    /// Number of `mkIf` applications.
    pub mk_if: usize,
    /// Number of `mkMerge` applications.
    pub mk_merge: usize,
    /// Number of `let … in` expressions.
    pub let_ins: usize,
    /// Number of string literals.
    pub strings: usize,
    /// Whether the tree carried ERROR or MISSING nodes.
    pub has_error: bool,
    /// How many tree positions reported an error.
    pub error_count: usize,
}

impl NixStructure {
    /// The module's family hint from the options it declares: `nixos` (services./system.),
    /// `home-manager` (home./programs.), both, or `generic`.
    pub fn family_hint(&self) -> &'static str {
        let mut nixos = false;
        let mut home = false;
        for option in &self.options {
            if option.path.starts_with("home.") || option.path.starts_with("programs.") {
                home = true;
            }
            if option.path.starts_with("services.") || option.path.starts_with("system.") {
                nixos = true;
            }
        }
        match (nixos, home) {
            (true, false) => "nixos",
            (false, true) => "home-manager",
            (true, true) => "nixos+home-manager",
            (false, false) => "generic",
        }
    }
}

/// Analyze `.nix` bytes into a [`NixStructure`]: option declarations, imports,
/// mkIf/mkMerge/let-in/string counts and the error state. Non-UTF-8 is the same typed error as
/// `parse`.
pub fn analyze(bytes: &[u8]) -> Result<NixStructure> {
    let text = std::str::from_utf8(bytes).map_err(|error| {
        error_at(
            ErrorCode::Encoding,
            format!("the file is not UTF-8: {error}"),
            Span::zero(),
        )
    })?;
    let tree = parse_tree(text)?;
    let root = tree.root_node();
    let mut structure = NixStructure {
        has_error: root.has_error(),
        ..NixStructure::default()
    };
    count_errors(root, &mut structure.error_count);
    walk_structure(root, bytes, &mut structure, None);
    Ok(structure)
}

fn count_errors(node: TsNode<'_>, count: &mut usize) {
    if node.is_error() || node.is_missing() {
        *count += 1;
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if child.has_error() {
            count_errors(child, count);
        }
    }
}

fn walk_structure(
    node: TsNode<'_>,
    bytes: &[u8],
    out: &mut NixStructure,
    options_prefix: Option<&[String]>,
) {
    match node.kind() {
        "binding" => {
            out.bindings += 1;
            let parts = node
                .child_by_field_name("attrpath")
                .map(|path| attrpath_parts(&path, bytes))
                .unwrap_or_default();
            let Some(expr) = node.child_by_field_name("expression") else {
                return;
            };
            if let Some(prefix) = options_prefix {
                if parts.is_empty() {
                    return;
                }
                let mut full = prefix.to_vec();
                full.extend(parts.clone());
                if is_mk_option(&expr, bytes) {
                    if let Some(option) = read_option(&full, &expr, bytes) {
                        out.options.push(option);
                    }
                    return;
                }
                if matches!(expr.kind(), "attrset_expression" | "rec_attrset_expression") {
                    walk_structure(expr, bytes, out, Some(&full));
                }
                return;
            }
            if parts.first().map(String::as_str) == Some("options") {
                let rest = parts[1..].to_vec();
                if is_mk_option(&expr, bytes) {
                    if let Some(option) = read_option(&rest, &expr, bytes) {
                        out.options.push(option);
                    }
                } else if matches!(expr.kind(), "attrset_expression" | "rec_attrset_expression") {
                    walk_structure(expr, bytes, out, Some(&rest));
                }
                return;
            }
            if parts.as_slice() == ["imports"] && expr.kind() == "list_expression" {
                let mut cursor = expr.walk();
                for child in expr.named_children(&mut cursor) {
                    let text = node_text(&child, bytes);
                    let trimmed = text.trim().to_string();
                    if !trimmed.is_empty() {
                        out.imports.push(trimmed);
                    }
                }
                return;
            }
            walk_structure(expr, bytes, out, None);
        }
        "let_expression" => {
            out.let_ins += 1;
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                walk_structure(child, bytes, out, options_prefix);
            }
        }
        "string_expression" | "indented_string_expression" => {
            out.strings += 1;
            // interpolation bodies may carry bindings of their own; keep walking nested nodes
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                if child.kind() == "interpolation" {
                    walk_structure(child, bytes, out, options_prefix);
                }
            }
        }
        "apply_expression" => {
            let name = node
                .named_child(0)
                .map(|function| node_text(&function, bytes))
                .unwrap_or_default();
            let last = name.rsplit('.').next().unwrap_or("").trim().to_string();
            if last == "mkIf" {
                out.mk_if += 1;
            } else if last == "mkMerge" {
                out.mk_merge += 1;
            }
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                if !matches!(child.kind(), "variable_expression" | "select_expression") {
                    walk_structure(child, bytes, out, options_prefix);
                }
            }
        }
        _ => {
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                walk_structure(child, bytes, out, options_prefix);
            }
        }
    }
}

fn is_mk_option(expr: &TsNode<'_>, bytes: &[u8]) -> bool {
    if expr.kind() != "apply_expression" {
        return false;
    }
    let Some(function) = expr.named_child(0) else {
        return false;
    };
    let name = node_text(&function, bytes);
    let last = name.rsplit('.').next().unwrap_or("").trim();
    let Some(argument) = expr.named_child(1) else {
        return false;
    };
    last == "mkOption"
        && matches!(
            argument.kind(),
            "attrset_expression" | "rec_attrset_expression"
        )
}

fn read_option(path: &[String], expr: &TsNode<'_>, bytes: &[u8]) -> Option<NixOption> {
    let attrset = expr.named_child(1)?;
    let mut option_type = String::new();
    let mut default = None;
    let mut example = None;
    let mut description = None;
    for child in bindings_of(&attrset) {
        let Some(parts_node) = child.child_by_field_name("attrpath") else {
            continue;
        };
        let key = attrpath_parts(&parts_node, bytes).join(".");
        let Some(value) = child.child_by_field_name("expression") else {
            continue;
        };
        match key.as_str() {
            "type" => option_type = normalise_type(&node_text(&value, bytes)),
            "default" => default = Some(node_text(&value, bytes).trim().to_string()),
            "example" => example = Some(node_text(&value, bytes).trim().to_string()),
            "description" => description = Some(string_value(&value, bytes)),
            _ => {}
        }
    }
    Some(NixOption {
        path: path.join("."),
        option_type,
        default,
        example,
        description,
        span: range_of(expr),
    })
}

/// Normalise an option type expression to the option-JSON vocabulary (`types.str` → `string`,
/// `types.int` → `int`, `types.bool` → `bool`, `types.path` → `path`, `types.port` → `port`,
/// `types.package` → `package`; anything else drops the `types.` prefix and keeps its text).
fn normalise_type(source: &str) -> String {
    let text = source.trim();
    let text = text.strip_prefix("lib.").unwrap_or(text).trim();
    match text {
        "types.str" | "types.nonEmptyStr" | "types.singleLineStr" => "string".to_string(),
        "types.int" | "types.signedInt" | "types.unsignedInt" => "int".to_string(),
        "types.bool" => "bool".to_string(),
        "types.path" => "path".to_string(),
        "types.port" => "port".to_string(),
        "types.package" => "package".to_string(),
        "types.anything" => "anything".to_string(),
        other => other.strip_prefix("types.").unwrap_or(other).to_string(),
    }
}
