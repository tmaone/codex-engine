//! The contract executor (§16.8): run a `Resolved`/`Anchored` contract against the graph and
//! return the result chain.
//!
//! Decisions recorded in the ORD-151 `## RESULT`: `tool` nodes resolve the binary through the
//! `bin` domain before any spawn (a typed refusal, never a spawn of an unknown name); a
//! `dry-run` defers `tool` nodes with their plan preview; `iterate` runs its body sequentially
//! (the `parallel` cap is parsed and recorded); `ask` is deferred in an interactive contract
//! and refused outside it; `contract` nodes with no inline `nodes` look the `ref` up in a plan
//! table supplied to the executor.

use std::collections::BTreeMap;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use codex_graph::Graph;
use codex_lang::{Ctx, EvalValue, evaluate_program, is_truthy, parse};
use codex_proto::{CodexError, DataValue};

use crate::envelope::{Envelope, Mode, Priority, Verbosity, Wait};
use crate::node::{Join, Node, NodeKind, OnFail, validate_nodes};
use crate::result::{
    Anchor, Event, Evidence, NodeError, NodeResult, NodeState, PostconditionResult, ResultChain,
    Summary,
};
use crate::state::ContractState;

/// The contract executor: runs a resolved contract against a graph.
#[derive(Debug)]
pub struct Executor<'a> {
    graph: &'a Graph,
    plans: BTreeMap<String, Vec<Node>>,
}

struct RunCtx {
    dry_run: bool,
    verbose: bool,
    interactive: bool,
    stream: bool,
    vars: Vec<(String, EvalValue)>,
    events: Vec<Event>,
    child_chains: Vec<ResultChain>,
}

impl<'a> Executor<'a> {
    /// A new executor over `graph`.
    pub fn new(graph: &'a Graph) -> Self {
        Self {
            graph,
            plans: BTreeMap::new(),
        }
    }

    /// Register named plans for `contract` nodes (`ref: plan:<name>`).
    pub fn with_plans(mut self, plans: BTreeMap<String, Vec<Node>>) -> Self {
        self.plans = plans;
        self
    }

    /// Execute `envelope` at `state`, returning the result chain.
    pub fn execute(&self, envelope: &Envelope, state: &ContractState) -> ResultChain {
        let contract_id = envelope.contract_id();
        let mut chain = ResultChain::new(contract_id);
        chain.anchor = match state {
            ContractState::Anchored {
                plan_hash,
                graph_epoch,
            } => Some(Anchor {
                plan_hash: plan_hash.clone(),
                graph_epoch: *graph_epoch,
            }),
            _ => None,
        };

        if let Err(message) = state.accepts(envelope.mode) {
            chain.state = NodeState::Failed;
            chain.nodes.push(contract_failure(message));
            chain.summary = Summary::of(&chain.nodes);
            return chain;
        }
        if let Err(message) = validate_nodes(&envelope.nodes) {
            chain.state = NodeState::Failed;
            chain.nodes.push(contract_failure(message));
            chain.summary = Summary::of(&chain.nodes);
            return chain;
        }

        if envelope.mode == Mode::Check {
            for node in &envelope.nodes {
                let mut result =
                    NodeResult::new(node.id.clone(), node.kind.kind_name(), NodeState::Skipped);
                result.out = Some(serde_json::json!({"check": "valid"}));
                chain.nodes.push(result);
            }
            chain.summary = Summary::of(&chain.nodes);
            chain.state = NodeState::Ok;
            return chain;
        }

        let started = Instant::now();
        let mut ctx = RunCtx {
            dry_run: envelope.mode == Mode::DryRun,
            verbose: envelope.verbosity == Verbosity::Verbose,
            interactive: envelope.priority == Priority::Interactive,
            stream: envelope.wait == Wait::Stream,
            vars: Vec::new(),
            events: Vec::new(),
            child_chains: Vec::new(),
        };

        for node in &envelope.nodes {
            let result = self.run_node(node, &mut ctx);
            let failed = result.state == NodeState::Failed;
            let on_fail = node.on_fail;
            chain.nodes.push(result);
            if failed {
                match on_fail {
                    OnFail::Next => continue,
                    OnFail::Stop | OnFail::Rollback | OnFail::Ask => break,
                }
            }
        }

        chain.child_chains = ctx.child_chains;
        chain.events = ctx.events;

        let mut postconditions = Vec::new();
        for check in &envelope.postconditions {
            postconditions.push(self.evaluate_postcondition(check, &[]));
        }
        let postconditions_ok = postconditions.iter().all(|entry| entry.ok);
        chain.postconditions = postconditions;

        chain.summary = Summary::of(&chain.nodes);
        chain.summary.elapsed_ms = started.elapsed().as_millis() as u64;
        chain.state = if chain.summary.failed > 0 || !postconditions_ok {
            NodeState::Failed
        } else {
            NodeState::Ok
        };
        chain
    }

    fn run_node(&self, node: &Node, ctx: &mut RunCtx) -> NodeResult {
        let started = Instant::now();
        let started_at = chrono::Utc::now().to_rfc3339();
        let mut result = NodeResult::new(node.id.clone(), node.kind.kind_name(), NodeState::Ok);
        result.started = started_at.clone();
        if ctx.stream {
            ctx.events.push(Event {
                node_id: node.id.clone(),
                kind: "started".to_string(),
                state: None,
            });
        }

        if let Some(when) = &node.when {
            match self.eval_bool(when, ctx) {
                Ok(true) => {}
                Ok(false) => {
                    result.state = NodeState::Skipped;
                    result.ended = chrono::Utc::now().to_rfc3339();
                    result.duration_ms = started.elapsed().as_millis() as u64;
                    return result;
                }
                Err(error) => {
                    result.state = NodeState::Failed;
                    result.error = Some(error);
                    result.ended = chrono::Utc::now().to_rfc3339();
                    result.duration_ms = started.elapsed().as_millis() as u64;
                    return result;
                }
            }
        }

        let attempts_allowed = node.retries.saturating_add(1).max(1);
        let mut attempts = 0;
        loop {
            attempts += 1;
            result = self.run_node_once(node, ctx);
            if result.state != NodeState::Failed || attempts >= attempts_allowed {
                break;
            }
            if ctx.dry_run {
                break;
            }
        }
        result.attempts = attempts;
        result.started = started_at.clone();

        if let Some(check) = &node.postcondition {
            let evaluation = self.evaluate_postcondition(check, &ctx.vars);
            let ok = evaluation.ok;
            let evaluable = evaluation.evaluable;
            result.postcondition = Some(evaluation);
            if !ok && result.state == NodeState::Ok {
                if evaluable {
                    // A postcondition that evaluates false is a verification failure.
                    result.state = NodeState::Failed;
                    result.error = Some(NodeError::new(
                        "E_VERIFY",
                        format!("postcondition not satisfied: {check}"),
                    ));
                } else {
                    // Cannot be evaluated at all: `uncertain`, never retried blindly.
                    result.state = NodeState::Uncertain;
                }
            }
        }

        result.undo = node.undo.clone();
        result.duration_ms = started.elapsed().as_millis() as u64;
        result.ended = chrono::Utc::now().to_rfc3339();

        if ctx.stream {
            ctx.events.push(Event {
                node_id: node.id.clone(),
                kind: "finished".to_string(),
                state: Some(result.state.name().to_string()),
            });
        }
        result
    }

    fn run_node_once(&self, node: &Node, ctx: &mut RunCtx) -> NodeResult {
        let mut result = NodeResult::new(node.id.clone(), node.kind.kind_name(), NodeState::Ok);
        match &node.kind {
            NodeKind::Cell { path } => self.exec_cell(path, &mut result),
            NodeKind::Tool { card, argv } => self.exec_tool(card, argv, ctx, &mut result),
            NodeKind::Expr { source } => self.exec_expr(source, ctx, &mut result),
            NodeKind::Contract { reference, nodes } => {
                self.exec_contract(node, reference.as_deref(), nodes, ctx, &mut result)
            }
            NodeKind::Condition {
                cond,
                then,
                otherwise,
            } => self.exec_condition(cond, then, otherwise, ctx, &mut result),
            NodeKind::Iterate {
                over,
                as_name,
                parallel,
                body,
            } => self.exec_iterate(over, as_name, *parallel, body, ctx, &mut result),
            NodeKind::Parallel { branches, join } => {
                self.exec_parallel(branches, *join, ctx, &mut result)
            }
            NodeKind::Sequence { nodes } => self.exec_sequence(nodes, ctx, &mut result),
            NodeKind::Wait { until, max } => self.exec_wait(until, *max, ctx, &mut result),
            NodeKind::Assert { check } => self.exec_assert(check, ctx, &mut result),
            NodeKind::Report { format } => {
                result.out = Some(serde_json::json!({"report": format}));
            }
            NodeKind::Ask { prompt } => {
                if ctx.interactive {
                    result.state = NodeState::Deferred;
                    result.out = Some(serde_json::json!({"prompt": prompt, "answer": null}));
                    result.error = Some(NodeError::new(
                        "E_DEFERRED",
                        "interactive ask has no answerer in this session",
                    ));
                } else {
                    result.state = NodeState::Failed;
                    result.error = Some(NodeError::new(
                        "E_NOT_ALLOWED",
                        "an `ask` node is only allowed in an interactive-priority contract",
                    ));
                }
            }
        }
        result
    }

    fn exec_cell(&self, path: &str, result: &mut NodeResult) {
        let parsed = match path.parse::<codex_proto::CellPath>() {
            Ok(parsed) => parsed,
            Err(error) => {
                fail(result, "E_PARSE", error.to_string());
                return;
            }
        };
        match self.graph.resolve(&parsed) {
            Ok(cell) => {
                let value = cell.value.to_json();
                result.evidence = Evidence::from_text(&value.to_string());
                result.out = Some(value);
            }
            Err(error) => {
                fail(result, error.code().as_str(), error.to_string());
            }
        }
    }

    fn exec_tool(&self, card: &str, argv: &[String], ctx: &RunCtx, result: &mut NodeResult) {
        let plan = format!("{card} {}", argv.join(" ")).trim().to_string();
        if ctx.dry_run {
            result.state = NodeState::Deferred;
            result.out = Some(serde_json::json!({"plan": plan, "spawned": false}));
            return;
        }
        // Typed refusal before spawn: the binary must resolve in the `bin` domain.
        let probe = format!("bin.{card}");
        match probe.parse::<codex_proto::CellPath>() {
            Ok(path) => match self.graph.resolve(&path) {
                Ok(cell) if cell.kind.is_some() && !cell.value.is_null() => {}
                Ok(_) => {
                    fail(
                        result,
                        "E_NOT_FOUND",
                        format!("tool `{card}` is not in the bin domain"),
                    );
                    return;
                }
                Err(error) => {
                    fail(result, error.code().as_str(), error.to_string());
                    return;
                }
            },
            Err(error) => {
                fail(result, "E_PARSE", error.to_string());
                return;
            }
        }
        let output = Command::new(card).args(argv).stdin(Stdio::null()).output();
        match output {
            Ok(output) => {
                let code = output.status.code();
                let stdout = String::from_utf8_lossy(&output.stdout).to_string();
                let stderr = String::from_utf8_lossy(&output.stderr).to_string();
                result.exit = code;
                result.evidence = Evidence::from_text(&stdout);
                result.out = Some(serde_json::json!({
                    "exit": code,
                    "stdout_bytes": stdout.len(),
                    "stderr_bytes": stderr.len(),
                }));
                if ctx.verbose {
                    result.stdout = Some(stdout);
                    result.stderr = Some(stderr);
                }
                if code == Some(0) {
                    result.state = NodeState::Ok;
                } else {
                    result.state = NodeState::Failed;
                    result.error = Some(NodeError::new(
                        "E_EXEC",
                        format!("tool `{card}` exited with {:?}", code),
                    ));
                }
            }
            Err(error) => {
                fail(result, "E_EXEC", format!("cannot spawn `{card}`: {error}"));
            }
        }
    }

    fn exec_expr(&self, source: &str, ctx: &RunCtx, result: &mut NodeResult) {
        match self.eval_value(source, ctx) {
            Ok(value) => match value.to_data_value() {
                Ok(data) => {
                    let json = data.to_json();
                    result.evidence = Evidence::from_text(&json.to_string());
                    result.out = Some(json);
                }
                Err(error) => {
                    fail(result, "E_TYPE", error.message);
                }
            },
            Err(error) => {
                result.state = NodeState::Failed;
                result.error = Some(error);
            }
        }
    }

    fn exec_contract(
        &self,
        node: &Node,
        reference: Option<&str>,
        nodes: &[Node],
        ctx: &mut RunCtx,
        result: &mut NodeResult,
    ) {
        let body: Vec<Node> = if !nodes.is_empty() {
            nodes.to_vec()
        } else if let Some(reference) = reference {
            let name = reference.strip_prefix("plan:").unwrap_or(reference);
            match self.plans.get(name) {
                Some(plan) => plan.clone(),
                None => {
                    fail(
                        result,
                        "E_NOT_FOUND",
                        format!("plan reference `{reference}` is not registered"),
                    );
                    return;
                }
            }
        } else {
            result.state = NodeState::Skipped;
            return;
        };

        let mut child = ResultChain::new(format!("{}/{}", node.id, "chain"));
        let mut failed = false;
        for node in &body {
            let node_result = self.run_node(node, ctx);
            if node_result.state == NodeState::Failed {
                failed = true;
            }
            child.nodes.push(node_result);
        }
        child.summary = Summary::of(&child.nodes);
        child.state = if failed {
            NodeState::Failed
        } else {
            NodeState::Ok
        };
        result.children = child.nodes.clone();
        result.state = child.state;
        if failed {
            result.error = Some(NodeError::new("E_CHILD", "a nested contract node failed"));
        }
        ctx.child_chains.push(child);
    }

    fn exec_condition(
        &self,
        cond: &str,
        then: &[Node],
        otherwise: &[Node],
        ctx: &mut RunCtx,
        result: &mut NodeResult,
    ) {
        let (chosen, branch_name) = match self.eval_bool(cond, ctx) {
            Ok(true) => (then, "then"),
            Ok(false) => (otherwise, "else"),
            Err(error) => {
                result.state = NodeState::Failed;
                result.error = Some(error);
                return;
            }
        };
        let mut failed = false;
        for node in chosen {
            let child = self.run_node(node, ctx);
            if child.state == NodeState::Failed {
                failed = true;
            }
            result.children.push(child);
        }
        result.out = Some(serde_json::json!({"branch": branch_name}));
        if failed {
            result.state = NodeState::Failed;
            result.error = Some(NodeError::new("E_CHILD", "a condition branch node failed"));
        }
    }

    fn exec_iterate(
        &self,
        over: &str,
        as_name: &str,
        parallel: u32,
        body: &[Node],
        ctx: &mut RunCtx,
        result: &mut NodeResult,
    ) {
        let value = match self.eval_value(over, ctx) {
            Ok(value) => value,
            Err(error) => {
                result.state = NodeState::Failed;
                result.error = Some(error);
                return;
            }
        };
        let items = match value {
            EvalValue::List(items) => items,
            other => {
                fail(
                    result,
                    "E_TYPE",
                    format!(
                        "iterate `over` must evaluate to a list, got {}",
                        other.type_name()
                    ),
                );
                return;
            }
        };
        let mut failed = false;
        let mut count = 0usize;
        for item in items {
            count += 1;
            if !as_name.is_empty() {
                ctx.vars.push((as_name.to_string(), item));
            }
            for node in body {
                let child = self.run_node(node, ctx);
                if child.state == NodeState::Failed {
                    failed = true;
                }
                result.children.push(child);
            }
            if !as_name.is_empty() {
                ctx.vars.pop();
            }
        }
        result.out = Some(serde_json::json!({
            "iterations": count,
            "parallel_cap": parallel,
        }));
        if failed {
            result.state = NodeState::Failed;
            result.error = Some(NodeError::new("E_CHILD", "an iterate body node failed"));
        }
    }

    fn exec_parallel(
        &self,
        branches: &[Node],
        join: Join,
        ctx: &mut RunCtx,
        result: &mut NodeResult,
    ) {
        let mut ok_count = 0usize;
        let mut failed_count = 0usize;
        for node in branches {
            let child = self.run_node(node, ctx);
            match child.state {
                NodeState::Failed => failed_count += 1,
                _ => ok_count += 1,
            }
            result.children.push(child);
        }
        let joined_ok = match join {
            Join::All => failed_count == 0,
            Join::Any => ok_count > 0,
            Join::None => true,
        };
        result.out = Some(serde_json::json!({
            "branches": branches.len(),
            "ok": ok_count,
            "failed": failed_count,
            "join": match join {
                Join::All => "all",
                Join::Any => "any",
                Join::None => "none",
            },
        }));
        if !joined_ok {
            result.state = NodeState::Failed;
            result.error = Some(NodeError::new("E_JOIN", "parallel join failed"));
        }
    }

    fn exec_sequence(&self, nodes: &[Node], ctx: &mut RunCtx, result: &mut NodeResult) {
        let mut failed = false;
        for node in nodes {
            let child = self.run_node(node, ctx);
            if child.state == NodeState::Failed {
                failed = true;
            }
            result.children.push(child);
        }
        if failed {
            result.state = NodeState::Failed;
            result.error = Some(NodeError::new("E_CHILD", "a sequence node failed"));
        }
    }

    fn exec_wait(&self, until: &str, max: Option<u64>, ctx: &RunCtx, result: &mut NodeResult) {
        let start = Instant::now();
        let max_secs = max.unwrap_or(0);
        loop {
            match self.eval_bool(until, ctx) {
                Ok(true) => {
                    result.out = Some(serde_json::json!({
                        "waited_ms": start.elapsed().as_millis() as u64,
                    }));
                    return;
                }
                Ok(false) => {
                    if start.elapsed() >= Duration::from_secs(max_secs) {
                        result.state = NodeState::Failed;
                        result.error = Some(NodeError::new(
                            "E_TIMEOUT",
                            format!("wait `{until}` did not hold within {max_secs}s"),
                        ));
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(error) => {
                    result.state = NodeState::Failed;
                    result.error = Some(error);
                    return;
                }
            }
        }
    }

    fn exec_assert(&self, check: &str, ctx: &RunCtx, result: &mut NodeResult) {
        match self.eval_bool(check, ctx) {
            Ok(true) => {
                result.out = Some(serde_json::json!({"check": check, "ok": true}));
            }
            Ok(false) => {
                fail(result, "E_VERIFY", format!("assertion failed: {check}"));
            }
            Err(error) => {
                result.state = NodeState::Failed;
                result.error = Some(error);
            }
        }
    }

    /// Evaluate a postcondition expression: `ok` is true when the expression is truthy and
    /// evaluable; an unevaluable expression yields `ok: false` with the message.
    fn evaluate_postcondition(
        &self,
        check: &str,
        vars: &[(String, EvalValue)],
    ) -> PostconditionResult {
        let ctx = RunCtx {
            dry_run: true,
            verbose: false,
            interactive: false,
            stream: false,
            vars: vars.to_vec(),
            events: Vec::new(),
            child_chains: Vec::new(),
        };
        match self.eval_bool(check, &ctx) {
            Ok(true) => PostconditionResult {
                check: check.to_string(),
                ok: true,
                evaluable: true,
                message: None,
            },
            Ok(false) => PostconditionResult {
                check: check.to_string(),
                ok: false,
                evaluable: true,
                message: Some(format!("postcondition `{check}` is false")),
            },
            Err(error) => PostconditionResult {
                check: check.to_string(),
                ok: false,
                evaluable: false,
                message: Some(format!("{}: {}", error.kind, error.message)),
            },
        }
    }

    fn eval_bool(&self, source: &str, ctx: &RunCtx) -> Result<bool, NodeError> {
        let value = self.eval_value(source, ctx)?;
        Ok(is_truthy(&value))
    }

    fn eval_value(&self, source: &str, ctx: &RunCtx) -> Result<EvalValue, NodeError> {
        let program = parse(source)
            .map_err(|error| NodeError::new(error.code().as_str(), error.to_string()))?;
        let mut lang_ctx = Ctx::new();
        lang_ctx.set_source(source);
        for (name, value) in &ctx.vars {
            lang_ctx.bind(name, value.clone());
        }
        let outcome = evaluate_program(&program, &mut lang_ctx);
        if let Some(error) = outcome.error {
            return Err(NodeError::new("E_EVAL", error.message));
        }
        match outcome.value {
            EvalValue::Error(error) => Err(NodeError::new("E_EVAL", error.message)),
            value => Ok(value),
        }
    }
}

fn fail(result: &mut NodeResult, kind: &str, message: impl Into<String>) {
    result.state = NodeState::Failed;
    result.error = Some(NodeError::new(kind, message));
}

fn contract_failure(message: impl Into<String>) -> NodeResult {
    let mut result = NodeResult::new("contract", "contract", NodeState::Failed);
    result.error = Some(NodeError::new("E_CONTRACT", message));
    result
}

/// Convert a `CodexError` into a node error (kind = the `E_*` code).
pub fn node_error_from_codex(error: &CodexError) -> NodeError {
    NodeError::new(error.code().as_str(), error.to_string())
}

/// Convert a `DataValue` into the JSON form used in `out`.
pub fn data_value_json(value: &DataValue) -> serde_json::Value {
    value.to_json()
}
