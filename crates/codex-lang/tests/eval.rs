//! T112 evaluator tests: statements/control flow, closures, pipelines, booleans, errors and
//! the INV11 budget (steps, depth, heap, deadline, determinism).

use std::time::{Duration, Instant};

use codex_lang::{
    Ctx, EvalBudget, EvalErrorCode, EvalValue, ProgramOutcome, evaluate_program, parse,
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

fn run(src: &str) -> ProgramOutcome {
    let (outcome, _, _) = run_with(src, EvalBudget::default());
    outcome
}

fn value(src: &str) -> EvalValue {
    let outcome = run(src);
    assert!(
        outcome.error.is_none(),
        "expected `{src}` to succeed, got {:?}",
        outcome.error
    );
    outcome.value
}

fn error_code(outcome: &ProgramOutcome) -> EvalErrorCode {
    match &outcome.error {
        Some(error) => {
            assert!(error.span.is_some(), "error has no span: {error:?}");
            error.code
        }
        None => panic!("expected an error, got value {:?}", outcome.value),
    }
}

#[test]
fn let_shadowing_blocks_and_nested_scopes() {
    assert_eq!(value("let x = 1\nlet x = x + 2\nx"), EvalValue::Int(3));
    // A top-level block statement is an expression block: its value is the last expression.
    assert_eq!(
        value("let x = 1\n{\n  let x = 2\n  x\n}"),
        EvalValue::Int(2)
    );
    assert_eq!(value("{\n  let a = 1\n  a + 1\n}"), EvalValue::Int(2));
    // Inner block binding is not visible outside.
    let outcome = run("{\n  let z = 2\n  z\n}\nz");
    assert_eq!(error_code(&outcome), EvalErrorCode::NotFound);
    // Empty block is null; let is null.
    assert_eq!(value("if true {\n} else {\n  1\n}"), EvalValue::Null);
}

#[test]
fn if_else_if_else() {
    assert_eq!(
        value(
            "let a = 2\nif a == 1 {\n  \"one\"\n} else if a == 2 {\n  \"two\"\n} else {\n  \"other\"\n}"
        ),
        EvalValue::Str("two".into())
    );
    assert_eq!(
        value("if 0 {\n  \"yes\"\n} else {\n  \"no\"\n}"),
        EvalValue::Str("no".into())
    );
    assert_eq!(value("if 1 {\n  \"yes\"\n}"), EvalValue::Str("yes".into()));
}

#[test]
fn for_over_lists_and_maps_and_non_iterable() {
    assert_eq!(
        value("let total = 0\nfor i in [1, 2, 3, 4] {\n  total = total + i\n}\ntotal"),
        EvalValue::Int(10)
    );
    assert_eq!(
        value("let s = \"\"\nfor k in {a: 1, b: 2} {\n  s = s + k\n}\ns"),
        EvalValue::Str("ab".into())
    );
    let outcome = run("for x in 5 {\n  x\n}");
    assert_eq!(error_code(&outcome), EvalErrorCode::Type);
    assert!(
        outcome
            .error
            .as_ref()
            .is_some_and(|error| error.message.contains("List or Map"))
    );
}

#[test]
fn while_countdown() {
    assert_eq!(
        value("let n = 3\nwhile n > 0 {\n  n = n - 1\n}\nn"),
        EvalValue::Int(0)
    );
    assert_eq!(
        value("let n = 0\nwhile false {\n  n = n + 1\n}\nn"),
        EvalValue::Int(0)
    );
}

#[test]
fn match_literal_binding_wildcard_guard_and_no_match() {
    assert_eq!(
        value("match 2 {\n  1 => \"one\"\n  2 => \"two\"\n  _ => \"other\"\n}"),
        EvalValue::Str("two".into())
    );
    assert_eq!(
        value("match 3 {\n  1 => \"one\"\n  n => n\n}"),
        EvalValue::Int(3)
    );
    assert_eq!(
        value("match 9 {\n  1 => \"one\"\n  _ => \"other\"\n}"),
        EvalValue::Str("other".into())
    );
    assert_eq!(
        value("match 5 {\n  1 => \"one\"\n  _ if 5 > 3 => \"guarded\"\n  _ => \"fallback\"\n}"),
        EvalValue::Str("guarded".into())
    );
    assert_eq!(
        value("match 2 {\n  1 => \"one\"\n  _ if 5 > 3 => \"guarded\"\n  _ => \"fallback\"\n}"),
        EvalValue::Str("guarded".into())
    );
    // Arm body block with binding visible.
    assert_eq!(
        value("match 4 {\n  n => {\n    let m = n + 1\n    m * 2\n  }\n}"),
        EvalValue::Int(10)
    );
    let outcome = run("match 9 {\n  1 => \"one\"\n}");
    assert_eq!(error_code(&outcome), EvalErrorCode::Type);
    assert!(
        outcome
            .error
            .as_ref()
            .is_some_and(|error| error.message.contains("no match arm"))
    );
}

#[test]
fn functions_defaults_recursion_and_capture() {
    assert_eq!(
        value(
            "fn greet(name, greeting = \"hello\") {\n  \"{greeting}, {name}\"\n}\ngreet(\"Ada\")"
        ),
        EvalValue::Str("hello, Ada".into())
    );
    assert_eq!(
        value(
            "fn greet(name, greeting = \"hello\") {\n  \"{greeting}, {name}\"\n}\ngreet(\"Ada\", \"hi\")"
        ),
        EvalValue::Str("hi, Ada".into())
    );
    assert_eq!(
        value(
            "fn fact(n) {\n  if n <= 1 {\n    1\n  } else {\n    n * fact(n - 1)\n  }\n}\nfact(5)"
        ),
        EvalValue::Int(120)
    );
    // Closures capture by value: later assignment to the outer binding does not change them.
    assert_eq!(
        value("let base = 10\nfn add(x) {\n  x + base\n}\nbase = 20\nadd(5)"),
        EvalValue::Int(15)
    );
    assert_eq!(
        value("fn make(n) {\n  x => x + n\n}\nlet add5 = make(5)\nadd5(3)"),
        EvalValue::Int(8)
    );
    // Default evaluated at call time in the callee scope (earlier params visible).
    assert_eq!(
        value("fn f(a, b = a + 1) {\n  a + b\n}\nf(4)"),
        EvalValue::Int(9)
    );
}

#[test]
fn arity_and_type_errors() {
    let outcome = run("fn f(a, b) {\n  a + b\n}\nf(1)");
    assert_eq!(error_code(&outcome), EvalErrorCode::Type);
    let message = outcome.error.map(|error| error.message).unwrap();
    assert!(message.contains("arity mismatch"), "{message}");
    assert!(message.contains("f(a, b)"), "{message}");
    let outcome = run("fn f(a, b) {\n  a + b\n}\nf(1, 2, 3)");
    assert_eq!(error_code(&outcome), EvalErrorCode::Type);
    assert!(outcome.error.unwrap().message.contains("arity mismatch"));
    let outcome = run("fn add(a, b) {\n  a + b\n}\nadd(\"x\", 1)");
    assert_eq!(error_code(&outcome), EvalErrorCode::Type);
    let outcome = run("let n = 1\nn(2)");
    assert_eq!(error_code(&outcome), EvalErrorCode::Type);
    assert!(
        outcome
            .error
            .as_ref()
            .is_some_and(|error| error.message.contains("not callable"))
    );
}

#[test]
fn pipelines_and_lambdas() {
    assert_eq!(
        value("fn double(x) {\n  x * 2\n}\n5 |> double"),
        EvalValue::Int(10)
    );
    let direct = value("fn sub(a, b) {\n  a - b\n}\nsub(10, 3)");
    let piped = value("fn sub(a, b) {\n  a - b\n}\n10 |> sub(3)");
    assert_eq!(direct, EvalValue::Int(7));
    assert_eq!(piped, direct);
    assert_eq!(
        value("fn inc(x) {\n  x + 1\n}\nfn double(x) {\n  x * 2\n}\n5 |> inc |> double"),
        EvalValue::Int(12)
    );
    assert_eq!(value("let inc = x => x + 1\ninc(4)"), EvalValue::Int(5));
    assert_eq!(
        value("let add = (a, b) => a + b\nadd(2, 3)"),
        EvalValue::Int(5)
    );
    assert_eq!(
        value("fn apply(f, x) {\n  f(x)\n}\napply(x => x * 2, 5)"),
        EvalValue::Int(10)
    );
    // Pipeline into a lambda value expression.
    assert_eq!(value("5 |> (x => x + 2)"), EvalValue::Int(7));
}

#[test]
fn postfix_map_fields_closures_and_builtins_placeholder() {
    assert_eq!(
        value("let m = {a: 1, f: x => x + 1}\nm.a"),
        EvalValue::Int(1)
    );
    assert_eq!(
        value("let m = {a: 1, f: x => x + 1}\nm.f(4)"),
        EvalValue::Int(5)
    );
    assert_eq!(value("let xs = [10, 20]\nxs[1]"), EvalValue::Int(20));
    assert_eq!(value("let m = {a: 1}\nm[\"a\"]"), EvalValue::Int(1));
    let outcome = run("5.foo()");
    assert_eq!(error_code(&outcome), EvalErrorCode::Type);
    assert!(outcome.error.unwrap().message.contains("T114"));
    let outcome = run("let m = {a: 1}\nm.missing");
    assert_eq!(error_code(&outcome), EvalErrorCode::NotFound);
    let outcome = run("unknown_name");
    assert_eq!(error_code(&outcome), EvalErrorCode::NotFound);
    let outcome = run("unknown_fn(1)");
    assert_eq!(error_code(&outcome), EvalErrorCode::NotFound);
    let outcome = run("let xs = [1]\nxs[4]");
    assert_eq!(error_code(&outcome), EvalErrorCode::NotFound);
}

#[test]
fn booleans_short_circuit_and_eager() {
    assert_eq!(value("false && (1 / 0)"), EvalValue::Bool(false));
    assert_eq!(value("true || (1 / 0)"), EvalValue::Bool(true));
    assert_eq!(value("true && 1"), EvalValue::Bool(true));
    assert_eq!(value("false || 0"), EvalValue::Bool(false));
    assert_eq!(value("true || 0"), EvalValue::Bool(true));
    assert_eq!(value("false && 1"), EvalValue::Bool(false));
    assert_eq!(value("true & false"), EvalValue::Bool(false));
    assert_eq!(value("false | true"), EvalValue::Bool(true));
    let outcome = run("true & (1 / 0)");
    assert_eq!(error_code(&outcome), EvalErrorCode::Validation);
    assert!(outcome.error.unwrap().message.contains("division by zero"));
    let outcome = run("false | (1 / 0)");
    assert_eq!(error_code(&outcome), EvalErrorCode::Validation);
    // Left error wins for eager `&`; the sibling is not evaluated.
    let outcome = run("(1 % 0) & (1 / 0)");
    assert_eq!(error_code(&outcome), EvalErrorCode::Validation);
    assert!(outcome.error.unwrap().message.contains("remainder by zero"));
    let outcome = run("(1 / 0) & (1 % 0)");
    assert_eq!(error_code(&outcome), EvalErrorCode::Validation);
    assert!(outcome.error.unwrap().message.contains("division by zero"));
}

#[test]
fn errors_stop_the_program_and_carry_spans() {
    let outcome = run("let x = 1 / 0\nx + 1");
    assert_eq!(outcome.value, EvalValue::Null);
    assert_eq!(error_code(&outcome), EvalErrorCode::Validation);
    assert!(outcome.error.unwrap().message.contains("division by zero"));
    let outcome = run("fn f() {\n  1 / 0\n}\nf()");
    assert_eq!(error_code(&outcome), EvalErrorCode::Validation);
    let outcome = run("let x = 1\nx = x + \"a\"\nx");
    assert_eq!(error_code(&outcome), EvalErrorCode::Type);
}

#[test]
fn budget_defaults_and_modest_program_finishes() {
    let budget = EvalBudget::default();
    assert_eq!(budget.max_steps, codex_lang::DEFAULT_MAX_STEPS);
    assert_eq!(budget.max_depth, codex_lang::DEFAULT_MAX_DEPTH);
    assert_eq!(budget.max_heap_bytes, codex_lang::DEFAULT_MAX_HEAP_BYTES);
    assert!(budget.deadline.is_none());
    assert_eq!(codex_lang::DEADLINE_CHECK_INTERVAL, 256);
    let outcome = run(
        "fn fact(n) {\n  if n <= 1 {\n    1\n  } else {\n    n * fact(n - 1)\n  }\n}\nfact(10)",
    );
    assert!(outcome.error.is_none());
    assert_eq!(outcome.value, EvalValue::Int(3_628_800));
    let (_, steps, heap) = run_with(
        "fn fact(n) {\n  if n <= 1 {\n    1\n  } else {\n    n * fact(n - 1)\n  }\n}\nfact(10)",
        EvalBudget::default(),
    );
    assert!(steps > 0 && steps < 100_000, "steps={steps}");
    assert!(heap > 0 && heap < 30 * 1024 * 1024, "heap={heap}");
}

#[test]
fn inv11_unbounded_recursion_hits_depth_budget() {
    let budget = EvalBudget::default();
    let (outcome, _, _) = run_with("fn f() {\n  f()\n}\nf()", budget);
    assert_eq!(error_code(&outcome), EvalErrorCode::Budget);
    let message = outcome.error.unwrap().message;
    assert!(
        message.contains("depth") || message.contains("recursion"),
        "{message}"
    );
}

#[test]
fn inv11_infinite_while_hits_step_budget() {
    let budget = EvalBudget::default().with_max_steps(5_000);
    let (outcome, steps, _) = run_with("while true {\n}", budget);
    assert_eq!(error_code(&outcome), EvalErrorCode::Budget);
    assert!(steps >= 5_000);
    let message = outcome.error.unwrap().message;
    assert!(message.contains("steps"), "{message}");
}

#[test]
fn inv11_nested_loop_step_bomb_hits_step_budget() {
    let budget = EvalBudget::default().with_max_steps(40);
    let (outcome, _, _) = run_with(
        "for i in [1, 2, 3] {\n  for j in [1, 2, 3] {\n    for k in [1, 2, 3] {\n      1\n    }\n  }\n}",
        budget,
    );
    assert_eq!(error_code(&outcome), EvalErrorCode::Budget);
    let message = outcome.error.unwrap().message;
    assert!(message.contains("steps"), "{message}");
}

#[test]
fn inv11_heap_bomb_hits_heap_budget_before_allocating() {
    let budget = EvalBudget::default().with_max_heap_bytes(4_096);
    let (outcome, _, heap) = run_with(
        "let xs = [1, 2, 3, 4]\nwhile true {\n  xs = xs + xs\n}",
        budget,
    );
    assert_eq!(error_code(&outcome), EvalErrorCode::Budget);
    assert!(heap <= 4_096, "heap accounted {heap}");
    let message = outcome.error.unwrap().message;
    assert!(message.contains("heap"), "{message}");
}

#[test]
fn inv11_deadline_hits_budget() {
    let deadline = Instant::now() + Duration::from_millis(20);
    let budget = EvalBudget::default()
        .with_max_steps(5_000_000)
        .with_deadline(deadline);
    let (outcome, _, _) = run_with("let n = 0\nwhile true {\n  n = n + 1\n}", budget);
    assert_eq!(error_code(&outcome), EvalErrorCode::Budget);
    let message = outcome.error.unwrap().message;
    assert!(message.contains("deadline"), "{message}");
}

#[test]
fn inv11_determinism_same_program_same_budget() {
    let program =
        "fn fib(n) {\n  if n < 2 {\n    n\n  } else {\n    fib(n - 1) + fib(n - 2)\n  }\n}\nfib(8)";
    let first = run(program);
    let second = run(program);
    assert_eq!(first, second);
    assert!(first.error.is_none());
    assert_eq!(first.value, EvalValue::Int(21));
    // Error outcomes are identical too.
    let failing = "fn f() {\n  f()\n}\nf()";
    assert_eq!(run(failing), run(failing));
}

#[test]
fn unsupported_constructs_are_error_values_not_panics() {
    for src in ["set x = 1", "xs = [1]", "for f in files.all {\n  f\n}"] {
        if let Ok(program) = parse(src) {
            let outcome = evaluate_program(&program, &mut Ctx::new());
            assert!(
                outcome.error.is_some(),
                "`{src}` should be an error in T112, got {:?}",
                outcome.value
            );
        }
    }
}
