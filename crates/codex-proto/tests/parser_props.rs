//! Property tests for the M0 parser (ORD-005 / M0-DoR D5): valid ASTs round-trip through the
//! canonical writer, arbitrary text never panics, every `E_PARSE` carries a span inside the
//! input, and canonical forms are stable.
//!
//! The same properties are exercised by the cargo-fuzz target `fuzz/fuzz_targets/parse.rs`.

use codex_proto::span::line_col;
use codex_proto::{
    ActionKind, CallArgs, CellExpr, CellPath, CodexError, Facet, FacetRequest, FacetSel, FlagArg,
    Literal, Segment, SegmentKind, Span, parse_expr, parse_facet_request, parse_path,
};
use proptest::prelude::*;

// ─────────────────────────────── AST → spans zeroed ───────────────────────────────

fn zero_args(args: &mut CallArgs) {
    for flag in &mut args.flags {
        flag.span = Span::zero();
        if let Some(value) = &mut flag.value {
            zero_literal(value);
        }
    }
    for value in &mut args.positional {
        zero_literal(value);
    }
}

fn zero_literal(literal: &mut Literal) {
    match literal {
        Literal::List(items) => items.iter_mut().for_each(zero_literal),
        Literal::Map(entries) => entries.iter_mut().for_each(|(_, v)| zero_literal(v)),
        Literal::Cell(path) => zero_path(path),
        Literal::Null
        | Literal::Bool(_)
        | Literal::Int(_)
        | Literal::Float(_)
        | Literal::Str(_) => {}
    }
}

fn zero_path(path: &mut CellPath) {
    for segment in &mut path.segments {
        segment.span = Span::zero();
        if let Some(args) = &mut segment.call {
            zero_args(args);
        }
    }
}

fn zero_expr(expr: &mut CellExpr) {
    zero_path(&mut expr.path);
    for facet in &mut expr.facets {
        facet.span = Span::zero();
    }
    for action in &mut expr.actions {
        action.span = Span::zero();
        if let Some(args) = &mut action.args {
            zero_args(args);
        }
    }
}

// ─────────────────────────────── strategies ───────────────────────────────

fn ident() -> impl Strategy<Value = String> {
    prop::string::string_regex("[A-Za-z_][A-Za-z0-9_-]{0,5}").expect("regex")
}

/// A root name: an identifier that is not a keyword literal.
fn root() -> impl Strategy<Value = String> {
    ident().prop_filter("not a keyword literal", |name| {
        !matches!(name.as_str(), "true" | "false" | "null")
    })
}

/// Arbitrary short text: any Unicode scalar, including quotes, backslashes, newlines and
/// control characters.
fn text() -> impl Strategy<Value = String> {
    prop::collection::vec(any::<char>(), 0..6).prop_map(|chars| chars.into_iter().collect())
}

/// A key: either a plain identifier or arbitrary text (written quoted and escaped).
fn key() -> impl Strategy<Value = String> {
    prop_oneof![ident(), text()]
}

fn leaf_literal(depth: u32) -> BoxedStrategy<Literal> {
    prop_oneof![
        Just(Literal::Null),
        any::<bool>().prop_map(Literal::Bool),
        any::<i64>().prop_map(Literal::Int),
        any::<f64>()
            .prop_filter("finite floats only", |f| f.is_finite())
            .prop_map(Literal::Float),
        text().prop_map(Literal::Str),
        path(depth).prop_map(Literal::Cell),
    ]
    .boxed()
}

fn literal(depth: u32) -> BoxedStrategy<Literal> {
    if depth == 0 {
        leaf_literal(0)
    } else {
        prop_oneof![
            6 => leaf_literal(depth - 1),
            1 => prop::collection::vec(literal(depth - 1), 0..3).prop_map(Literal::List),
            1 => prop::collection::vec((key(), literal(depth - 1)), 0..3).prop_map(Literal::Map),
        ]
        .boxed()
    }
}

fn args(depth: u32) -> BoxedStrategy<CallArgs> {
    let flag = (ident(), prop::option::of(literal(depth))).prop_map(|(name, value)| FlagArg {
        name,
        value,
        span: Span::zero(),
    });
    (
        prop::collection::vec(flag, 0..2),
        prop::collection::vec(literal(depth), 0..3),
    )
        .prop_map(|(flags, positional)| CallArgs { positional, flags })
        .boxed()
}

fn segment_kind() -> impl Strategy<Value = SegmentKind> {
    prop_oneof![
        6 => key().prop_map(SegmentKind::Key),
        2 => any::<i64>().prop_map(SegmentKind::Index),
        1 => Just(SegmentKind::Wildcard),
        2 => (any::<i64>(), any::<i64>()).prop_map(|(lo, hi)| SegmentKind::Range { lo, hi }),
        2 => Just(SegmentKind::Home),
    ]
}

fn segment(depth: u32) -> BoxedStrategy<Segment> {
    let call = if depth == 0 {
        Just(None).boxed()
    } else {
        prop::option::of(args(depth - 1)).boxed()
    };
    let plain = (segment_kind(), call, any::<bool>()).prop_map(|(kind, call, optional)| Segment {
        kind,
        optional,
        call,
        span: Span::zero(),
    });
    if depth == 0 {
        return plain.boxed();
    }
    let call_segment = args(depth - 1).prop_map(|args| Segment {
        kind: SegmentKind::Call,
        optional: false,
        call: Some(args),
        span: Span::zero(),
    });
    prop_oneof![8 => plain, 1 => call_segment].boxed()
}

fn path(depth: u32) -> BoxedStrategy<CellPath> {
    let segments = if depth == 0 {
        prop::collection::vec(segment(0), 0..4).boxed()
    } else {
        prop::collection::vec(segment(depth - 1), 0..4).boxed()
    };
    (root(), segments)
        .prop_map(|(root, segments)| CellPath { root, segments })
        .boxed()
}

fn expr() -> impl Strategy<Value = CellExpr> {
    let facet = key().prop_map(|name| FacetSel {
        name,
        span: Span::zero(),
    });
    let action = (
        prop::sample::select(ActionKind::ALL.to_vec()),
        prop::option::of(args(0)),
    )
        .prop_map(|(kind, args)| codex_proto::Action {
            kind,
            args,
            span: Span::zero(),
        });
    (
        path(1),
        prop::collection::vec(facet, 0..3),
        prop::collection::vec(action, 0..2),
        any::<bool>(),
    )
        .prop_map(|(path, facets, actions, optional)| CellExpr {
            path,
            facets,
            actions,
            optional,
        })
}

fn facet_request() -> impl Strategy<Value = FacetRequest> {
    (
        prop::option::of(path(1)),
        prop::collection::vec(prop::sample::select(Facet::ALL.to_vec()), 1..4),
    )
        .prop_map(|(path, facets)| FacetRequest { path, facets })
}

/// Render a [`FacetRequest`] in the canonical request syntax the parser accepts.
fn render_request(request: &FacetRequest) -> String {
    let names: Vec<String> = request
        .facets
        .iter()
        .map(|facet| format!("@{}", facet.name()))
        .collect();
    match &request.path {
        Some(path) => format!("{path}{}", names.join(",")),
        None => names.join(","),
    }
}

// ─────────────────────────────── span validation ───────────────────────────────

fn check_span(source: &str, span: Span) {
    let start = span.start as usize;
    let end = span.end as usize;
    assert!(start <= end, "span start > end: {span:?} in {source:?}");
    assert!(
        end <= source.len(),
        "span past input: {span:?} in {source:?}"
    );
    assert!(
        source.is_char_boundary(start),
        "span start not a char boundary: {span:?} in {source:?}"
    );
    assert!(
        source.is_char_boundary(end),
        "span end not a char boundary: {span:?} in {source:?}"
    );
    let (line, col) = line_col(source, start);
    assert_eq!(
        (span.line, span.col),
        (line, col),
        "span line:col does not match the input: {span:?} in {source:?}"
    );
}

// ─────────────────────────────── properties ───────────────────────────────

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    #[test]
    fn paths_round_trip_through_the_canonical_writer(mut original in path(1)) {
        zero_path(&mut original);
        let text = original.to_string();
        let mut parsed = parse_path(&text)
            .unwrap_or_else(|e| panic!("canonical path `{text}` must parse: {e}"));
        // Parsed spans lie inside the text.
        for segment in &parsed.segments {
            check_span(&text, segment.span);
        }
        zero_path(&mut parsed);
        prop_assert_eq!(parsed, original);

        // Canonical form is stable: parse(write(parse(text))) writes the same text.
        let again = parse_path(&text.to_string()).expect("re-parse");
        prop_assert_eq!(again.to_string(), text);
    }

    #[test]
    fn expressions_round_trip_through_the_canonical_writer(original in expr()) {
        let text = original.to_string();
        let parsed = parse_expr(&text)
            .unwrap_or_else(|e| panic!("canonical expr `{text}` must parse: {e}"));

        // `?` after a bare path segment is the segment's `?` (§7.2), so an expression-level `?`
        // only round-trips when it is distinguishable from it. Skip the one form that cannot
        // come from parsing (see the ORD-005 RESULT).
        let ambiguous = original.optional
            && original.facets.is_empty()
            && original.actions.is_empty()
            && original
                .path
                .segments
                .last()
                .is_some_and(|segment| !segment.optional);
        prop_assume!(!ambiguous);

        let mut parsed = parsed;
        zero_expr(&mut parsed);
        let mut original = original;
        zero_expr(&mut original);
        prop_assert_eq!(parsed, original);

        let again = parse_expr(&text).expect("re-parse");
        prop_assert_eq!(again.to_string(), text);
    }

    #[test]
    fn facet_requests_round_trip(request in facet_request()) {
        let text = render_request(&request);
        let mut parsed = parse_facet_request(&text)
            .unwrap_or_else(|e| panic!("canonical request `{text}` must parse: {e}"));
        if let Some(path) = &mut parsed.path {
            zero_path(path);
        }
        prop_assert_eq!(&parsed, &request);
    }

    #[test]
    fn arbitrary_text_never_panics_and_parse_errors_span_inside_the_input(
        chars in prop::collection::vec(any::<char>(), 0..48)
    ) {
        let source: String = chars.into_iter().collect();

        if let Err(error) = parse_path(&source) {
            check_span(&source, error.span);
        }
        if let Err(error) = parse_expr(&source) {
            check_span(&source, error.span);
        }
        match parse_facet_request(&source) {
            Err(CodexError::Parse(error)) => check_span(&source, error.span),
            Err(CodexError::NoFacet { .. }) | Ok(_) => {}
            Err(other) => panic!("unexpected error kind for {source:?}: {other:?}"),
        }
    }

    #[test]
    fn canonical_output_of_parsed_text_is_stable(bytes in prop::collection::vec(any::<u8>(), 0..64)) {
        let Ok(source) = String::from_utf8(bytes) else {
            return Ok(());
        };
        if let Ok(path) = parse_path(&source) {
            let text = path.to_string();
            let again = parse_path(&text).expect("canonical path must re-parse");
            prop_assert_eq!(again.to_string(), text);
        }
        if let Ok(expr) = parse_expr(&source) {
            let text = expr.to_string();
            let again = parse_expr(&text).expect("canonical expr must re-parse");
            prop_assert_eq!(again.to_string(), text);
        }
    }
}

// ─────────────────────────────── unit checks ───────────────────────────────

#[test]
fn deeply_nested_literals_are_a_parse_error_not_a_stack_overflow() {
    let deep = format!("foo.bar({}{})", "[".repeat(500), "]".repeat(500));
    let error = parse_expr(&deep).expect_err("nesting limit");
    assert_eq!(error.code(), codex_proto::ErrorCode::Parse);
    assert!(error.message.contains("nesting"), "{}", error.message);
    check_span(&deep, error.span);

    // A modest nesting is accepted.
    let shallow = format!("foo.bar({}1{})", "[".repeat(8), "]".repeat(8));
    assert!(parse_expr(&shallow).is_ok(), "{shallow}");
}

#[test]
fn nesting_through_call_arguments_is_bounded_too() {
    let deep = format!("{}foo{}", "foo.bar(".repeat(200), ")".repeat(200));
    let error = parse_expr(&deep).expect_err("nesting limit");
    assert!(error.message.contains("nesting"), "{}", error.message);

    let shallow = format!("{}foo{}", "foo.bar(".repeat(8), ")".repeat(8));
    assert!(parse_expr(&shallow).is_ok(), "{shallow}");
}
