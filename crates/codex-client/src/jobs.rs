//! The jobs view model (§21.11): the job rows the workspace sheet prints, read from the job
//! store's own files (`<config>/jobs.toml`, `<config>/jobs.d/*.toml`, `<config>/job-state.json`).
//!
//! A tolerant **read model** — it reads the files the scheduler writes and never loads or runs a
//! job (2-R101 §9.3: the workspace is a client; a view is a read model). The authoritative job
//! model stays in `codex-jobs` on the engine side; this only shapes the rows the sheet draws.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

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

/// Read the job rows from a job store's config directory: the jobs sorted by name with their
/// status, last run and next run. A missing store is an empty list; an unreadable file is a
/// `Err` naming the file.
pub fn rows(config_dir: &Path) -> Result<Vec<JobRow>, String> {
    let jobs = load_jobs(config_dir)?;
    let state = load_state(config_dir)?;
    let running: Vec<String> = state
        .get("running")
        .and_then(|value| value.as_array())
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    let mut rows: Vec<JobRow> = Vec::new();
    for (name, job) in jobs {
        let is_running = running.iter().any(|candidate| candidate == &name);
        let last = state.get("last_runs").and_then(|value| value.get(&name));
        let status = if is_running {
            "running".to_string()
        } else {
            match last
                .and_then(|last| last.get("run"))
                .and_then(|run| run.get("exit_code"))
            {
                Some(serde_json::Value::Number(code)) if code.as_i64() == Some(0) => {
                    "ok".to_string()
                }
                Some(serde_json::Value::Null) | None => "idle".to_string(),
                Some(serde_json::Value::Number(_)) => "failed".to_string(),
                Some(_) => "ok".to_string(),
            }
        };
        let last_run = last.and_then(|last| last.get("run")).map(|run| {
            let code = match run.get("exit_code") {
                Some(serde_json::Value::Number(code)) => format!("exit={code}"),
                _ => "exit=none".to_string(),
            };
            format!(
                "{code} · {}ms · {}",
                run.get("duration_ms")
                    .and_then(serde_json::Value::as_u64)
                    .unwrap_or(0),
                run.get("started_at")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("")
            )
        });
        let next_run = state
            .get("next_runs")
            .and_then(|value| value.get(&name))
            .and_then(|next| next.get("next_run"))
            .and_then(serde_json::Value::as_str)
            .map(str::to_string);
        rows.push(JobRow {
            name,
            schedule: schedule_text(&job),
            status,
            last_run,
            next_run,
            enabled: job
                .get("enabled")
                .and_then(toml::Value::as_bool)
                .unwrap_or(true),
        });
    }
    rows.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(rows)
}

/// The jobs as a name → table map: `jobs.toml` then `jobs.d/*.toml` merged on top, sorted by
/// filename (the store's own load order).
fn load_jobs(config_dir: &Path) -> Result<BTreeMap<String, toml::Value>, String> {
    let mut jobs = BTreeMap::new();
    let path = config_dir.join("jobs.toml");
    if path.exists() {
        let text = std::fs::read_to_string(&path)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        let parsed: BTreeMap<String, toml::Value> =
            toml::from_str(&text).map_err(|error| format!("{}: {error}", path.display()))?;
        jobs.extend(parsed);
    }
    let dropin = config_dir.join("jobs.d");
    if dropin.is_dir() {
        let mut files: Vec<PathBuf> = std::fs::read_dir(&dropin)
            .map_err(|error| format!("{}: {error}", dropin.display()))?
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "toml"))
            .collect();
        files.sort();
        for file in files {
            let text = std::fs::read_to_string(&file)
                .map_err(|error| format!("{}: {error}", file.display()))?;
            let parsed: BTreeMap<String, toml::Value> =
                toml::from_str(&text).map_err(|error| format!("{}: {error}", file.display()))?;
            jobs.extend(parsed);
        }
    }
    Ok(jobs)
}

/// `job-state.json` as a JSON object (empty when the file does not exist).
fn load_state(config_dir: &Path) -> Result<serde_json::Value, String> {
    let path = config_dir.join("job-state.json");
    if !path.exists() {
        return Ok(serde_json::Value::Object(serde_json::Map::new()));
    }
    let text =
        std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    serde_json::from_str(&text).map_err(|error| format!("{}: {error}", path.display()))
}

/// The schedule text of a job table (`cron.expression` or `interval.interval`).
fn schedule_text(job: &toml::Value) -> String {
    let schedule = job.get("schedule");
    if let Some(expression) = schedule
        .and_then(|schedule| schedule.get("expression"))
        .and_then(toml::Value::as_str)
    {
        return expression.to_string();
    }
    if let Some(interval) = schedule
        .and_then(|schedule| schedule.get("interval"))
        .and_then(toml::Value::as_str)
    {
        return interval.to_string();
    }
    String::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_read_the_store_files_and_sort_by_name() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(
            dir.path().join("jobs.toml"),
            "[harvest]\nname = \"harvest\"\ncommand = \"echo hi\"\n\
             schedule = { type = \"cron\", expression = \"0 3 * * *\" }\n\
             [lint]\nname = \"lint\"\ncommand = \"true\"\nschedule = { type = \"interval\", interval = \"1h\" }\nenabled = false\n",
        )
        .expect("write jobs");
        std::fs::write(
            dir.path().join("job-state.json"),
            r#"{"last_runs":{"harvest":{"job_name":"harvest","run":{"started_at":"2027-01-01T03:00:00Z","finished_at":"2027-01-01T03:00:01Z","exit_code":0,"stdout_tail":"","stderr_tail":"","duration_ms":12,"status":"success"}}},"next_runs":{"harvest":{"next_run":"2027-01-02T03:00:00Z","schedule":"0 3 * * *"}},"running":[]}"#,
        )
        .expect("write state");
        let rows = rows(dir.path()).expect("rows");
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].name, "harvest");
        assert_eq!(rows[0].schedule, "0 3 * * *");
        assert_eq!(rows[0].status, "ok");
        assert_eq!(
            rows[0].last_run.as_deref(),
            Some("exit=0 · 12ms · 2027-01-01T03:00:00Z")
        );
        assert_eq!(rows[0].next_run.as_deref(), Some("2027-01-02T03:00:00Z"));
        assert_eq!(rows[1].name, "lint");
        assert_eq!(rows[1].schedule, "1h");
        assert_eq!(rows[1].status, "idle");
        assert!(!rows[1].enabled);
        assert!(rows[1].line().starts_with('!'));
    }

    #[test]
    fn a_missing_store_is_an_empty_list() {
        let dir = tempfile::tempdir().expect("tempdir");
        assert!(rows(dir.path()).expect("rows").is_empty());
    }
}
