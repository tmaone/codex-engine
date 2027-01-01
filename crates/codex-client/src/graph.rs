//! The local graph reader — the M0 read path (`get`, `tree`) over `codex-graph`, with no engine
//! and no socket (2-R101 §3.2, §3.6).
//!
//! This is the one read implementation every surface uses: the CLI mounts its registries on
//! [`host`] and passes the graph in, the workspace front reads the same way through
//! [`host`]. Moved out of `codex-cli`'s `get.rs`/`tree.rs` in ORD-196 (T200) so no surface
//! re-implements the read path.

use std::collections::BTreeMap;

use codex_graph::{Graph, resolve_get_argument};
use codex_proto::{
    Cell, CodexError, DataValue, Facet, FacetEntry, FacetMap, ParseError, Span,
    parse_facet_request, parse_path,
};
use serde_json::Value;

use crate::display::{finish, render_facet, render_value, value_json};

/// The most children one listing prints before it is capped (`@truncated`, §7.4).
pub const CHILD_CAP: usize = 256;

/// The base host graph: the domains `codex-graph` provides itself (`env`, `fs`, `bin`, the
/// process facts). A front mounts its extra registries on top of it.
pub fn host() -> Graph {
    Graph::host()
}

/// `srv/<name>` — the control filesystem's spelling of a registry entry (ORD-204) — reads as the
/// cell path `srv.<name>`; every other argument is unchanged.
fn normalize_srv_slash(arg: &str) -> String {
    let Some(rest) = arg.strip_prefix("srv/") else {
        return arg.to_string();
    };
    let (cell, facets) = split_cell_and_facets(rest);
    let mut out = String::from("srv");
    for segment in cell.split('/') {
        out.push('.');
        out.push_str(segment);
    }
    if let Some(facets) = facets {
        out.push_str(facets);
    }
    out
}

/// `get <cell>[@facet,…] [--json [--pretty]]` (M0-DoR D4; §7.2, §7.4, §17.3; R10).
///
/// Returns the text to print on stdout, or the typed error to render on stderr.
pub fn get(graph: &Graph, arg: &str, json: bool, pretty: bool) -> Result<String, CodexError> {
    let arg = &normalize_srv_slash(arg);
    // Resolve the cell part first (§7.10 order: alias -> loc-relative -> unique prefix), then
    // parse the rooted path plus the optional facet list through the normal request parser.
    let (cell_part, facet_part) = split_cell_and_facets(arg);
    let resolved = if cell_part.trim().is_empty() {
        None
    } else {
        Some(resolve_get_argument(graph, cell_part)?)
    };
    let (translated_facets, count_alias) = match facet_part {
        Some(part) => {
            let (translated, alias) = translate_count_facet(part);
            (Some(translated), alias)
        }
        None => (None, false),
    };
    let mut request_arg = resolved
        .as_ref()
        .map(|resolved| resolved.path.to_string())
        .unwrap_or_default();
    if let Some(part) = &translated_facets {
        request_arg.push_str(part);
    }
    let request = parse_facet_request(&request_arg)?;
    let Some(path) = request.path else {
        return Err(CodexError::Parse(ParseError::new(
            "a cell path is required before a facet list (e.g. `env.PATH@type`)",
            Span::zero(),
        )));
    };
    let cell = graph.resolve(&path)?;
    let mut wanted: Vec<Facet> = Vec::new();
    for facet in request.facets {
        if !wanted.contains(&facet) {
            wanted.push(facet);
        }
    }
    let facets = graph.facets(&path, &wanted)?;
    if json {
        Ok(json_object(
            graph,
            &cell,
            &wanted,
            &facets,
            pretty,
            count_alias,
        ))
    } else {
        Ok(text_output(&cell, &wanted, &facets))
    }
}

/// Split the argument at the first top-level `@` (outside a quoted key) into the cell part and
/// the `@facet,…` selector part.
fn split_cell_and_facets(arg: &str) -> (&str, Option<&str>) {
    let mut in_quotes = false;
    let mut escaped = false;
    for (index, ch) in arg.char_indices() {
        if in_quotes {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_quotes = false;
            }
            continue;
        }
        match ch {
            '"' => in_quotes = true,
            '@' => return (&arg[..index], Some(&arg[index..])),
            _ => {}
        }
    }
    (arg, None)
}

/// `@count` is not a member of the closed facet vocabulary; it maps to [`Facet::Children`] (the
/// carrier the `ctx` resolver sets on `ctx.history`) and is printed back under the `count` key.
fn translate_count_facet(part: &str) -> (String, bool) {
    let body = part.strip_prefix('@').unwrap_or(part);
    let mut count_alias = false;
    let tokens: Vec<&str> = body
        .split(',')
        .map(|token| {
            let trimmed = token.trim();
            if trimmed == "count" {
                count_alias = true;
                "children"
            } else {
                trimmed
            }
        })
        .collect();
    (format!("@{}", tokens.join(",")), count_alias)
}

/// The `--json` object: sorted keys `cell · epoch · facets · kind · type · value`.
fn json_object(
    graph: &Graph,
    cell: &Cell,
    wanted: &[Facet],
    facets: &FacetMap,
    pretty: bool,
    count_alias: bool,
) -> String {
    // `BTreeMap`, not `serde_json::Map`: the workspace enables `preserve_order` for §7.1's value
    // map, so a JSON object keeps insertion order — the sorted insert order is the sort.
    let mut facets_object: BTreeMap<String, Value> = BTreeMap::new();
    let mut null_reason: Option<String> = None;
    for facet in wanted {
        let name = if count_alias && *facet == Facet::Children {
            "count".to_string()
        } else {
            facet.name().to_string()
        };
        match facets.get(*facet) {
            Some(FacetEntry::Value(value)) => {
                facets_object.insert(name, value_json(value));
            }
            Some(FacetEntry::Null(reason)) => {
                facets_object.insert(name, Value::Null);
                if null_reason.is_none() {
                    null_reason = Some(reason.why.clone());
                }
            }
            None => {
                facets_object.insert(name, Value::Null);
            }
        }
    }
    if cell.kind.is_none() && null_reason.is_none() {
        // An absent domain (R1) or an optional miss: the reason lives on the `@kind` entry.
        if let Some(FacetEntry::Null(reason)) = facets.get(Facet::Kind) {
            null_reason = Some(reason.why.clone());
        }
    }
    if let Some(why) = null_reason
        && !wanted.contains(&Facet::Desc)
    {
        facets_object.insert("desc".to_string(), Value::String(why));
    }

    let mut object: BTreeMap<String, Value> = BTreeMap::new();
    object.insert("cell".to_string(), Value::String(cell.path.to_string()));
    object.insert("epoch".to_string(), Value::from(graph.epoch().get()));
    object.insert(
        "facets".to_string(),
        Value::Object(facets_object.into_iter().collect()),
    );
    object.insert(
        "kind".to_string(),
        match cell.kind {
            Some(kind) => Value::String(kind.as_str().to_string()),
            None => Value::Null,
        },
    );
    object.insert("type".to_string(), Value::String(cell.type_label()));
    object.insert("value".to_string(), value_json(&cell.value));
    finish(&Value::Object(object.into_iter().collect()), pretty)
}

/// Text mode: the value for `@value`; the value of the single requested facet; or one
/// `@name: value` line per facet when several were asked.
fn text_output(cell: &Cell, wanted: &[Facet], facets: &FacetMap) -> String {
    let mut out = String::new();
    if wanted == [Facet::Value] {
        out.push_str(&render_value(&cell.value));
    } else if wanted.len() == 1 {
        out.push_str(&render_facet(facets.get(wanted[0])));
    } else {
        for (index, facet) in wanted.iter().enumerate() {
            if index > 0 {
                out.push('\n');
            }
            out.push_str(&format!(
                "@{}: {}",
                facet.name(),
                render_facet(facets.get(*facet))
            ));
        }
    }
    out.push('\n');
    out
}

/// One node of the listing tree.
struct Node {
    cell: Cell,
    children: Vec<Node>,
    /// Children existed beyond [`CHILD_CAP`].
    truncated: bool,
    /// Children the resolver reported, before the cap.
    total: usize,
}

/// `tree <cell> [--depth N] [--json [--pretty]]` (M0-DoR D4; §7.2, §7.4, R10).
pub fn tree(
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
