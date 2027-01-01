//! Job records as graph nodes with `@last_run`/`@next_run` cells, restart adoption (§28; M6; ORD-148).
//!
//! Provides `job.<name>` cells with fields: `command`, `schedule`, `env`, `working_dir`,
//! `timeout`, `max_output`, `on_failure`, `user`, `@last_run`, `@next_run`.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;

use chrono::{DateTime, Utc};
use codex_graph::Resolver;
use codex_proto::{
    Cell, CellKind, CellPath, CodexError, DataValue, ErrorCode, ErrorPayload, Facet, FacetMap,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use thiserror::Error;
use tokio::process::Command as TokioCommand;

pub mod action;
pub mod session;

/// Job schedule type.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Schedule {
    /// Cron expression (5-field + @hourly/@daily/@weekly/@monthly/@reboot)
    Cron { expression: String },
    /// Fixed interval (e.g., "1h", "30m", "1d")
    Interval { interval: String },
}

/// Job definition.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Job {
    /// Unique job name.
    pub name: String,
    /// Command to execute (shell command string). Empty when the job body is a `verbs` sequence.
    #[serde(default)]
    pub command: String,
    /// Verb-sequence job body (R23/T171): codex-lang statements run in order through the same
    /// resolver `codex run` uses; the last value is the result. Empty for a shell-command job.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub verbs: Vec<String>,
    /// Schedule (cron or interval).
    pub schedule: Schedule,
    /// Environment variables.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub env: BTreeMap<String, String>,
    /// Working directory.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub working_dir: Option<PathBuf>,
    /// Timeout in seconds.
    #[serde(
        default = "default_timeout",
        skip_serializing_if = "is_default_timeout"
    )]
    pub timeout: u64,
    /// Max output bytes to capture (stdout+stderr combined).
    #[serde(
        default = "default_max_output",
        skip_serializing_if = "is_default_max_output"
    )]
    pub max_output: usize,
    /// Action on failure: "continue" | "disable" | "retry".
    #[serde(
        default = "default_on_failure",
        skip_serializing_if = "is_default_on_failure"
    )]
    pub on_failure: String,
    /// User to run as (for elevated jobs).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user: Option<String>,
    /// Whether the job is enabled.
    #[serde(default = "default_true", skip_serializing_if = "is_true")]
    pub enabled: bool,
    /// Job description.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

fn default_timeout() -> u64 {
    300
}
fn is_default_timeout(v: &u64) -> bool {
    *v == 300
}
fn default_max_output() -> usize {
    65536
}
fn is_default_max_output(v: &usize) -> bool {
    *v == 65536
}
fn default_on_failure() -> String {
    "continue".to_string()
}
fn is_default_on_failure(v: &str) -> bool {
    v == "continue"
}
fn default_true() -> bool {
    true
}
fn is_true(v: &bool) -> bool {
    *v
}

impl Job {
    /// Create a new job with defaults.
    pub fn new(name: String, command: String, schedule: Schedule) -> Self {
        Self {
            name,
            command,
            verbs: Vec::new(),
            schedule,
            env: BTreeMap::new(),
            working_dir: None,
            timeout: default_timeout(),
            max_output: default_max_output(),
            on_failure: default_on_failure(),
            user: None,
            enabled: true,
            description: None,
        }
    }
}

/// Result of a job execution.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JobRun {
    /// When the run started (UTC).
    pub started_at: DateTime<Utc>,
    /// When the run finished (UTC).
    pub finished_at: DateTime<Utc>,
    /// Exit code (None if timed out or killed).
    pub exit_code: Option<i32>,
    /// Captured stdout (tail).
    pub stdout_tail: String,
    /// Captured stderr (tail).
    pub stderr_tail: String,
    /// Duration in milliseconds.
    pub duration_ms: u64,
    /// Status: "success" | "failed" | "timeout" | "interrupted" | "error".
    pub status: String,
}

/// Last run information stored in `@last_run` cell.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LastRun {
    /// The job run record.
    pub run: JobRun,
    /// Job name (for reference).
    pub job_name: String,
}

/// Next run information stored in `@next_run` cell.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NextRun {
    /// Next scheduled run time (UTC).
    pub next_run: DateTime<Utc>,
    /// Cron expression or interval (for display).
    pub schedule: String,
}

/// Persisted job state: `@last_run`, `@next_run` and the `running` set (restart adoption).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct JobState {
    /// Last run per job name (`@last_run`).
    #[serde(default)]
    pub last_runs: BTreeMap<String, LastRun>,
    /// Next run per job name (`@next_run`).
    #[serde(default)]
    pub next_runs: BTreeMap<String, NextRun>,
    /// Job names currently marked running (a restart marks these `interrupted`).
    #[serde(default)]
    pub running: Vec<String>,
}

/// Job store for persistence.
#[derive(Debug, Clone)]
pub struct JobStore {
    config_dir: PathBuf,
}

impl JobStore {
    /// Create a new job store at the given config directory.
    pub fn new(config_dir: PathBuf) -> Self {
        Self { config_dir }
    }

    /// Path to the jobs.toml file.
    pub fn jobs_path(&self) -> PathBuf {
        self.config_dir.join("jobs.toml")
    }

    /// Load all jobs from disk: `<config_dir>/jobs.toml` plus `<config_dir>/jobs.d/*.toml`
    /// (the drop-in directory is merged on top, sorted by filename).
    pub fn load_jobs(&self) -> Result<BTreeMap<String, Job>, JobsError> {
        let mut jobs = BTreeMap::new();
        let path = self.jobs_path();
        if path.exists() {
            let text = std::fs::read_to_string(&path).map_err(JobsError::Io)?;
            let parsed: BTreeMap<String, Job> = toml::from_str(&text).map_err(JobsError::Parse)?;
            jobs.extend(parsed);
        }
        let dropin = self.config_dir.join("jobs.d");
        if dropin.is_dir() {
            let mut files: Vec<PathBuf> = std::fs::read_dir(&dropin)
                .map_err(JobsError::Io)?
                .filter_map(|entry| entry.ok())
                .map(|entry| entry.path())
                .filter(|p| p.extension().is_some_and(|ext| ext == "toml"))
                .collect();
            files.sort();
            for file in files {
                let text = std::fs::read_to_string(&file).map_err(JobsError::Io)?;
                let parsed: BTreeMap<String, Job> =
                    toml::from_str(&text).map_err(JobsError::Parse)?;
                jobs.extend(parsed);
            }
        }
        Ok(jobs)
    }

    /// Save all jobs to disk.
    pub fn save_jobs(&self, jobs: &BTreeMap<String, Job>) -> Result<(), JobsError> {
        let path = self.jobs_path();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(JobsError::Io)?;
        }
        let text = toml::to_string_pretty(jobs).map_err(JobsError::Serialize)?;
        std::fs::write(&path, text).map_err(JobsError::Io)?;
        Ok(())
    }

    /// Get a single job by name.
    pub fn get_job(&self, name: &str) -> Result<Option<Job>, JobsError> {
        let jobs = self.load_jobs()?;
        Ok(jobs.get(name).cloned())
    }

    /// Add or update a job.
    pub fn upsert_job(&self, job: Job) -> Result<(), JobsError> {
        let mut jobs = self.load_jobs()?;
        jobs.insert(job.name.clone(), job);
        self.save_jobs(&jobs)
    }

    /// Remove a job.
    pub fn remove_job(&self, name: &str) -> Result<bool, JobsError> {
        let mut jobs = self.load_jobs()?;
        let removed = jobs.remove(name).is_some();
        if removed {
            self.save_jobs(&jobs)?;
        }
        Ok(removed)
    }

    /// Path to the job state file (`@last_run` / `@next_run`).
    pub fn state_path(&self) -> PathBuf {
        self.config_dir.join("job-state.json")
    }

    /// Load the persisted job state (empty when the file does not exist).
    pub fn load_state(&self) -> Result<JobState, JobsError> {
        let path = self.state_path();
        if !path.exists() {
            return Ok(JobState::default());
        }
        let text = std::fs::read_to_string(&path).map_err(JobsError::Io)?;
        let state: JobState = serde_json::from_str(&text).map_err(JobsError::State)?;
        Ok(state)
    }

    /// Save the persisted job state.
    pub fn save_state(&self, state: &JobState) -> Result<(), JobsError> {
        let path = self.state_path();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(JobsError::Io)?;
        }
        let text = serde_json::to_string_pretty(state).map_err(JobsError::State)?;
        std::fs::write(&path, text).map_err(JobsError::Io)?;
        Ok(())
    }

    /// Restart adoption: every job left `running` at startup becomes `interrupted`.
    ///
    /// Returns the names of the jobs whose last run was marked interrupted. The
    /// `@last_run` fields are preserved; only the status becomes `interrupted`.
    pub fn adopt_restarts(&self) -> Result<Vec<String>, JobsError> {
        let mut state = self.load_state()?;
        let mut adopted = Vec::new();
        for name in std::mem::take(&mut state.running) {
            if let Some(last) = state.last_runs.get_mut(&name) {
                last.run.status = "interrupted".to_string();
                adopted.push(name);
            } else {
                // No last_run recorded yet: record an interrupted stub so the restart is visible.
                let now = Utc::now();
                state.last_runs.insert(
                    name.clone(),
                    LastRun {
                        job_name: name.clone(),
                        run: JobRun {
                            started_at: now,
                            finished_at: now,
                            exit_code: None,
                            stdout_tail: String::new(),
                            stderr_tail: "interrupted by restart".to_string(),
                            duration_ms: 0,
                            status: "interrupted".to_string(),
                        },
                    },
                );
                adopted.push(name);
            }
        }
        if !adopted.is_empty() {
            self.save_state(&state)?;
        }
        Ok(adopted)
    }
}

/// Errors for job operations.
#[derive(Debug, Error)]
pub enum JobsError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("TOML parse error: {0}")]
    Parse(#[from] toml::de::Error),
    #[error("TOML serialize error: {0}")]
    Serialize(#[from] toml::ser::Error),
    #[error("state JSON error: {0}")]
    State(#[from] serde_json::Error),
    #[error("Job not found: {0}")]
    NotFound(String),
    #[error("Job execution error: {0}")]
    Execution(String),
    #[error("Validation error: {0}")]
    Validation(String),
}

impl From<JobsError> for CodexError {
    fn from(err: JobsError) -> Self {
        CodexError::Coded(ErrorPayload::new(
            match err {
                JobsError::NotFound(_) => ErrorCode::NotFound,
                JobsError::Validation(_) => ErrorCode::Validation,
                _ => ErrorCode::Validation,
            },
            err.to_string(),
        ))
    }
}

/// Job runner for executing jobs.
#[derive(Debug, Clone)]
pub struct JobRunner {
    store: JobStore,
}

impl JobRunner {
    /// Create a new job runner.
    pub fn new(store: JobStore) -> Self {
        Self { store }
    }

    /// Run a job by name, returning the run result.
    pub async fn run_job(&self, name: &str) -> Result<JobRun, JobsError> {
        let job = self
            .store
            .get_job(name)?
            .ok_or_else(|| JobsError::NotFound(name.to_string()))?;

        if !job.enabled {
            return Err(JobsError::Validation(format!("job '{name}' is disabled")));
        }

        let started_at = Utc::now();
        let child = TokioCommand::new("sh")
            .arg("-c")
            .arg(&job.command)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| JobsError::Execution(format!("spawn failed: {e}")))?;

        // Wait with timeout
        let timeout = Duration::from_secs(job.timeout);
        let output = match tokio::time::timeout(timeout, child.wait_with_output()).await {
            Ok(Ok(output)) => output,
            Ok(Err(e)) => {
                return Err(JobsError::Execution(format!("wait failed: {e}")));
            }
            Err(_) => {
                // child was moved into wait_with_output, so we can't kill it here
                // The timeout will have already killed the process
                let finished_at = Utc::now();
                return Ok(JobRun {
                    started_at,
                    finished_at,
                    exit_code: None,
                    stdout_tail: String::new(),
                    stderr_tail: "timeout".to_string(),
                    duration_ms: timeout.as_millis() as u64,
                    status: "timeout".to_string(),
                });
            }
        };

        let finished_at = Utc::now();
        let duration_ms = (finished_at - started_at).num_milliseconds().max(0) as u64;

        let mut stdout = String::from_utf8_lossy(&output.stdout).to_string();
        let mut stderr = String::from_utf8_lossy(&output.stderr).to_string();

        // Tail to max_output
        if stdout.len() > job.max_output {
            stdout = stdout[stdout.len() - job.max_output..].to_string();
        }
        if stderr.len() > job.max_output {
            stderr = stderr[stderr.len() - job.max_output..].to_string();
        }

        let status = if output.status.success() {
            "success".to_string()
        } else {
            "failed".to_string()
        };

        Ok(JobRun {
            started_at,
            finished_at,
            exit_code: output.status.code(),
            stdout_tail: stdout,
            stderr_tail: stderr,
            duration_ms,
            status,
        })
    }

    /// Run a job and record the result in `@last_run` and `@next_run`.
    ///
    /// Marks the job `running` before the spawn and clears the marker when the
    /// run finishes, so a crash in between is adopted at restart (the marker
    /// remains on disk and `JobStore::adopt_restarts` marks it `interrupted`).
    pub async fn run_and_record(&self, name: &str) -> Result<JobRun, JobsError> {
        let job = self
            .store
            .get_job(name)?
            .ok_or_else(|| JobsError::NotFound(name.to_string()))?;

        if !job.enabled {
            return Err(JobsError::Validation(format!("job '{name}' is disabled")));
        }

        // Mark running before the spawn (restart adoption reads this marker).
        {
            let mut state = self.store.load_state()?;
            if !state.running.iter().any(|n| n == name) {
                state.running.push(name.to_string());
                self.store.save_state(&state)?;
            }
        }

        let run = match self.run_job(name).await {
            Ok(run) => run,
            Err(err) => {
                // Never leave a stale running marker after a failed spawn.
                if let Ok(mut state) = self.store.load_state() {
                    state.running.retain(|n| n != name);
                    let _ = self.store.save_state(&state);
                }
                return Err(err);
            }
        };

        self.record_run(&job, run.clone())?;
        Ok(run)
    }

    /// Record a finished run for a job: `@last_run`, the next run time from its schedule, and the
    /// `running` marker cleared. Used by shell runs and by verb-sequence jobs alike.
    pub fn record_run(&self, job: &Job, run: JobRun) -> Result<(), JobsError> {
        let name = job.name.as_str();
        let mut state = self.store.load_state()?;
        state.last_runs.insert(
            name.to_string(),
            LastRun {
                job_name: name.to_string(),
                run: run.clone(),
            },
        );
        if let Some(next) = next_run_time(&job.schedule, run.finished_at) {
            state.next_runs.insert(
                name.to_string(),
                NextRun {
                    next_run: next,
                    schedule: match &job.schedule {
                        Schedule::Cron { expression } => expression.clone(),
                        Schedule::Interval { interval } => interval.clone(),
                    },
                },
            );
        }
        state.running.retain(|n| n != name);
        self.store.save_state(&state)?;
        Ok(())
    }

    /// Record the result of a verb-sequence job (R23/T171): the timestamp, status and truncated
    /// output of one run through the codex-lang resolver, stored like any other run.
    pub fn record_verb_result(
        &self,
        name: &str,
        outcome: Result<String, String>,
    ) -> Result<JobRun, JobsError> {
        let job = self
            .store
            .get_job(name)?
            .ok_or_else(|| JobsError::NotFound(name.to_string()))?;
        if !job.enabled {
            return Err(JobsError::Validation(format!("job '{name}' is disabled")));
        }
        let started = Utc::now();
        let (status, stdout_tail, stderr_tail, exit_code) = match outcome {
            Ok(text) => (
                "success".to_string(),
                truncate_tail(&text, job.max_output),
                String::new(),
                Some(0),
            ),
            Err(message) => (
                "failed".to_string(),
                String::new(),
                truncate_tail(&message, job.max_output),
                Some(1),
            ),
        };
        let finished = Utc::now();
        let run = JobRun {
            started_at: started,
            finished_at: finished,
            exit_code,
            stdout_tail,
            stderr_tail,
            duration_ms: (finished - started).num_milliseconds().max(0) as u64,
            status,
        };
        self.record_run(&job, run.clone())?;
        Ok(run)
    }
}

/// Record a first-start system probe as a `system-probe` job run (T171): a zero-duration success
/// run whose stdout is the probe JSON, stored as the job's `@last_run` and returned for the audit
/// log. Cheap by construction — the probe only looks at PATH, no tool is spawned.
pub fn record_probe_run(name: &str, probe_json: String) -> Result<JobRun, JobsError> {
    let now = Utc::now();
    let run = JobRun {
        started_at: now,
        finished_at: now,
        exit_code: Some(0),
        stdout_tail: truncate_tail(&probe_json, 65536),
        stderr_tail: String::new(),
        duration_ms: 0,
        status: "success".to_string(),
    };
    let store = JobStore::new(config_home());
    let mut state = store.load_state()?;
    state.last_runs.insert(
        name.to_string(),
        LastRun {
            job_name: name.to_string(),
            run: run.clone(),
        },
    );
    store.save_state(&state)?;
    Ok(run)
}

/// Keep the tail of `text` within `cap` bytes, on a char boundary.
fn truncate_tail(text: &str, cap: usize) -> String {
    if text.len() <= cap {
        return text.to_string();
    }
    let mut start = text.len() - cap;
    while !text.is_char_boundary(start) {
        start += 1;
    }
    text[start..].to_string()
}

/// Compute the next run time for a schedule from a base time.
pub fn next_run_time(schedule: &Schedule, from: DateTime<Utc>) -> Option<DateTime<Utc>> {
    match schedule {
        Schedule::Cron { expression } => {
            // Simplified: use cron library or implement basic parsing
            // For now, return None (would need cron parser)
            parse_cron_next(expression, from)
        }
        Schedule::Interval { interval } => parse_interval_next(interval, from),
    }
}

/// Parse cron expression and compute next run (simplified).
fn parse_cron_next(expr: &str, from: DateTime<Utc>) -> Option<DateTime<Utc>> {
    // Simplified: support @hourly, @daily, @weekly, @monthly, @reboot
    // For full cron, would use a library like `cron`
    match expr.trim() {
        "@hourly" => Some(from + chrono::Duration::hours(1)),
        "@daily" => Some(from + chrono::Duration::days(1)),
        "@weekly" => Some(from + chrono::Duration::weeks(1)),
        "@monthly" => Some(from + chrono::Duration::days(30)),
        "@reboot" => None, // Special: run at startup
        _ => {
            // Try to parse as 5-field cron (minute hour day month dow)
            // Simplified: return next minute for now
            Some(from + chrono::Duration::minutes(1))
        }
    }
}

/// Parse interval string and compute next run.
pub fn parse_interval_next(interval: &str, from: DateTime<Utc>) -> Option<DateTime<Utc>> {
    let interval = interval.trim();
    if let Some(rest) = interval.strip_suffix('s') {
        let secs: u64 = rest.parse().ok()?;
        Some(from + chrono::Duration::seconds(secs as i64))
    } else if let Some(rest) = interval.strip_suffix('m') {
        let mins: u64 = rest.parse().ok()?;
        Some(from + chrono::Duration::minutes(mins as i64))
    } else if let Some(rest) = interval.strip_suffix('h') {
        let hours: u64 = rest.parse().ok()?;
        Some(from + chrono::Duration::hours(hours as i64))
    } else if let Some(rest) = interval.strip_suffix('d') {
        let days: u64 = rest.parse().ok()?;
        Some(from + chrono::Duration::days(days as i64))
    } else {
        None
    }
}

/// Resolver for `job.*` cells.
#[derive(Debug)]
pub struct JobResolver {
    store: JobStore,
    /// The action root (`<state>/jobs`): the T209 ledger of submitted jobs (`jobs.<id>`).
    actions: Option<PathBuf>,
}

impl JobResolver {
    /// Create a new job resolver over a job store.
    pub fn new(store: JobStore) -> Self {
        Self {
            store,
            actions: None,
        }
    }

    /// A resolver over a store and an action root: the job definitions (`jobs.<name>`) and the
    /// submitted action jobs of the ledger (`jobs.<id>`, T209).
    pub fn with_actions(store: JobStore, actions: PathBuf) -> Self {
        Self {
            store,
            actions: Some(actions),
        }
    }

    /// One ledger record, when an action root is set and the record exists.
    fn record(&self, id: &str) -> Option<action::JobRecord> {
        let root = self.actions.as_ref()?;
        action::Ledger::new(root).get(id).ok().flatten()
    }

    /// Resolve `jobs.<id>[.<field>]` for a ledger record (T209).
    fn resolve_record(
        &self,
        path: &CellPath,
        record: &action::JobRecord,
        rest: &[String],
    ) -> Result<Cell, CodexError> {
        match rest {
            [] => cell_from_json(
                path,
                CellKind::Configuration,
                record.to_json(),
                format!(
                    "action job {} ({}, {})",
                    record.id, record.digest, record.state
                ),
            ),
            [field] => match record.field(field) {
                Some(value) => cell_from_json(
                    path,
                    CellKind::Configuration,
                    value,
                    format!("job.{}.{field}", record.id),
                ),
                None => Err(CodexError::NotFound {
                    path: path.to_string(),
                    candidates: action::RECORD_FIELDS
                        .iter()
                        .map(|f| (*f).to_string())
                        .collect(),
                }),
            },
            _ => Err(CodexError::NotFound {
                path: path.to_string(),
                candidates: Vec::new(),
            }),
        }
    }

    /// Resolve `job.<name>` and its sub-fields, plus the job facets `@last_run` / `@next_run`.
    pub fn resolve(&self, path: &CellPath) -> Result<Cell, CodexError> {
        let keys = key_segments(path)?;
        if keys.is_empty() {
            return self.root_cell(path);
        }
        let name = &keys[0];
        let job = self.store.get_job(name).map_err(jobs_err)?;
        let Some(job) = job else {
            // T209: a submitted action job (`jobs.<id>`), when the ledger has the record
            if let Some(record) = self.record(name) {
                return self.resolve_record(path, &record, &keys[1..]);
            }
            return Err(CodexError::NotFound {
                path: path.to_string(),
                candidates: self.job_candidates(),
            });
        };
        match keys.len() {
            1 => {
                let mut cell = job_cell(path, &job)?;
                self.attach_run_facets(&mut cell, name);
                Ok(cell)
            }
            2 => {
                let field = keys[1].as_str();
                let value = job_field(&job, field);
                let Some(value) = value else {
                    return Err(CodexError::NotFound {
                        path: path.to_string(),
                        candidates: job_field_names(),
                    });
                };
                cell_from_json(
                    path,
                    CellKind::Configuration,
                    value,
                    format!("job.{name}.{field}"),
                )
            }
            _ => Err(CodexError::NotFound {
                path: path.to_string(),
                candidates: Vec::new(),
            }),
        }
    }

    fn root_cell(&self, path: &CellPath) -> Result<Cell, CodexError> {
        let jobs = self.store.load_jobs().map_err(jobs_err)?;
        let names: Vec<Value> = jobs.keys().map(|n| Value::String(n.clone())).collect();
        cell_from_json(
            path,
            CellKind::Directory,
            Value::Array(names),
            "job definitions (job.<name>)",
        )
    }

    fn job_candidates(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .store
            .load_jobs()
            .map(|jobs| jobs.keys().cloned().collect())
            .unwrap_or_default();
        if let Some(root) = &self.actions
            && let Ok(records) = action::Ledger::new(root).load()
        {
            names.extend(records.keys().cloned());
        }
        names.sort();
        names.dedup();
        names
    }

    /// Attach `@last_run`, `@next_run`, `@status`, `@last_result`, `@schedule` facets.
    fn attach_run_facets(&self, cell: &mut Cell, name: &str) {
        let state = self.store.load_state().unwrap_or_default();
        if let Some(last) = state.last_runs.get(name)
            && let Ok(last_val) =
                DataValue::from_json(serde_json::to_value(&last.run).unwrap_or(Value::Null))
        {
            cell.set_facet(Facet::LastRun, last_val);
            if let Ok(status_val) = DataValue::from_json(Value::String(last.run.status.clone())) {
                cell.set_facet(Facet::Status, status_val);
            }
            if let Ok(result_val) = DataValue::from_json(serde_json::json!({
                "exit_code": last.run.exit_code,
                "status": last.run.status,
                "duration_ms": last.run.duration_ms,
            })) {
                cell.set_facet(Facet::LastResult, result_val);
            }
        }
        if let Some(next) = state.next_runs.get(name)
            && let Ok(next_val) = DataValue::from_json(serde_json::json!({
                "next_run": next.next_run.to_rfc3339(),
                "schedule": next.schedule,
            }))
        {
            cell.set_facet(Facet::NextRun, next_val);
        }
        if let Some(job) = self.store.get_job(name).ok().flatten()
            && let Ok(sched_val) =
                DataValue::from_json(serde_json::to_value(&job.schedule).unwrap_or(Value::Null))
        {
            cell.set_facet(Facet::Schedule, sched_val);
        }
    }
}

fn jobs_err(err: JobsError) -> CodexError {
    CodexError::from(err)
}

fn key_segments(path: &CellPath) -> Result<Vec<String>, CodexError> {
    use codex_proto::SegmentKind;
    let mut keys = Vec::new();
    for segment in &path.segments {
        match &segment.kind {
            SegmentKind::Key(name) => keys.push(name.clone()),
            _ => {
                return Err(CodexError::Coded(ErrorPayload::new(
                    ErrorCode::Validation,
                    "job paths use key segments only",
                )));
            }
        }
    }
    Ok(keys)
}

fn cell_from_json(
    path: &CellPath,
    kind: CellKind,
    value: serde_json::Value,
    desc: impl Into<String>,
) -> Result<Cell, CodexError> {
    let data = DataValue::from_json(value)
        .map_err(|error| CodexError::Coded(ErrorPayload::new(ErrorCode::Validation, error)))?;
    let mut cell = Cell::with_basic_facets(path.clone(), kind, data);
    cell.set_facet(Facet::Desc, DataValue::Str(desc.into()));
    cell.set_facet(Facet::DescOrigin, DataValue::Str("generated".to_string()));
    Ok(cell)
}

fn job_cell(path: &CellPath, job: &Job) -> Result<Cell, CodexError> {
    let value = serde_json::json!({
        "name": job.name,
        "command": job.command,
        "verbs": job.verbs,
        "schedule": job.schedule,
        "env": job.env,
        "working_dir": job.working_dir,
        "timeout": job.timeout,
        "max_output": job.max_output,
        "on_failure": job.on_failure,
        "user": job.user,
        "enabled": job.enabled,
        "description": job.description,
    });
    cell_from_json(
        path,
        CellKind::Configuration,
        value,
        format!("job {}", job.name),
    )
}

fn job_field(job: &Job, field: &str) -> Option<serde_json::Value> {
    match field {
        "name" => Some(Value::String(job.name.clone())),
        "command" => Some(Value::String(job.command.clone())),
        "schedule" => Some(serde_json::to_value(&job.schedule).ok()?),
        "env" => Some(serde_json::to_value(&job.env).ok()?),
        "working_dir" => match &job.working_dir {
            Some(p) => Some(Value::String(p.display().to_string())),
            None => Some(Value::Null),
        },
        "timeout" => Some(Value::Number(job.timeout.into())),
        "max_output" => Some(Value::Number((job.max_output as u64).into())),
        "on_failure" => Some(Value::String(job.on_failure.clone())),
        "user" => match &job.user {
            Some(u) => Some(Value::String(u.clone())),
            None => Some(Value::Null),
        },
        "enabled" => Some(Value::Bool(job.enabled)),
        "description" => match &job.description {
            Some(d) => Some(Value::String(d.clone())),
            None => Some(Value::Null),
        },
        _ => None,
    }
}

fn job_field_names() -> Vec<String> {
    [
        "name",
        "command",
        "verbs",
        "schedule",
        "env",
        "working_dir",
        "timeout",
        "max_output",
        "on_failure",
        "user",
        "enabled",
        "description",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect()
}

impl Resolver for JobResolver {
    fn resolve(&self, path: &CellPath) -> Result<Cell, CodexError> {
        JobResolver::resolve(self, path)
    }

    fn children(&self, path: &CellPath) -> Result<Vec<Cell>, CodexError> {
        let keys = key_segments(path)?;
        if keys.is_empty() {
            let jobs = self.store.load_jobs().map_err(jobs_err)?;
            let mut names: Vec<String> = jobs.keys().cloned().collect();
            if let Some(root) = &self.actions
                && let Ok(records) = action::Ledger::new(root).load()
            {
                names.extend(records.keys().cloned());
            }
            names.sort();
            names.dedup();
            let mut cells = Vec::new();
            for name in &names {
                let mut segments = path.segments.clone();
                segments.push(codex_proto::Segment {
                    kind: codex_proto::SegmentKind::Key(name.clone()),
                    optional: false,
                    call: None,
                    span: codex_proto::Span::zero(),
                });
                let child = CellPath {
                    root: path.root.clone(),
                    segments,
                };
                cells.push(JobResolver::resolve(self, &child)?);
            }
            return Ok(cells);
        }
        if keys.len() == 1 {
            let names: Vec<String> = match self.record(&keys[0]) {
                Some(_) => action::RECORD_FIELDS
                    .iter()
                    .map(|f| (*f).to_string())
                    .collect(),
                None => job_field_names(),
            };
            let mut cells = Vec::new();
            for field in names {
                let mut segments = path.segments.clone();
                segments.push(codex_proto::Segment {
                    kind: codex_proto::SegmentKind::Key(field.clone()),
                    optional: false,
                    call: None,
                    span: codex_proto::Span::zero(),
                });
                let child = CellPath {
                    root: path.root.clone(),
                    segments,
                };
                if let Ok(cell) = JobResolver::resolve(self, &child) {
                    cells.push(cell);
                }
            }
            return Ok(cells);
        }
        Ok(Vec::new())
    }

    fn domain(&self) -> &'static str {
        "jobs"
    }

    fn facets(&self, path: &CellPath, _wanted: &[Facet]) -> Result<FacetMap, CodexError> {
        let cell = JobResolver::resolve(self, path)?;
        Ok(cell.facets)
    }
}

/// The config-home root: the codex home root (`~/.codex`, or `$CODEX_HOME`; §6.3, T203; legacy
/// `CODEX_CONFIG_HOME` → `$XDG_CONFIG_HOME/codex` → `~/.config/codex` in the deprecation window).
pub fn config_home() -> PathBuf {
    codex_proto::home::config_root(&codex_proto::home::env_lookup)
        .map(|resolved| resolved.dir)
        .unwrap_or_else(|| PathBuf::from(".").join(".codex"))
}

/// The state root (`$CODEX_STATE_DIR`, else the home's `state` dir; T203) — where the action
/// ledger and the action cache live (T209).
pub fn state_root() -> PathBuf {
    codex_proto::home::state_root(&codex_proto::home::env_lookup)
        .map(|resolved| resolved.dir)
        .unwrap_or_else(|| config_home().join("state"))
}

/// The action root: `<state>/jobs` — the ledger (`ledger.json`) and the action cache
/// (`action-cache.json`) of T209.
pub fn action_root() -> PathBuf {
    state_root().join("jobs")
}

/// Load jobs from the default config location.
pub fn load_jobs_from_config() -> Result<BTreeMap<String, Job>, JobsError> {
    let store = JobStore::new(config_home());
    store.load_jobs()
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn job_new_with_defaults() {
        let job = Job::new(
            "test-job".to_string(),
            "echo hello".to_string(),
            Schedule::Cron {
                expression: "@daily".to_string(),
            },
        );
        assert_eq!(job.name, "test-job");
        assert_eq!(job.command, "echo hello");
        assert!(job.enabled);
        assert_eq!(job.timeout, 300);
        assert_eq!(job.max_output, 65536);
        assert_eq!(job.on_failure, "continue");
    }

    #[test]
    fn job_store_roundtrip() {
        let dir = tempdir().unwrap();
        let store = JobStore::new(dir.path().to_path_buf());

        let job = Job::new(
            "test-job".to_string(),
            "echo hello".to_string(),
            Schedule::Cron {
                expression: "@daily".to_string(),
            },
        );

        store.upsert_job(job.clone()).unwrap();
        let loaded = store.get_job("test-job").unwrap().unwrap();

        assert_eq!(loaded.name, job.name);
        assert_eq!(loaded.command, job.command);
    }

    #[test]
    fn interval_parsing() {
        let now = Utc::now();
        assert_eq!(
            parse_interval_next("1h", now),
            Some(now + chrono::Duration::hours(1))
        );
        assert_eq!(
            parse_interval_next("30m", now),
            Some(now + chrono::Duration::minutes(30))
        );
        assert_eq!(
            parse_interval_next("1d", now),
            Some(now + chrono::Duration::days(1))
        );
        assert!(parse_interval_next("invalid", now).is_none());
    }

    #[test]
    fn cron_special_expressions() {
        let now = Utc::now();
        assert_eq!(
            parse_cron_next("@hourly", now),
            Some(now + chrono::Duration::hours(1))
        );
        assert_eq!(
            parse_cron_next("@daily", now),
            Some(now + chrono::Duration::days(1))
        );
        assert_eq!(
            parse_cron_next("@weekly", now),
            Some(now + chrono::Duration::weeks(1))
        );
        assert_eq!(
            parse_cron_next("@monthly", now),
            Some(now + chrono::Duration::days(30))
        );
        assert_eq!(parse_cron_next("@reboot", now), None);
    }
}
