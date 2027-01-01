//! `codex intent` handlers (§15; M6.5; ORD-152): plan, run, verify, report, undo, list.

use codex_intent::{Engine, Record};
use codex_proto::{CodexError, ErrorCode, ErrorPayload};
use serde_json::{Value as JsonValue, json};

fn validation(message: impl Into<String>) -> CodexError {
    CodexError::Coded(ErrorPayload::new(ErrorCode::Validation, message))
}

fn actor() -> String {
    format!(
        "user:{}",
        std::env::var("USER").unwrap_or_else(|_| "unknown".to_string())
    )
}

/// One step line for the text report: the runner, its argv and the exit for an on-demand step.
fn runner_line(step: &codex_intent::StepOutcome) -> String {
    match (&step.runner, &step.argv) {
        (Some(runner), Some(argv)) => format!(
            "  {} {}: runner {} `{}` ({}{})\n",
            step.op,
            step.id,
            runner,
            argv.join(" "),
            step.state,
            step.exit
                .map(|code| format!(", exit {code}"))
                .unwrap_or_default()
        ),
        _ => String::new(),
    }
}

fn record_json(record: &Record) -> Result<String, CodexError> {
    serde_json::to_string_pretty(record)
        .map_err(|error| validation(format!("cannot serialize the record: {error}")))
}

/// Run the `codex intent` subcommand.
pub(crate) fn run_intent(cmd: crate::cli::IntentCommand) -> Result<String, CodexError> {
    use crate::cli::IntentCommand;
    let engine = Engine::from_env();
    match cmd {
        IntentCommand::Plan { text, json } => {
            let graph = codex_client::host_graph::host_graph();
            let epoch = graph.epoch().get();
            let record = engine.plan(&text, &actor(), epoch)?;
            if json {
                record_json(&record)
            } else {
                let dry = record.dry_run.clone().unwrap_or_else(|| {
                    codex_intent::dry_run(&text, record.plan.as_ref().expect("plan"))
                });
                let mut out = format!(
                    "intent {} state={} confidence={:.2}\n",
                    record.id,
                    record.state.name(),
                    record.confidence
                );
                out.push_str(&dry.render());
                Ok(out)
            }
        }
        IntentCommand::Run {
            target,
            json,
            yes,
            dry_run,
        } => {
            let graph = codex_client::host_graph::host_graph();
            let id = if engine.load(&target).is_ok() {
                target.clone()
            } else {
                let epoch = graph.epoch().get();
                engine.plan(&target, &actor(), epoch)?.id
            };
            if dry_run {
                let record = engine.load(&id)?;
                let plan = record
                    .plan
                    .clone()
                    .ok_or_else(|| validation(format!("intent `{id}` has no plan")))?;
                let outcome = codex_intent::execute_with(
                    &graph,
                    &plan,
                    codex_intent::RunOptions {
                        allow_runners: false,
                        dry_run: true,
                    },
                )?;
                return if json {
                    serde_json::to_string_pretty(&outcome).map_err(|error| {
                        validation(format!("cannot serialize the outcome: {error}"))
                    })
                } else {
                    let mut out = format!("dry-run: {}\n", outcome.summary);
                    for step in &outcome.steps {
                        out.push_str(&runner_line(step));
                    }
                    Ok(out)
                };
            }
            let record = engine.run_with(
                &id,
                &graph,
                codex_intent::RunOptions {
                    allow_runners: yes,
                    dry_run: false,
                },
            )?;
            if json {
                record_json(&record)
            } else {
                let mut out = record.report_line();
                out.push('\n');
                if let Some(outcome) = &record.outcome {
                    for step in &outcome.steps {
                        out.push_str(&runner_line(step));
                    }
                }
                Ok(out)
            }
        }
        IntentCommand::Verify { id, json } => {
            let record = engine.verify(&id)?;
            if json {
                record_json(&record)
            } else {
                let mut out = format!("intent {} verification\n", record.id);
                if let Some(verification) = &record.verification {
                    for check in &verification.checks {
                        out.push_str(&format!(
                            "  {} {} ({})\n",
                            if check.ok { "ok" } else { "failed" },
                            check.check,
                            check.detail
                        ));
                    }
                    out.push_str(&format!(
                        "verification: {}\n",
                        if verification.ok { "passed" } else { "failed" }
                    ));
                }
                Ok(out)
            }
        }
        IntentCommand::Report { id, json } => {
            let record = engine.load(&id)?;
            if json {
                let value = json!({
                    "id": record.id,
                    "state": record.state.name(),
                    "report": record.report_line(),
                    "verification": record.verification,
                    "txn": record.txn,
                    "lease": record.lease_source.map(|source| source.name()),
                    "blocked_by": record.blocked_by,
                });
                serde_json::to_string_pretty(&value)
                    .map_err(|error| validation(format!("cannot serialize the report: {error}")))
            } else {
                Ok(format!("{}\n", record.report_line()))
            }
        }
        IntentCommand::Undo { id, json } => {
            let graph = codex_client::host_graph::host_graph();
            let record = engine.undo(&id, &graph)?;
            if json {
                record_json(&record)
            } else {
                let mut out = format!("intent {} undo\n", record.id);
                if let Some(report) = &record.undo {
                    for step in &report.steps {
                        out.push_str(&format!(
                            "  {} {} {} ({})\n",
                            if step.ok { "ok" } else { "failed" },
                            step.id,
                            step.argv.join(" "),
                            step.detail
                        ));
                    }
                    out.push_str(&format!(
                        "undo: {}\n",
                        if report.ok { "ok" } else { "incomplete" }
                    ));
                }
                Ok(out)
            }
        }
        IntentCommand::List { json } => {
            let records = engine.store.list();
            if json {
                let items: Vec<JsonValue> = records
                    .iter()
                    .map(|record| {
                        json!({
                            "id": record.id,
                            "state": record.state.name(),
                            "text": record.text,
                            "txn": record.txn.id,
                        })
                    })
                    .collect();
                serde_json::to_string_pretty(&json!({"intents": items}))
                    .map_err(|error| validation(format!("cannot serialize: {error}")))
            } else {
                let mut out = String::new();
                for record in records {
                    out.push_str(&format!(
                        "{} {} {}\n",
                        record.id,
                        record.state.name(),
                        record.text
                    ));
                }
                if out.is_empty() {
                    out.push_str("no intents\n");
                }
                Ok(out)
            }
        }
    }
}
