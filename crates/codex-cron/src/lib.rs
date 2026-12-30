//! Codex Engine cron scheduler: reads jobs.toml, runs due jobs via codex-jobs (§28; M6; ORD-148).
//!
//! Reads job definitions from `<config_home>/jobs.toml`, parses cron expressions
//! (standard 5-field + @hourly/@daily/@weekly/@monthly/@reboot).
//! Runs as part of the daemon; a background task wakes every minute, finds due jobs,
//! spawns them via `codex-jobs`.

use std::collections::BTreeMap;
use std::sync::Arc;

use chrono::{DateTime, Utc};
use codex_jobs::{JobRunner, JobStore, Schedule};
use cron::Schedule as CronSchedule;
use tokio::sync::RwLock;
use tokio::time::{Duration as TokioDuration, interval};

/// Cron scheduler that runs jobs based on their schedules.
pub struct CronScheduler {
    store: JobStore,
    runner: JobRunner,
    running: Arc<RwLock<bool>>,
    next_run_times: Arc<RwLock<BTreeMap<String, DateTime<Utc>>>>,
    run_hook: Option<RunHook>,
}

/// A callback invoked after every scheduler-driven job run (the daemon registers one to append
/// the result to the audit log).
pub type RunHook = Arc<dyn Fn(&str, &codex_jobs::JobRun) + Send + Sync>;

impl std::fmt::Debug for CronScheduler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CronScheduler")
            .field("store", &self.store)
            .field("next_run_times", &self.next_run_times)
            .field("has_run_hook", &self.run_hook.is_some())
            .finish()
    }
}

impl CronScheduler {
    /// Create a new cron scheduler.
    pub fn new(store: JobStore) -> Self {
        let runner = JobRunner::new(store.clone());
        Self {
            store,
            runner,
            running: Arc::new(RwLock::new(false)),
            next_run_times: Arc::new(RwLock::new(BTreeMap::new())),
            run_hook: None,
        }
    }

    /// Register a hook called after each scheduler-driven run (`run_and_record` result).
    pub fn with_run_hook(mut self, hook: RunHook) -> Self {
        self.run_hook = Some(hook);
        self
    }

    /// Start the cron scheduler background task.
    pub async fn start(&self) -> Result<(), codex_jobs::JobsError> {
        *self.running.write().await = true;
        self.refresh_next_run_times().await?;

        let scheduler = self.clone();
        tokio::spawn(async move {
            scheduler.run_loop().await;
        });

        Ok(())
    }

    /// Stop the cron scheduler.
    pub async fn stop(&self) {
        *self.running.write().await = false;
    }

    /// Check if the scheduler is running.
    pub async fn is_running(&self) -> bool {
        *self.running.read().await
    }

    /// Refresh the next run times for all enabled jobs (`@next_run` from each schedule).
    pub async fn refresh_next_run_times(&self) -> Result<(), codex_jobs::JobsError> {
        let jobs = self.store.load_jobs()?;
        let mut next_times = self.next_run_times.write().await;
        next_times.clear();

        let now = Utc::now();
        for (name, job) in jobs {
            if !job.enabled {
                continue;
            }
            if let Some(next) = self.compute_next_run(&job.schedule, now) {
                next_times.insert(name, next);
            }
        }
        Ok(())
    }

    /// Compute the next run time for a schedule from now.
    fn compute_next_run(&self, schedule: &Schedule, from: DateTime<Utc>) -> Option<DateTime<Utc>> {
        match schedule {
            codex_jobs::Schedule::Cron { expression } => self.parse_cron_next(expression, from),
            codex_jobs::Schedule::Interval { interval } => {
                codex_jobs::parse_interval_next(interval, from)
            }
        }
    }

    /// Parse cron expression using the cron library.
    fn parse_cron_next(&self, expr: &str, from: DateTime<Utc>) -> Option<DateTime<Utc>> {
        // Handle special expressions
        match expr.trim() {
            "@hourly" => return Some(from + chrono::Duration::hours(1)),
            "@daily" => return Some(from + chrono::Duration::days(1)),
            "@weekly" => return Some(from + chrono::Duration::weeks(1)),
            "@monthly" => return Some(from + chrono::Duration::days(30)),
            "@reboot" => return None, // Handled separately
            _ => {}
        }

        // Try to parse as standard cron
        let cron_sched: CronSchedule = match expr.parse() {
            Ok(s) => s,
            Err(_) => {
                // If parsing fails, default to running every minute
                return Some(from + chrono::Duration::minutes(1));
            }
        };

        // Find the next occurrence after `from`
        cron_sched.after(&from).next()
    }

    /// Main scheduler loop: wakes every minute, checks for due jobs.
    async fn run_loop(&self) {
        let mut tick = interval(TokioDuration::from_secs(60));
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

        while *self.running.read().await {
            tick.tick().await;
            if let Err(e) = self.tick().await {
                eprintln!("Cron scheduler error: {e}");
            }
        }
    }

    /// Check for due jobs and run them.
    async fn tick(&self) -> Result<(), codex_jobs::JobsError> {
        let now = Utc::now();
        let mut next_times = self.next_run_times.write().await;

        // Find jobs that are due
        let mut due_jobs = Vec::<String>::new();
        {
            let now = Utc::now();
            for (name, &next_run) in next_times.iter() {
                if next_run <= now {
                    due_jobs.push(name.clone());
                }
            }
        }

        for name in due_jobs {
            // Run the job
            match self.runner.run_and_record(&name).await {
                Ok(run) => {
                    eprintln!("Job '{}' completed with status: {}", name, run.status);
                    if let Some(hook) = &self.run_hook {
                        hook(&name, &run);
                    }
                }
                Err(e) => {
                    eprintln!("Job '{}' failed: {}", name, e);
                }
            }

            // Update next run time for this job
            if let Some(job) = self.store.get_job(&name)? {
                if job.enabled {
                    if let Some(next) = self.compute_next_run(&job.schedule, now) {
                        next_times.insert(name, next);
                    } else {
                        next_times.remove(&name);
                    }
                } else {
                    next_times.remove(&name);
                }
            } else {
                next_times.remove(&name);
            }
        }

        Ok(())
    }

    /// Get the next run time for a job.
    pub async fn next_run(&self, name: &str) -> Option<DateTime<Utc>> {
        self.next_run_times.read().await.get(name).copied()
    }

    /// List all scheduled jobs with their next run times.
    pub async fn list_scheduled(&self) -> BTreeMap<String, DateTime<Utc>> {
        self.next_run_times.read().await.clone()
    }

    /// Run a job immediately (outside of schedule).
    pub async fn run_now(&self, name: &str) -> Result<codex_jobs::JobRun, codex_jobs::JobsError> {
        self.runner.run_and_record(name).await
    }
}

impl Clone for CronScheduler {
    fn clone(&self) -> Self {
        Self {
            store: self.store.clone(),
            runner: self.runner.clone(),
            running: self.running.clone(),
            next_run_times: self.next_run_times.clone(),
            run_hook: self.run_hook.clone(),
        }
    }
}

/// Load the cron scheduler from the default config location.
pub async fn load_scheduler_from_config() -> Result<CronScheduler, codex_jobs::JobsError> {
    let store = JobStore::new(codex_jobs::config_home());
    let scheduler = CronScheduler::new(store);
    scheduler.refresh_next_run_times().await?;
    Ok(scheduler)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;
    use tempfile::tempdir;

    #[tokio::test]
    async fn cron_scheduler_start_stop() {
        let dir = tempdir().unwrap();
        let store = codex_jobs::JobStore::new(dir.path().to_path_buf());
        let scheduler = CronScheduler::new(store);

        assert!(!scheduler.is_running().await);
        scheduler.start().await.unwrap();
        assert!(scheduler.is_running().await);
        scheduler.stop().await;
        assert!(!scheduler.is_running().await);
    }

    #[test]
    fn cron_special_expressions() {
        let dir = tempdir().unwrap();
        let store = codex_jobs::JobStore::new(dir.path().to_path_buf());
        let scheduler = CronScheduler::new(store);

        let now = Utc::now();
        assert_eq!(
            scheduler.parse_cron_next("@hourly", now),
            Some(now + chrono::Duration::hours(1))
        );
        assert_eq!(
            scheduler.parse_cron_next("@daily", now),
            Some(now + chrono::Duration::days(1))
        );
        assert_eq!(
            scheduler.parse_cron_next("@weekly", now),
            Some(now + chrono::Duration::weeks(1))
        );
        assert_eq!(
            scheduler.parse_cron_next("@monthly", now),
            Some(now + chrono::Duration::days(30))
        );
        assert_eq!(scheduler.parse_cron_next("@reboot", now), None);
    }
}
