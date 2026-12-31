//! Job rows and the jobs sheet (§21.11; M6 job store): the `jobs` rows and the sheet with status,
//! last run and next run.

use codex_jobs::{JobStore, Schedule};

/// One job row of the jobs sheet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobRow {
    /// The job name.
    pub name: String,
    /// The schedule text (`*/5 * * * *` or `1h`).
    pub schedule: String,
    /// `running`, `ok`, `failed` or `idle`.
    pub status: String,
    /// The last run as `exit=<code> · <duration>ms · <started>` (when any).
    pub last_run: Option<String>,
    /// The next run as an RFC-3339 timestamp (when scheduled).
    pub next_run: Option<String>,
    /// Whether the job is enabled.
    pub enabled: bool,
}

impl JobRow {
    /// The sheet row text: name, schedule, status, last run, next run.
    pub fn line(&self) -> String {
        let last = self.last_run.as_deref().unwrap_or("never");
        let next = self.next_run.as_deref().unwrap_or("—");
        let marker = if self.enabled { " " } else { "!" };
        format!(
            "{marker} {:<20} {:<14} {:<8} last {last}  next {next}",
            self.name, self.schedule, self.status
        )
    }
}

/// The schedule text of a job.
pub fn schedule_text(schedule: &Schedule) -> String {
    match schedule {
        Schedule::Cron { expression } => expression.clone(),
        Schedule::Interval { interval } => interval.clone(),
    }
}

/// Read the job rows from the store: the jobs sorted by name with their status, last run and
/// next run.
pub fn job_rows(store: &JobStore) -> Result<Vec<JobRow>, codex_jobs::JobsError> {
    let jobs = store.load_jobs()?;
    let state = store.load_state().unwrap_or_default();
    let mut rows: Vec<JobRow> = Vec::new();
    for (name, job) in jobs {
        let running = state.running.contains(&name);
        let last = state.last_runs.get(&name);
        let status = if running {
            "running".to_string()
        } else {
            match last.map(|last| last.run.exit_code) {
                Some(Some(0)) | Some(None) => "ok".to_string(),
                Some(Some(_)) => "failed".to_string(),
                None => "idle".to_string(),
            }
        };
        let last_run = last.map(|last| {
            let code = match last.run.exit_code {
                Some(code) => format!("exit={code}"),
                None => "exit=none".to_string(),
            };
            format!(
                "{code} · {}ms · {}",
                last.run.duration_ms,
                last.run.started_at.to_rfc3339()
            )
        });
        let next_run = state
            .next_runs
            .get(&name)
            .map(|next| next.next_run.to_rfc3339());
        rows.push(JobRow {
            name,
            schedule: schedule_text(&job.schedule),
            status,
            last_run,
            next_run,
            enabled: job.enabled,
        });
    }
    rows.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(rows)
}

/// The jobs sheet lines: a header and one line per job (or a placeholder when empty).
pub fn sheet_lines(rows: &[JobRow]) -> Vec<String> {
    let mut lines = vec!["jobs · status · last run · next run".to_string()];
    if rows.is_empty() {
        lines.push("no jobs".to_string());
        return lines;
    }
    for row in rows {
        lines.push(row.line());
    }
    lines
}
