//! `codex get <cell>[@facet,…] [--json [--pretty]]` (M0-DoR D4; §7.2, §7.4, §17.3; R10).

use std::collections::BTreeMap;

use codex_graph::Graph;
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
    let request = parse_facet_request(arg)?;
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
        Ok(json_object(graph, &cell, &wanted, &facets, pretty))
    } else {
        Ok(text_output(&cell, &wanted, &facets))
    }
}

/// The `--json` object: sorted keys `cell · epoch · facets · kind · type · value`.
fn json_object(
    graph: &Graph,
    cell: &Cell,
    wanted: &[Facet],
    facets: &FacetMap,
    pretty: bool,
) -> String {
    // `BTreeMap`, not `serde_json::Map`: the workspace enables `preserve_order` for §7.1's value
    // map, so a JSON object keeps insertion order — the sorted insert order is the sort.
    let mut facets_object: BTreeMap<String, Value> = BTreeMap::new();
    let mut null_reason: Option<String> = None;
    for facet in wanted {
        match facets.get(*facet) {
            Some(FacetEntry::Value(value)) => {
                facets_object.insert(facet.name().to_string(), value_json(value));
            }
            Some(FacetEntry::Null(reason)) => {
                facets_object.insert(facet.name().to_string(), Value::Null);
                if null_reason.is_none() {
                    null_reason = Some(reason.why.clone());
                }
            }
            None => {
                facets_object.insert(facet.name().to_string(), Value::Null);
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
