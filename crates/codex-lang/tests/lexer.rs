//! Lexer-level tests: spans (lines, character columns), escapes, unicode, numeric suffixes,
//! comments, glyph normalisation.

use codex_lang::{parse, write_canonical};
use codex_proto::ErrorCode;

fn canonical(src: &str) -> String {
    write_canonical(&parse(src).expect("parse"))
}

#[test]
fn columns_are_character_counts_not_bytes() {
    // "é" is two UTF-8 bytes; the span of the following token counts characters.
    let src = "let café = 1\nlet y = “x”";
    let err = parse(src).expect_err("curly quotes are not syntax");
    assert_eq!(err.code(), ErrorCode::Parse);
    let payload = err.to_payload();
    let span = payload.span.expect("span");
    assert_eq!(span.line, 2);
    assert_eq!(
        span.col, 9,
        "the curly quote is the 9th character: {payload:?}"
    );

    let program = parse("let x = \"héllo\"\nlet y = 2\n").expect("unicode in a string");
    assert_eq!(program.stmts.len(), 2);
    assert_eq!(program.stmts[1].span.line, 2);
    assert_eq!(program.stmts[1].span.col, 1);
    // "let x = \"héllo\"" is 15 bytes (é = 2 bytes) but 14 chars; the next line starts at 16.
    assert_eq!(program.stmts[1].span.start, 17);
}

#[test]
fn string_escapes_and_unicode() {
    let program = parse("let s = \"a\\nb\\tc\\\\d\\\"e\\{f\\}g\\n\"").expect("escapes");
    let codex_lang::StmtKind::Let { value, .. } = &program.stmts[0].kind else {
        panic!("let");
    };
    let codex_lang::ExprKind::Str(lit) = &value.kind else {
        panic!("str");
    };
    let codex_lang::StrPart::Lit(text) = &lit.parts[0] else {
        panic!("lit");
    };
    assert_eq!(text, "a\nb\tc\\d\"e{f}g\n");

    // Multi-byte characters in identifiers and fenced content survive.
    assert_eq!(canonical("let π = 3.14159"), "let π = 3.14159\n");
    let fenced = "let s = ```\n  héllo wörld\n  ```";
    assert_eq!(canonical(fenced), "let s = \"héllo wörld\\n\"\n");
}

#[test]
fn numbers_sizes_durations_percents() {
    for src in [
        "let a = 0",
        "let a = 42",
        "let a = 1_000_000",
        "let a = 3.25",
        "let a = 1e9",
        "let a = 2.5e-3",
        "let a = 512B",
        "let a = 4KiB",
        "let a = 4MiB",
        "let a = 2GB",
        "let a = 1TiB",
        "let a = 100ns",
        "let a = 50us",
        "let a = 50µs",
        "let a = 500ms",
        "let a = 2s",
        "let a = 1m30s",
        "let a = 1h30m",
        "let a = 1.5h",
        "let a = 50%",
        "let a = 12.5%",
    ] {
        assert_eq!(canonical(src), format!("{src}\n"), "roundtrip {src}");
    }
    for bad in [
        "let a = 1x",
        "let a = 1m30x",
        "let a = 4MiBs",
        "let a = 10%%",
    ] {
        let err = parse(bad).expect_err(bad);
        assert_eq!(err.code(), ErrorCode::Parse, "{bad}");
        assert!(err.to_payload().span.is_some(), "{bad}");
    }
}

#[test]
fn comments_and_separators() {
    assert_eq!(
        canonical("let x = 1 # trailing\n# whole line\nlet y = 2"),
        "let x = 1\nlet y = 2\n"
    );
    assert_eq!(canonical(";let x = 1;;"), "let x = 1\n");
    assert_eq!(canonical(""), "");
    assert_eq!(canonical("\n\n# only a comment\n\n"), "");
    // A `#` inside a string is not a comment.
    assert_eq!(canonical("let s = \"a # b\""), "let s = \"a # b\"\n");
}

#[test]
fn regex_versus_division_prefix_position() {
    // `/` in operand position starts a regex; elsewhere it is division.
    assert_eq!(canonical("let r = /ab+c/"), "let r = /ab+c/\n");
    assert_eq!(canonical("let x = a / b"), "let x = a / b\n");
    assert_eq!(canonical("let r = f(/x/)"), "let r = f(/x/)\n");
    assert_eq!(canonical("let r = [/a/, /b/]"), "let r = [/a/, /b/]\n");
    assert_eq!(canonical("let x = (a) / b"), "let x = a / b\n");
    assert_eq!(canonical("let q = 7/2"), "let q = 7 / 2\n");
    // `//` in operand position is the empty regex.
    let err = parse("let r = // trailing text").expect_err("`//` is an empty regex, not a comment");
    assert_eq!(err.code(), ErrorCode::Parse);
    let program = parse("let r = //").expect("empty regex");
    assert_eq!(write_canonical(&program), "let r = //\n");
}

#[test]
fn glyphs_are_normalised_to_ascii() {
    let src = "let g = (a ▷ f) ∧ ¬b ∨ c ≠ d\nx ≔ 1\nlet s = xs[1 ‥ 3]\nlet i = y ∈ ys\nf ⇒ f + 1";
    let out = canonical(src);
    assert!(out.contains("a |> f && !b || c != d"), "{out}");
    assert!(out.contains("x = 1"), "{out}");
    assert!(out.contains("xs[1..3]"), "{out}");
    assert!(out.contains("y in ys"), "{out}");
    assert!(!out.contains("→"), "{out}");
    assert!(out.contains("f => f + 1"), "{out}");
    for glyph in [
        '▷', '⇒', '∧', '∨', '⋏', '⋎', '¬', '≠', '≥', '≤', '≡', '≃', '≄', '≔', '∈', '‥',
    ] {
        assert!(
            !out.contains(glyph),
            "canonical output must be ASCII: {out}"
        );
    }
    assert_eq!(canonical("a ⋏ b ⋎ c"), "a & b | c\n");
    assert_eq!(canonical("a ≥ b"), "a >= b\n");
    assert_eq!(canonical("a ≃ /x/"), "a ~= /x/\n");
    assert_eq!(canonical("a ≄ /x/"), "a !~ /x/\n");
    assert_eq!(canonical("a ≡ b"), "a == b\n");
}

#[test]
fn error_payload_shape() {
    let err = parse("let x = ").expect_err("eof");
    assert_eq!(err.code(), ErrorCode::Parse);
    let payload = err.to_payload();
    assert_eq!(payload.code, ErrorCode::Parse);
    assert!(!payload.message.is_empty());
    assert!(payload.hint.is_some());
    let span = payload.span.expect("span");
    assert_eq!(span.line, 1);
    assert!(span.start <= span.end);
}
