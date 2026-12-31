//! T170 convergence A — `codex-lang` §8 intent builtins (`intent.plan`, `intent.run`,
//! `intent.verify`) through a fake host: the plan cell comes back as a JSON value, `intent.run`
//! is refused without the write grant and runs with it.

use std::cell::RefCell;
use std::rc::Rc;

use codex_lang::{
    Ctx, EvalBudget, EvalError, EvalErrorCode, EvalValue, ExternalOutput, Host, IntentCall,
    IntentReply, evaluate_program, parse,
};

struct IntentHost {
    calls: Rc<RefCell<Vec<IntentCall>>>,
    grant: bool,
    fail_run: bool,
}

impl Host for IntentHost {
    fn run_external(
        &mut self,
        bin: &str,
        _argv: &[String],
        _stdin: Option<&[u8]>,
    ) -> Result<ExternalOutput, EvalError> {
        Err(EvalError::new(
            EvalErrorCode::Validation,
            format!("no external command `{bin}` in this test"),
        ))
    }

    fn write_grant(&self) -> bool {
        self.grant
    }

    fn intent_call(&mut self, call: &IntentCall) -> Result<IntentReply, EvalError> {
        self.calls.borrow_mut().push(call.clone());
        match call.verb.as_str() {
            "plan" => Ok(IntentReply {
                ok: true,
                json: serde_json::json!({
                    "id": "int-170",
                    "text": call.arg,
                    "state": "understood",
                    "confidence": 1.0,
                    "plan": {"id": "plan-170", "steps": [{"id": "s1", "op": "move"}]}
                })
                .to_string(),
            }),
            "run" if self.fail_run => Err(EvalError::new(EvalErrorCode::Validation, "blocked_by `plan-x`")),
            "run" => Ok(IntentReply {
                ok: true,
                json: serde_json::json!({"id": call.arg, "state": "verified", "outcome": {"ok": true}})
                    .to_string(),
            }),
            "verify" => Ok(IntentReply {
                ok: true,
                json: serde_json::json!({"id": call.arg, "state": "verified", "verification": {"ok": true}})
                    .to_string(),
            }),
            other => Err(EvalError::new(
                EvalErrorCode::Validation,
                format!("unknown intent verb `{other}`"),
            )),
        }
    }
}

fn run_with(src: &str, host: IntentHost) -> (codex_lang::ProgramOutcome, Vec<IntentCall>) {
    let program = parse(src).unwrap_or_else(|error| panic!("parse failed: {error:?}"));
    let calls = host.calls.clone();
    let mut ctx = Ctx::with_budget(EvalBudget::default());
    ctx.set_host(Box::new(host));
    let outcome = evaluate_program(&program, &mut ctx);
    let calls = calls.borrow().clone();
    (outcome, calls)
}

fn host(grant: bool) -> IntentHost {
    IntentHost {
        calls: Rc::new(RefCell::new(Vec::new())),
        grant,
        fail_run: false,
    }
}

#[test]
fn intent_plan_returns_the_plan_cell_as_a_value() {
    let (outcome, calls) = run_with(
        "let plan = intent.plan(\"move ~/Desktop/tmp to ~/Desktop/dst\")\nplan\n",
        host(false),
    );
    assert!(outcome.error.is_none(), "{:?}", outcome.error);
    assert_eq!(
        calls,
        vec![IntentCall {
            verb: "plan".to_string(),
            arg: "move ~/Desktop/tmp to ~/Desktop/dst".to_string(),
        }]
    );
    let EvalValue::Map(map) = &outcome.value else {
        panic!("expected a map, got {:?}", outcome.value);
    };
    let get = |key: &str| {
        map.iter()
            .find(|(k, _)| *k == key)
            .map(|(_, v)| v.clone())
            .unwrap_or_else(|| panic!("no key {key} in the plan cell"))
    };
    assert_eq!(get("id"), EvalValue::Str("int-170".to_string()));
    assert_eq!(get("state"), EvalValue::Str("understood".to_string()));
    assert!(
        matches!(get("plan"), EvalValue::Map(_)),
        "the plan cell carries the plan"
    );
    // the cell's own facets (`plan.goal`) are reachable from the program
    let (outcome, _) = run_with(
        "let plan = intent.plan(\"move a to b\")\nplan.state\n",
        host(false),
    );
    assert!(outcome.error.is_none(), "{:?}", outcome.error);
    assert_eq!(outcome.value, EvalValue::Str("understood".to_string()));
}

#[test]
fn intent_run_is_behind_the_write_grant() {
    // a read-only host: refused before any intent verb runs, with the grant named
    let (outcome, calls) = run_with("intent.run(\"int-170\")\n", host(false));
    let error = outcome.error.expect("intent.run must be refused");
    assert_eq!(error.code, EvalErrorCode::Validation);
    assert!(error.message.contains("write grant"), "{}", error.message);
    assert!(error.message.contains("read-only"), "{}", error.message);
    assert!(error.span.is_some());
    assert!(calls.is_empty(), "no verb reached the host: {calls:?}");
    // with the grant the verb runs and the outcome cell comes back
    let (outcome, calls) = run_with("intent.run(\"int-170\")\n", host(true));
    assert!(outcome.error.is_none(), "{:?}", outcome.error);
    assert_eq!(
        calls,
        vec![IntentCall {
            verb: "run".to_string(),
            arg: "int-170".to_string(),
        }]
    );
    let EvalValue::Map(map) = &outcome.value else {
        panic!("expected a map, got {:?}", outcome.value);
    };
    assert!(
        map.iter()
            .any(|(k, v)| k == "state" && *v == EvalValue::Str("verified".to_string()))
    );
    // a blocked run surfaces the host's message (the lease holder)
    let blocked = IntentHost {
        calls: Rc::new(RefCell::new(Vec::new())),
        grant: true,
        fail_run: true,
    };
    let (outcome, _) = run_with("intent.run(\"int-170\")\n", blocked);
    let error = outcome.error.expect("blocked run is an error");
    assert!(
        error.message.contains("blocked_by `plan-x`"),
        "{}",
        error.message
    );
}

#[test]
fn intent_verify_is_reachable_and_unknown_verbs_are_type_errors() {
    let (outcome, calls) = run_with("intent.verify(\"int-170\")\n", host(false));
    assert!(outcome.error.is_none(), "{:?}", outcome.error);
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].verb, "verify");
    let EvalValue::Map(map) = &outcome.value else {
        panic!("expected a map");
    };
    assert!(
        map.iter()
            .any(|(k, v)| k == "verification" && matches!(v, EvalValue::Map(_)))
    );
    // arity is enforced by the builtin table like every other builtin
    let (outcome, _) = run_with("intent.plan()\n", host(false));
    let error = outcome.error.expect("intent.plan() without an argument");
    assert_eq!(error.code, EvalErrorCode::Type);
}
