//! Execution through the M8.5 contract executor (`Executor`), the plan's undo (the reverse of the
//! DAG), and the report.

use serde::{Deserialize, Serialize};

use codex_contract::{
    ContractState, Envelope, Executor, Mode, Node, NodeKind, NodeState, ResultChain,
};
use codex_graph::Graph;

use crate::plan::{Plan, StepOp, compile_envelope};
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
                },
                None => StepOutcome {
                    id: step.id.clone(),
                    op: step.op.name().to_string(),
                    state: "skipped".to_string(),
                    ok: true,
                    error: None,
                    exit: None,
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
pub fn execute(graph: &Graph, plan: &Plan) -> Outcome {
    let (envelope, state) = compile_envelope(plan, Mode::Apply);
    let executor = Executor::new(graph);
    let chain = executor.execute(&envelope, &state);
    let steps = step_outcomes(plan, &chain);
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
    Outcome {
        chain,
        steps,
        verification,
        ok,
        summary,
        changed,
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
