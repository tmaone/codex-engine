//! T117 INV11 adversarial/property corpus: every divergent program is bounded by the
//! `EvalBudget` (depth, steps, heap, deadline), yields `E_BUDGET` with a span, never panics and
//! never allocates past the cap; deterministic programs return the identical outcome twice.

use std::time::{Duration, Instant};

use codex_lang::{
    Ctx, DEFAULT_MAX_HEAP_BYTES, DEFAULT_MAX_STEPS, EvalBudget, EvalErrorCode, EvalValue,
    ProgramOutcome, evaluate_program, parse,
};

fn parse_ok(src: &str) -> codex_lang::Program {
    parse(src).unwrap_or_else(|error| panic!("parse failed for `{src}`: {error:?}"))
}

fn run_with(src: &str, budget: EvalBudget) -> (ProgramOutcome, u64, usize) {
    let program = parse_ok(src);
    let mut ctx = Ctx::with_budget(budget);
    let outcome = evaluate_program(&program, &mut ctx);
    (outcome, ctx.meter().steps(), ctx.meter().heap_used())
}

fn budget_error(outcome: &ProgramOutcome) -> (EvalErrorCode, String) {
    match &outcome.error {
        Some(error) => {
            assert!(
                error.span.is_some(),
                "E_BUDGET must carry a span: {error:?}"
            );
            (error.code, error.message.clone())
        }
        None => panic!("expected E_BUDGET, got value {:?}", outcome.value),
    }
}

fn assert_budget(src: &str, budget: EvalBudget, needle: &str) -> (ProgramOutcome, u64, usize) {
    let started = Instant::now();
    let (outcome, steps, heap) = run_with(src, budget);
    let elapsed = started.elapsed();
    let (code, message) = budget_error(&outcome);
    assert_eq!(code, EvalErrorCode::Budget, "message: {message}");
    assert!(
        message.contains(needle),
        "expected `{needle}` in `{message}`"
    );
    assert!(
        elapsed < Duration::from_secs(5),
        "budget breach took {elapsed:?}"
    );
    (outcome, steps, heap)
}

#[test]
fn inv11_unbounded_recursion_hits_depth_budget_and_is_deterministic() {
    let src = "fn f(n) {\n  f(n + 1)\n}\nf(0)";
    let budget = EvalBudget::default();
    let (first, _, _) = assert_budget(src, budget, "depth");
    let (second, _, _) = run_with(src, budget);
    assert_eq!(
        first, second,
        "same program + same budget must yield the same outcome"
    );
    assert_eq!(outcome_display(&first), outcome_display(&second));
}

fn outcome_display(outcome: &ProgramOutcome) -> String {
    format!("{:?}|{:?}", outcome.value, outcome.error)
}

#[test]
fn inv11_infinite_while_hits_step_budget_and_is_deterministic() {
    let src = "while true {\n}";
    let budget = EvalBudget::default().with_max_steps(5_000);
    let (first, steps, _) = assert_budget(src, budget, "steps");
    assert!(steps >= 5_000, "steps={steps}");
    let (second, second_steps, _) = run_with(src, budget);
    assert_eq!(first, second);
    assert_eq!(steps, second_steps);
}

#[test]
fn inv11_nested_loop_step_bomb_hits_step_budget_and_is_deterministic() {
    let src = "for i in [1, 2, 3, 4, 5, 6, 7, 8, 9, 10] {\n  for j in [1, 2, 3, 4, 5, 6, 7, 8, 9, 10] {\n    for k in [1, 2, 3, 4, 5, 6, 7, 8, 9, 10] {\n      1\n    }\n  }\n}";
    let budget = EvalBudget::default().with_max_steps(1_000);
    let (first, _, _) = assert_budget(src, budget, "steps");
    let (second, _, _) = run_with(src, budget);
    assert_eq!(first, second);
}

#[test]
fn inv11_list_heap_bomb_stays_within_the_cap() {
    let src = "let xs = [1, 2, 3, 4]\nwhile true {\n  xs = xs + xs\n}";
    let budget = EvalBudget::default().with_max_heap_bytes(4_096);
    let (first, _, heap) = assert_budget(src, budget, "heap");
    assert!(heap <= 4_096, "heap accounted {heap} > 4096");
    let (second, _, second_heap) = run_with(src, budget);
    assert_eq!(first, second);
    assert_eq!(heap, second_heap);
}

#[test]
fn inv11_string_blowup_stays_within_the_cap() {
    let src = "let s = \"abcdefgh\"\nwhile true {\n  s = s + s\n}";
    let budget = EvalBudget::default().with_max_heap_bytes(4_096);
    let (first, _, heap) = assert_budget(src, budget, "heap");
    assert!(heap <= 4_096, "heap accounted {heap} > 4096");
    let (second, _, second_heap) = run_with(src, budget);
    assert_eq!(first, second);
    assert_eq!(heap, second_heap);
}

#[test]
fn inv11_map_blowup_stays_within_the_cap() {
    let src = "let m = {a: 1}\nwhile true {\n  m = {x: m}\n}";
    let budget = EvalBudget::default().with_max_heap_bytes(4_096);
    let (first, _, heap) = assert_budget(src, budget, "heap");
    assert!(heap <= 4_096, "heap accounted {heap} > 4096");
    let (second, _, second_heap) = run_with(src, budget);
    assert_eq!(first, second);
    assert_eq!(heap, second_heap);
}

#[test]
fn inv11_deep_expression_nesting_is_parser_bounded_not_a_crash() {
    let deep_parens = format!("{}1{}", "(".repeat(300), ")".repeat(300));
    let error = parse(&deep_parens).expect_err("deep parentheses must be E_PARSE");
    assert_eq!(error.code(), codex_proto::ErrorCode::Parse);
    assert!(error.to_payload().message.contains("nesting too deep"));

    let deep_sum = format!("{}1", "1 + ".repeat(2_000));
    let error = parse(&deep_sum).expect_err("deep binary nesting must be E_PARSE");
    assert_eq!(error.code(), codex_proto::ErrorCode::Parse);
    assert!(error.to_payload().message.contains("nesting too deep"));

    // A reasonable nested expression still evaluates under the default budget.
    let ok = format!("{}1{}", "(".repeat(20), ")".repeat(20));
    let (outcome, _, _) = run_with(&ok, EvalBudget::default());
    assert!(outcome.error.is_none(), "{:?}", outcome.error);
    assert_eq!(outcome.value, EvalValue::Int(1));
}

#[test]
fn inv11_tiny_deadline_hits_deadline_budget() {
    let deadline = Instant::now() + Duration::from_millis(20);
    let budget = EvalBudget::default()
        .with_max_steps(5_000_000)
        .with_deadline(deadline);
    let src = "let n = 0\nwhile true {\n  n = n + 1\n}";
    let (outcome, steps, _) = assert_budget(src, budget, "deadline");
    assert!(steps > 0, "deadline checked after at least one step");
    let (again, _, _) = run_with(
        src,
        EvalBudget::default()
            .with_max_steps(5_000_000)
            .with_deadline(Instant::now() + Duration::from_millis(20)),
    );
    let (again_code, _) = budget_error(&again);
    assert_eq!(again_code, EvalErrorCode::Budget);
    let (first_code, _) = budget_error(&outcome);
    assert_eq!(first_code, EvalErrorCode::Budget);
}

#[test]
fn inv11_reasonable_exit_script_logic_finishes_within_default_budget() {
    let src = r#"
let rows = "-rw-r--r-- 1 u g 10 Dec 30 12:00 small.log\n-rw-r--r-- 1 u g 30 Dec 30 12:00 spaced name.log\n-rw-r--r-- 1 u g 60 Dec 30 12:00 large.log\n-rw-r--r-- 1 u g 100 Dec 30 12:00 biggest.log\n-rw-r--r-- 1 u g 200 Dec 30 12:00 medium.txt\n".lines()
let entry = /^-.*?\s+(\d+)\s+\S+\s+\S+\s+(\d+)\s+\S+\s+\d+\s+\S+\s+(.+)$/
let parsed = rows |> map(line => line.match(entry)) |> filter(m => m)
let files = parsed |> map(m => { name: m[3], size: parse.json(m[2]) }) |> sort(by = f => f.size)
let log_name = /\.log$/
let logs = files |> filter(f => f.name.re_match(log_name))
let names = logs |> map(f => f.name)
names |> join(sep = ",")
"#;
    let budget = EvalBudget::default();
    assert_eq!(budget.max_steps, DEFAULT_MAX_STEPS);
    assert_eq!(budget.max_heap_bytes, DEFAULT_MAX_HEAP_BYTES);
    let started = Instant::now();
    let (first, steps, heap) = run_with(src, budget);
    let elapsed = started.elapsed();
    assert!(first.error.is_none(), "{:?}", first.error);
    assert_eq!(
        first.value,
        EvalValue::Str("small.log,spaced name.log,large.log,biggest.log".into())
    );
    assert!(steps > 0 && steps < 100_000, "steps={steps}");
    assert!(heap > 0 && heap < DEFAULT_MAX_HEAP_BYTES, "heap={heap}");
    assert!(
        elapsed < Duration::from_secs(2),
        "reasonable program took {elapsed:?}"
    );
    let (second, second_steps, second_heap) = run_with(src, budget);
    assert_eq!(first, second);
    assert_eq!(steps, second_steps);
    assert_eq!(heap, second_heap);
}
