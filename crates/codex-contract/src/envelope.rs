//! The contract envelope (§16.2) — fixed fields with defaults, serde-tagged enums for the
//! mode, verbosity, priority, wait, report and rollback fields.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::node::Node;

/// Contract execution mode (§16.2): `dry-run`, `check` or `apply` (the default).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum Mode {
    /// Plan only when the contract is Resolved: no writes run, the plan is returned.
    DryRun,
    /// Validate the envelope only.
    Check,
    /// Execute the contract (requires an Anchored contract).
    #[default]
    Apply,
}

/// How much the result carries (§16.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum Verbosity {
    /// No narrative, only the states.
    Silent,
    /// Summary (the default).
    #[default]
    Report,
    /// Full node output, exit, stdout and stderr.
    Verbose,
}

/// Priority class (§16.2, §16.6): `interactive` > `foreground` > `background` > `idle`.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default,
)]
#[serde(rename_all = "kebab-case")]
pub enum Priority {
    /// Waiting on a human (the highest class).
    Interactive,
    /// The user is waiting.
    #[default]
    Foreground,
    /// Long-running work.
    Background,
    /// Runs when the machine is otherwise idle.
    #[serde(alias = "maintenance")]
    Idle,
}

impl Priority {
    /// Numeric class for sorting (higher = sooner).
    pub fn rank(self) -> u8 {
        match self {
            Priority::Interactive => 3,
            Priority::Foreground => 2,
            Priority::Background => 1,
            Priority::Idle => 0,
        }
    }
}

/// How the client wants the result (§16.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum Wait {
    /// Return the chain when done (the default).
    #[default]
    Return,
    /// Emit progress events keyed by node id while running.
    Stream,
    /// Accept the contract and return immediately.
    Detach,
}

/// What the result must include (§16.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum Report {
    /// Summary only (the default).
    #[default]
    Summary,
    /// Summary plus evidence.
    Evidence,
    /// Summary plus diffs.
    Diffs,
    /// Everything.
    Full,
}

/// Rollback policy on failure (§16.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum RollbackPolicy {
    /// Undo on failure (the default).
    #[default]
    Auto,
    /// The caller decides.
    Manual,
    /// Never undo.
    Never,
}

/// Undo strategy (§16.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum RollbackStrategy {
    /// Undo in reverse node order.
    #[default]
    Reverse,
    /// Restore from a snapshot.
    Snapshot,
    /// No undo available.
    None,
}

/// The rollback pair: when to undo and how.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rollback {
    /// Policy: `auto`, `manual`, `never`.
    #[serde(default)]
    pub policy: RollbackPolicy,
    /// Strategy: `reverse`, `snapshot`, `none`.
    #[serde(default)]
    pub strategy: RollbackStrategy,
}

impl Default for Rollback {
    fn default() -> Self {
        Self {
            policy: RollbackPolicy::Auto,
            strategy: RollbackStrategy::Reverse,
        }
    }
}

/// The contract envelope (§16.2): one JSON object, fixed fields, each optional unless marked.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Envelope {
    /// Contract id (uuidv7). Generated when absent.
    #[serde(default)]
    pub id: Option<String>,
    /// The client's idempotency key: a resend never doubles a write.
    #[serde(default)]
    pub idem_key: Option<String>,
    /// Sender: `user:<uid>`, `agent:<id>`, `session:<id>`, `cron:<job>`, `tui:<client>`.
    #[serde(default = "default_from")]
    pub from: String,
    /// The human the work is for (agents act for a user).
    #[serde(default)]
    pub on_behalf_of: Option<String>,
    /// Session id for the journal and replay (§22).
    #[serde(default)]
    pub session: Option<String>,
    /// `dry-run` · `check` · `apply` (default).
    #[serde(default)]
    pub mode: Mode,
    /// `silent` · `report` (default) · `verbose`.
    #[serde(default)]
    pub verbosity: Verbosity,
    /// `interactive` (default) · `foreground` · `background` · `idle`.
    #[serde(default)]
    pub priority: Priority,
    /// Absolute time or duration after which the contract is cancelled.
    #[serde(default)]
    pub deadline: Option<String>,
    /// `return` (default) · `stream` · `detach`.
    #[serde(default)]
    pub wait: Wait,
    /// The body: an ordered / keyed list of nodes (§16.3).
    #[serde(default)]
    pub nodes: Vec<Node>,
    /// Checks that must hold after the whole contract for it to be `verified`.
    #[serde(default)]
    pub postconditions: Vec<String>,
    /// Rollback policy and strategy.
    #[serde(default)]
    pub rollback: Rollback,
    /// The client's claim that every slot was resolved; the daemon re-checks.
    #[serde(default)]
    pub satisfiable: Option<bool>,
    /// What the result must include: `summary` · `evidence` · `diffs` · `full`.
    #[serde(default)]
    pub report: Report,
    /// Secret handles only (`@secret:name`) — never values.
    #[serde(default)]
    pub secrets: Vec<String>,
    /// Free labels: cause, capability, plan id, intent id (§15).
    #[serde(default)]
    pub annotations: BTreeMap<String, String>,
}

fn default_from() -> String {
    "user:unknown".to_string()
}

impl Default for Envelope {
    fn default() -> Self {
        Self {
            id: None,
            idem_key: None,
            from: default_from(),
            on_behalf_of: None,
            session: None,
            mode: Mode::default(),
            verbosity: Verbosity::default(),
            priority: Priority::default(),
            deadline: None,
            wait: Wait::default(),
            nodes: Vec::new(),
            postconditions: Vec::new(),
            rollback: Rollback::default(),
            satisfiable: None,
            report: Report::default(),
            secrets: Vec::new(),
            annotations: BTreeMap::new(),
        }
    }
}

impl Envelope {
    /// Parse an envelope from JSON text.
    pub fn from_json(text: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(text)
    }

    /// The contract id, generating a uuidv7 when the envelope carries none.
    pub fn contract_id(&self) -> String {
        match &self.id {
            Some(id) if !id.is_empty() => id.clone(),
            _ => uuid::Uuid::now_v7().to_string(),
        }
    }

    /// Ensure the envelope has an id (assigns a fresh uuidv7 when `id` is absent).
    pub fn ensure_id(&mut self) -> String {
        if self.id.as_deref().is_none_or(str::is_empty) {
            self.id = Some(uuid::Uuid::now_v7().to_string());
        }
        self.id.clone().unwrap_or_default()
    }

    /// Whether the sender is a recognised identity form (`user:`, `agent:`, `session:`,
    /// `cron:`, `tui:`).
    pub fn sender_form_valid(&self) -> bool {
        ["user:", "agent:", "session:", "cron:", "tui:"]
            .iter()
            .any(|prefix| self.from.starts_with(prefix))
    }

    /// Whether a `@secret:name` handle appears as a literal value anywhere in the nodes JSON.
    pub fn has_plaintext_secret(&self) -> bool {
        let text = serde_json::to_string(&self.nodes).unwrap_or_default();
        text.contains("@secret:")
    }
}
