//! Execution through the M8.5 contract executor (`Executor`), the plan's undo (the reverse of the
//! DAG), and the report.

use std::process::Stdio;

use serde::{Deserialize, Serialize};

use codex_contract::{
    ContractState, Envelope, Executor, Mode, Node, NodeKind, NodeState, ResultChain,
};
use codex_graph::Graph;
use codex_proto::{CodexError, ErrorCode, ErrorPayload};

use crate::capability::ON_DEMAND_RUNNERS;
use crate::plan::{Plan, Step, StepOp, compile_envelope};
use crate::verify::{Verification, verify_plan};

/// One step's execution outcome, read from the contract result chain.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepOutcome {
    /// The step id.
    pub id: String,
    /// The step op name.
    pub op: String,
    /// The contract node state name.
    pub state: String,
    /// Whether the step succeeded.
    pub ok: bool,
    /// The error message when it failed.
    #[serde(default)]
    pub error: Option<String>,
    /// The tool exit code when there was one.
    #[serde(default)]
    pub exit: Option<i32>,
    /// The on-demand runner of an `ensure` step (`nix`, `uvx`, `npx`), when the step ran one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
    /// The runner argv, when the step ran one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub argv: Option<Vec<String>>,
}

/// Options for executing a plan (§15.4 on-demand runners, T179).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RunOptions {
    /// The write grant: execute on-demand runner steps (`nix run`, `uvx`, `npx`).
    pub allow_runners: bool,
    /// Plan only: a runner step is shown (`deferred`), nothing is spawned.
    pub dry_run: bool,
}

/// Whether `step` is an on-demand runner ensure step (§15.4: `nix run`, `uvx`, `npx`).
pub fn is_runner_step(step: &Step) -> bool {
    step.op == StepOp::Ensure
        && step
            .tool
            .as_deref()
            .is_some_and(|tool| ON_DEMAND_RUNNERS.contains(&tool))
}

/// What `run` returns.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Outcome {
    /// The contract result chain (the one execution path).
    pub chain: ResultChain,
    /// One outcome per plan step.
    pub steps: Vec<StepOutcome>,
    /// The verification result.
    pub verification: Verification,
    /// Whether every step and every postcondition succeeded.
    pub ok: bool,
    /// The one-line summary.
    pub summary: String,
    /// The paths the run changed (for the undo journal and the report).
    pub changed: Vec<String>,
}

/// Result-chain step outcomes keyed by node id.
fn step_outcomes(plan: &Plan, chain: &ResultChain) -> Vec<StepOutcome> {
    plan.steps
        .iter()
        .map(|step| {
            let node = find_node(chain, &step.id);
            match node {
                Some(node) => StepOutcome {
                    id: step.id.clone(),
                    op: step.op.name().to_string(),
                    state: node.state.name().to_string(),
                    ok: node.state == NodeState::Ok,
                    error: node
                        .error
                        .as_ref()
                        .map(|e| format!("{}: {}", e.kind, e.message)),
                    exit: node.exit,
                    runner: None,
                    argv: None,
                },
                None => StepOutcome {
                    id: step.id.clone(),
                    op: step.op.name().to_string(),
                    state: "skipped".to_string(),
                    ok: true,
                    error: None,
                    exit: None,
                    runner: None,
                    argv: None,
                },
            }
        })
        .collect()
}

fn find_node<'a>(chain: &'a ResultChain, id: &str) -> Option<&'a codex_contract::NodeResult> {
    chain.nodes.iter().find(|node| node.id == id).or_else(|| {
        chain
            .nodes
            .iter()
            .flat_map(|n| n.children.iter())
            .find(|n| n.id == id)
    })
}

/// Execute a plan through the contract executor (the single execution path, §15.5).
///
/// The plan compiles to an Anchored envelope (`compile_envelope`); transform steps whose tool
/// writes to stdout (jq) have that stdout written to the step's `out` path by the engine, which
/// is the engine's own diff becoming real.
pub fn execute(graph: &Graph, plan: &Plan) -> Result<Outcome, CodexError> {
    execute_with(graph, plan, RunOptions::default())
}

/// Execute a plan with options: on-demand runner steps (`nix run`, `uvx`, `npx`) are refused
/// with `E_GRANT_DENIED` without the write grant (`allow_runners`), planned only in a dry-run,
/// and executed under the grant — each spawn recorded in the step outcome (runner, argv, exit);
/// a failing runner is a typed step failure, never a panic.
pub fn execute_with(graph: &Graph, plan: &Plan, opts: RunOptions) -> Result<Outcome, CodexError> {
    let runners: Vec<&Step> = plan.steps.iter().filter(|s| is_runner_step(s)).collect();
    if let Some(step) = runners.first()
        && !opts.allow_runners
        && !opts.dry_run
    {
        return Err(CodexError::Coded(ErrorPayload::new(
            ErrorCode::GrantDenied,
            format!(
                "on-demand runner step `{}` (`{}`) needs the write grant: re-run with --yes",
                step.description,
                step.argv.join(" ")
            ),
        )));
    }
    let mode = if opts.dry_run {
        Mode::DryRun
    } else {
        Mode::Apply
    };
    let (envelope, state) = compile_envelope(plan, mode);
    let executor = Executor::new(graph);
    let chain = executor.execute(&envelope, &state);
    let mut steps = step_outcomes(plan, &chain);
    // on-demand runner steps: deferred in a dry-run, spawned under the write grant
    for step in &runners {
        let runner = step
            .argv
            .first()
            .cloned()
            .or_else(|| step.tool.clone())
            .unwrap_or_default();
        let outcome = if opts.dry_run {
            StepOutcome {
                id: step.id.clone(),
                op: step.op.name().to_string(),
                state: "deferred".to_string(),
                ok: true,
                error: None,
                exit: None,
                runner: Some(runner),
                argv: Some(step.argv.clone()),
            }
        } else {
            run_on_demand(step, &runner)
        };
        if let Some(slot) = steps.iter_mut().find(|slot| slot.id == step.id) {
            *slot = outcome;
        } else {
            steps.push(outcome);
        }
    }
    let mut changed = Vec::new();
    for step in &plan.steps {
        if !matches!(
            step.op,
            StepOp::Move | StepOp::Copy | StepOp::Transform | StepOp::Mkdir
        ) {
            continue;
        }
        if step.op == StepOp::Transform
            && let Some(out) = step.args["out"].as_str()
            && let Some(node) = find_node(&chain, &step.id)
            && let Some(stdout) = &node.stdout
            && !stdout.is_empty()
        {
            let _ = std::fs::write(out, stdout);
        }
        if let Some(dst) = step.args["dst"].as_str() {
            changed.push(dst.to_string());
        }
        if let Some(out) = step.args["out"].as_str() {
            changed.push(out.to_string());
        }
        if step.op == StepOp::Mkdir
            && let Some(dir) = step.argv.get(1)
        {
            changed.push(dir.clone());
        }
    }
    let verification = verify_plan(plan);
    let steps_ok = steps.iter().all(|s| s.ok);
    let ok = steps_ok && verification.ok;
    let summary = summarise(plan, &steps, &verification);
    Ok(Outcome {
        chain,
        steps,
        verification,
        ok,
        summary,
        changed,
    })
}

/// Spawn one on-demand runner step: `<runner> <args…>` (an argv array, never a shell string).
/// A failing or unspawnable runner is a typed step failure carrying the exit code.
fn run_on_demand(step: &Step, runner: &str) -> StepOutcome {
    let argv = step.argv.clone();
    let trailing: Vec<String> = argv.iter().skip(1).cloned().collect();
    let base = StepOutcome {
        id: step.id.clone(),
        op: step.op.name().to_string(),
        state: "failed".to_string(),
        ok: false,
        error: None,
        exit: None,
        runner: Some(runner.to_string()),
        argv: Some(argv),
    };
    let output = std::process::Command::new(runner)
        .args(&trailing)
        .stdin(Stdio::null())
        .output();
    match output {
        Ok(output) => {
            let code = output.status.code();
            let ok = code == Some(0);
            StepOutcome {
                state: if ok { "ok" } else { "failed" }.to_string(),
                ok,
                exit: code,
                error: if ok {
                    None
                } else {
                    Some(format!(
                        "E_EXEC: on-demand runner `{runner}` exited with {code:?} ({})",
                        String::from_utf8_lossy(&output.stderr).trim()
                    ))
                },
                ..base
            }
        }
        Err(error) => StepOutcome {
            error: Some(format!("E_EXEC: cannot spawn `{runner}`: {error}")),
            ..base
        },
    }
}

fn summarise(plan: &Plan, steps: &[StepOutcome], verification: &Verification) -> String {
    let done = steps.iter().filter(|s| s.ok).count();
    let failed = steps.len() - done;
    let items: usize = plan.enumerated.iter().map(|set| set.count).sum();
    let bytes: u64 = plan.enumerated.iter().map(|set| set.bytes).sum();
    format!(
        "{} {} ({}) — {} of {} steps ok; checks {}",
        items,
        if items == 1 { "item" } else { "items" },
        crate::enumerate::human_bytes(bytes),
        done,
        steps.len(),
        if verification.ok { "passed" } else { "failed" }
    ) + if failed > 0 {
        " (failed steps present)"
    } else {
        ""
    }
}

/// One undo step's outcome.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UndoOutcome {
    /// The step id whose inverse ran.
    pub id: String,
    /// The inverse argv.
    pub argv: Vec<String>,
    /// Whether the inverse succeeded.
    pub ok: bool,
    /// The detail (stderr tail on failure).
    pub detail: String,
}

/// What `undo` returns.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UndoReport {
    /// One outcome per inverted step, in reverse DAG order.
    pub steps: Vec<UndoOutcome>,
    /// Whether every inverse succeeded.
    pub ok: bool,
}

/// Undo a plan: reverse the DAG, running each executed step's inverse through the contract
/// executor (a `tool` node per inverse).
///
/// `executed` names the step ids that ran; when empty every step with an undo runs.
pub fn undo(graph: &Graph, plan: &Plan, executed: &[String]) -> UndoReport {
    let mut nodes: Vec<Node> = Vec::new();
    let mut outcomes: Vec<UndoOutcome> = Vec::new();
    for step in plan.steps.iter().rev() {
        let Some(undo) = &step.undo else { continue };
        if !executed.is_empty() && !executed.contains(&step.id) {
            continue;
        }
        let node_id = format!("undo-{}", step.id);
        nodes.push(Node::new(
            node_id.clone(),
            NodeKind::Tool {
                card: undo.tool.clone(),
                argv: undo.argv.clone(),
            },
        ));
    }
    if nodes.is_empty() {
        return UndoReport {
            steps: outcomes,
            ok: true,
        };
    }
    let mut envelope = Envelope {
        id: Some(format!("{}-undo", plan.id)),
        from: "user:intent".to_string(),
        mode: Mode::Apply,
        ..Envelope::default()
    };
    envelope
        .annotations
        .insert("undo".to_string(), plan.id.clone());
    envelope.nodes = nodes;
    let state = ContractState::Anchored {
        plan_hash: codex_contract::plan_hash(&envelope.nodes),
        graph_epoch: plan.graph_epoch,
    };
    let chain = Executor::new(graph).execute(&envelope, &state);
    for step in plan.steps.iter().rev() {
        let Some(undo) = &step.undo else { continue };
        if !executed.is_empty() && !executed.contains(&step.id) {
            continue;
        }
        let node_id = format!("undo-{}", step.id);
        let node = chain.nodes.iter().find(|n| n.id == node_id);
        let (ok, detail) = match node {
            Some(node) if node.state == NodeState::Ok => (true, "ok".to_string()),
            Some(node) if step.op == StepOp::Mkdir && node.state == NodeState::Failed => {
                // `rmdir` on a non-empty directory is not an undo failure (it held other files).
                (true, "directory not empty; left in place".to_string())
            }
            Some(node) => (
                false,
                node.error
                    .as_ref()
                    .map(|e| format!("{}: {}", e.kind, e.message))
                    .unwrap_or_else(|| "failed".to_string()),
            ),
            None => (false, "no node result".to_string()),
        };
        outcomes.push(UndoOutcome {
            id: step.id.clone(),
            argv: undo.argv.clone(),
            ok,
            detail,
        });
    }
    let ok = outcomes.iter().all(|outcome| outcome.ok);
    UndoReport {
        steps: outcomes,
        ok,
    }
}
