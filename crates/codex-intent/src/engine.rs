//! The intent transaction (§15.9), the record, the store and the engine: `plan`, `run`,
//! `verify`, `report`, `undo`.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use codex_graph::Graph;
use codex_proto::{CodexError, ErrorCode, ErrorPayload};

use crate::capability::Registry;
use crate::enumerate::now_unix;
use crate::model::{Parsed, parse};
use crate::plan::{DryRun, Plan, build, dry_run};
use crate::run::{Outcome, UndoReport, execute_with, undo};
use crate::verify::{Verification, verify_plan};

/// The transaction states (§15.9): `understood → planned → dry-run → confirmed → running →
/// verified | partially-applied | failed | cancelled | undone`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TxnState {
    /// The sentence was parsed into the six fields.
    Understood,
    /// A plan exists.
    Planned,
    /// The dry-run was computed.
    DryRun,
    /// The user confirmed the plan.
    Confirmed,
    /// The plan is executing.
    Running,
    /// Every step and postcondition passed.
    Verified,
    /// Some steps ran and some did not.
    PartiallyApplied,
    /// The run failed.
    Failed,
    /// The intent was cancelled before or during the run.
    Cancelled,
    /// The plan's undo ran.
    Undone,
}

impl TxnState {
    /// The state name as written in JSON.
    pub fn name(self) -> &'static str {
        match self {
            TxnState::Understood => "understood",
            TxnState::Planned => "planned",
            TxnState::DryRun => "dry-run",
            TxnState::Confirmed => "confirmed",
            TxnState::Running => "running",
            TxnState::Verified => "verified",
            TxnState::PartiallyApplied => "partially-applied",
            TxnState::Failed => "failed",
            TxnState::Cancelled => "cancelled",
            TxnState::Undone => "undone",
        }
    }

    /// Whether `next` is a legal successor of `self` in the transaction state machine.
    pub fn can_transition(self, next: TxnState) -> bool {
        use TxnState::{
            Cancelled, Confirmed, DryRun, Failed, PartiallyApplied, Planned, Running, Understood,
            Undone, Verified,
        };
        matches!(
            (self, next),
            (Understood, Planned | Cancelled | Failed)
                | (Planned, DryRun | Confirmed | Cancelled | Failed)
                | (DryRun, Confirmed | Cancelled | Failed)
                | (Confirmed, Running | Cancelled)
                | (Running, Verified | PartiallyApplied | Failed | Cancelled)
                | (Verified | PartiallyApplied | Failed | Cancelled, Undone)
                | (Understood, DryRun)
                | (Planned, Running)
        )
    }
}

/// The transaction: links the intent, the plan, the steps run, the paths changed and the audit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Txn {
    /// `txn.<id>`.
    pub id: String,
    /// The intent id.
    pub intent_id: String,
    /// The plan id when one exists.
    #[serde(default)]
    pub plan_id: Option<String>,
    /// The state.
    pub state: TxnState,
    /// Step ids that completed.
    #[serde(default)]
    pub steps_done: Vec<String>,
    /// Paths the run changed.
    #[serde(default)]
    pub changed: Vec<String>,
    /// Audit lines, one per transition.
    #[serde(default)]
    pub audit: Vec<String>,
    /// Created (unix seconds).
    pub created: u64,
    /// Updated (unix seconds).
    pub updated: u64,
}

impl Txn {
    /// Move the transaction to a new state, recording the audit line.
    pub fn advance(&mut self, next: TxnState, note: &str) {
        self.state = next;
        self.updated = now_unix();
        self.audit.push(format!(
            "{} {} {} {note}",
            self.updated,
            self.id,
            next.name()
        ));
    }
}

/// One intent record: the sentence, the six fields, the plan, the dry-run, the outcome, the txn.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Record {
    /// The intent id (uuidv7).
    pub id: String,
    /// The sentence as given.
    pub text: String,
    /// Who asked (`user:<uid>`, `agent:<id>`, …).
    pub actor: String,
    /// The state.
    pub state: TxnState,
    /// Confidence: 1.0 minus a penalty per question and per assumption.
    pub confidence: f64,
    /// The six fields and the parse notes.
    pub parsed: Parsed,
    /// The plan.
    #[serde(default)]
    pub plan: Option<Plan>,
    /// The dry-run.
    #[serde(default)]
    pub dry_run: Option<DryRun>,
    /// The execution outcome.
    #[serde(default)]
    pub outcome: Option<Outcome>,
    /// The verification result.
    #[serde(default)]
    pub verification: Option<Verification>,
    /// The undo report.
    #[serde(default)]
    pub undo: Option<UndoReport>,
    /// The transaction.
    pub txn: Txn,
    /// Created (unix seconds).
    pub created: u64,
    /// The lease the last run held or was refused (`T170`, §28.2).
    #[serde(default)]
    pub lease: Option<crate::lease::LeaseInfo>,
    /// The holder that blocked the last run when a lease collided (`T170`).
    #[serde(default)]
    pub blocked_by: Option<String>,
    /// Where the last run's lease was granted: the daemon arbiter (`daemon`) or the
    /// process-local fallback (`local`) — T180, §28.2.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lease_source: Option<crate::lease::LeaseSource>,
}

/// The `blocked_by` label: the holder id alone for a process-local lease, and the holder plus
/// `(pid N, host)` when the daemon arbiter named the holder's process (T180).
fn blocked_by_label(block: &crate::lease::LeaseBlock) -> String {
    match (block.pid, block.host.as_deref()) {
        (Some(pid), Some(host)) => format!("{} (pid {pid}, {host})", block.holder),
        (Some(pid), None) => format!("{} (pid {pid})", block.holder),
        (None, _) => block.holder.clone(),
    }
}

impl Record {
    /// The one-line report (§15.6).
    pub fn report_line(&self) -> String {
        let mut line = format!("intent {} [{}] {}", self.id, self.state.name(), self.text);
        if let Some(dry) = &self.dry_run {
            for set in &dry.enumerated {
                line.push_str(&format!(
                    "\n  enumerated: {} {}",
                    set.selector,
                    set.summary()
                ));
            }
        }
        if let Some(plan) = &self.plan {
            line.push_str(&format!(
                "\n  plan {} ({} steps, risk {})",
                plan.id,
                plan.steps.len(),
                plan.risk.name()
            ));
        }
        if let Some(outcome) = &self.outcome {
            line.push_str(&format!("\n  {}", outcome.summary));
            for check in &outcome.verification.checks {
                line.push_str(&format!(
                    "\n  check {}: {} ({})",
                    if check.ok { "ok" } else { "failed" },
                    check.check,
                    check.detail
                ));
            }
        }
        for assumption in &self.parsed.assumptions {
            line.push_str(&format!("\n  assumed: {assumption}"));
        }
        for question in &self.parsed.questions {
            line.push_str(&format!("\n  question: {}", question.text));
        }
        line
    }
}

fn validation(message: impl Into<String>) -> CodexError {
    CodexError::Coded(ErrorPayload::new(ErrorCode::Validation, message))
}

/// The on-disk store: `<state dir>/intents/<id>.json`.
#[derive(Debug, Clone)]
pub struct IntentStore {
    root: PathBuf,
}

impl IntentStore {
    /// A store rooted at `root`.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// The store from the environment: `CODEX_STATE_DIR/intents`, else
    /// `$XDG_STATE_HOME/codex/intents`, else `~/.local/state/codex/intents`.
    pub fn from_env() -> Self {
        let root = if let Ok(dir) = std::env::var("CODEX_STATE_DIR")
            && !dir.is_empty()
        {
            PathBuf::from(dir).join("intents")
        } else if let Ok(dir) = std::env::var("XDG_STATE_HOME")
            && !dir.is_empty()
        {
            PathBuf::from(dir).join("codex").join("intents")
        } else {
            let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
            PathBuf::from(home).join(".local/state/codex/intents")
        };
        Self { root }
    }

    /// The directory intents are stored under.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The file of one intent.
    pub fn path(&self, id: &str) -> PathBuf {
        self.root.join(format!("{id}.json"))
    }

    /// Save a record.
    pub fn save(&self, record: &Record) -> Result<(), CodexError> {
        std::fs::create_dir_all(&self.root).map_err(|error| {
            validation(format!("cannot create {}: {error}", self.root.display()))
        })?;
        let text = serde_json::to_string_pretty(record)
            .map_err(|error| validation(format!("cannot serialize the record: {error}")))?;
        std::fs::write(self.path(&record.id), text)
            .map_err(|error| validation(format!("cannot write the record: {error}")))
    }

    /// Load a record by id.
    pub fn load(&self, id: &str) -> Result<Record, CodexError> {
        let text = std::fs::read_to_string(self.path(id))
            .map_err(|error| validation(format!("no intent `{id}`: {error}")))?;
        serde_json::from_str(&text)
            .map_err(|error| validation(format!("intent `{id}` is not a record: {error}")))
    }

    /// Every record, sorted by creation.
    pub fn list(&self) -> Vec<Record> {
        let mut records: Vec<Record> = Vec::new();
        let Ok(entries) = std::fs::read_dir(&self.root) else {
            return records;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            if let Ok(text) = std::fs::read_to_string(&path)
                && let Ok(record) = serde_json::from_str::<Record>(&text)
            {
                records.push(record);
            }
        }
        records.sort_by_key(|record| record.created);
        records
    }
}

/// The intent engine: parse → plan → dry-run → execute → verify → report → undo.
#[derive(Debug, Clone)]
pub struct Engine {
    /// The home directory the selectors expand against.
    pub home: PathBuf,
    /// The record store.
    pub store: IntentStore,
    /// The capability registry.
    pub registry: Registry,
}

impl Engine {
    /// The engine from the environment (home from `HOME`, store from `IntentStore::from_env`,
    /// registry from `PATH`).
    pub fn from_env() -> Self {
        Self {
            home: PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| ".".to_string())),
            store: IntentStore::from_env(),
            registry: Registry::from_env(),
        }
    }

    /// Compile a sentence to a plan and its dry-run; register the intent and the transaction.
    pub fn plan(&self, text: &str, actor: &str, graph_epoch: u64) -> Result<Record, CodexError> {
        let parsed = parse(text);
        let id = uuid::Uuid::now_v7().to_string();
        let now = now_unix();
        let plan = build(&id, &parsed, &self.home, &self.registry, now, graph_epoch);
        let dry = dry_run(text, &plan);
        let questions = parsed.questions.len();
        let assumptions = parsed.assumptions.len();
        let confidence = (1.0 - 0.25 * questions as f64 - 0.1 * assumptions as f64).max(0.0);
        let state = if plan.questions.is_empty() && !plan.steps.is_empty() {
            TxnState::Planned
        } else {
            TxnState::Understood
        };
        let mut txn = Txn {
            id: format!("txn.{id}"),
            intent_id: id.clone(),
            plan_id: Some(plan.id.clone()),
            state: TxnState::Understood,
            steps_done: Vec::new(),
            changed: Vec::new(),
            audit: Vec::new(),
            created: now,
            updated: now,
        };
        txn.advance(state, "planned from text");
        let record = Record {
            id,
            text: text.to_string(),
            actor: actor.to_string(),
            state,
            confidence,
            parsed,
            plan: Some(plan),
            dry_run: Some(dry),
            outcome: None,
            verification: None,
            undo: None,
            txn,
            created: now,
            lease: None,
            blocked_by: None,
            lease_source: None,
        };
        self.store.save(&record)?;
        Ok(record)
    }

    /// Load one record.
    pub fn load(&self, id: &str) -> Result<Record, CodexError> {
        self.store.load(id)
    }

    /// Execute the plan through the contract executor and verify it (no on-demand runner grant:
    /// a plan with an on-demand `ensure` step is refused with `E_GRANT_DENIED`).
    pub fn run(&self, id: &str, graph: &Graph) -> Result<Record, CodexError> {
        self.run_with(id, graph, crate::run::RunOptions::default())
    }

    /// Execute the plan with [`crate::run::RunOptions`]: `allow_runners` is the write grant for
    /// on-demand runner steps (`nix run`, `uvx`, `npx`), `dry_run` plans them only.
    pub fn run_with(
        &self,
        id: &str,
        graph: &Graph,
        options: crate::run::RunOptions,
    ) -> Result<Record, CodexError> {
        let mut record = self.store.load(id)?;
        let plan = record
            .plan
            .clone()
            .ok_or_else(|| validation(format!("intent `{id}` has no plan")))?;
        if !plan.questions.is_empty() {
            return Err(validation(format!(
                "intent `{id}` asks: {}",
                plan.questions
                    .iter()
                    .map(|q| q.text.clone())
                    .collect::<Vec<_>>()
                    .join("; ")
            )));
        }
        if plan.steps.is_empty() {
            return Err(validation(format!("intent `{id}` has no steps")));
        }
        // the plan's write set compiled into an arbiter lease (§28.2): a second intent touching
        // the same paths is blocked by the holder and serializes behind the TTL
        let holder = plan.id.clone();
        // the daemon arbiter when it answers (cross-process), the process-local table otherwise
        let grant = match crate::lease::acquire_plan_lease_arbitrated(
            &plan,
            &holder,
            crate::lease::LEASE_TTL_SECS,
        ) {
            Ok(grant) => grant,
            Err(block) => {
                record.lease = Some(block.lease.as_ref().clone());
                record.lease_source = None;
                record.blocked_by = Some(blocked_by_label(&block));
                self.store.save(&record)?;
                return Err(CodexError::Coded(ErrorPayload::new(
                    ErrorCode::Busy,
                    format!(
                        "intent `{id}` is blocked_by `{}` holding the lease on {} (token {}, expires at {})",
                        blocked_by_label(&block),
                        block.keys.join(", "),
                        block.token,
                        block.expires_at
                    ),
                )));
            }
        };
        if options.dry_run {
            // a dry-run leaves the record planned and returns the planned outcome
            crate::lease::release_lease_grant(&grant);
            record.lease = Some(grant.lease.clone());
            record.lease_source = Some(grant.source);
            record.blocked_by = None;
            record.outcome = Some(execute_with(graph, &plan, options)?);
            return Ok(record);
        }
        record.lease = Some(grant.lease.clone());
        record.lease_source = Some(grant.source);
        record.blocked_by = None;
        let outcome = match execute_with(graph, &plan, options) {
            Ok(outcome) => outcome,
            Err(error) => {
                crate::lease::release_lease_grant(&grant);
                return Err(error);
            }
        };
        crate::lease::release_lease_grant(&grant);
        record.txn.steps_done = outcome
            .steps
            .iter()
            .filter(|step| step.ok)
            .map(|step| step.id.clone())
            .collect();
        record.txn.changed = outcome.changed.clone();
        let next = if outcome.ok {
            TxnState::Verified
        } else {
            TxnState::PartiallyApplied
        };
        record
            .txn
            .advance(next, "executed through the contract executor");
        record.state = next;
        record.verification = Some(outcome.verification.clone());
        record.outcome = Some(outcome);
        self.store.save(&record)?;
        Ok(record)
    }

    /// Re-evaluate the postconditions of a plan against the current host.
    pub fn verify(&self, id: &str) -> Result<Record, CodexError> {
        let mut record = self.store.load(id)?;
        let plan = record
            .plan
            .clone()
            .ok_or_else(|| validation(format!("intent `{id}` has no plan")))?;
        let verification = verify_plan(&plan);
        record.verification = Some(verification);
        self.store.save(&record)?;
        Ok(record)
    }

    /// Undo the executed steps: the reverse of the DAG.
    pub fn undo(&self, id: &str, graph: &Graph) -> Result<Record, CodexError> {
        let mut record = self.store.load(id)?;
        let plan = record
            .plan
            .clone()
            .ok_or_else(|| validation(format!("intent `{id}` has no plan")))?;
        let executed: Vec<String> = record.txn.steps_done.clone();
        let report = undo(graph, &plan, &executed);
        if report.ok {
            record
                .txn
                .advance(TxnState::Undone, "undo reversed the dag");
            record.state = TxnState::Undone;
        } else {
            record
                .txn
                .advance(TxnState::PartiallyApplied, "undo partially failed");
        }
        record.undo = Some(report);
        self.store.save(&record)?;
        Ok(record)
    }

    /// The report text for one intent.
    pub fn report(&self, id: &str) -> Result<String, CodexError> {
        Ok(self.store.load(id)?.report_line())
    }
}
