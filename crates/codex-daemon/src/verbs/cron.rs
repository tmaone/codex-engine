//! `codex cron` handlers — list, next, run (§28; M6; ORD-148).

use codex_cron::CronScheduler;
use codex_jobs::JobStore;
use codex_proto::CodexError;

/// Run the `codex cron` subcommand.
pub(crate) async fn run_cron(cmd: codex_client::cli::CronCommand) -> Result<String, CodexError> {
    let store = JobStore::new(codex_jobs::config_home());
    let scheduler = CronScheduler::new(store);
    scheduler.refresh_next_run_times().await?;

    match cmd {
        codex_client::cli::CronCommand::List { json } => run_cron_list(&scheduler, json).await,
        codex_client::cli::CronCommand::Next { name } => run_cron_next(&scheduler, &name).await,
        codex_client::cli::CronCommand::Run { name, now } => {
            run_cron_run(&scheduler, &name, now).await
        }
    }
}

async fn run_cron_list(scheduler: &CronScheduler, json: bool) -> Result<String, CodexError> {
    let scheduled = scheduler.list_scheduled().await;
    let output = if json {
        serde_json::to_string_pretty(&scheduled).unwrap()
    } else if scheduled.is_empty() {
        "No scheduled jobs.".to_string()
    } else {
        let mut s = String::new();
        for (name, next_run) in &scheduled {
            s.push_str(&format!("{name} -> next: {next_run}\n"));
        }
        s
    };
    Ok(output)
}

async fn run_cron_next(scheduler: &CronScheduler, name: &str) -> Result<String, CodexError> {
    let output = if let Some(next) = scheduler.next_run(name).await {
        format!("{next}")
    } else {
        format!("No next run scheduled for '{name}'")
    };
    Ok(output)
}

async fn run_cron_run(
    scheduler: &CronScheduler,
    name: &str,
    now: bool,
) -> Result<String, CodexError> {
    let run = scheduler.run_now(name).await?;
    super::job::record_job_audit("cron", name, &run);
    let mut output = String::new();
    output.push_str(&format!("Job '{}' completed: {}\n", name, run.status));
    if now {
        output.push_str(&format!("  started:  {}\n", run.started_at));
        output.push_str(&format!("  finished: {}\n", run.finished_at));
        output.push_str(&format!("  exit:     {:?}\n", run.exit_code));
        output.push_str(&format!("  duration: {}ms\n", run.duration_ms));
    }
    Ok(output)
}
