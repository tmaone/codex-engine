//! The result chain (§16.8): the result tree with the same shape as the contract.

use serde::{Deserialize, Serialize};

/// Per-node state (§16.8).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum NodeState {
    /// Ran and succeeded.
    Ok,
    /// Ran and failed.
    Failed,
    /// Did not run (guard false, branch not taken).
    Skipped,
    /// Cancelled before or during the run.
    Cancelled,
    /// Deferred (dry-run preview, interactive-only node, `wait: detach`).
    Deferred,
    /// Ran, but the postcondition could not be evaluated — never retried blindly.
    Uncertain,
}

impl NodeState {
    /// Whether the state counts as a success for a join/sequence.
    pub fn is_ok(self) -> bool {
        matches!(
            self,
            NodeState::Ok | NodeState::Skipped | NodeState::Deferred
        )
    }

    /// The state name as written in JSON.
    pub fn name(self) -> &'static str {
        match self {
            NodeState::Ok => "ok",
            NodeState::Failed => "failed",
            NodeState::Skipped => "skipped",
            NodeState::Cancelled => "cancelled",
            NodeState::Deferred => "deferred",
            NodeState::Uncertain => "uncertain",
        }
    }
}

/// Bounded evidence (§16.8): counts, bytes, a sample.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct Evidence {
    /// Number of items observed.
    #[serde(default)]
    pub count: usize,
    /// Bytes observed.
    #[serde(default)]
    pub bytes: u64,
    /// A bounded sample (first line, first item, first diff hunk).
    #[serde(default)]
    pub sample: Option<String>,
}

impl Evidence {
    /// Build evidence from a text sample: count 1, its byte length, the first 200 chars.
    pub fn from_text(text: &str) -> Self {
        let sample: String = text.chars().take(200).collect();
        Self {
            count: 1,
            bytes: text.len() as u64,
            sample: Some(sample),
        }
    }
}

/// A node error: message plus kind.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NodeError {
    /// The error code (`E_NOT_FOUND`, `E_VALIDATION`, …).
    pub kind: String,
    /// The human message.
    pub message: String,
}

impl NodeError {
    /// Construct a node error.
    pub fn new(kind: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            kind: kind.into(),
            message: message.into(),
        }
    }
}

/// The result of one postcondition check.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PostconditionResult {
    /// The check expression.
    pub check: String,
    /// Whether it holds.
    pub ok: bool,
    /// Whether the expression could be evaluated at all (false → the node is `uncertain`).
    #[serde(default = "evaluable_default")]
    pub evaluable: bool,
    /// The message (why it failed).
    #[serde(default)]
    pub message: Option<String>,
}

fn evaluable_default() -> bool {
    true
}

/// One progress event (`wait: stream`, keyed by node id).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Event {
    /// The node id.
    pub node_id: String,
    /// `started` · `finished` · `skipped` · `failed`.
    pub kind: String,
    /// The node state at the event.
    #[serde(default)]
    pub state: Option<String>,
}

/// The result of one node.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NodeResult {
    /// The node id.
    pub id: String,
    /// The node kind name.
    pub kind: String,
    /// The node state.
    pub state: NodeState,
    /// The node output (the value read, the expression value, the tool exit).
    #[serde(default)]
    pub out: Option<serde_json::Value>,
    /// Bounded evidence.
    #[serde(default)]
    pub evidence: Evidence,
    /// Attempts made (1 + retries).
    #[serde(default)]
    pub attempts: u32,
    /// Duration in milliseconds.
    #[serde(default)]
    pub duration_ms: u64,
    /// Start time (RFC 3339, UTC).
    #[serde(default)]
    pub started: String,
    /// End time (RFC 3339, UTC).
    #[serde(default)]
    pub ended: String,
    /// The error when the node failed.
    #[serde(default)]
    pub error: Option<NodeError>,
    /// The node's own postcondition result.
    #[serde(default)]
    pub postcondition: Option<PostconditionResult>,
    /// The undo handle.
    #[serde(default)]
    pub undo: Option<String>,
    /// The tool exit code.
    #[serde(default)]
    pub exit: Option<i32>,
    /// Tool stdout (only when `verbosity: verbose`).
    #[serde(default)]
    pub stdout: Option<String>,
    /// Tool stderr (only when `verbosity: verbose`).
    #[serde(default)]
    pub stderr: Option<String>,
    /// Child node results (for condition/iterate/parallel/sequence/contract nodes).
    #[serde(default)]
    pub children: Vec<NodeResult>,
}

impl NodeResult {
    /// A minimal result with the given state.
    pub fn new(id: impl Into<String>, kind: impl Into<String>, state: NodeState) -> Self {
        let now = chrono::Utc::now().to_rfc3339();
        Self {
            id: id.into(),
            kind: kind.into(),
            state,
            out: None,
            evidence: Evidence::default(),
            attempts: 1,
            duration_ms: 0,
            started: now.clone(),
            ended: now,
            error: None,
            postcondition: None,
            undo: None,
            exit: None,
            stdout: None,
            stderr: None,
            children: Vec::new(),
        }
    }
}

/// The contract-level summary.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct Summary {
    /// Total nodes in the result tree.
    pub total: usize,
    /// Nodes that succeeded.
    pub ok: usize,
    /// Nodes that failed.
    pub failed: usize,
    /// Nodes that were skipped.
    pub skipped: usize,
    /// Nodes that were deferred.
    pub deferred: usize,
    /// Nodes that were cancelled.
    pub cancelled: usize,
    /// Nodes that are uncertain.
    pub uncertain: usize,
    /// Elapsed wall time in milliseconds.
    pub elapsed_ms: u64,
}

impl Summary {
    /// Tally a node result tree.
    pub fn of(nodes: &[NodeResult]) -> Self {
        let mut summary = Summary::default();
        for node in nodes {
            summary.total += 1;
            match node.state {
                NodeState::Ok => summary.ok += 1,
                NodeState::Failed => summary.failed += 1,
                NodeState::Skipped => summary.skipped += 1,
                NodeState::Deferred => summary.deferred += 1,
                NodeState::Cancelled => summary.cancelled += 1,
                NodeState::Uncertain => summary.uncertain += 1,
            }
            let children = Summary::of(&node.children);
            summary.total += children.total;
            summary.ok += children.ok;
            summary.failed += children.failed;
            summary.skipped += children.skipped;
            summary.deferred += children.deferred;
            summary.cancelled += children.cancelled;
            summary.uncertain += children.uncertain;
        }
        summary
    }
}

/// The result chain (§16.8): the result tree with the same shape as the contract.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResultChain {
    /// The contract id.
    pub contract_id: String,
    /// The contract state the run ended in (`ok` or `failed`).
    pub state: NodeState,
    /// The node results, in contract order.
    pub nodes: Vec<NodeResult>,
    /// Results of nested `contract` nodes.
    #[serde(default)]
    pub child_chains: Vec<ResultChain>,
    /// The summary.
    pub summary: Summary,
    /// Top-level postcondition results.
    #[serde(default)]
    pub postconditions: Vec<PostconditionResult>,
    /// Progress events (`wait: stream`).
    #[serde(default)]
    pub events: Vec<Event>,
    /// The plan hash and graph epoch the run was anchored at (when anchored).
    #[serde(default)]
    pub anchor: Option<Anchor>,
}

/// The anchor a contract was executed under.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Anchor {
    /// The plan hash.
    pub plan_hash: String,
    /// The graph epoch.
    pub graph_epoch: u64,
}

impl ResultChain {
    /// An empty chain for a contract with the given id.
    pub fn new(contract_id: impl Into<String>) -> Self {
        Self {
            contract_id: contract_id.into(),
            state: NodeState::Ok,
            nodes: Vec::new(),
            child_chains: Vec::new(),
            summary: Summary::default(),
            postconditions: Vec::new(),
            events: Vec::new(),
            anchor: None,
        }
    }
}
