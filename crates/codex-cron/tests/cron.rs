//! Integration tests for `codex-cron` — schedule computation and the scheduler's lifecycle.

use codex_cron::CronScheduler;
use codex_jobs::{Job, JobStore, Schedule};

fn temp_store() -> (tempfile::TempDir, JobStore) {
    let dir = tempfile::tempdir().expect("tempdir");
    let store = JobStore::new(dir.path().to_path_buf());
    (dir, store)
}

#[tokio::test]
async fn scheduler_start_stop_toggles_running_flag() {
    let (_dir, store) = temp_store();
    let scheduler = CronScheduler::new(store);

    assert!(!scheduler.is_running().await);
    scheduler.start().await.expect("start");
    assert!(scheduler.is_running().await);
    scheduler.stop().await;
    assert!(!scheduler.is_running().await);
}

#[tokio::test]
async fn start_schedules_enabled_jobs_into_the_future() {
    let (_dir, store) = temp_store();
    store
        .upsert_job(Job::new(
            "daily-job".to_string(),
            "echo daily".to_string(),
            Schedule::Cron {
                expression: "@daily".to_string(),
            },
        ))
        .expect("upsert");

    let scheduler = CronScheduler::new(store);
    scheduler.start().await.expect("start");

    let scheduled = scheduler.list_scheduled().await;
    assert!(scheduled.contains_key("daily-job"));
    let next = scheduler.next_run("daily-job").await.expect("next_run");
    assert!(next > chrono::Utc::now());
    scheduler.stop().await;
}

#[tokio::test]
async fn run_now_executes_a_configured_job() {
    let (_dir, store) = temp_store();
    store
        .upsert_job(Job::new(
            "cron-run".to_string(),
            "echo from-cron".to_string(),
            Schedule::Cron {
                expression: "@hourly".to_string(),
            },
        ))
        .expect("upsert");

    let scheduler = CronScheduler::new(store);
    let run = scheduler.run_now("cron-run").await.expect("run");
    assert_eq!(run.status, "success");
    assert!(run.stdout_tail.contains("from-cron"));
}
