//! T115 host-boundary tests with a fake host: argv assembly (no shell splitting, Bool refused),
//! L0 value/status semantics, L1 line streams, and status chains.

use std::cell::RefCell;
use std::rc::Rc;

use codex_lang::{
    AssignOp, Ctx, EvalError, EvalErrorCode, EvalValue, ExternalOutput, Host, WriteOutcome,
    evaluate_program, parse,
};
use codex_proto::DataValue;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Call {
    bin: String,
    argv: Vec<String>,
    stdin: Option<Vec<u8>>,
}

struct FakeHost {
    calls: Rc<RefCell<Vec<Call>>>,
}

impl Host for FakeHost {
    fn run_external(
        &mut self,
        bin: &str,
        argv: &[String],
        stdin: Option<&[u8]>,
    ) -> Result<ExternalOutput, EvalError> {
        self.calls.borrow_mut().push(Call {
            bin: bin.to_string(),
            argv: argv.to_vec(),
            stdin: stdin.map(|bytes| bytes.to_vec()),
        });
        let output = match bin {
            "false" => ExternalOutput {
                status: 1,
                stdout: Vec::new(),
                stderr: b"boom".to_vec(),
            },
            "true" => ExternalOutput {
                status: 0,
                stdout: Vec::new(),
                stderr: Vec::new(),
            },
            "grep" => {
                let pattern = argv.first().map(String::as_str).unwrap_or("");
                let input = stdin.map(String::from_utf8_lossy).unwrap_or_default();
                let mut stdout = String::new();
                for line in input.lines() {
                    if line.contains(pattern) {
                        stdout.push_str(line);
                        stdout.push('\n');
                    }
                }
                ExternalOutput {
                    status: 0,
                    stdout: stdout.into_bytes(),
                    stderr: Vec::new(),
                }
            }
            "wc" => {
                let input = stdin.map(String::from_utf8_lossy).unwrap_or_default();
                let count = input.lines().count();
                ExternalOutput {
                    status: 0,
                    stdout: format!("{count}\n").into_bytes(),
                    stderr: Vec::new(),
                }
            }
            _ => {
                let mut stdout = argv.join(" ").into_bytes();
                stdout.push(b'\n');
                ExternalOutput {
                    status: 0,
                    stdout,
                    stderr: Vec::new(),
                }
            }
        };
        Ok(output)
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
fn argv_is_assembled_without_shell_splitting_or_globbing() {
    let (value, error, calls) =
        run("bin.echo(\"a; b\", \"*\", \"$HOME\", [\"x\", \"y\"], 42, 1KB, 2s, --flag)");
    assert!(error.is_none(), "{error:?}");
    assert_eq!(
        value,
        EvalValue::Str("a; b * $HOME x y 42 1KB 2s --flag\n".into())
    );
    assert_eq!(calls.len(), 1);
    let call = &calls[0];
    assert_eq!(call.bin, "echo");
    assert_eq!(
        call.argv,
        vec![
            "a; b".to_string(),
            "*".to_string(),
            "$HOME".to_string(),
            "x".to_string(),
            "y".to_string(),
            "42".to_string(),
            "1KB".to_string(),
            "2s".to_string(),
            "--flag".to_string(),
        ]
    );
    assert!(call.stdin.is_none());
}

#[test]
fn bool_arguments_are_refused_as_type_errors() {
    let (_, error, calls) = run("bin.echo(true)");
    let error = error.expect("bool argument should fail");
    assert_eq!(error.code, EvalErrorCode::Type);
    assert!(error.message.contains("Bool"), "{}", error.message);
    assert!(calls.is_empty());
}

#[test]
fn l0_value_nonzero_error_and_status_chains() {
    let (value, error, _) = run("bin.echo(\"hi\")");
    assert!(error.is_none());
    assert_eq!(value, EvalValue::Str("hi\n".into()));

    let (_, error, _) = run("bin.false");
    let error = error.expect("non-zero exit in value context should be an error");
    assert_eq!(error.code, EvalErrorCode::Validation);
    assert!(error.message.contains("status 1"), "{}", error.message);
    assert!(error.message.contains("boom"), "{}", error.message);

    let (value, error, _) = run("bin.false && bin.true");
    assert!(error.is_none());
    assert_eq!(value, EvalValue::Bool(false));

    let (value, error, _) = run("bin.true || bin.false");
    assert!(error.is_none());
    assert_eq!(value, EvalValue::Bool(true));

    let (value, error, _) = run("!bin.false");
    assert!(error.is_none());
    assert_eq!(value, EvalValue::Bool(true));
}

#[test]
fn l1_line_stream_pipeline_feeds_stdin_and_returns_lines() {
    let (value, error, calls) =
        run("let lines = \"x1\\ny\\nx2\\n\".lines()\nlines |> bin.grep(\"x\") |> bin.wc(-l)");
    assert!(error.is_none(), "{error:?}");
    assert_eq!(value, EvalValue::List(vec![EvalValue::Str("2".into())]));
    assert_eq!(calls.len(), 2);
    assert_eq!(calls[0].bin, "grep");
    assert_eq!(calls[0].argv, vec!["x".to_string()]);
    assert_eq!(calls[0].stdin.as_deref(), Some(b"x1\ny\nx2\n".as_slice()));
    assert_eq!(calls[1].bin, "wc");
    assert_eq!(calls[1].argv, vec!["-l".to_string()]);
    assert_eq!(calls[1].stdin.as_deref(), Some(b"x1\nx2\n".as_slice()));
}

#[test]
fn missing_host_is_not_found_naming_the_binary() {
    let program = parse("bin.echo(\"x\")").expect("parse");
    let mut ctx = Ctx::new();
    let outcome = evaluate_program(&program, &mut ctx);
    let error = outcome.error.expect("no host should fail");
    assert_eq!(error.code, EvalErrorCode::NotFound);
    assert!(error.message.contains("echo"), "{}", error.message);
}

struct WriteHost {
    calls: Rc<RefCell<Vec<(String, AssignOp, DataValue)>>>,
}

impl Host for WriteHost {
    fn run_external(
        &mut self,
        bin: &str,
        argv: &[String],
        stdin: Option<&[u8]>,
    ) -> Result<ExternalOutput, EvalError> {
        let _ = (bin, argv, stdin);
        Ok(ExternalOutput {
            status: 0,
            stdout: Vec::new(),
            stderr: Vec::new(),
        })
    }

    fn write_cell(
        &mut self,
        addr: &str,
        op: AssignOp,
        value: &DataValue,
    ) -> Result<WriteOutcome, EvalError> {
        self.calls
            .borrow_mut()
            .push((addr.to_string(), op, value.clone()));
        Ok(WriteOutcome::Committed)
    }
}

fn run_with_write_host(
    source: &str,
) -> (
    EvalValue,
    Option<EvalError>,
    Vec<(String, AssignOp, DataValue)>,
) {
    let program = parse(source).expect("parse");
    let calls = Rc::new(RefCell::new(Vec::new()));
    let mut ctx = Ctx::new();
    ctx.set_host(Box::new(WriteHost {
        calls: Rc::clone(&calls),
    }));
    let outcome = evaluate_program(&program, &mut ctx);
    let calls = calls.borrow().clone();
    (outcome.value, outcome.error, calls)
}

#[test]
fn set_statement_writes_cell_address_op_and_datavalue() {
    let (value, error, calls) = run_with_write_host(
        "set config.\"~/.config/fish/config.fish\".PATH += \"/opt/bin\"\n\"done\"\n",
    );
    assert!(error.is_none(), "{error:?}");
    assert_eq!(value, EvalValue::Str("done".into()));
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].0, "config.\"~/.config/fish/config.fish\".PATH");
    assert_eq!(calls[0].1, AssignOp::Append);
    assert_eq!(calls[0].2, DataValue::Str("/opt/bin".into()));

    let (value, error, calls) =
        run_with_write_host("set shell.fish.config.paths = [\"a\", \"b\"]\n");
    assert!(error.is_none(), "{error:?}");
    assert_eq!(value, EvalValue::Null, "set statement yields null");
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].0, "shell.fish.config.paths");
    assert_eq!(calls[0].1, AssignOp::Set);
    assert_eq!(
        calls[0].2,
        DataValue::List(vec![DataValue::Str("a".into()), DataValue::Str("b".into())])
    );

    let (value, error, calls) = run_with_write_host("set shell.fish.confd.tools.parser = \"x\"\n");
    assert!(error.is_none(), "{error:?}");
    assert_eq!(value, EvalValue::Null);
    assert_eq!(calls[0].1, AssignOp::Set);
    assert_eq!(
        calls.first().map(|call| call.0.as_str()),
        Some("shell.fish.confd.tools.parser")
    );
}

#[test]
fn set_bare_identifier_and_failing_values_never_write() {
    let (_, error, calls) = run_with_write_host("set x = 1\n");
    let error = error.expect("bare set must fail");
    assert_eq!(error.code, EvalErrorCode::Validation);
    assert!(error.message.contains("local binding"), "{}", error.message);
    assert!(calls.is_empty());

    let (_, error, calls) = run_with_write_host("set config.\"~/r.json\".PATH = missing_name\n");
    let error = error.expect("failing value expression must error before writing");
    assert_eq!(error.code, EvalErrorCode::NotFound);
    assert!(calls.is_empty());

    let (_, error, calls) = run_with_write_host("set config.\"~/r.json\".PATH = x => x\n");
    let error = error.expect("closure has no DataValue conversion");
    assert_eq!(error.code, EvalErrorCode::Validation);
    assert!(calls.is_empty());
}

#[test]
fn set_without_write_host_uses_the_default_refusal() {
    let program = parse("set config.\"~/r.json\".PATH = \"/x\"\n").expect("parse");
    let calls = Rc::new(RefCell::new(Vec::new()));
    let mut ctx = Ctx::new();
    ctx.set_host(Box::new(FakeHost {
        calls: Rc::clone(&calls),
    }));
    let outcome = evaluate_program(&program, &mut ctx);
    let error = outcome.error.expect("default write hook refuses");
    assert_eq!(error.code, EvalErrorCode::Validation);
    assert!(
        error.message.contains("writes are not available"),
        "{}",
        error.message
    );
}
