//! Named regression tests for every `parse_lang` fuzz artifact (ORD-110b).
//!
//! Each artifact in `fuzz/artifacts/parse_lang/` was minimised/triaged in ORD-110 and pinned as a
//! curated seed in `tests/seeds/parse_lang/`; these tests name the distinct bug behind each
//! artifact. An input must parse to a program whose canonical text re-parses and is idempotent, or
//! return `E_PARSE`/`E_ENCODING` with a span — never panic, hang or exceed the bounds.

use codex_lang::{parse, parse_bytes, write_canonical};
use codex_proto::ErrorCode;

fn seed(name: &str) -> &'static [u8] {
    match name {
        "09" => include_bytes!("seeds/parse_lang/seed-09-control-char"),
        "10" => include_bytes!("seeds/parse_lang/seed-10-pipeline-assign"),
        "11" => include_bytes!("seeds/parse_lang/seed-11-open-range"),
        "12" => include_bytes!("seeds/parse_lang/seed-12-prefix-ranges"),
        "13" => include_bytes!("seeds/parse_lang/seed-13-dots"),
        "14" => include_bytes!("seeds/parse_lang/seed-14-parens-removed"),
        "15" => include_bytes!("seeds/parse_lang/seed-15-cmd-flag-boundary"),
        "16" => include_bytes!("seeds/parse_lang/seed-16-cmd-paren-arg"),
        "17" => include_bytes!("seeds/parse_lang/seed-17-facet-newline"),
        "18" => include_bytes!("seeds/parse_lang/seed-18-empty-facet"),
        "19" => include_bytes!("seeds/parse_lang/seed-19-raw-cr"),
        "20" => include_bytes!("seeds/parse_lang/seed-20-fence-lines"),
        "21" => include_bytes!("seeds/parse_lang/seed-21-fence-redirect"),
        "22" => include_bytes!("seeds/parse_lang/seed-22-lambda-assign-target"),
        "23" => include_bytes!("seeds/parse_lang/seed-23-cmd-range-flag"),
        "24" => include_bytes!("seeds/parse_lang/seed-24-cmd-unary-args"),
        "25" => include_bytes!("seeds/parse_lang/seed-25-cmd-ident-paren-arg"),
        "26" => include_bytes!("seeds/parse_lang/seed-26-deep-unary-chain"),
        "27" => include_bytes!("seeds/parse_lang/seed-27-cmd-arg-action"),
        "28" => include_bytes!("seeds/parse_lang/seed-28-cmd-string-tilde"),
        "29" => include_bytes!("seeds/parse_lang/seed-29-cmd-bracket-arg"),
        "30" => include_bytes!("seeds/parse_lang/seed-30-cmd-unary-action-arg"),
        "31" => include_bytes!("seeds/parse_lang/seed-31-stmt-comparison-gt"),
        "32" => include_bytes!("seeds/parse_lang/seed-32-deep-range-chain"),
        "33" => include_bytes!("seeds/parse_lang/seed-33-open-redirect-lambda"),
        "34" => include_bytes!("seeds/parse_lang/seed-34-deep-prefix-range"),
        "35" => include_bytes!("seeds/parse_lang/seed-35-nested-gt-statement"),
        "36" => include_bytes!("seeds/parse_lang/seed-36-block-inner-redirect"),
        "37" => include_bytes!("seeds/parse_lang/seed-37-lambda-annotation"),
        "38" => include_bytes!("seeds/parse_lang/seed-38-timeout-param-annotation"),
        other => panic!("unknown seed {other}"),
    }
}

/// The fuzz target's invariants: parse or a coded error with span; on success, the canonical text
/// re-parses to the same canonical text.
fn check(bytes: &[u8]) {
    match parse_bytes(bytes) {
        Ok(program) => {
            let written = write_canonical(&program);
            let again = parse(&written).unwrap_or_else(|err| {
                panic!("canonical text failed to re-parse: {err:?}\n{written}")
            });
            assert_eq!(
                write_canonical(&again),
                written,
                "canonical writer must be idempotent"
            );
        }
        Err(err) => {
            assert!(
                matches!(err.code(), ErrorCode::Parse | ErrorCode::Encoding),
                "unexpected error code: {:?}",
                err.code()
            );
            if err.code() == ErrorCode::Parse {
                assert!(
                    err.to_payload().span.is_some(),
                    "parse error without a span"
                );
            }
        }
    }
}

#[test]
fn control_character_in_string_has_a_span() {
    // crash-c0091919…: control byte inside a string literal is refused with E_PARSE + span.
    let bytes = seed("09");
    let err = parse_bytes(bytes).expect_err("control byte must be refused");
    assert_eq!(err.code(), ErrorCode::Parse);
    assert!(err.to_payload().span.is_some());
}

#[test]
fn pipeline_is_not_an_assignment_target() {
    // crash-3e7d08b5…: `PATH |> joi |> joio(":") = …` is not an assignment: the left side must
    // be a cell path, so it is E_PARSE with a span.
    let err = parse_bytes(seed("10")).expect_err("pipeline target must be refused");
    assert_eq!(err.code(), ErrorCode::Parse);
    assert!(err.to_payload().span.is_some());
}

#[test]
fn open_range_slice_roundtrips() {
    // crash-4a7a1227…: open-ended range slices (`xs[1 ‥+3]`, `a == b..c`, `(1..)..2`).
    check(seed("11"));
}

#[test]
fn prefix_range_roundtrips() {
    // crash-15aa036b…: prefix `..` ranges keep their association through the canonical writer.
    check(seed("12"));
}

#[test]
fn dots_after_binding_roundtrip() {
    // crash-16d249e2…: `..` in unary position followed by a postfix step, depth-counted.
    check(seed("13"));
}

#[test]
fn parentheses_are_not_ast_nodes_roundtrip() {
    // crash-e15a1a79…: `ar-r-oʚ` is arithmetic, not a command; the writer parenthesises only
    // where precedence needs it, so the re-parsed AST matches.
    check(seed("14"));
}

#[test]
fn command_flag_boundary_roundtrips() {
    // crash-5f0b15d3…: `dibi bo~… -co` keeps the flag as a separate argument and the action
    // before it; the canonical argument order does not swallow it as subtraction.
    check(seed("15"));
}

#[test]
fn command_parenthesised_argument_roundtrips() {
    // crash-83f7d572…: a parenthesised binary expression as a command argument.
    check(seed("16"));
}

#[test]
fn facet_newline_roundtrips() {
    // crash-101d14d5…: a facet string carrying a newline is escaped in the canonical form.
    check(seed("17"));
}

#[test]
fn empty_facet_roundtrips() {
    // crash-f09f0633…: an empty facet string is a plain string, not an interpolation error.
    check(seed("18"));
}

#[test]
fn raw_string_with_cr_roundtrips() {
    // crash-9818a22f…: a raw short string containing CR stays short in canonical form.
    check(seed("19"));
}

#[test]
fn fenced_string_command_continuation_roundtrips() {
    // crash-948f62ce…: a fenced string argument followed by a command action; the closing fence
    // ends its line and a single newline is a continuation inside the command statement.
    check(seed("20"));
}

#[test]
fn nested_gt_comparison_statement_is_grouped() {
    // crash-391d817c…: a `>` comparison nested inside an `&&` expression statement is grouped,
    // so the statement-level parser does not cut it into a redirect.
    check(seed("35"));
}

#[test]
fn partial_range_chain_does_not_exceed_depth_bound_on_roundtrip() {
    // crash-9f83dfc9…: prefix ranges are operands and take no parentheses in a binary chain,
    // so a deep chain of `..` ranges with `+` stays within the 64-deep bound.
    check(seed("34"));
}

#[test]
fn lambda_statement_with_redirect_is_grouped() {
    // crash-69225199…: a lambda expression statement whose body has a `>` comparison is
    // parenthesised so the redirect parser does not split it at the comparison.
    check(seed("33"));
}

#[test]
fn deep_range_chain_does_not_exceed_depth_bound_on_roundtrip() {
    // crash-deb8c7c0…: a deep left-associative range chain is written without redundant
    // parentheses, so the canonical text re-parses within the 64-deep bound.
    check(seed("32"));
}

#[test]
fn statement_level_gt_comparison_is_parenthesised() {
    // crash-77705958…: `(w > ww(w))` as an expression statement keeps its parentheses so the
    // canonical text is not re-read as `w` with a `>` redirect.
    check(seed("31"));
}

#[test]
fn command_unary_argument_with_postfix_action_keeps_parentheses() {
    // crash-35f9b099…: a unary-minus argument whose operand has a `~action` postfix step keeps
    // its parentheses, so the step stays a postfix step of the argument.
    check(seed("30"));
}

#[test]
fn command_spaced_bracket_is_a_new_argument_not_an_index() {
    // crash-c6b2a9f1…: `cmd x [q]` is two arguments; a spaced `[` does not continue the
    // preceding argument as an index postfix step.
    check(seed("29"));
}

#[test]
fn command_string_argument_with_tilde_is_not_parenthesised() {
    // crash-1275f591…: a string argument containing `~` stays a plain argument; parenthesising
    // it after the verb would turn the command into a call expression.
    check(seed("28"));
}

#[test]
fn command_argument_with_postfix_action_keeps_its_parentheses() {
    // crash-4949340d…: a command argument whose expression has a `~action` postfix step is
    // parenthesised so the step stays a postfix step of the argument, not an action of the
    // command, and the canonical text is idempotent.
    check(seed("27"));
}

#[test]
fn deep_unary_chain_does_not_exceed_depth_bound_on_roundtrip() {
    // crash-27ec90cc…: a long unary-minus chain stays within the depth bound and its canonical
    // text re-parses to the same canonical text.
    check(seed("26"));
}

#[test]
fn command_ident_then_parenthesised_argument_is_not_a_call() {
    // crash-85ce90d7…: `f f (-f)` is a command with two arguments; a spaced `(` after an
    // identifier argument does not turn it into a call `f(-f)`.
    check(seed("25"));
}

#[test]
fn command_unary_minus_arguments_roundtrip() {
    // crash-c2cb6a41…: runs of unary-minus command arguments are parenthesised in canonical
    // form so they neither re-lex as flags nor merge with a preceding prefix range.
    check(seed("24"));
}

#[test]
fn command_prefix_range_then_flag_does_not_merge() {
    // crash-9463026e…: `..` (empty prefix range) followed by `-BBjj` stays two command arguments;
    // the flag is not the range end, so the canonical text is idempotent.
    check(seed("23"));
}

#[test]
fn lambda_is_not_an_assignment_target() {
    // crash-8d1a593b…: `ggg => (g > w) = …` was parsed as an assignment to a lambda; the left
    // side must be a cell path, so this is E_PARSE with a span.
    let bytes = seed("22");
    let err = parse_bytes(bytes).expect_err("lambda target must be refused");
    assert_eq!(err.code(), ErrorCode::Parse);
    assert!(err.to_payload().span.is_some());
}

#[test]
fn block_containing_an_inner_redirect_is_not_grouped_into_a_map() {
    // crash-c385f17e…: a block whose nested statement is `{haaa} < 0` must stay a statement-level
    // block; wrapping it in `(...)` makes `({` read as a map literal and the canonical text fails
    // to re-parse ("expected `:`, found a newline").
    check(seed("36"));
}

#[test]
fn single_param_lambda_keeps_its_annotation_in_canonical_form() {
    // crash-91c7d47d…: the single-parameter shorthand `x => …` must not drop an annotation
    // `(ggg: V>w) => g`; writing `ggg => g` reparses with annotation None.
    check(seed("37"));
}

#[test]
fn unclosed_param_annotation_ends_at_eof_instead_of_looping() {
    // timeout-a4786b2c…: an unclosed `(` whose parameter annotation contains a `{…}` with a `)`
    // inside it made `paren_followed_by_arrow` see `=>` after the balanced paren; the annotation
    // scan then consumed `=>PW` and spun on Eof forever. It must return E_PARSE with a span.
    let started = std::time::Instant::now();
    check(seed("38"));
    assert!(
        started.elapsed() < std::time::Duration::from_secs(2),
        "timed-out input took {:?}",
        started.elapsed()
    );
}

#[test]
fn fenced_string_line_then_redirect_like_input_is_not_a_comparison() {
    // crash-a0b4d6fd…: a fenced string followed by a newline and `<W` is not `<` comparison; at
    // statement level `<` starts a redirect (or an invalid statement), never an infix operator
    // after a fenced string's newline.
    check(seed("21"));
}
