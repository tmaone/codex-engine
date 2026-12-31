//! The Codex language front end (M1.5-DoR D1): lexer, parser for the §8.2 grammar with the v3.9
//! additions (SR-01…SR-04, SR-06), an AST with a `Span` on every node, parse errors as
//! `codex_proto::CodexError` (`E_PARSE` + span + hint), and the canonical ASCII writer.
//!
//! Entry points:
//!
//! * [`parse`] — source text to [`Program`]; `E_PARSE` (with span and hint) on syntax errors,
//!   `E_TOO_LARGE` above [`MAX_SOURCE_BYTES`] (4 MiB, the adapter parse cap), never a panic.
//! * [`parse_bytes`] — the same over raw bytes; invalid UTF-8 is `E_ENCODING`.
//! * [`write_canonical`] — AST to canonical ASCII source; `parse(write_canonical(ast))` equals
//!   `ast` modulo spans, and `write_canonical` of a re-parse is byte-identical (idempotent).
//!
//! Bounds (INV11, §8.8): expressions and blocks nest at most [`MAX_DEPTH`] = 64 deep (a deeper
//! `(((` / `{{{` flood is `E_PARSE` "nesting too deep"); the source is at most
//! [`MAX_SOURCE_BYTES`]; left-associative chains iterate rather than recurse.
//!
//! Decisions recorded in ORD-110's RESULT (the grammar leaves these open):
//!
//! * regex literal: `/…/` in prefix (operand) position, `\/` escapes a slash, no newline;
//!   elsewhere `/` is division. `//` in operand position is the empty regex.
//! * arithmetic precedence: `+ -` (6) and `* / %` (7) bind tighter than `|>` (5), ranges (4) and
//!   comparisons (3), below unary (8) and postfix (9).
//! * flag-like atoms: `-` immediately followed by an ASCII letter, or `--` immediately followed
//!   by an alphanumeric, extends through `[-A-Za-z0-9_.=]` and is accepted only in call /
//!   command argument position (`bin.wc(-l)`, `jsx --json`); elsewhere `-` is unary minus.
//! * comments: `#` to the end of the line (outside strings).
//! * statement-level `>` / `<` begin a redirect; parenthesise a comparison there.
//! * glyph forms and keyword aliases are normalised by the lexer; the canonical writer is
//!   ASCII-only. LaTeX names (`\to` …) are REPL-layer and not in M1.5.
//! * interpolation is AST (`StrPart::Expr`); fenced strings dedent the common leading whitespace
//!   and keep a trailing newline, and a closing fence is at least 3 backticks, longer than any
//!   backtick run in the content.

mod ast;
mod budget;
mod eval;
mod fn_store;
mod host;
mod parser;
mod semantics;
mod span;
mod stdlib;
mod token;
mod value;
mod writer;

use codex_proto::{CodexError, ErrorCode, ErrorPayload};

pub use ast::*;
pub use budget::{
    BudgetMeter, DEADLINE_CHECK_INTERVAL, DEFAULT_MAX_DEPTH, DEFAULT_MAX_HEAP_BYTES,
    DEFAULT_MAX_STEPS, EvalBudget,
};
pub use eval::{
    ClosureBody, ClosureValue, Ctx, Env, ProgramOutcome, estimate_heap, evaluate_expr_in,
    evaluate_program,
};
pub use fn_store::{
    FnDiagnostic, FnEntry, FnNode, FnRegistry, FnSwitch, RESERVED_ROOTS, config_home_from_env,
    export_def, export_program, fn_file_path, fn_root, reserved_root,
};
pub use host::{
    ExternalOutput, Host, IntentCall, IntentReply, SwitchSpec, SwitchTable, SwitchType,
    WriteOutcome,
};
pub use parser::MAX_DEPTH;
pub use semantics::{EmptyScope, Scope, eq_values, evaluate_expr, is_truthy};
pub use span::LineIndex;
pub use value::{
    DurationUnit, DurationValue, EvalError, EvalErrorCode, EvalMap, EvalValue, RegexValue,
    SizeUnit, SizeValue, parse_duration_literal, parse_percent_literal, parse_size_literal,
};
pub use writer::write_canonical;

/// Maximum accepted source size in bytes: 4 MiB (the shared adapter parse cap).
pub const MAX_SOURCE_BYTES: usize = 4 * 1024 * 1024;

fn coded(code: ErrorCode, message: impl Into<String>, hint: &str) -> CodexError {
    let mut payload = ErrorPayload::new(code, message);
    payload.hint = Some(hint.to_string());
    CodexError::Coded(payload)
}

/// Parse a whole program from UTF-8 source text.
///
/// Errors are `codex_proto::CodexError` with code `E_PARSE` (a span and a hint are attached),
/// or `E_TOO_LARGE` when the source exceeds [`MAX_SOURCE_BYTES`].
pub fn parse(src: &str) -> Result<Program, CodexError> {
    if src.len() > MAX_SOURCE_BYTES {
        return Err(coded(
            ErrorCode::TooLarge,
            format!(
                "the source is {} bytes; the parse cap is {MAX_SOURCE_BYTES} bytes",
                src.len()
            ),
            "a script is at most 4 MiB (§8.8)",
        ));
    }
    let line_index = LineIndex::new(src);
    let tokens = token::lex(src, &line_index)?;
    let mut parser = parser::Parser::new(tokens, src, &line_index);
    parser.parse_program()
}

/// Parse from raw bytes: invalid UTF-8 is `E_ENCODING`, otherwise as [`parse`].
pub fn parse_bytes(bytes: &[u8]) -> Result<Program, CodexError> {
    let Ok(text) = std::str::from_utf8(bytes) else {
        return Err(coded(
            ErrorCode::Encoding,
            "the source is not valid UTF-8",
            "scripts are UTF-8; invalid bytes are refused, not transcoded (W5)",
        ));
    };
    parse(text)
}
