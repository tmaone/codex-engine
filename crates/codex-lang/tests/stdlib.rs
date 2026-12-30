//! T114 standard library tests: list vocabulary, strings/regex, JSON/TOML parse+render,
//! read-only host trio, pipeline/postfix composition, shadowing, and EvalBudget behaviour.

use codex_lang::{
    Ctx, EvalBudget, EvalErrorCode, EvalValue, Program, SizeUnit, evaluate_program, parse,
    write_canonical,
};

fn parse_ok(source: &str) -> Program {
    match parse(source) {
        Ok(program) => program,
        Err(error) => panic!("parse failed for {source:?}: {error:?}"),
    }
}

fn run_with(source: &str, budget: EvalBudget) -> EvalValue {
    let program = parse_ok(source);
    let mut ctx = Ctx::with_budget(budget);
    let outcome = evaluate_program(&program, &mut ctx);
    match (outcome.value, outcome.error) {
        (value, None) => value,
        (_, Some(error)) => EvalValue::Error(error),
    }
}

fn run(source: &str) -> EvalValue {
    run_with(source, EvalBudget::default())
}

fn value(source: &str) -> EvalValue {
    let program = parse_ok(source);
    let mut ctx = Ctx::default();
    let outcome = evaluate_program(&program, &mut ctx);
    assert!(
        outcome.error.is_none(),
        "expected {source:?} to succeed, got {:?}",
        outcome.error
    );
    outcome.value
}

fn expr_value(expression: &str) -> EvalValue {
    run(&format!("let __r = ({expression})\n__r"))
}

fn expect_value(expression: &str) -> EvalValue {
    match expr_value(expression) {
        EvalValue::Error(error) => panic!("{expression} errored: {error}"),
        value => value,
    }
}

fn expect_err(expression: &str) -> (EvalErrorCode, String) {
    expect_program_err(&format!("let __r = ({expression})\n__r"))
}

fn expect_program_err(source: &str) -> (EvalErrorCode, String) {
    let program = parse_ok(source);
    let mut ctx = Ctx::default();
    let outcome = evaluate_program(&program, &mut ctx);
    match (outcome.value, outcome.error) {
        (_, Some(error)) => (error.code, error.message),
        (EvalValue::Error(error), None) => (error.code, error.message),
        (value, None) => panic!("{source} did not error: {value:?}"),
    }
}

fn int(value: i64) -> EvalValue {
    EvalValue::Int(value)
}

fn string(value: &str) -> EvalValue {
    EvalValue::Str(value.to_string())
}

fn list(items: Vec<EvalValue>) -> EvalValue {
    EvalValue::List(items)
}

fn ints(values: &[i64]) -> Vec<EvalValue> {
    values.iter().map(|value| int(*value)).collect()
}

fn strs(values: &[&str]) -> Vec<EvalValue> {
    values.iter().map(|value| string(value)).collect()
}

#[test]
fn list_vocabulary_basics() {
    assert_eq!(expect_value("[1, 2, 3].len()"), int(3));
    assert_eq!(expect_value("[1, 2, 3].first()"), int(1));
    assert_eq!(expect_value("[1, 2, 3].last()"), int(3));
    assert_eq!(expect_value("[].is_empty()"), EvalValue::Bool(true));
    assert_eq!(expect_value("[1].is_empty()"), EvalValue::Bool(false));
    assert_eq!(expect_value("[1, 2].append(3)"), list(ints(&[1, 2, 3])));
    assert_eq!(expect_value("[1, 2].prepend(0)"), list(ints(&[0, 1, 2])));
    assert_eq!(expect_value("[1, 2, 3].remove_at(1)"), list(ints(&[1, 3])));
    assert_eq!(
        expect_value("[1, 3].insert_at(1, 2)"),
        list(ints(&[1, 2, 3]))
    );
    assert_eq!(expect_value("[1, 2, 3].reverse()"), list(ints(&[3, 2, 1])));
    assert_eq!(
        expect_value("[1, [2, [3]], 4].flatten()"),
        list(vec![int(1), int(2), list(vec![int(3)]), int(4)])
    );
    assert_eq!(expect_value("[1, 2, 3, 4].take(2)"), list(ints(&[1, 2])));
    assert_eq!(expect_value("[1, 2, 3, 4].drop(2)"), list(ints(&[3, 4])));
    assert_eq!(expect_value("[1,2].take(9)"), list(ints(&[1, 2])));
    assert_eq!(expect_value("[1,2].drop(9)"), list(vec![]));
    assert_eq!(expect_value("len(split(\"a,b\", \",\"))"), int(2));
    assert_eq!(expect_value("len(\"abc\")"), int(3));
    assert_eq!(expect_value("len({a: 1, b: 2})"), int(2));
}

#[test]
fn empty_and_type_errors_for_list_vocabulary() {
    assert_eq!(expect_err("[].first()").0, EvalErrorCode::NotFound);
    assert_eq!(expect_err("[].last()").0, EvalErrorCode::NotFound);
    assert_eq!(expect_err("[].remove_at(0)").0, EvalErrorCode::Shape);
    assert_eq!(expect_err("[1].remove_at(1)").0, EvalErrorCode::Shape);
    assert_eq!(expect_err("[].insert_at(1, 2)").0, EvalErrorCode::Shape);
    assert_eq!(expect_err("[].take(-1)").0, EvalErrorCode::Validation);
    assert_eq!(expect_err("[1].first(2)").0, EvalErrorCode::Type);
    assert_eq!(expect_err("len(1)").0, EvalErrorCode::Type);
    let (code, message) = expect_err("[1, 2].sort(by = 5)");
    assert_eq!(code, EvalErrorCode::Type);
    assert!(message.contains("closure"), "{message}");
}

#[test]
fn zip_enumerate_and_slice_shapes() {
    assert_eq!(
        expect_value("zip([1, 2, 3], [\"a\", \"b\"])"),
        list(vec![
            list(vec![int(1), string("a")]),
            list(vec![int(2), string("b")]),
        ])
    );
    assert_eq!(
        expect_value("enumerate([\"a\", \"b\"])"),
        list(vec![
            list(vec![int(0), string("a")]),
            list(vec![int(1), string("b")]),
        ])
    );
    assert_eq!(
        value("let xs = [10, 20, 30, 40]\nxs[1..3]"),
        list(ints(&[20, 30]))
    );
    assert_eq!(
        value("let xs = [10, 20, 30, 40]\nxs[2..]"),
        list(ints(&[30, 40]))
    );
    assert_eq!(
        value("let xs = [10, 20, 30, 40]\nxs[..2]"),
        list(ints(&[10, 20]))
    );
    assert_eq!(value("let xs = [10, 20, 30, 40]\nxs[4..4]"), list(vec![]));
    let (code, message) = expect_program_err("let xs = [10, 20]\nxs[1..3]");
    assert_eq!(code, EvalErrorCode::Shape);
    assert!(message.contains("length 2"), "{message}");
    let (code, _) = expect_program_err("let xs = [10, 20]\nxs[-1..1]");
    assert_eq!(code, EvalErrorCode::Shape);
    let (code, message) = expect_err("[1, 2] * [1]");
    assert_eq!(code, EvalErrorCode::Shape);
    assert!(message.contains('2') && message.contains('1'), "{message}");
}

#[test]
fn sort_unique_group_and_by_closures() {
    assert_eq!(expect_value("[3, 1, 2].sort()"), list(ints(&[1, 2, 3])));
    assert_eq!(
        expect_value("[3, 1, 2].sort(by = x => -x)"),
        list(ints(&[3, 2, 1]))
    );
    assert_eq!(
        expect_value("[\"bbb\", \"a\", \"cc\", \"dd\"].sort(by = x => len(x))"),
        list(strs(&["a", "cc", "dd", "bbb"]))
    );
    assert_eq!(
        expect_value("[\"a\", \"b\"].sort(by = (x, i) => -i)"),
        list(strs(&["b", "a"]))
    );
    assert_eq!(
        expect_value("[1, 2, 1, 3, 2].unique()"),
        list(ints(&[1, 2, 3]))
    );
    assert_eq!(expect_value("[1, 2, 1].uniq()"), list(ints(&[1, 2])));
    assert_eq!(
        expect_value("[1, 2, 3, 4].unique(by = x => x % 2)"),
        list(ints(&[1, 2]))
    );
    assert_eq!(
        value("let xs = [\"a\", \"a\", \"b\"]\nxs.group()"),
        value("{a: [\"a\", \"a\"], b: [\"b\"]}")
    );
    assert_eq!(
        value("[\"a\", \"b\"] |> group(by = x => x + \"!\")"),
        value("{\"a!\": [\"a\"], \"b!\": [\"b\"]}")
    );
    let (code, message) =
        expect_err("[\"apple\", \"avocado\", \"banana\"] |> group(by = x => x.split(\"a\"))");
    assert_eq!(code, EvalErrorCode::Type);
    assert!(message.contains("Str"), "{message}");
    let (code, _) = expect_err("[1, 2].group()");
    assert_eq!(code, EvalErrorCode::Type);
}

#[test]
fn size_and_duration_element_types_are_preserved() {
    let sorted = expect_value("[2MB, 500KB].sort()");
    match sorted {
        EvalValue::List(items) => {
            assert_eq!(items.len(), 2);
            assert!(matches!(items[0], EvalValue::Size(size) if size.bytes == 500_000));
            assert!(matches!(items[1], EvalValue::Size(size) if size.bytes == 2_000_000));
        }
        other => panic!("expected list, got {other:?}"),
    }
    let summed = expect_value("[2MB, 500KB].sort() |> sum()");
    match summed {
        EvalValue::Size(size) => assert_eq!(size.bytes, 2_500_000),
        other => panic!("expected Size, got {other:?}"),
    }
    let avg = expect_value("[1s, 3s].avg()");
    match avg {
        EvalValue::Duration(duration) => assert_eq!(duration.nanos, 2_000_000_000),
        other => panic!("expected Duration, got {other:?}"),
    }
    let filtered = value("let xs = [1KB, 2MB, 3KB]\nxs.filter(x => x < 1MB)");
    match filtered {
        EvalValue::List(items) => {
            assert_eq!(items.len(), 2);
            assert!(matches!(items[0], EvalValue::Size(size) if size.bytes == 1_000));
        }
        other => panic!("expected list, got {other:?}"),
    }
    let (code, _) = expect_err("[1, 2KB].sort()");
    assert_eq!(code, EvalErrorCode::Type);
    let unit = match expect_value("[500KB].sum()") {
        EvalValue::Size(size) => size.unit,
        other => panic!("expected Size, got {other:?}"),
    };
    assert_eq!(unit, SizeUnit::KB);
}

#[test]
fn map_filter_any_all_find_count_and_index_of() {
    assert_eq!(
        expect_value("[1, 2, 3].map(x => x * 2)"),
        list(ints(&[2, 4, 6]))
    );
    assert_eq!(
        expect_value("[1, 2, 3].map((x, i) => x * i)"),
        list(ints(&[0, 2, 6]))
    );
    assert_eq!(
        expect_value("[1, 2, 3, 4].filter(x => x % 2 == 0)"),
        list(ints(&[2, 4]))
    );
    assert_eq!(
        expect_value("[1, 2, 3].any(x => x > 2)"),
        EvalValue::Bool(true)
    );
    assert_eq!(
        expect_value("[1, 2, 3].any(x => x > 9)"),
        EvalValue::Bool(false)
    );
    assert_eq!(
        expect_value("[1, 2, 3].all(x => x > 0)"),
        EvalValue::Bool(true)
    );
    assert_eq!(expect_value("[].all(x => x > 0)"), EvalValue::Bool(true));
    assert_eq!(expect_value("[].any(x => x > 0)"), EvalValue::Bool(false));
    assert_eq!(expect_value("[1, 2, 3].find(x => x > 1)"), int(2));
    assert_eq!(expect_value("[1, 2, 3].find(x => x > 9)"), EvalValue::Null);
    assert_eq!(expect_value("[1, 2, 3].count(x => x > 1)"), int(2));
    assert_eq!(expect_value("[1, 2, 3].count()"), int(3));
    assert_eq!(expect_value("[1, 2, 3].index_of(2)"), int(1));
    assert_eq!(expect_value("[1, 2, 3].index_of(9)"), int(-1));
    assert_eq!(
        expect_value("[1, 2, 3].index_of(2) == 1"),
        EvalValue::Bool(true)
    );
    let (code, _) = expect_err("[1, 2].index_of(\"x\")");
    assert_eq!(code, EvalErrorCode::Type);
}

#[test]
fn set_verbs_fold_reduce_and_aggregates() {
    assert_eq!(
        expect_value("[1, 2, 3, 2].intersect([2, 3, 4])"),
        list(ints(&[2, 3]))
    );
    assert_eq!(expect_value("[1, 2, 3, 2].diff([2])"), list(ints(&[1, 3])));
    assert_eq!(
        expect_value("[1, 2].union([2, 3, 1, 4])"),
        list(ints(&[1, 2, 3, 4]))
    );
    assert_eq!(
        expect_value("[1, 2, 3].fold(10, (acc, x) => acc + x)"),
        int(16)
    );
    assert_eq!(
        expect_value("[1, 2, 3].fold(0, (acc, x, i) => acc + x * i)"),
        int(8)
    );
    assert_eq!(expect_value("[1, 2, 3].reduce((a, b) => a + b)"), int(6));
    assert_eq!(
        expect_value("[1, 2].reduce((a, b, i) => a + b * i)"),
        int(3)
    );
    let (code, message) = expect_err("[].reduce((a, b) => a + b)");
    assert_eq!(code, EvalErrorCode::Validation);
    assert!(message.contains("empty"), "{message}");
    assert_eq!(expect_value("[].sum()"), int(0));
    assert_eq!(expect_value("[1, 2, 3].sum()"), int(6));
    assert_eq!(expect_value("[1, 2, 3].avg()"), EvalValue::Float(2.0));
    assert_eq!(expect_value("[3, 1, 2].min()"), int(1));
    assert_eq!(expect_value("[3, 1, 2].max()"), int(3));
    assert_eq!(expect_value("[1, 2.5].sum()"), EvalValue::Float(3.5));
    let (code, _) = expect_err("[].avg()");
    assert_eq!(code, EvalErrorCode::Validation);
    let (code, _) = expect_err("[].min()");
    assert_eq!(code, EvalErrorCode::Validation);
    let (code, _) = expect_err("[].max()");
    assert_eq!(code, EvalErrorCode::Validation);
}

#[test]
fn strings_and_regex_verbs() {
    assert_eq!(
        expect_value("\"a.b.c\".split(\".\")"),
        list(strs(&["a", "b", "c"]))
    );
    assert_eq!(expect_value("\"abc\".split(\".\")"), list(strs(&["abc"])));
    let (code, message) = expect_err("\"abc\".split(\"\")");
    assert_eq!(code, EvalErrorCode::Validation);
    assert!(message.contains("empty"), "{message}");
    assert_eq!(
        expect_value("\"a\\nb\\n\".lines()"),
        list(strs(&["a", "b"]))
    );
    assert_eq!(expect_value("[\"a\", \"b\"].join()"), string("a:b"));
    assert_eq!(
        expect_value("[\"a\", \"b\"].join(sep = \"-\")"),
        string("a-b")
    );
    assert_eq!(
        expect_value("\"x\" in split(\"a,x,b\", \",\")"),
        EvalValue::Bool(true)
    );
    assert_eq!(
        expect_value("\"a1b2\".replace(/[0-9]/, \"#\")"),
        string("a#b#")
    );
    assert_eq!(
        expect_value("\"a1\".replace(/[0-9]/, \"#\", literal = true)"),
        string("a1")
    );
    assert_eq!(
        expect_value("\"a1b2\".replace(\"1\", \"X\")"),
        string("aXb2")
    );
    assert_eq!(
        expect_value("\"abc123\".match(/([a-z]+)([0-9]+)/)"),
        list(strs(&["abc123", "abc", "123"]))
    );
    assert_eq!(expect_value("\"abc\".match(/[0-9]+/)"), EvalValue::Null);
    assert_eq!(
        expect_value("\"abc123\".re_match(/([a-z]+)([0-9]+)/)"),
        list(strs(&["abc123", "abc", "123"]))
    );
    let (code, message) = expect_err("\"abc\".match(/[/)");
    assert_eq!(code, EvalErrorCode::Validation);
    assert!(message.contains("invalid regex"), "{message}");
    let (code, _) = expect_err("\"abc\".match(\"abc\")");
    assert_eq!(code, EvalErrorCode::Type);
    assert_eq!(expect_value("\"Abc\".upper()"), string("ABC"));
    assert_eq!(expect_value("\"AbC\".lower()"), string("abc"));
    assert_eq!(expect_value("\"  hi  \".trim()"), string("hi"));
    assert_eq!(
        expect_value("\"hello\".starts_with(\"he\")"),
        EvalValue::Bool(true)
    );
    assert_eq!(
        expect_value("\"hello\".ends_with(\"lo\")"),
        EvalValue::Bool(true)
    );
    assert_eq!(
        expect_value("\"hello\".contains(\"ell\")"),
        EvalValue::Bool(true)
    );
    assert_eq!(expect_value("[1, 2].contains(2)"), EvalValue::Bool(true));
    assert_eq!(
        expect_value("{a: 1}.contains(\"a\")"),
        EvalValue::Bool(true)
    );
    assert_eq!(
        expect_value("glob(\"*.md\", \"a.md\")"),
        EvalValue::Bool(true)
    );
    assert_eq!(
        expect_value("\"a.md\".glob(\"*.md\")"),
        EvalValue::Bool(true)
    );
    assert_eq!(
        expect_value("\"a.txt\".glob(\"*.md\")"),
        EvalValue::Bool(false)
    );
}

#[test]
fn parse_and_render_json_and_toml_round_trips() {
    assert_eq!(
        expect_value("parse_json(\"[1, true, null]\")"),
        expect_value("[1, true, null]")
    );
    assert_eq!(
        expect_value("parse.json(\"[1, 2]\")"),
        expect_value("[1, 2]")
    );
    assert_eq!(
        expect_value("render_json({a: [1, true, null]})"),
        string("{\"a\":[1,true,null]}")
    );
    assert_eq!(
        value("let text = render.json({a: [1, 2], b: \"x\"})\nparse.json(text)"),
        value("{a: [1, 2], b: \"x\"}")
    );
    let (code, message) = expect_err("parse.json(\"notjson\")");
    assert_eq!(code, EvalErrorCode::Validation);
    assert!(message.contains("invalid JSON"), "{message}");
    let (code, _) = expect_err("render.json(1KB)");
    assert_eq!(code, EvalErrorCode::Type);

    assert_eq!(
        expect_value("parse.toml(\"a = 1\\nb = \\\"x\\\"\\n[table]\\nc = true\\n\")"),
        expect_value("{a: 1, b: \"x\", table: {c: true}}")
    );
    assert_eq!(
        value("let text = render.toml({a: 1, b: \"x\", table: {c: true}})\nparse.toml(text)"),
        value("{a: 1, b: \"x\", table: {c: true}}")
    );
    let (code, message) = expect_err("parse_toml(\"a = \")");
    assert_eq!(code, EvalErrorCode::Validation);
    assert!(message.contains("invalid TOML"), "{message}");
    let (code, _) = expect_err("render_toml({a: null})");
    assert_eq!(code, EvalErrorCode::Type);
}

#[test]
fn read_only_host_trio() {
    let dir = std::env::temp_dir().join(format!("codex-stdlib-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let text_path = dir.join("sample.txt");
    std::fs::write(&text_path, "hello\nworld").expect("write sample");
    let binary_path = dir.join("bytes.bin");
    std::fs::write(&binary_path, [0xff, 0xfe, 0xfd]).expect("write binary");
    let text = text_path.to_string_lossy().to_string();
    let binary = binary_path.to_string_lossy().to_string();
    let missing = dir.join("missing.txt").to_string_lossy().to_string();
    assert_eq!(
        expect_value(&format!("exists({text:?})")),
        EvalValue::Bool(true)
    );
    assert_eq!(
        expect_value(&format!("exists({missing:?})")),
        EvalValue::Bool(false)
    );
    assert_eq!(
        expect_value(&format!("read({text:?})")),
        string("hello\nworld")
    );
    let (code, _) = expect_err(&format!("read({:?})", missing));
    assert_eq!(code, EvalErrorCode::NotFound);
    let (code, message) = expect_err(&format!("read({binary:?})"));
    assert_eq!(code, EvalErrorCode::Encoding);
    assert!(message.contains("E_ENCODING"), "{message}");
    assert_eq!(
        expect_value("which(\"definitely-not-a-real-binary-xyz\")"),
        EvalValue::Null
    );
    match expect_value("which(\"sh\")") {
        EvalValue::Str(path) => assert!(path.ends_with("/sh"), "{path}"),
        other => panic!("expected which sh to find a path or null, got {other:?}"),
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn pipelines_postfix_and_named_arguments_compose() {
    let result = value(
        "let xs = [5, 3, 4, 1, 2]\n\
         xs |> filter(x => x > 1) |> sort(by = x => -x) |> take(3)",
    );
    assert_eq!(result, list(ints(&[5, 4, 3])));
    let chained = expect_value("[1, 2, 3, 4].filter(x => x > 2).map(x => x * 10).take(1)");
    assert_eq!(chained, list(ints(&[30])));
    let mapped = value(
        "let xs = [\"a\", \"b\", \"c\"]\n\
         xs |> map(x => x + \"!\") |> join(sep = \"-\")",
    );
    assert_eq!(mapped, string("a!-b!-c!"));
    let named = expect_value("[3, 1, 2] |> sort(by = x => -x)");
    assert_eq!(named, list(ints(&[3, 2, 1])));
    let source = "[3, 1, 2] |> sort(by = x => -x)";
    let program = parse_ok(source);
    let canonical = write_canonical(&program);
    assert!(canonical.contains("by = "), "{canonical}");
    let reparsed = parse_ok(&canonical);
    let mut ctx = Ctx::default();
    let outcome = evaluate_program(&reparsed, &mut ctx);
    assert_eq!(outcome.value, EvalValue::List(ints(&[3, 2, 1])));
    let (code, message) = expect_err("[1, 2].sort(by = x => -x, extra = 1)");
    assert_eq!(code, EvalErrorCode::Type);
    assert!(message.contains("unknown named argument"), "{message}");
    let (code, message) = expect_err("[1, 2].sort(x => -x, [3])");
    assert_eq!(code, EvalErrorCode::Type);
    assert!(message.contains("sort(xs, by = …)"), "{message}");
}

#[test]
fn scope_and_map_fields_win_over_builtins() {
    let shadowed_let = value("let len = x => 99\nlen([1, 2])");
    assert_eq!(shadowed_let, int(99));
    let shadowed_fn = value("fn map(x, f) { 7 }\nmap([1, 2], x => x)");
    assert_eq!(shadowed_fn, int(7));
    let piped = value("fn filter(xs, p) { 8 }\n[1, 2] |> filter(x => true)");
    assert_eq!(piped, int(8));
    let field = value("let m = {len: x => 42}\nm.len([1])");
    assert_eq!(field, int(42));
    let field_map = value("let m = {map: x => 43}\nm.map([1])");
    assert_eq!(field_map, int(43));
    let map_receiver = value("let m = {a: 1}\nm.len()");
    assert_eq!(map_receiver, int(1));
}

#[test]
fn stdlib_respects_eval_budget() {
    let mut source = String::from("let xs = [");
    for index in 0..100 {
        if index > 0 {
            source.push_str(", ");
        }
        source.push_str(&index.to_string());
    }
    source.push_str("]\nxs.map(x => x + 1)");
    let program = parse_ok(&source);
    let heap_budget = EvalBudget::default().with_max_heap_bytes(4_000);
    let mut ctx = Ctx::with_budget(heap_budget);
    let outcome = evaluate_program(&program, &mut ctx);
    let error = outcome.error.expect("heap budget should trip");
    assert_eq!(error.code, EvalErrorCode::Budget);
    assert!(error.message.contains("heap"), "{}", error.message);

    let step_budget = EvalBudget::default().with_max_steps(150);
    let mut ctx = Ctx::with_budget(step_budget);
    let outcome = evaluate_program(&program, &mut ctx);
    let error = outcome.error.expect("step budget should trip");
    assert_eq!(error.code, EvalErrorCode::Budget);
    assert!(error.message.contains("step"), "{}", error.message);
}

#[test]
fn builtins_work_without_receivers() {
    assert_eq!(expect_value("sum([1, 2, 3])"), int(6));
    assert_eq!(expect_value("join([\"a\", \"b\"], \"+\")"), string("a+b"));
    assert_eq!(
        expect_value("split(\"a,b\", \",\")"),
        list(strs(&["a", "b"]))
    );
    assert_eq!(expect_value("lines(\"a\\nb\")"), list(strs(&["a", "b"])));
    assert_eq!(expect_value("upper(\"ab\")"), string("AB"));
    assert_eq!(expect_value("trim(\" x \")"), string("x"));
    assert_eq!(expect_value("min([2, 1])"), int(1));
}
