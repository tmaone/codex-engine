//! Text and JSON rendering shared by the local reads (`get`, `tree`) and every other surface
//! (2-R101 §3.6: one presentation layer, the surfaces do not re-implement it).
//!
//! Moved out of `codex-cli`'s `render.rs` in ORD-196 (T200) so the workspace front and the CLI
//! print the same values the same way.

use codex_proto::{CodexError, DataValue, FacetEntry};

/// A `DataValue` in the proto JSON form (§7.1 wire form: a path is `{"$path": …}`).
pub fn value_json(value: &DataValue) -> serde_json::Value {
    serde_json::to_value(value).unwrap_or(serde_json::Value::Null)
}

/// A `DataValue` as text: scalars as written, a list one item per line, anything else in its
/// JSON form.
pub fn render_value(value: &DataValue) -> String {
    match value {
        DataValue::Null => "null".to_string(),
        DataValue::Bool(flag) => flag.to_string(),
        DataValue::Int(number) => number.to_string(),
        DataValue::Str(text) => text.clone(),
        DataValue::Path(path) => path.display().to_string(),
        DataValue::List(items) => items
            .iter()
            .map(render_value)
            .collect::<Vec<String>>()
            .join("\n"),
        other => other.to_string(),
    }
}

/// A facet entry as one text line: the value, or `null (reason)` for a null facet (R10).
pub fn render_facet(entry: Option<&FacetEntry>) -> String {
    match entry {
        Some(FacetEntry::Value(value)) => render_value(value),
        Some(FacetEntry::Null(reason)) => format!("null ({})", reason.why),
        None => "null (not computed)".to_string(),
    }
}

/// One JSON value, compact or pretty, with a trailing newline.
pub fn finish(value: &serde_json::Value, pretty: bool) -> String {
    let mut text = if pretty {
        serde_json::to_string_pretty(value)
    } else {
        serde_json::to_string(value)
    }
    .unwrap_or_else(|_| "null".to_string());
    text.push('\n');
    text
}

/// A typed error as stderr text (§17.3): `CODE: message`, then optional detail lines.
pub fn render_error(error: &CodexError) -> String {
    let payload = error.to_payload();
    let mut out = format!("{}: {}\n", payload.code, payload.message);
    if let Some(span) = &payload.span {
        out.push_str(&format!("  at {}:{}\n", span.line, span.col));
    }
    if let Some(hint) = &payload.hint {
        out.push_str(&format!("  hint: {hint}\n"));
    }
    if !payload.candidates.is_empty() {
        out.push_str(&format!(
            "  candidates: {}\n",
            payload.candidates.join(", ")
        ));
    }
    if let Some(path) = &payload.path
        && !payload.message.contains(path.as_str())
    {
        out.push_str(&format!("  path: {path}\n"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use codex_proto::NullReason;

    #[test]
    fn values_render_as_text() {
        assert_eq!(render_value(&DataValue::Str("hi".into())), "hi");
        assert_eq!(
            render_value(&DataValue::Path("/bin".into())),
            "/bin".to_string()
        );
        assert_eq!(render_value(&DataValue::Int(-3)), "-3");
        assert_eq!(render_value(&DataValue::Null), "null");
        assert_eq!(
            render_value(&DataValue::List(vec![
                DataValue::Path("/bin".into()),
                DataValue::Path("/usr/bin".into()),
            ])),
            "/bin\n/usr/bin"
        );
    }

    #[test]
    fn facet_entries_render_values_and_null_reasons() {
        assert_eq!(
            render_facet(Some(&FacetEntry::Value(DataValue::Int(5)))),
            "5"
        );
        assert_eq!(
            render_facet(Some(&FacetEntry::Null(NullReason::not_computed("x")))),
            "null (not computed: x)"
        );
        assert_eq!(render_facet(None), "null (not computed)");
    }

    #[test]
    fn errors_render_code_first_with_detail_lines() {
        let err = CodexError::NotFound {
            path: "env.NOPE".into(),
            candidates: vec!["env.PATH".into(), "env.PWD".into()],
        };
        assert_eq!(
            render_error(&err),
            "E_NOT_FOUND: no such cell `env.NOPE`\n  candidates: env.PATH, env.PWD\n"
        );
        let parse = CodexError::Parse(codex_proto::ParseError::new(
            "expected a segment after `.`",
            codex_proto::Span::new(4, 4, 1, 5),
        ));
        assert_eq!(
            render_error(&parse),
            "E_PARSE: expected a segment after `.`\n  at 1:5\n"
        );
        let no_facet = CodexError::NoFacet {
            facet: "colour".into(),
            path: Some("env.PATH".into()),
            hint: Some("@desc".into()),
        };
        assert_eq!(
            render_error(&no_facet),
            "E_NO_FACET: no facet `@colour`\n  hint: @desc\n  path: env.PATH\n"
        );
    }
}
