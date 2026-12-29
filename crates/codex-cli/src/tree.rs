//! `codex tree <cell> [--depth N] [--json [--pretty]]` (M0-DoR D4; §7.2, §7.4, R10).

use std::collections::BTreeMap;

use codex_graph::Graph;
use codex_proto::{Cell, CodexError, DataValue, Facet, parse_path};
use serde_json::Value;

use crate::render::finish;

/// The most children one listing prints before it is capped (`@truncated`, §7.4).
pub(crate) const CHILD_CAP: usize = 256;

/// One node of the listing tree.
struct Node {
    cell: Cell,
    children: Vec<Node>,
    /// Children existed beyond [`CHILD_CAP`].
    truncated: bool,
    /// Children the resolver reported, before the cap.
    total: usize,
}

/// Run `codex tree`.
pub(crate) fn run(
    graph: &Graph,
    arg: &str,
    depth: u32,
    json: bool,
    pretty: bool,
) -> Result<String, CodexError> {
    let path = parse_path(arg)?;
    let root_cell = graph.resolve(&path)?;
    let root = build(graph, root_cell, depth)?;
    if json {
        Ok(finish(&node_json(&root), pretty))
    } else {
        Ok(text_tree(&root))
    }
}

fn build(graph: &Graph, cell: Cell, depth: u32) -> Result<Node, CodexError> {
    let mut node = Node {
        cell,
        children: Vec::new(),
        truncated: false,
        total: 0,
    };
    if depth == 0 {
        return Ok(node);
    }
    let mut children = graph.children(&node.cell.path)?;
    node.total = children.len();
    node.truncated = children.len() > CHILD_CAP;
    children.truncate(CHILD_CAP);
    for child in children {
        node.children.push(build(graph, child, depth - 1)?);
    }
    Ok(node)
}

/// One node as a sorted-key JSON object: `cell · children · epoch · kind · mtime · size ·
/// truncated` (`mtime`/`size` only when the resolver computed them; `truncated` only when
/// the listing was capped).
fn node_json(node: &Node) -> Value {
    // `BTreeMap`: the workspace's `serde_json` has `preserve_order`, so insertion order is the
    // output order — inserting from a sorted map is the sorted-key guarantee.
    let mut object: BTreeMap<String, Value> = BTreeMap::new();
    object.insert(
        "cell".to_string(),
        Value::String(node.cell.path.to_string()),
    );
    object.insert(
        "children".to_string(),
        Value::Array(node.children.iter().map(node_json).collect()),
    );
    object.insert(
        "epoch".to_string(),
        node.cell
            .facet_value(Facet::Epoch)
            .and_then(DataValue::as_i64)
            .map_or(Value::Null, Value::from),
    );
    object.insert(
        "kind".to_string(),
        match node.cell.kind {
            Some(kind) => Value::String(kind.as_str().to_string()),
            None => Value::Null,
        },
    );
    if let Some(mtime) = node
        .cell
        .facet_value(Facet::Mtime)
        .and_then(DataValue::as_i64)
    {
        object.insert("mtime".to_string(), Value::from(mtime));
    }
    if let Some(size) = node
        .cell
        .facet_value(Facet::Size)
        .and_then(DataValue::as_i64)
    {
        object.insert("size".to_string(), Value::from(size));
    }
    if node.truncated {
        object.insert("truncated".to_string(), Value::Bool(true));
    }
    Value::Object(object.into_iter().collect())
}

/// Text mode: one line per node, two spaces of indent per level, `name  kind  size=…  mtime=…`.
fn text_tree(root: &Node) -> String {
    let mut out = String::new();
    let label = root.cell.path.to_string();
    out.push_str(&format_line("", &label, &root.cell));
    out.push('\n');
    render_children(root, 1, &mut out);
    out
}

fn render_children(node: &Node, level: usize, out: &mut String) {
    let parent = node.cell.path.to_string();
    let prefix = format!("{parent}.");
    let indent = "  ".repeat(level);
    for child in &node.children {
        let full = child.cell.path.to_string();
        let name = full.strip_prefix(&prefix).unwrap_or(&full);
        out.push_str(&format_line(&indent, name, &child.cell));
        out.push('\n');
        render_children(child, level + 1, out);
    }
    if node.truncated {
        out.push_str(&format!(
            "{indent}… truncated ({} of {} children)\n",
            node.children.len(),
            node.total
        ));
    }
}

fn format_line(indent: &str, label: &str, cell: &Cell) -> String {
    let mut line = format!("{indent}{label}");
    if let Some(kind) = cell.kind {
        line.push_str("  ");
        line.push_str(kind.as_str());
    }
    if let Some(size) = cell.facet_value(Facet::Size).and_then(DataValue::as_i64) {
        line.push_str(&format!("  size={size}"));
    }
    if let Some(mtime) = cell.facet_value(Facet::Mtime).and_then(DataValue::as_i64) {
        line.push_str(&format!("  mtime={mtime}"));
    }
    line
}
