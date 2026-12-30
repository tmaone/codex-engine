//! Contract nodes (§16.3): the node kinds and the attributes every node shares.

use serde::{Deserialize, Serialize};

/// What happens when a node fails.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum OnFail {
    /// Continue with the next node.
    Next,
    /// Stop the chain (the default).
    #[default]
    Stop,
    /// Roll the contract back.
    Rollback,
    /// Ask the user (interactive only).
    Ask,
}

/// How parallel branches join.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum Join {
    /// All branches must succeed (the default).
    #[default]
    All,
    /// Any branch succeeding is enough.
    Any,
    /// Run the branches but ignore their outcomes.
    None,
}

/// The node kind, tagged by the JSON field `kind` (§16.3).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum NodeKind {
    /// Read a cell path through the graph.
    Cell {
        /// The cell path to read (e.g. `env.PATH`).
        path: String,
    },
    /// Run a grounded binary with an argv (never a shell).
    Tool {
        /// The tool card name (the executed binary).
        card: String,
        /// The argv (excluding argv[0]).
        #[serde(default)]
        argv: Vec<String>,
    },
    /// Evaluate a `codex` language expression.
    Expr {
        /// The expression source.
        source: String,
    },
    /// A nested contract (`ref: plan:…` or inline nodes).
    Contract {
        /// A plan reference (`plan:<name>`).
        #[serde(default, rename = "ref")]
        reference: Option<String>,
        /// Inline nested nodes.
        #[serde(default)]
        nodes: Vec<Node>,
    },
    /// A conditional: `if cond then … else …`.
    Condition {
        /// The condition expression.
        cond: String,
        /// Nodes run when the condition is truthy.
        #[serde(default)]
        then: Vec<Node>,
        /// Nodes run otherwise.
        #[serde(default, rename = "else")]
        otherwise: Vec<Node>,
    },
    /// Iterate a list: `over`, `as`, optional `parallel` cap, `do`.
    Iterate {
        /// An expression yielding a list.
        over: String,
        /// The loop variable name.
        #[serde(default, rename = "as")]
        as_name: String,
        /// Parallelism cap (0 or 1 = sequential).
        #[serde(default)]
        parallel: u32,
        /// Body nodes.
        #[serde(default, rename = "do")]
        body: Vec<Node>,
    },
    /// Fan out branches and join.
    Parallel {
        /// Branch nodes.
        #[serde(default)]
        branches: Vec<Node>,
        /// Join mode.
        #[serde(default)]
        join: Join,
    },
    /// An ordered sequence of nodes.
    Sequence {
        /// Child nodes.
        #[serde(default)]
        nodes: Vec<Node>,
    },
    /// Wait until a condition holds or `max` seconds elapse.
    Wait {
        /// The condition expression.
        until: String,
        /// Maximum seconds to wait.
        #[serde(default)]
        max: Option<u64>,
    },
    /// Assert a condition holds.
    Assert {
        /// The check expression.
        check: String,
    },
    /// Format a report string.
    Report {
        /// The report format string (with `{count}` / `{summary}` placeholders).
        format: String,
    },
    /// Ask the user (interactive only).
    Ask {
        /// The prompt text.
        prompt: String,
    },
}

impl NodeKind {
    /// The kind name as written in JSON.
    pub fn kind_name(&self) -> &'static str {
        match self {
            NodeKind::Cell { .. } => "cell",
            NodeKind::Tool { .. } => "tool",
            NodeKind::Expr { .. } => "expr",
            NodeKind::Contract { .. } => "contract",
            NodeKind::Condition { .. } => "condition",
            NodeKind::Iterate { .. } => "iterate",
            NodeKind::Parallel { .. } => "parallel",
            NodeKind::Sequence { .. } => "sequence",
            NodeKind::Wait { .. } => "wait",
            NodeKind::Assert { .. } => "assert",
            NodeKind::Report { .. } => "report",
            NodeKind::Ask { .. } => "ask",
        }
    }

    /// The child nodes this kind contains (for validation walks).
    pub fn children(&self) -> Vec<&Node> {
        match self {
            NodeKind::Condition {
                then, otherwise, ..
            } => then.iter().chain(otherwise.iter()).collect(),
            NodeKind::Iterate { body, .. } => body.iter().collect(),
            NodeKind::Parallel { branches, .. } => branches.iter().collect(),
            NodeKind::Sequence { nodes } => nodes.iter().collect(),
            NodeKind::Contract { nodes, .. } => nodes.iter().collect(),
            _ => Vec::new(),
        }
    }
}

/// One contract node (§16.3): the shared attributes plus the kind.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Node {
    /// Node id, unique within the contract.
    pub id: String,
    /// Guard expression: the node runs only when truthy.
    #[serde(default)]
    pub when: Option<String>,
    /// Timeout in seconds.
    #[serde(default)]
    pub timeout: Option<u64>,
    /// Retry count (0 = no retry).
    #[serde(default)]
    pub retries: u32,
    /// Backoff between retries (`100ms`, `1s`, `exponential`).
    #[serde(default)]
    pub backoff: Option<String>,
    /// What to do on failure.
    #[serde(default)]
    pub on_fail: OnFail,
    /// Node ids this node depends on.
    #[serde(default)]
    pub depends_on: Vec<String>,
    /// Evidence to collect (bounded: counts, bytes, sample).
    #[serde(default)]
    pub evidence: Option<String>,
    /// Postcondition expression evaluated after the node.
    #[serde(default)]
    pub postcondition: Option<String>,
    /// Undo handle description.
    #[serde(default)]
    pub undo: Option<String>,
    /// Silent override.
    #[serde(default)]
    pub silent: Option<bool>,
    /// Verbose override.
    #[serde(default)]
    pub verbose: Option<bool>,
    /// A human label.
    #[serde(default)]
    pub label: Option<String>,
    /// The node kind plus its kind-specific fields.
    #[serde(flatten)]
    pub kind: NodeKind,
}

impl Node {
    /// Construct a node of `kind` with the default shared attributes.
    pub fn new(id: impl Into<String>, kind: NodeKind) -> Self {
        Self {
            id: id.into(),
            when: None,
            timeout: None,
            retries: 0,
            backoff: None,
            on_fail: OnFail::Stop,
            depends_on: Vec::new(),
            evidence: None,
            postcondition: None,
            undo: None,
            silent: None,
            verbose: None,
            label: None,
            kind,
        }
    }
}

/// Collect every node id in a list of nodes (recursively) — used to validate uniqueness.
pub fn collect_ids(nodes: &[Node], out: &mut Vec<String>) {
    for node in nodes {
        out.push(node.id.clone());
        let children = node.kind.children();
        let owned: Vec<Node> = children.into_iter().cloned().collect();
        collect_ids(&owned, out);
    }
}

/// Validate a node list: ids non-empty and unique; `depends_on` names exist.
pub fn validate_nodes(nodes: &[Node]) -> Result<(), String> {
    let mut ids = Vec::new();
    collect_ids(nodes, &mut ids);
    let mut seen = std::collections::BTreeSet::new();
    for id in &ids {
        if id.is_empty() {
            return Err("a node has an empty id".to_string());
        }
        if !seen.insert(id.clone()) {
            return Err(format!("duplicate node id `{id}`"));
        }
    }
    fn check_deps(nodes: &[Node], all: &std::collections::BTreeSet<String>) -> Result<(), String> {
        for node in nodes {
            for dep in &node.depends_on {
                if !all.contains(dep) {
                    return Err(format!(
                        "node `{}` depends on unknown node `{dep}`",
                        node.id
                    ));
                }
            }
            let children: Vec<Node> = node.kind.children().into_iter().cloned().collect();
            check_deps(&children, all)?;
        }
        Ok(())
    }
    check_deps(nodes, &seen)?;
    Ok(())
}
