//! Integration tests for `codex-jobs` — job execution, `@last_run` persistence, restart adoption.

use codex_jobs::{Job, JobRunner, JobStore, Schedule};

fn temp_store() -> (tempfile::TempDir, JobStore) {
    let dir = tempfile::tempdir().expect("tempdir");
    let store = JobStore::new(dir.path().to_path_buf());
    (dir, store)
}

#[tokio::test]
async fn job_runs_and_updates_last_run() {
    let (_dir, store) = temp_store();
    let job = Job::new(
        "echo-job".to_string(),
        "echo hello".to_string(),
        Schedule::Cron {
            expression: "@daily".to_string(),
        },
    );
    store.upsert_job(job).expect("upsert");

    let runner = JobRunner::new(store.clone());
    let run = runner.run_and_record("echo-job").await.expect("run");

    assert_eq!(run.status, "success");
    assert_eq!(run.exit_code, Some(0));
    assert!(run.stdout_tail.contains("hello"));

    // @last_run persisted in the state file.
    let state = store.load_state().expect("state");
    let last = state.last_runs.get("echo-job").expect("last_run");
    assert_eq!(last.run.status, "success");
    assert_eq!(last.job_name, "echo-job");

    // @next_run computed from the schedule.
    let next = state.next_runs.get("echo-job").expect("next_run");
    assert_eq!(next.schedule, "@daily");
    assert!(next.next_run > run.finished_at);

    // The running marker is cleared after completion.
    assert!(!state.running.iter().any(|n| n == "echo-job"));
}

#[tokio::test]
async fn failing_job_records_failed_status() {
    let (_dir, store) = temp_store();
    store
        .upsert_job(Job::new(
            "fail-job".to_string(),
            "exit 3".to_string(),
            Schedule::Interval {
                interval: "1h".to_string(),
            },
        ))
        .expect("upsert");

    let runner = JobRunner::new(store.clone());
    let run = runner.run_and_record("fail-job").await.expect("run");
    assert_eq!(run.status, "failed");
    assert_eq!(run.exit_code, Some(3));

    let state = store.load_state().expect("state");
    assert_eq!(state.last_runs["fail-job"].run.status, "failed");
}

#[tokio::test]
async fn disabled_job_is_not_runnable() {
    let (_dir, store) = temp_store();
    let mut job = Job::new(
        "off-job".to_string(),
        "echo nope".to_string(),
        Schedule::Cron {
            expression: "@hourly".to_string(),
        },
    );
    job.enabled = false;
    store.upsert_job(job).expect("upsert");

    let runner = JobRunner::new(store.clone());
    let err = runner
        .run_and_record("off-job")
        .await
        .expect_err("disabled");
    assert!(err.to_string().contains("disabled"));
}

#[test]
fn restart_adoption_marks_running_job_interrupted() {
    let (_dir, store) = temp_store();
    store
        .upsert_job(Job::new(
            "crash-job".to_string(),
            "sleep 9999".to_string(),
            Schedule::Cron {
                expression: "@daily".to_string(),
            },
        ))
        .expect("upsert");

    // Simulate a crash: a state file with the job left in `running`.
    let mut state = store.load_state().expect("state");
    state.running.push("crash-job".to_string());
    store.save_state(&state).expect("save state");

    let adopted = store.adopt_restarts().expect("adopt");
    assert_eq!(adopted, vec!["crash-job".to_string()]);

    let state = store.load_state().expect("state");
    let last = state.last_runs.get("crash-job").expect("last_run");
    assert_eq!(last.run.status, "interrupted");
    assert!(state.running.is_empty());
}

#[test]
fn restart_adoption_is_a_noop_when_nothing_running() {
    let (_dir, store) = temp_store();
    let adopted = store.adopt_restarts().expect("adopt");
    assert!(adopted.is_empty());
}
