//! ORD-110 front-end goldens: statements, literals, precedence, postfix, glyphs, errors, bounds.

use codex_lang::{ExprKind, MAX_SOURCE_BYTES, parse, parse_bytes, write_canonical};
use codex_proto::ErrorCode;

fn canonical(src: &str) -> String {
    let program = parse(src).unwrap_or_else(|err| panic!("parse failed for {src:?}: {err:?}"));
    write_canonical(&program)
}

fn assert_canonical(src: &str, expected: &str) {
    assert_eq!(canonical(src), expected, "input: {src:?}");
}

fn assert_roundtrip(src: &str) {
    let program = parse(src).unwrap_or_else(|err| panic!("parse failed for {src:?}: {err:?}"));
    let written = write_canonical(&program);
    let again =
        parse(&written).unwrap_or_else(|err| panic!("re-parse failed for {written:?}: {err:?}"));
    assert_eq!(
        write_canonical(&again),
        written,
        "writer not idempotent for {src:?}"
    );
    assert_eq!(
        unspanned(&program),
        unspanned(&again),
        "AST changed on round trip for {src:?} (written: {written:?})"
    );
}

/// The Debug rendering with every `span: Span { … }` removed (AST equality modulo spans).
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
        // Drop through `}`, plus a following `, ` if present.
        let mut remainder = &after[close + 1..];
        if let Some(stripped) = remainder.strip_prefix(", ") {
            remainder = stripped;
        }
        out.push_str("span: _, ");
        rest = remainder;
    }
    out.push_str(rest);
    // Span values compared inside `Debug` of Program span itself: normalize the leading span.
    out
}

fn parse_error(src: &str) -> codex_proto::ErrorPayload {
    let err = parse(src).expect_err(&format!("expected a parse error for {src:?}"));
    assert_eq!(err.code(), ErrorCode::Parse, "code for {src:?}: {err:?}");
    err.to_payload()
}

#[test]
fn statements_goldens() {
    assert_canonical("let x = 1", "let x = 1\n");
    assert_canonical("let x = 1; let y = 2\n", "let x = 1\nlet y = 2\n");
    assert_canonical("\n\nlet x = 1\n", "let x = 1\n");
    assert_canonical(
        "fn greet(name, greeting = \"hello\") { \"hi\" }",
        "fn greet(name, greeting = \"hello\") {\n  \"hi\"\n}\n",
    );
    assert_canonical(
        "export fn files.markdowns(dir = \".\") { dir }",
        "export fn files.markdowns(dir = \".\") {\n  dir\n}\n",
    );
    assert_canonical(
        "if a == 1 { x } else if a == 2 { y } else { z }",
        "if a == 1 {\n  x\n} else if a == 2 {\n  y\n} else {\n  z\n}\n",
    );
    assert_canonical("for f in files.all { f }", "for f in files.all {\n  f\n}\n");
    assert_canonical("while x < 3 { x += 1 }", "while x < 3 {\n  x += 1\n}\n");
    assert_canonical(
        "match x {\n  1 => \"one\"\n  n => n\n  _ if x > 3 => { let y = 1; y }\n  _ => null\n}",
        "match x {\n  1 => \"one\"\n  n => n\n  _ if x > 3 => {\n    let y = 1\n    y\n  }\n  _ => null\n}\n",
    );
    assert_canonical("set env.FOO = \"v\"", "set env.FOO = \"v\"\n");
    assert_canonical("x.y += 2", "x.y += 2\n");
    assert_canonical("x -= [1]", "x -= [1]\n");
    assert_canonical("FOO = \"v\"", "FOO = \"v\"\n");
    assert_canonical("bin.ls()", "bin.ls()\n");
    assert_canonical("{ let a = 1; a }", "{\n  let a = 1\n  a\n}\n");
}

#[test]
fn command_statements_and_flag_atoms() {
    assert_canonical("copy a b", "copy a b\n");
    assert_canonical("jsx --json -n5", "jsx --json -n5\n");
    assert_canonical("bin.wc(-l)", "bin.wc(-l)\n");
    assert_canonical("bin.grep(-la, x)", "bin.grep(-la, x)\n");
    assert_canonical("tool --opt=value arg", "tool --opt=value arg\n");
    assert_canonical("run a ~echo", "run a ~echo\n");
    assert_roundtrip("copy a b");
    assert_roundtrip("jsx --json -n5");
    assert_roundtrip("bin.wc(-l)");
    assert_roundtrip("tool --opt=value arg");
}

#[test]
fn literals_goldens() {
    assert_canonical("let n = 1_000", "let n = 1_000\n");
    assert_canonical("let f = 1.5", "let f = 1.5\n");
    assert_canonical("let s = 4MiB", "let s = 4MiB\n");
    assert_canonical("let s = 2GB", "let s = 2GB\n");
    assert_canonical("let d = 2s", "let d = 2s\n");
    assert_canonical("let d = 1m30s", "let d = 1m30s\n");
    assert_canonical("let d = 500ms", "let d = 500ms\n");
    assert_canonical("let p = 50%", "let p = 50%\n");
    assert_canonical("let t = true", "let t = true\n");
    assert_canonical("let f = false", "let f = false\n");
    assert_canonical("let n = null", "let n = null\n");
    assert_canonical("let xs = [1, 2, 3]", "let xs = [1, 2, 3]\n");
    assert_canonical("let xs = []", "let xs = []\n");
    assert_canonical(
        "let m = { a: 1, \"b c\": 2 }",
        "let m = { a: 1, \"b c\": 2 }\n",
    );
    assert_canonical("let m = {}", "let m = {}\n");
    assert_canonical("let r = /a\\/b/", "let r = /a\\/b/\n");
    assert_canonical("let g = '*.md'", "let g = '*.md'\n");
    assert_canonical("let q = 7 / 2", "let q = 7 / 2\n");
    assert_canonical("let q = 7 % 2", "let q = 7 % 2\n");
    assert_roundtrip("let r = /a\\/b/");
    assert_roundtrip("let m = { a: 1, \"b\\{c\\}\": [2, 3] }");
}

#[test]
fn strings_and_interpolation() {
    assert_canonical("let s = \"hi\"", "let s = \"hi\"\n");
    assert_canonical("let s = \"hi {name}!\"", "let s = \"hi {name}!\"\n");
    assert_canonical("let s = \"a\\nb\\tc\"", "let s = \"a\\nb\\tc\"\n");
    assert_canonical("let s = \"\\{lit\\}\"", "let s = \"\\{lit\\}\"\n");
    assert_canonical("let s = \"{(a + b) * 2}\"", "let s = \"{(a + b) * 2}\"\n");
    assert_canonical("let s = \"{ {a: 1} }\"", "let s = \"{{ a: 1 }}\"\n");
    assert_canonical(
        "let s = r\"no\\nescape {interp}\"",
        "let s = r\"no\\nescape {interp}\"\n",
    );
    // Fenced: dedent, interpolation, trailing newline; the canonical form of an escapeable
    // string is short (newlines written as `\n`).
    let fenced = "let s = ```\n    line one\n    line {two}\n  ```";
    assert_eq!(canonical(fenced), "let s = \"line one\\nline {two}\\n\"\n");
    // A fenced string whose content is only backticks and newlines is canonicalised short too.
    let ticks = "let s = ````\n```\n{code}\n```\n````";
    let out = canonical(ticks);
    assert_eq!(out, "let s = \"```\\n{code}\\n```\\n\"\n");
    // A raw carriage return (or any control character other than tab/newline) has no canonical
    // form in a non-raw string: rejected with E_PARSE (fuzz artifact c0091919, ORD-110).
    let cr = "let s = ```\na\r\nb\n```";
    assert_eq!(
        parse(cr).expect_err("CR in string is E_PARSE").code(),
        ErrorCode::Parse
    );
    assert!(parse("let s = \"a\u{1}b\"").is_err());
    // Raw fenced.
    let raw = "let s = r```\n  a {b}\n  c \\n\n  ```";
    assert_eq!(canonical(raw), "let s = r```\na {b}\nc \\n\n```\n");
    assert_roundtrip("let s = \"hi {name}!\"");
    assert_roundtrip(fenced);
    assert_roundtrip(ticks);
    assert_roundtrip(raw);
}

#[test]
fn precedence_goldens() {
    assert_eq!(canonical("a or b and c"), "a || b && c\n");
    assert_eq!(canonical("a ∨ b ∧ c"), "a || b && c\n");
    assert_eq!(canonical("a && b || c"), "a && b || c\n");
    assert_eq!(canonical("a & b | c"), "a & b | c\n");
    assert_eq!(canonical("a == b && c == d"), "a == b && c == d\n");
    assert_eq!(canonical("a + b * c"), "a + b * c\n");
    assert_eq!(canonical("(a + b) * c"), "(a + b) * c\n");
    assert_eq!(canonical("a - (b - c)"), "a - (b - c)\n");
    assert_eq!(canonical("a - b - c"), "a - b - c\n");
    assert_eq!(canonical("a * b == c + d"), "a * b == c + d\n");
    assert_eq!(canonical("a |> f |> g"), "a |> f |> g\n");
    assert_eq!(canonical("a -> f"), "a |> f\n");
    assert_eq!(canonical("a ▷ f(x)"), "a |> f(x)\n");
    assert_eq!(canonical("a + 1 |> f"), "a + 1 |> f\n");
    assert_eq!(canonical("!a && -b"), "!a && -b\n");
    assert_eq!(canonical("not a"), "!a\n");
    assert_eq!(canonical("¬a"), "!a\n");
    assert_eq!(canonical("a == b == c"), "a == b == c\n");
    assert_eq!(canonical("a in xs"), "a in xs\n");
    assert_eq!(canonical("a ∈ xs"), "a in xs\n");
    assert_eq!(canonical("a != b"), "a != b\n");
    assert_eq!(canonical("a ≠ b"), "a != b\n");
    assert_eq!(canonical("a >= b"), "a >= b\n");
    assert_eq!(canonical("a ≥ b"), "a >= b\n");
    assert_eq!(canonical("a <= b"), "a <= b\n");
    assert_eq!(canonical("a ≤ b"), "a <= b\n");
    assert_eq!(canonical("a ~= /x/"), "a ~= /x/\n");
    assert_eq!(canonical("a ≃ /x/"), "a ~= /x/\n");
    assert_eq!(canonical("a !~ /x/"), "a !~ /x/\n");
    assert_eq!(canonical("a ≄ /x/"), "a !~ /x/\n");
    assert_eq!(canonical("a == b"), "a == b\n");
    assert_eq!(canonical("a ≡ b"), "a == b\n");
    assert_eq!(canonical("x ≔ 1"), "x = 1\n");
    assert_eq!(canonical("a && b"), "a && b\n");
    assert_eq!(canonical("a ⇒ a"), "a => a\n");
}

#[test]
fn postfix_goldens() {
    assert_eq!(canonical("a.b"), "a.b\n");
    assert_eq!(canonical("a.b(1, 2)"), "a.b(1, 2)\n");
    assert_eq!(canonical("a.b.c"), "a.b.c\n");
    assert_eq!(canonical("f(x)"), "f(x)\n");
    assert_eq!(canonical("x.(\"len\")"), "x.(\"len\")\n");
    assert_eq!(canonical("x.(len)"), "x.(len)\n");
    assert_eq!(canonical("x@prev"), "x@prev\n");
    assert_eq!(canonical("x@\"desc\""), "x@\"desc\"\n");
    assert_eq!(canonical("x~set(1)"), "x~set(1)\n");
    assert_eq!(canonical("x~reload"), "x~reload\n");
    assert_eq!(canonical("xs[0]"), "xs[0]\n");
    assert_eq!(canonical("xs[1..3]"), "xs[1..3]\n");
    assert_eq!(canonical("xs[..3]"), "xs[..3]\n");
    assert_eq!(canonical("xs[1..]"), "xs[1..]\n");
    assert_eq!(canonical("env[X = 1, Y]"), "env[X = 1, Y]\n");
    assert_eq!(canonical("a.b(x)[0]@f~r"), "a.b(x)[0]@f~r\n");
}

#[test]
fn redirects_goldens() {
    assert_eq!(canonical("run > out.txt"), "run > out.txt\n");
    assert_eq!(canonical("run >> out.txt"), "run >> out.txt\n");
    assert_eq!(canonical("run !> err.log"), "run !> err.log\n");
    assert_eq!(canonical("run !>> err.log"), "run !>> err.log\n");
    assert_eq!(canonical("run :> both.log"), "run :> both.log\n");
    assert_eq!(canonical("run :>> both.log"), "run :>> both.log\n");
    assert_eq!(canonical("run < in.txt"), "run < in.txt\n");
    assert_eq!(
        canonical("{ a; b } > out.txt"),
        "{\n  a\n  b\n} > out.txt\n"
    );
    assert_eq!(
        canonical("run > \"a.txt\" < \"b.txt\""),
        "run > \"a.txt\" < \"b.txt\"\n"
    );
    assert_eq!(canonical("x = (a > b)"), "x = a > b\n");
    assert_eq!(canonical("if a > b { a }"), "if a > b {\n  a\n}\n");
}

#[test]
fn lambdas_patterns_env() {
    assert_eq!(
        canonical("files |> filter(f => f.ext == \"md\")"),
        "files |> filter(f => f.ext == \"md\")\n"
    );
    assert_eq!(
        canonical("map((a, b = 2) => a + b)"),
        "map((a, b = 2) => a + b)\n"
    );
    assert_eq!(canonical("f(x => x + 1)"), "f(x => x + 1)\n");
    assert_eq!(canonical("let x = FOO"), "let x = FOO\n");
    assert_eq!(
        canonical("x = env.FOO@universal"),
        "x = env.FOO@universal\n"
    );
    assert_eq!(
        canonical("match x { \"a\" => 1, 2 => 2, b => b, _ => 0 }"),
        "match x {\n  \"a\" => 1\n  2 => 2\n  b => b\n  _ => 0\n}\n"
    );
    assert_eq!(
        canonical("match x { -1 => 0 }"),
        "match x {\n  -1 => 0\n}\n"
    );
    assert_roundtrip("match x { \"a\" => 1, 2 => 2, b => b, _ => 0 }");
    assert_roundtrip("files |> filter(f => f.ext == \"md\")");
}

#[test]
fn statements_roundtrip() {
    for src in [
        "let x = 1",
        "fn greet(name, greeting = \"hello\") {\n  \"{greeting}, {name}\"\n}",
        "export fn files.markdowns(dir = \".\") {\n  dir\n}",
        "if a == 1 {\n  x\n} else if a == 2 {\n  y\n} else {\n  z\n}",
        "for f in files.all {\n  f\n}",
        "while x < 3 {\n  x += 1\n}",
        "set env.FOO = \"v\"",
        "FOO = \"v\"",
        "x.y += 2",
        "a.b(x)[0]@f~r",
        "bin.grep(-la, x)",
        "run > out.txt",
        "{ a; b } > out.txt",
        "env[X = 1, Y]",
        "x = (a > b)",
        "let s = /x/",
        "let l = [[1], [2, 3]]",
        "let m = { a: { b: 1 } }",
        // Fuzz regressions (ORD-110/110b): a unary-minus argument that must not re-lex as a
        // flag atom; a pipeline is not an assignment target (rejected in `fuzz_regressions`).
        "let x = bin.echo(- 1, - y)",
        "let z = f(--flag, -2)",
        "let s = xs[1 ‥+3]",
        "let t = a == b..c",
        "let u = (1..)..2",
        "let p = ..1..2",
        "let q = ..(a == b)..",
        "let r2 = ..x.y",
        "dibi bo -co ~act",
    ] {
        assert_roundtrip(src);
    }
}

#[test]
fn errors_have_code_span_and_hint() {
    let payload = parse_error("let = 1");
    assert!(payload.span.is_some(), "span missing: {payload:?}");
    assert!(payload.hint.is_some(), "hint missing: {payload:?}");
    let span = payload.span.unwrap();
    assert_eq!((span.line, span.col), (1, 5), "{payload:?}");

    let payload = parse_error("let x = 1\nlet y = ");
    let span = payload.span.expect("span");
    assert_eq!(span.line, 2, "{payload:?}");

    for src in [
        "import x",
        "try { a }",
        "fn f<T>(x) { x }",
        "foo!()",
        "a <<EOF",
        "a <<< b",
        "let x = \"unterminated",
        "let x = \"a\nb\"",
        "let x = /unterminated",
        "let x = 'unterminated",
        "let x = ```\nno closing fence\n",
        "let x = \"\\q\"",
        "let x = 1abc",
        "}",
        "let x =",
        "(1 + 2",
        "[1, 2",
        "{ a: }",
        "let x = 1 2",
        "fn f( { }",
    ] {
        let payload = parse_error(src);
        assert!(payload.span.is_some(), "no span for {src:?}: {payload:?}");
        assert!(payload.hint.is_some(), "no hint for {src:?}: {payload:?}");
    }
}

#[test]
fn error_spans_point_at_the_offence() {
    let payload = parse_error("let x = 1\nlet y = 1 +");
    let span = payload.span.expect("span");
    assert_eq!(span.line, 2);
    let payload = parse_error("match x {");
    assert!(payload.span.is_some());
    let payload = parse_error("let x = \"a\\q\"");
    let span = payload.span.expect("span");
    assert_eq!(span.line, 1);
    assert_eq!(span.col, 11, "escape starts at col 11: {payload:?}");
}

#[test]
fn call_arguments_are_full_expressions() {
    // CI counterexample (run 52682152913): a call argument is a full expr (§8.2), so a pipeline
    // whose head is unary negation parses, round-trips and is idempotent.
    let ci = "set env.FOO = f(-true |> f(0))";
    assert_canonical(ci, "set env.FOO = f(- true |> f(0))\n");
    assert_roundtrip(ci);
    assert_roundtrip("f(a, b |> g)");
    assert_roundtrip("let y = f(x => x + 1)");
    assert_roundtrip("f(a and b || c, x == y)");
}

#[test]
fn depth_bound_is_64_and_never_overflows() {
    let ok = format!("let x = {}1{}", "(".repeat(60), ")".repeat(60));
    assert!(parse(&ok).is_ok(), "60 levels must parse");
    let deep = format!("let x = {}1{}", "(".repeat(80), ")".repeat(80));
    let payload = parse_error(&deep);
    assert!(
        payload.message.contains("nesting too deep"),
        "message: {}",
        payload.message
    );
    assert!(payload.span.is_some());
    let braces = format!("{}{}", "{".repeat(80), "}".repeat(80));
    let payload = parse_error(&braces);
    assert!(payload.message.contains("nesting too deep"));
    let arrays = format!("let x = {}1{}", "[".repeat(80), "]".repeat(80));
    let payload = parse_error(&arrays);
    assert!(payload.message.contains("nesting too deep"));
    // Very long flat chains iterate (no recursion): 5000 additions parse fine.
    // Long chains are depth-counted, not recursed: 60 terms parse, 5000 is a bounded error.
    let mut chain60 = String::from("let x = 1");
    for _ in 0..60 {
        chain60.push_str(" + 1");
    }
    assert!(parse(&chain60).is_ok(), "60 additions must parse");
    // A longer chain is E_PARSE.
    let chain = {
        let mut s = String::from("let x = 1");
        for _ in 0..5000 {
            s.push_str(" + 1");
        }
        s
    };
    let payload = parse_error(&chain);
    assert!(payload.message.contains("nesting too deep"), "{payload:?}");
    // A flood of unary `!` is bounded the same way, never a stack overflow.
    let bangs = format!("let x = {}true", "!".repeat(5000));
    let payload = parse_error(&bangs);
    assert!(payload.message.contains("nesting too deep"), "{payload:?}");
    // A flood of postfix steps is bounded too.
    let mut steps = String::from("let x = a");
    for _ in 0..5000 {
        steps.push_str(".b");
    }
    let payload = parse_error(&steps);
    assert!(payload.message.contains("nesting too deep"), "{payload:?}");
    // Nested string interpolations are bounded in the lexer as well.
    let mut nested = String::from("let x = \"a");
    for _ in 0..200 {
        nested.push_str("{ \"");
    }
    nested.push('x');
    for _ in 0..200 {
        nested.push_str("\" }");
    }
    nested.push('"');
    let err = parse(&nested).expect_err("deep interpolation nesting");
    assert_eq!(err.code(), ErrorCode::Parse);
}

#[test]
fn size_bound_and_bytes() {
    let big = " ".repeat(MAX_SOURCE_BYTES + 1);
    let err = parse(&big).expect_err("over the cap");
    assert_eq!(err.code(), ErrorCode::TooLarge);
    let ok = parse(&" ".repeat(MAX_SOURCE_BYTES)).expect("at the cap");
    assert!(ok.stmts.is_empty());
    let err = parse_bytes(&[b'l', b'e', b't', b' ', 0xff]).expect_err("not utf-8");
    assert_eq!(err.code(), ErrorCode::Encoding);
    let ok = parse_bytes(b"let x = 1").expect("utf-8 bytes");
    assert_eq!(ok.stmts.len(), 1);
}

#[test]
fn spans_track_lines_and_columns() {
    let src = "let x = 1\nlet y = \"a\"\n";
    let program = parse(src).unwrap();
    assert_eq!(program.stmts.len(), 2);
    let first = &program.stmts[0];
    assert_eq!((first.span.line, first.span.col), (1, 1));
    assert_eq!(first.span.start, 0);
    let second = &program.stmts[1];
    assert_eq!((second.span.line, second.span.col), (2, 1));
    assert_eq!(second.span.start, 10);
    // The string's span covers the quotes.
    let codex_lang::StmtKind::Let { value, .. } = &second.kind else {
        panic!("expected let");
    };
    let ExprKind::Str(_) = &value.kind else {
        panic!("expected str");
    };
    assert_eq!(value.span.start, 18);
    assert_eq!(value.span.end, 21);
    assert_eq!(value.span.col, 9);
}
