//! `codex get <cell>[@facet,…] [--json [--pretty]]` (M0-DoR D4; §7.2, §7.4, §17.3; R10).

use std::collections::BTreeMap;

use codex_graph::{Graph, resolve_get_argument};
use codex_proto::{
    Cell, CodexError, Facet, FacetEntry, FacetMap, ParseError, Span, parse_facet_request,
};
use serde_json::Value;

use crate::render::{finish, render_facet, render_value, value_json};

/// Run `codex get`. Returns the text to print on stdout, or the typed error to render on stderr.
pub(crate) fn run(
    graph: &Graph,
    arg: &str,
    json: bool,
    pretty: bool,
) -> Result<String, CodexError> {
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
