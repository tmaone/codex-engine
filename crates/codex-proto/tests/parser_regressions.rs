//! Regression cases found by the cargo-fuzz target (ORD-005): each input must parse and its
//! canonical text must re-parse and write the same text again.

use codex_proto::{parse_expr, parse_facet_request, parse_path};

fn check_path(text: &str) -> String {
    let path = parse_path(text).unwrap_or_else(|e| panic!("{text:?} should parse: {e}"));
    let rendered = path.to_string();
    let again = parse_path(&rendered)
        .unwrap_or_else(|e| panic!("canonical {rendered:?} (from {text:?}) must re-parse: {e}"));
    assert_eq!(again.to_string(), rendered, "{text:?}");
    rendered
}

fn check_expr(text: &str) -> String {
    let expr = parse_expr(text).unwrap_or_else(|e| panic!("{text:?} should parse: {e}"));
    let rendered = expr.to_string();
    let again = parse_expr(&rendered)
        .unwrap_or_else(|e| panic!("canonical {rendered:?} (from {text:?}) must re-parse: {e}"));
    assert_eq!(again.to_string(), rendered, "{text:?}");
    rendered
}

#[test]
fn bracket_segment_with_a_call_and_optional_round_trips() {
    // fuzz artifact crash-51c49e1f…: `k.(z.[*](z.[*]?.ɏAs)?.ɏAs)`
    // The dotted branch accepted `z.[*](…)`; the canonical writer prints `z[*](…)`, which the
    // postfix branch did not accept.
    let text = "k.(z.[*](z.[*]?.\u{24f}As)?.\u{24f}As)";
    let rendered = check_path(text);
    assert_eq!(rendered, "k.(z[*](z[*]?.\u{24f}As)?.\u{24f}As)");
    check_expr(text);
    let _ = parse_facet_request(text);
}

#[test]
fn bracket_segment_call_forms_round_trip() {
    assert_eq!(check_path("z[*](x)"), "z[*](x)");
    assert_eq!(check_path("z[0](x)?"), "z[0](x)?");
    assert_eq!(
        check_path("z[1..3](--flag=1, \"v\")"),
        "z[1..3](--flag=1, \"v\")"
    );
    // A dotted bracket segment with a call keeps its call through the canonical form.
    assert_eq!(check_path("z.[*](x)"), "z[*](x)");
    assert_eq!(check_path("z.[0]?"), "z[0]?");
}

#[test]
fn float_literals_must_be_finite_to_round_trip() {
    // fuzz artifact crash-3b321712…: `f64::from_str` parsed the huge exponent to -inf, whose
    // canonical `{f:?}` text is `-inf`, which is not a literal.
    for text in [
        "o.(-6e8888888888888888888888888888888888)",
        "o.([1e999])",
        "o.({k: 1e400})",
    ] {
        assert!(parse_expr(text).is_err(), "{text} must be out of range");
        assert!(parse_path(text).is_err(), "{text} must be out of range");
    }
    // In-range bounds still parse and round-trip.
    for text in [
        "o.(1e308)",
        "o.(-1.7976931348623157e308)",
        "o.(5e-324)",
        "o.(0.0)",
    ] {
        check_expr(text);
        check_path(text);
    }
}

#[test]
fn typical_paths_and_exprs_stay_stable() {
    for text in [
        "env.PATH",
        "fs.~",
        "fs.\"~/.config\"",
        "fs.~.\"a.txt\"",
        "ctx.history[0]",
        "fs.files[0..5]",
        "fs.files[*]",
        "shell.default.config?",
        "foo.bar(--flag=1, \"x\", [1, 2], {a: 1}, env.PATH)",
        "link.(--json)",
        "a.b()",
    ] {
        check_path(text);
        check_expr(text);
    }
    for text in [
        "env.PATH@type,@desc",
        "env.PATH@\"agent:claude\"?",
        "env.PATH@type~undo?",
        "env.PATH~undo",
    ] {
        check_expr(text);
    }
}
