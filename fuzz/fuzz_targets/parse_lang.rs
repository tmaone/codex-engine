//! cargo-fuzz target `parse_lang` (M1.5-DoR D1, ORD-110).
//!
//! Arbitrary bytes go through the codex-lang front end: `parse_bytes` (invalid UTF-8 is
//! `E_ENCODING`, valid UTF-8 is parsed) and, when the parse succeeds, the canonical writer is
//! checked for its round-trip properties:
//!
//! - never panic on any input (any `Result` is fine; a panic aborts the fuzz process);
//! - `write_canonical(ast)` re-parses;
//! - the writer is idempotent: `write(parse(write(ast))) == write(ast)`;
//! - the re-parsed AST equals the original modulo spans (checked through the canonical text
//!   plus Debug-without-spans, the same comparison the property tests use).
//!
//! A crash artifact lands in `fuzz/artifacts/parse_lang/` (git-ignored).

#![no_main]

use libfuzzer_sys::fuzz_target;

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

fuzz_target!(|data: &[u8]| {
    match codex_lang::parse_bytes(data) {
        Ok(program) => {
            let written = codex_lang::write_canonical(&program);
            let again = codex_lang::parse(&written)
                .unwrap_or_else(|err| panic!("canonical output failed to re-parse: {err:?}\n{written}"));
            assert_eq!(
                codex_lang::write_canonical(&again),
                written,
                "canonical writer must be idempotent"
            );
            assert_eq!(
                unspanned(&program),
                unspanned(&again),
                "AST must survive the round trip modulo spans"
            );
        }
        Err(_) => {
            // Invalid UTF-8 -> E_ENCODING, syntax errors -> E_PARSE: both are fine.
        }
    }
});
