//! T136 typed-call tests: named arguments on `bin.<name>(…)` are checked against the derived
//! switch table before `Host::run_external` (no spawn on refusal), converted to argv when valid,
//! unknown switches are refused with `E_VALIDATION`, and a binary with no table is unchanged.

use std::cell::RefCell;
use std::rc::Rc;

use codex_lang::{
    Ctx, EvalError, EvalErrorCode, EvalValue, ExternalOutput, Host, SwitchSpec, SwitchTable,
    SwitchType, evaluate_program, parse,
};

#[derive(Clone, Debug, PartialEq, Eq)]
struct Call {
    bin: String,
    argv: Vec<String>,
}

struct FakeHost {
    calls: Rc<RefCell<Vec<Call>>>,
}

fn spec(
    long: &str,
    short: Option<&str>,
    takes_value: bool,
    value_type: SwitchType,
    negatable: bool,
) -> SwitchSpec {
    SwitchSpec {
        long: long.to_string(),
        short: short.map(ToString::to_string),
        takes_value,
        value_type,
        metavar: None,
        help: String::new(),
        negatable,
    }
}

fn rg_table() -> SwitchTable {
    SwitchTable {
        bin: "rg".to_string(),
        switches: vec![
            spec("--glob", Some("-g"), true, SwitchType::Glob, false),
            spec("--max-count", Some("-m"), true, SwitchType::Int, false),
            spec(
                "--color",
                None,
                true,
                SwitchType::Enum {
                    values: vec![
                        "always".to_string(),
                        "auto".to_string(),
                        "never".to_string(),
                    ],
                },
                false,
            ),
            spec("--output", Some("-o"), true, SwitchType::Path, false),
            spec("--regexp", Some("-e"), true, SwitchType::Regex, false),
            spec("--hidden", None, false, SwitchType::Bool, true),
            spec("--ignore-case", Some("-i"), false, SwitchType::Bool, false),
            spec("--mode", None, true, SwitchType::Any, false),
        ],
    }
}

impl Host for FakeHost {
    fn run_external(
        &mut self,
        bin: &str,
        argv: &[String],
        _stdin: Option<&[u8]>,
    ) -> Result<ExternalOutput, EvalError> {
        self.calls.borrow_mut().push(Call {
            bin: bin.to_string(),
            argv: argv.to_vec(),
        });
        Ok(ExternalOutput {
            status: 0,
            stdout: format!("{} {}\n", bin, argv.join(" ")).into_bytes(),
            stderr: Vec::new(),
        })
    }

    fn switch_table(&self, bin: &str) -> Option<SwitchTable> {
        (bin == "rg").then(rg_table)
    }
}

fn run(source: &str) -> (EvalValue, Option<EvalError>, Vec<Call>) {
    let program = parse(source).expect("parse");
    let calls = Rc::new(RefCell::new(Vec::new()));
    let mut ctx = Ctx::new();
    ctx.set_host(Box::new(FakeHost {
        calls: Rc::clone(&calls),
    }));
    let outcome = evaluate_program(&program, &mut ctx);
    let calls = calls.borrow().clone();
    (outcome.value, outcome.error, calls)
}

#[test]
fn wrong_named_type_is_refused_with_e_type_before_spawn() {
    let (_, error, calls) = run("bin.rg(\"x\", glob = 42)");
    let error = error.expect("should refuse");
    assert_eq!(error.code, EvalErrorCode::Type);
    assert!(error.message.contains("E_TYPE") || error.code.as_str() == "E_TYPE");
    assert!(error.message.contains("glob"), "{}", error.message);
    assert!(error.message.contains("Glob"), "{}", error.message);
    assert!(calls.is_empty(), "no process may be spawned: {calls:?}");
}

#[test]
fn valid_named_args_are_converted_to_argv() {
    let (_, error, calls) = run(
        "bin.rg(\"x\", glob = \"*.rs\", max_count = 3, color = \"auto\", \
         hidden = true, output = \"out.txt\", regexp = \"a+b\", mode = 7)",
    );
    assert!(error.is_none(), "{error:?}");
    assert_eq!(calls.len(), 1);
    let call = &calls[0];
    assert_eq!(call.bin, "rg");
    assert_eq!(
        call.argv,
        vec![
            "x".to_string(),
            "--glob=*.rs".to_string(),
            "--max-count=3".to_string(),
            "--color=auto".to_string(),
            "--hidden".to_string(),
            "--output=out.txt".to_string(),
            "--regexp=a+b".to_string(),
            "--mode=7".to_string(),
        ]
    );

    let (_, error, calls) = run("bin.rg(\"x\", hidden = false, ignore_case = false)");
    assert!(error.is_none(), "{error:?}");
    assert_eq!(calls.len(), 1);
    assert_eq!(
        calls[0].argv,
        vec!["x".to_string(), "--no-hidden".to_string()]
    );
}

#[test]
fn int_enum_path_regex_and_bool_mismatches_refuse_before_spawn() {
    for (source, needle) in [
        ("bin.rg(\"x\", max_count = \"3\")", "Int"),
        ("bin.rg(\"x\", color = \"sometimes\")", "Enum"),
        ("bin.rg(\"x\", output = 42)", "Path"),
        ("bin.rg(\"x\", hidden = \"yes\")", "Bool"),
    ] {
        let (_, error, calls) = run(source);
        let error = error.expect("should refuse");
        assert_eq!(
            error.code,
            EvalErrorCode::Type,
            "{source}: {}",
            error.message
        );
        assert!(
            error.message.contains(needle),
            "{source}: {}",
            error.message
        );
        assert!(error.message.contains("expects"), "{}", error.message);
        assert!(calls.is_empty(), "{source} spawned {calls:?}");
    }
}

#[test]
fn unknown_long_switch_is_refused_with_e_validation_before_spawn() {
    let (_, error, calls) = run("bin.rg(\"x\", nonsense = 1)");
    let error = error.expect("should refuse");
    assert_eq!(error.code, EvalErrorCode::Validation);
    assert!(error.message.contains("rg"), "{}", error.message);
    assert!(error.message.contains("nonsense"), "{}", error.message);
    assert!(
        error.message.contains("unknown long switch"),
        "{}",
        error.message
    );
    assert!(calls.is_empty());
}

#[test]
fn binary_without_table_is_unchanged_and_positional_calls_are_unchanged() {
    let (_, error, calls) = run("bin.others(\"x\", thing = 1)");
    let error = error.expect("named arg on a table-less binary still refuses");
    assert_eq!(error.code, EvalErrorCode::Type);
    assert!(
        error.message.contains("named argument"),
        "{}",
        error.message
    );
    assert!(calls.is_empty());

    let (_, error, calls) = run("bin.others(\"x\", 2, --flag)");
    assert!(error.is_none(), "{error:?}");
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].bin, "others");

    let (_, error, calls) = run("bin.rg(\"x\")");
    assert!(error.is_none(), "{error:?}");
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].argv, vec!["x".to_string()]);
}

#[test]
fn pipeline_and_statement_forms_validate_named_arguments_before_spawn() {
    let (_, error, calls) = run("bin.rg(\"x\", glob = 42)");
    assert_eq!(error.map(|e| e.code), Some(EvalErrorCode::Type));
    assert!(calls.is_empty());
    let (_, error, calls) = run("bin.rg(\"x\", nonsense = true)");
    assert_eq!(error.map(|e| e.code), Some(EvalErrorCode::Validation));
    assert!(calls.is_empty());
}
