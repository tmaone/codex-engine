//! Property tests: canonical round-trip and idempotence over generated snippets, and no panic
//! on arbitrary input (INV11).

use codex_lang::{parse, parse_bytes, write_canonical};
use proptest::prelude::*;

/// Debug rendering with every `span: Span { … }` removed (AST equality modulo spans).
fn unspanned<T: std::fmt::Debug>(value: &T) -> String {
    let text = format!("{value:?}");
    let mut out = String::new();
    let mut rest = text.as_str();
    while let Some(index) = rest.find("span: Span {") {
        out.push_str(&rest[..index]);
        let after = &rest[index..];
        let Some(close) = after.find('}') else {
            break;
        };
        let mut remainder = &after[close + 1..];
        if let Some(stripped) = remainder.strip_prefix(", ") {
            remainder = stripped;
        }
        out.push_str("span: _, ");
        rest = remainder;
    }
    out.push_str(rest);
    out
}

fn ident() -> impl Strategy<Value = String> {
    prop::sample::select(vec![
        "a".to_string(),
        "b".to_string(),
        "foo".to_string(),
        "x_1".to_string(),
        "files".to_string(),
        "env".to_string(),
    ])
}

fn literal() -> impl Strategy<Value = String> {
    prop::sample::select(vec![
        "0".to_string(),
        "42".to_string(),
        "1_000".to_string(),
        "3.5".to_string(),
        "4MiB".to_string(),
        "2s".to_string(),
        "50%".to_string(),
        "true".to_string(),
        "false".to_string(),
        "null".to_string(),
        "\"hi\"".to_string(),
        "\"a {x} b\"".to_string(),
        "/x+/".to_string(),
        "'*.md'".to_string(),
        "FOO".to_string(),
    ])
}

fn expr() -> impl Strategy<Value = String> {
    let leaf = prop_oneof![literal(), ident()];
    leaf.prop_recursive(3, 16, 3, |inner| {
        prop_oneof![
            (inner.clone(), inner.clone()).prop_map(|(a, b)| format!("({a} + {b})")),
            (inner.clone(), inner.clone()).prop_map(|(a, b)| format!("({a} * {b})")),
            (inner.clone(), inner.clone()).prop_map(|(a, b)| format!("({a} == {b})")),
            (inner.clone(), inner.clone()).prop_map(|(a, b)| format!("({a} && {b})")),
            (inner.clone(), inner.clone()).prop_map(|(a, b)| format!("({a} || {b})")),
            (inner.clone(), inner.clone()).prop_map(|(a, b)| format!("({a} & {b})")),
            (inner.clone(), inner.clone()).prop_map(|(a, b)| format!("({a} | {b})")),
            (inner.clone(), inner.clone()).prop_map(|(a, b)| format!("{a} |> f({b})")),
            inner.clone().prop_map(|a| format!("!{a}")),
            inner.clone().prop_map(|a| format!("-{a}")),
            inner.clone().prop_map(|a| format!("{a}.field")),
            inner.clone().prop_map(|a| format!("{a}.field(1, -2)")),
            (inner.clone(), inner.clone()).prop_map(|(a, b)| format!("{a}[{b}]")),
            inner.clone().prop_map(|a| format!("{a}@facet")),
            inner.clone().prop_map(|a| format!("{a}~act(1)")),
            inner.clone().prop_map(|a| format!("[{a}, 1]")),
            (inner.clone(), inner.clone()).prop_map(|(a, b)| format!("{{ k: {a}, s: {b} }}")),
            inner.clone().prop_map(|a| format!("f({a})")),
            (inner.clone(), inner.clone()).prop_map(|(a, b)| format!("({a}..{b})")),
            inner.clone().prop_map(|a| format!("(x => x + {a})")),
            (0u8..100).prop_map(|n| format!("format(\"v={n}\")")),
            Just("format(\"v={x} w\")".to_string()),
            Just("a.b.c[0]@f~g(1, --flag)".to_string()),
        ]
    })
}

fn stmt() -> impl Strategy<Value = String> {
    prop_oneof![
        (ident(), expr()).prop_map(|(name, e)| format!("let {name} = {e}")),
        expr(),
        (ident(), expr()).prop_map(|(name, e)| format!("x.{name} = {e}")),
        expr().prop_map(|e| format!("set env.FOO = {e}")),
        Just("fn f(a, b = 2) {\n  a + b\n}".to_string()),
        Just("export fn files.markdowns(dir = \".\") {\n  dir\n}".to_string()),
        (expr(), expr()).prop_map(|(c, e)| format!("if {c} {{\n  {e}\n}} else {{\n  null\n}}")),
        (ident(), expr(), expr()).prop_map(|(v, it, e)| format!("for {v} in {it} {{\n  {e}\n}}")),
        (expr(), expr()).prop_map(|(c, e)| format!("while {c} {{\n  {e}\n}}")),
        (expr(), expr(), expr())
            .prop_map(|(s, a, b)| format!("match {s} {{\n  1 => {a}\n  n => {b}\n  _ => null\n}}")),
        expr().prop_map(|e| format!("{e} > out.txt")),
        Just("copy a b --force".to_string()),
        Just("bin.grep(-i, pat, file) ~reload".to_string()),
        Just("{\n  a\n  b\n} :> both.log".to_string()),
        Just("run(x) !>> err.log".to_string()),
    ]
}

fn program() -> impl Strategy<Value = String> {
    prop::collection::vec(stmt(), 1..5).prop_map(|stmts| stmts.join("\n"))
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn roundtrip_ast_and_idempotent(src in program()) {
        let ast = parse(&src).unwrap_or_else(|e| panic!("generated snippet failed: {src}\n{e:?}"));
        let written = write_canonical(&ast);
        let reparsed = parse(&written)
            .unwrap_or_else(|e| panic!("canonical output failed to parse: {written}\n{e:?}"));
        prop_assert_eq!(unspanned(&ast), unspanned(&reparsed));
        prop_assert_eq!(write_canonical(&reparsed), written);
    }

    #[test]
    fn arbitrary_text_never_panics(bytes in prop::collection::vec(any::<u8>(), 0..512)) {
        // Either valid UTF-8 that parses or errors (Ok/Err), or invalid UTF-8 -> Encoding.
        match parse_bytes(&bytes) {
            Ok(program) => {
                let written = write_canonical(&program);
                // Canonical output of a parsed program always parses again.
                prop_assert!(parse(&written).is_ok(), "canonical reparse failed: {written:?}");
            }
            Err(err) => {
                let _ = err.code();
            }
        }
    }

    #[test]
    fn arbitrary_strings_never_panic(src in ".{0,400}") {
        if let Ok(program) = parse(&src) {
            let written = write_canonical(&program);
            prop_assert!(parse(&written).is_ok(), "canonical reparse failed for {src:?} -> {written:?}");
        }
    }

    #[test]
    fn nesting_flood_is_bounded(depth in 66usize..200) {
        let opens = format!("{}1{}", "(".repeat(depth), ")".repeat(depth));
        let err = parse(&opens).expect_err("too deep");
        prop_assert_eq!(err.code(), codex_proto::ErrorCode::Parse);
        let braces = format!("{}{}", "{".repeat(depth), "}".repeat(depth));
        prop_assert!(parse(&braces).is_err());
        let brackets = format!("let x = {}1{}", "[".repeat(depth), "]".repeat(depth));
        prop_assert!(parse(&brackets).is_err());
    }
}
