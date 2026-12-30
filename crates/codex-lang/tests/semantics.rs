//! T111 value-layer semantics tests: truthiness, equality/order matrices, the §8.14 unit
//! table, vector rules, strings/regex/`in`, error propagation, DataValue round-trips and
//! proptests.

use codex_lang::{
    DurationValue, EmptyScope, EvalError, EvalErrorCode, EvalMap, EvalValue, RegexValue, SizeUnit,
    SizeValue, StmtKind, eq_values, evaluate_expr, is_truthy, parse, parse_duration_literal,
    parse_size_literal,
};
use codex_proto::{CodexError, DataValue, ErrorCode};
use proptest::prelude::*;

fn eval_src(src: &str) -> EvalValue {
    // Parenthesise as a `let` value so statement-level `>`/`<` redirects do not intercept a
    // comparison expression; this is also how an expression appears inside a binding.
    let wrapped = format!("let __v = ({src})");
    let program = parse(&wrapped).unwrap_or_else(|error| panic!("parse `{src}` failed: {error:?}"));
    let stmt = program
        .stmts
        .into_iter()
        .next()
        .unwrap_or_else(|| panic!("no statement in `{src}`"));
    let expr = match stmt.kind {
        StmtKind::Let { value, .. } => value,
        other => panic!("unsupported statement for expression test: {other:?}"),
    };
    evaluate_expr(&expr, &EmptyScope)
}

fn eval_ok(src: &str) -> EvalValue {
    let value = eval_src(src);
    assert!(
        value.as_error().is_none(),
        "expected `{src}` to evaluate, got {:?}",
        value
    );
    value
}

fn eval_err(src: &str, code: EvalErrorCode, needle: &str) -> EvalError {
    match eval_src(src) {
        EvalValue::Error(error) => {
            assert_eq!(error.code, code, "`{src}`: {error:?}");
            assert!(
                error.message.contains(needle),
                "`{src}`: message {:?} missing {needle:?}",
                error.message
            );
            assert!(error.span.is_some(), "`{src}`: error has no span");
            error
        }
        other => panic!("expected `{src}` to fail, got {other:?}"),
    }
}

fn size(bytes: u64, unit: SizeUnit) -> EvalValue {
    EvalValue::Size(SizeValue::new(bytes, unit))
}

fn duration(nanos: i128) -> EvalValue {
    EvalValue::Duration(DurationValue::new(nanos))
}

fn regex(pattern: &str) -> EvalValue {
    EvalValue::Regex(RegexValue::compile(pattern, "", None).unwrap())
}

fn map(pairs: Vec<(&str, EvalValue)>) -> EvalValue {
    let mut out = EvalMap::new();
    for (key, value) in pairs {
        out.insert(key, value);
    }
    EvalValue::Map(out)
}

fn sample_values() -> Vec<EvalValue> {
    vec![
        EvalValue::Null,
        EvalValue::Bool(true),
        EvalValue::Int(1),
        EvalValue::Float(1.5),
        EvalValue::Str("x".into()),
        size(1_000, SizeUnit::B),
        duration(1),
        EvalValue::Percent(50.0),
        regex("a"),
        EvalValue::List(vec![EvalValue::Int(1)]),
        map(vec![("a", EvalValue::Int(1))]),
        EvalValue::CellPath("env.FOO".into()),
        EvalValue::Opaque("tool".into()),
        EvalValue::Error(EvalError::new(EvalErrorCode::Type, "bad")),
    ]
}

#[test]
fn truthiness_table() {
    for (value, expected) in [
        (EvalValue::Null, false),
        (EvalValue::Bool(false), false),
        (EvalValue::Bool(true), true),
        (EvalValue::Int(0), false),
        (EvalValue::Int(1), true),
        (EvalValue::Int(-1), true),
        (EvalValue::Float(0.0), false),
        (EvalValue::Float(-0.0), false),
        (EvalValue::Float(0.1), true),
        (EvalValue::Float(f64::NAN), true),
        (EvalValue::Float(f64::INFINITY), true),
        (EvalValue::Str(String::new()), false),
        (EvalValue::Str("x".into()), true),
        (EvalValue::List(vec![]), false),
        (EvalValue::List(vec![EvalValue::Null]), true),
        (map(vec![]), false),
        (map(vec![("a", EvalValue::Null)]), true),
        (
            EvalValue::Error(EvalError::new(EvalErrorCode::Type, "x")),
            true,
        ),
    ] {
        assert_eq!(is_truthy(&value), expected, "{value:?}");
    }
    assert!(!is_truthy(&eval_ok("null")));
    assert!(!is_truthy(&eval_ok("false")));
    assert!(!is_truthy(&eval_ok("0")));
    assert!(!is_truthy(&eval_ok("0.0")));
    assert!(!is_truthy(&eval_ok("\"\"")));
    assert!(is_truthy(&eval_ok("true")));
    assert!(is_truthy(&eval_ok("1")));
}

#[test]
fn equality_matrix_is_type_strict() {
    let values = sample_values();
    for (i, left) in values.iter().enumerate() {
        for (j, right) in values.iter().enumerate() {
            if i == j {
                // Same-kind values compare equality except the unorderable kinds.
                let result = eq_values(left, right);
                match left {
                    EvalValue::Regex(_)
                    | EvalValue::Error(_)
                    | EvalValue::Opaque(_)
                    | EvalValue::CellPath(_) => {
                        assert!(matches!(result, Err(ref e) if e.code == EvalErrorCode::Type));
                    }
                    // Int(1) vs Float(1.5) are in different slots here; same value slot
                    // reflexive equality holds for all comparable kinds.
                    _ => assert_eq!(result, Ok(true), "{left:?}"),
                }
            } else if matches!(
                (left, right),
                (EvalValue::Int(_), EvalValue::Float(_)) | (EvalValue::Float(_), EvalValue::Int(_))
            ) {
                assert!(eq_values(left, right).is_ok());
            } else {
                let result = eq_values(left, right);
                assert!(
                    matches!(result, Err(ref e) if e.code == EvalErrorCode::Type),
                    "{left:?} vs {right:?}: {result:?}"
                );
            }
        }
    }
    // Int↔Float widening is the only coercion.
    assert_eq!(
        eq_values(&EvalValue::Int(1), &EvalValue::Float(1.0)),
        Ok(true)
    );
    assert_eq!(
        eq_values(&EvalValue::Int(1), &EvalValue::Float(1.5)),
        Ok(false)
    );
    assert_eq!(eval_ok("1 == 1.0"), EvalValue::Bool(true));
    assert_eq!(eval_ok("1 != 1.5"), EvalValue::Bool(true));
    // Structural List/Map equality.
    assert_eq!(eval_ok("[1, 2] == [1, 2]"), EvalValue::Bool(true));
    assert_eq!(eval_ok("[1, 2] == [1, 3]"), EvalValue::Bool(false));
    assert_eq!(eval_ok("[1] == [1, 2]"), EvalValue::Bool(false));
    assert_eq!(
        eval_ok("{a: 1, b: 2} == {b: 2, a: 1}"),
        EvalValue::Bool(true)
    );
    assert_eq!(eval_ok("{a: 1} == {a: 2}"), EvalValue::Bool(false));
    // Cross-type equality is E_TYPE, not false.
    eval_err("1 == \"1\"", EvalErrorCode::Type, "Int");
    eval_err("1MB == \"1MB\"", EvalErrorCode::Type, "Size");
    eval_err("null == false", EvalErrorCode::Type, "Null");
    eval_err("/a/ == /a/", EvalErrorCode::Type, "Regex");
}

#[test]
fn nan_is_never_equal_and_never_ordered() {
    let nan = EvalValue::Float(f64::NAN);
    assert_eq!(eq_values(&nan, &nan), Ok(false));
    assert_eq!(eq_values(&nan, &EvalValue::Float(1.0)), Ok(false));
    assert_eq!(eq_values(&EvalValue::Int(1), &nan), Ok(false));
    assert!(nan != nan);
    // Ordering involving a NaN binding is E_VALIDATION (see `scope_lookup_and_env_reads`);
    // truthiness of NaN is true (see `nan_truthiness_is_true`).
}

#[test]
fn nan_truthiness_is_true() {
    assert!(is_truthy(&EvalValue::Float(f64::NAN)));
}

#[test]
fn equality_and_order_basics() {
    assert_eq!(eval_ok("1 < 2"), EvalValue::Bool(true));
    assert_eq!(eval_ok("1.5 > 1"), EvalValue::Bool(true));
    assert_eq!(eval_ok("\"a\" < \"b\""), EvalValue::Bool(true));
    assert_eq!(eval_ok("\"b\" <= \"b\""), EvalValue::Bool(true));
    assert_eq!(eval_ok("2MiB > 1MB"), EvalValue::Bool(true));
    assert_eq!(eval_ok("1MiB < 2KB"), EvalValue::Bool(false));
    assert_eq!(eval_ok("2s > 500ms"), EvalValue::Bool(true));
    assert_eq!(eval_ok("50% < 60%"), EvalValue::Bool(true));
    eval_err("1 < \"2\"", EvalErrorCode::Type, "Int");
    eval_err("true < false", EvalErrorCode::Type, "Bool");
    eval_err("null < 1", EvalErrorCode::Type, "Null");
}

#[test]
fn unit_arithmetic_table_rows() {
    // Size ± Size → Size; Size / Size → Float; Size * Float → Size; Size / Int → Size;
    // Size * Percent → Size.
    assert_eq!(eval_ok("1MiB + 1MiB").to_text(), "2MiB");
    assert_eq!(eval_ok("2MB - 500KB").to_text(), "1.5MB");
    assert_eq!(eval_ok("1MiB / 1KiB"), EvalValue::Float(1024.0));
    assert_eq!(eval_ok("2MB * 1.5").to_text(), "3MB");
    assert_eq!(eval_ok("10MB / 2").to_text(), "5MB");
    assert_eq!(eval_ok("200MB * 25%").to_text(), "50MB");
    assert_eq!(eval_ok("25% * 200MB").to_text(), "50MB");
    // Duration + Duration, Duration - Duration, Duration * Int/Float, Duration / Duration,
    // Duration / Int.
    assert_eq!(eval_ok("2s + 500ms").to_text(), "2.5s");
    assert_eq!(eval_ok("2s - 500ms").to_text(), "1.5s");
    assert_eq!(eval_ok("2s * 3").to_text(), "6s");
    assert_eq!(eval_ok("2s * 1.5").to_text(), "3s");
    assert_eq!(eval_ok("2s / 500ms"), EvalValue::Float(4.0));
    assert_eq!(eval_ok("2s / 2").to_text(), "1s");
    // Percent ± Percent, Percent * Float, Percent / Float, Percent / Percent.
    assert_eq!(eval_ok("40% + 10%").to_text(), "50%");
    assert_eq!(eval_ok("50% - 20%").to_text(), "30%");
    assert_eq!(eval_ok("50% * 0.5").to_text(), "25%");
    assert_eq!(eval_ok("50% / 2").to_text(), "25%");
    assert_eq!(eval_ok("50% / 25%"), EvalValue::Float(2.0));
    // Integer and float arithmetic (Int stays Int; a Float widens).
    assert_eq!(eval_ok("1 + 2"), EvalValue::Int(3));
    assert_eq!(eval_ok("1 + 2.0"), EvalValue::Float(3.0));
    assert_eq!(eval_ok("7 / 2"), EvalValue::Int(3));
    assert_eq!(eval_ok("7 % 2"), EvalValue::Int(1));
    assert_eq!(eval_ok("-5"), EvalValue::Int(-5));
    assert_eq!(eval_ok("!true"), EvalValue::Bool(false));
    assert_eq!(eval_ok("not false"), EvalValue::Bool(true));
}

#[test]
fn unit_refusals_name_both_units() {
    // Cross-dimension is E_TYPE and prints both units.
    let error = eval_err("500MB + 3h", EvalErrorCode::Type, "Size (500MB)");
    assert!(
        error.message.contains("Duration (3h)"),
        "{:?}",
        error.message
    );
    let error = eval_err("1MiB + 2s", EvalErrorCode::Type, "Size (1MiB)");
    assert!(
        error.message.contains("Duration (2s)"),
        "{:?}",
        error.message
    );
    let error = eval_err("500MB * 3h", EvalErrorCode::Type, "500MB");
    assert!(error.message.contains("3h"), "{:?}", error.message);
    let error = eval_err("50% + 1MB", EvalErrorCode::Type, "Percent (50%)");
    assert!(error.message.contains("Size (1MB)"), "{:?}", error.message);
    let error = eval_err("2h / 1MB", EvalErrorCode::Type, "Duration (2h)");
    assert!(error.message.contains("Size (1MB)"), "{:?}", error.message);
    eval_err("1MB * 1MB", EvalErrorCode::Type, "Size");
    eval_err("50% * 2s", EvalErrorCode::Type, "Percent");
    eval_err("1MB - 2MB", EvalErrorCode::Validation, "negative");
    eval_err("150%", EvalErrorCode::Validation, "outside");
    eval_err("60% + 50%", EvalErrorCode::Validation, "outside");
}

#[test]
fn division_by_zero_is_validation_and_says_which() {
    let error = eval_err("1 / 0", EvalErrorCode::Validation, "division by zero");
    assert!(error.message.contains("Int / Int"), "{:?}", error.message);
    let error = eval_err("1.0 / 0.0", EvalErrorCode::Validation, "division by zero");
    assert!(error.message.contains("Float"), "{:?}", error.message);
    let error = eval_err("1 % 0", EvalErrorCode::Validation, "remainder by zero");
    assert!(error.message.contains("Int % Int"), "{:?}", error.message);
    let error = eval_err("1MB / 0B", EvalErrorCode::Validation, "division by zero");
    assert!(error.message.contains("Size / Size"), "{:?}", error.message);
    let error = eval_err("1s / 0s", EvalErrorCode::Validation, "division by zero");
    assert!(
        error.message.contains("Duration / Duration"),
        "{:?}",
        error.message
    );
}

#[test]
fn vector_broadcast_pairwise_and_shape_errors() {
    assert_eq!(
        eval_ok("[1, 2, 3] * 2"),
        EvalValue::List(vec![
            EvalValue::Int(2),
            EvalValue::Int(4),
            EvalValue::Int(6)
        ])
    );
    assert_eq!(
        eval_ok("[1, 2] + [3, 4]"),
        EvalValue::List(vec![
            EvalValue::Int(1),
            EvalValue::Int(2),
            EvalValue::Int(3),
            EvalValue::Int(4)
        ])
    );
    assert_eq!(
        eval_ok("[1, 2] + 3"),
        EvalValue::List(vec![EvalValue::Int(4), EvalValue::Int(5)])
    );
    assert_eq!(
        eval_ok("[1, 2] * [3, 4]"),
        EvalValue::List(vec![EvalValue::Int(3), EvalValue::Int(8)])
    );
    assert_eq!(
        eval_ok("[10MB, 600MB] > 500MB"),
        EvalValue::List(vec![EvalValue::Bool(false), EvalValue::Bool(true)])
    );
    assert_eq!(eval_ok("[10MB, 600MB] * 50%").to_text(), "[5MB, 300MB]");
    assert_eq!(
        eval_ok("[1, 2] < [1, 3]"),
        EvalValue::List(vec![EvalValue::Bool(false), EvalValue::Bool(true)])
    );
    let error = eval_err("[1, 2] * [1]", EvalErrorCode::Shape, "2 and 1");
    assert!(error.message.contains("E_SHAPE"), "{:?}", error.message);
    let error = eval_err("[1, 2] < [1, 2, 3]", EvalErrorCode::Shape, "2 and 3");
    assert!(error.message.contains("E_SHAPE"), "{:?}", error.message);
    // List arithmetic element errors propagate as E_TYPE.
    eval_err("[\"a\"] * 2", EvalErrorCode::Type, "Str");
}

#[test]
fn strings_concat_and_interpolate() {
    assert_eq!(eval_ok("\"a\" + \"b\""), EvalValue::Str("ab".into()));
    assert_eq!(
        eval_ok("\"a{1 + 2}b{true}\""),
        EvalValue::Str("a3btrue".into())
    );
    assert_eq!(eval_ok("\"l={[1, 2]}\""), EvalValue::Str("l=[1, 2]".into()));
    assert_eq!(eval_ok("\"n={1.0}\""), EvalValue::Str("n=1".into()));
    assert_eq!(eval_ok("\"v={1MB + 1MB}\""), EvalValue::Str("v=2MB".into()));
    // Nested interpolation braces evaluate innermost out.
    assert_eq!(
        eval_ok("\"x={\"y={1 + 1}\"}\""),
        EvalValue::Str("x=y=2".into())
    );
    // An error inside interpolation becomes the string's error value.
    eval_err(
        "\"x={1 / 0}\"",
        EvalErrorCode::Validation,
        "division by zero",
    );
}

#[test]
fn regex_match_and_invalid_patterns() {
    assert_eq!(eval_ok("\"abc\" ~= /b/"), EvalValue::Bool(true));
    assert_eq!(eval_ok("\"abc\" ~= /z/"), EvalValue::Bool(false));
    assert_eq!(eval_ok("\"abc\" !~ /z/"), EvalValue::Bool(true));
    assert_eq!(eval_ok("\"abc\" !~ /b/"), EvalValue::Bool(false));
    assert_eq!(
        eval_ok("[\"a\", \"b\"] ~= /^b$/"),
        EvalValue::List(vec![EvalValue::Bool(false), EvalValue::Bool(true)])
    );
    let error = eval_err("\"x\" ~= /[/", EvalErrorCode::Validation, "invalid regex");
    assert!(error.span.is_some());
    eval_err("1 ~= /a/", EvalErrorCode::Type, "Int");
    eval_err("\"x\" ~= \"x\"", EvalErrorCode::Type, "Regex");
}

#[test]
fn membership_on_str_list_map() {
    assert_eq!(eval_ok("\"bc\" in \"abcd\""), EvalValue::Bool(true));
    assert_eq!(eval_ok("\"zz\" in \"abcd\""), EvalValue::Bool(false));
    assert_eq!(eval_ok("2 in [1, 2, 3]"), EvalValue::Bool(true));
    assert_eq!(eval_ok("4 in [1, 2, 3]"), EvalValue::Bool(false));
    assert_eq!(eval_ok("\"a\" in {a: 1}"), EvalValue::Bool(true));
    assert_eq!(eval_ok("\"b\" in {a: 1}"), EvalValue::Bool(false));
    eval_err("1 in {a: 1}", EvalErrorCode::Type, "map keys are Str");
    eval_err("1 in 2", EvalErrorCode::Type, "`in` expects");
}

#[test]
fn error_propagation_order_and_short_circuit() {
    // Left operand error wins; right not evaluated.
    let error = eval_err(
        "1 / 0 + \"a\"",
        EvalErrorCode::Validation,
        "division by zero",
    );
    assert!(error.message.contains("Int / Int"));
    let error = eval_err(
        "\"a\" + (1 / 0)",
        EvalErrorCode::Validation,
        "division by zero",
    );
    assert!(error.message.contains("Int / Int"));
    // Eager & evaluates both; a left error still wins, a right error surfaces.
    eval_err(
        "(1 / 0) & (1 / 0)",
        EvalErrorCode::Validation,
        "division by zero",
    );
    eval_err(
        "true & (1 / 0)",
        EvalErrorCode::Validation,
        "division by zero",
    );
    assert_eq!(eval_ok("true & false"), EvalValue::Bool(false));
    assert_eq!(eval_ok("true | false"), EvalValue::Bool(true));
    // Shell chains short-circuit: false && … is false; true || … is true without evaluating.
    assert_eq!(eval_ok("false && (1 / 0)"), EvalValue::Bool(false));
    assert_eq!(eval_ok("true || (1 / 0)"), EvalValue::Bool(true));
    assert_eq!(eval_ok("false || 0"), EvalValue::Bool(false));
    assert_eq!(eval_ok("true && 1"), EvalValue::Bool(true));
    eval_err(
        "true && (1 / 0)",
        EvalErrorCode::Validation,
        "division by zero",
    );
    // into_result mapping.
    let type_error = eval_err("1 == \"1\"", EvalErrorCode::Type, "Int");
    let result = EvalValue::Error(type_error).into_result();
    match result {
        Err(CodexError::Coded(payload)) => assert_eq!(payload.code, ErrorCode::Type),
        other => panic!("expected coded type error, got {other:?}"),
    }
    let shape = EvalValue::Error(EvalError::new(EvalErrorCode::Shape, "lengths 1 and 2"));
    match shape.into_result() {
        Err(CodexError::Coded(payload)) => {
            assert_eq!(payload.code, ErrorCode::Validation);
            assert!(payload.message.starts_with("E_SHAPE:"));
        }
        other => panic!("expected coded validation error, got {other:?}"),
    }
    assert_eq!(EvalValue::Int(7).into_result().unwrap(), EvalValue::Int(7));
}

struct Bindings(Vec<(String, EvalValue)>);

impl codex_lang::Scope for Bindings {
    fn get(&self, name: &str) -> Option<EvalValue> {
        self.0
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.clone())
    }
}

#[test]
fn scope_lookup_and_env_reads() {
    let scope = Bindings(vec![
        ("x".into(), EvalValue::Int(4)),
        ("env.FOO".into(), EvalValue::Str("bar".into())),
        ("env.NAN".into(), EvalValue::Float(f64::NAN)),
    ]);
    let expr = match parse("x + 1")
        .unwrap()
        .stmts
        .into_iter()
        .next()
        .unwrap()
        .kind
    {
        StmtKind::Expr { expr, .. } => expr,
        other => panic!("unexpected {other:?}"),
    };
    assert_eq!(evaluate_expr(&expr, &scope), EvalValue::Int(5));
    let env_expr = match parse("FOO").unwrap().stmts.into_iter().next().unwrap().kind {
        StmtKind::Expr { expr, .. } => expr,
        other => panic!("unexpected {other:?}"),
    };
    assert_eq!(
        evaluate_expr(&env_expr, &scope),
        EvalValue::Str("bar".into())
    );
    let nan_expr = match parse("let __v = (NAN < 1)")
        .unwrap()
        .stmts
        .into_iter()
        .next()
        .unwrap()
        .kind
    {
        StmtKind::Let { value, .. } => value,
        other => panic!("unexpected {other:?}"),
    };
    match evaluate_expr(&nan_expr, &scope) {
        EvalValue::Error(error) => {
            assert_eq!(error.code, EvalErrorCode::Validation);
            assert!(error.message.contains("NaN"));
        }
        other => panic!("expected NaN order error, got {other:?}"),
    }
    // Unsupported constructs are error values, not panics.
    for src in ["f(1)", "x => x", "x[0]", "1..2", "x |> f"] {
        let value = eval_src(src);
        assert!(
            value.as_error().is_some(),
            "`{src}` should be an error value in the value layer, got {value:?}"
        );
    }
}

#[test]
fn data_value_round_trip_lossless_kinds() {
    let values = vec![
        EvalValue::Null,
        EvalValue::Bool(true),
        EvalValue::Int(-42),
        EvalValue::Float(1.5),
        EvalValue::Str("text".into()),
        size(4 * 1024 * 1024, SizeUnit::MiB),
        duration(1_500_000_000),
        EvalValue::Percent(12.5),
        regex("a+b"),
        EvalValue::List(vec![
            EvalValue::Int(1),
            EvalValue::List(vec![EvalValue::Str("n".into())]),
        ]),
        map(vec![
            ("a", EvalValue::Int(1)),
            ("b", EvalValue::List(vec![EvalValue::Bool(false)])),
        ]),
    ];
    for value in values {
        let data = value
            .to_data_value()
            .unwrap_or_else(|error| panic!("to_data_value({value:?}): {error:?}"));
        let back = EvalValue::from_data_value(&data)
            .unwrap_or_else(|error| panic!("from_data_value({data:?}): {error:?}"));
        assert_eq!(back, value, "round trip of {value:?}");
        let data2 = back.to_data_value().unwrap();
        assert_eq!(data2, data);
    }
    // Non-DataValue kinds return a validation error.
    let opaque = EvalValue::Opaque("tool".into());
    assert_eq!(
        opaque.to_data_value().unwrap_err().code,
        EvalErrorCode::Validation
    );
    assert_eq!(
        EvalValue::from_data_value(&DataValue::Null).unwrap(),
        EvalValue::Null
    );
    let error_value = EvalValue::from_data_value(&DataValue::Error(
        codex_proto::ErrorPayload::new(ErrorCode::Type, "bad"),
    ))
    .unwrap();
    assert!(matches!(error_value, EvalValue::Error(_)));
}

proptest! {
    #[test]
    fn equality_is_reflexive_for_comparable_values(
        value in prop_oneof![
            Just(EvalValue::Null),
            any::<bool>().prop_map(EvalValue::Bool),
            any::<i64>().prop_map(EvalValue::Int),
            (-1.0e6f64..1.0e6).prop_map(EvalValue::Float),
            "[a-z]{0,8}".prop_map(EvalValue::Str),
        ],
    ) {
        let result = eq_values(&value, &value);
        match &value {
            EvalValue::Float(f) if f.is_nan() => prop_assert_eq!(result, Ok(false)),
            _ => prop_assert_eq!(result, Ok(true)),
        }
    }

    #[test]
    fn equality_is_symmetric(
        left in prop_oneof![
            Just(EvalValue::Null),
            any::<bool>().prop_map(EvalValue::Bool),
            any::<i64>().prop_map(EvalValue::Int),
            (-1.0e6f64..1.0e6).prop_map(EvalValue::Float),
            "[a-z]{0,6}".prop_map(EvalValue::Str),
        ],
        right in prop_oneof![
            Just(EvalValue::Null),
            any::<bool>().prop_map(EvalValue::Bool),
            any::<i64>().prop_map(EvalValue::Int),
            (-1.0e6f64..1.0e6).prop_map(EvalValue::Float),
            "[a-z]{0,6}".prop_map(EvalValue::Str),
        ],
    ) {
        let forward = eq_values(&left, &right);
        let backward = eq_values(&right, &left);
        match (forward, backward) {
            (Ok(a), Ok(b)) => prop_assert_eq!(a, b),
            (Err(a), Err(b)) => prop_assert_eq!(a.code, b.code),
            _ => prop_assert!(false, "asymmetry: {left:?} vs {right:?}"),
        }
    }

    #[test]
    fn integer_float_widening_is_consistent(value in -100000i64..100000) {
        let widened = EvalValue::Float(value as f64);
        prop_assert_eq!(eq_values(&EvalValue::Int(value), &widened), Ok(true));
        prop_assert_eq!(eval_src(&format!("{value} == {value}.0")), EvalValue::Bool(true));
        prop_assert_eq!(
            eval_src(&format!("{value} < {}", value as f64 + 0.5)),
            EvalValue::Bool(true)
        );
    }

    #[test]
    fn ordering_is_transitive_on_integers(a in -50i64..50, b in -50i64..50, c in -50i64..50) {
        let ab = eval_src(&format!("{a} < {b}"));
        let bc = eval_src(&format!("{b} < {c}"));
        let ac = eval_src(&format!("{a} < {c}"));
        if ab == EvalValue::Bool(true) && bc == EvalValue::Bool(true) {
            prop_assert_eq!(ac, EvalValue::Bool(true));
        }
        // Totality for distinct integers: exactly one of a<b, b<a holds.
        if a != b {
            let ba = eval_src(&format!("{b} < {a}"));
            prop_assert_ne!(ab, ba);
        }
    }

    #[test]
    fn size_display_round_trips_through_literal_parser(
        unit_index in 0usize..9,
        whole in 0u64..100_000,
    ) {
        let units = [
            SizeUnit::B, SizeUnit::KB, SizeUnit::MB, SizeUnit::GB, SizeUnit::TB,
            SizeUnit::KiB, SizeUnit::MiB, SizeUnit::GiB, SizeUnit::TiB,
        ];
        let unit = units[unit_index];
        let bytes = whole.checked_mul(unit.factor()).unwrap();
        let value = SizeValue::new(bytes, unit);
        let text = value.to_string();
        let parsed = parse_size_literal(&text, None).unwrap();
        prop_assert_eq!(parsed, value);
        prop_assert_eq!(parsed.bytes, bytes);
    }

    #[test]
    fn duration_display_round_trips_through_literal_parser(
        unit_index in 0usize..8,
        whole in 0u64..100_000,
    ) {
        let units = [
            codex_lang::DurationUnit::Ns,
            codex_lang::DurationUnit::Us,
            codex_lang::DurationUnit::Ms,
            codex_lang::DurationUnit::S,
            codex_lang::DurationUnit::Min,
            codex_lang::DurationUnit::H,
            codex_lang::DurationUnit::D,
            codex_lang::DurationUnit::W,
        ];
        let unit = units[unit_index];
        let nanos = whole as i128 * unit.factor();
        let value = DurationValue::with_unit(nanos, unit);
        let text = value.to_string();
        let parsed = parse_duration_literal(&text, None).unwrap();
        prop_assert_eq!(parsed.nanos, nanos);
    }

    #[test]
    fn data_value_round_trip_proptest(
        int in any::<i64>(),
        text in "[a-z]{0,10}",
        flag in any::<bool>(),
    ) {
        let value = EvalValue::List(vec![
            EvalValue::Int(int),
            EvalValue::Str(text),
            EvalValue::Bool(flag),
            size(1024, SizeUnit::KiB),
        ]);
        let data = value.to_data_value().unwrap();
        let back = EvalValue::from_data_value(&data).unwrap();
        prop_assert_eq!(back.clone(), value);
        let again = back.to_data_value().unwrap();
        prop_assert_eq!(again, data);
    }
}
