//! `codex job` handlers — list, run, enable/disable, status (§28; M6; ORD-148).

use codex_jobs::{Job, JobRunner, JobStore, Schedule};
use codex_proto::CodexError;
use std::path::PathBuf;

/// Run the `codex job` subcommand.
pub(crate) async fn run_job(cmd: codex_client::cli::JobCommand) -> Result<String, CodexError> {
    let store = JobStore::new(codex_jobs::config_home());

    match cmd {
        codex_client::cli::JobCommand::List { json } => run_job_list(&store, json).await,
        codex_client::cli::JobCommand::Run { name, now } => run_job_run(&store, &name, now).await,
        codex_client::cli::JobCommand::Status { name, json } => {
            run_job_status(&store, &name, json).await
        }
        codex_client::cli::JobCommand::Enable { name } => run_job_enable(&store, &name, true).await,
        codex_client::cli::JobCommand::Disable { name } => {
            run_job_enable(&store, &name, false).await
        }
    }
}

async fn run_job_list(store: &JobStore, json: bool) -> Result<String, CodexError> {
    let jobs = store.load_jobs()?;
    let mut output = String::new();
    if json {
        output = serde_json::to_string_pretty(&jobs).unwrap();
    } else {
        if jobs.is_empty() {
            output = "No jobs configured.\n".to_string();
        } else {
            for (name, job) in jobs {
                let schedule_str = match &job.schedule {
                    Schedule::Cron { expression } => format!("cron({expression})"),
                    Schedule::Interval { interval } => format!("interval({interval})"),
                };
                let status = if job.enabled { "enabled" } else { "disabled" };
                output.push_str(&format!(
                    "{name} [{status}] {schedule_str}: {}\n",
                    job.command
                ));
            }
        }
    }
    Ok(output)
}

async fn run_job_run(store: &JobStore, name: &str, _now: bool) -> Result<String, CodexError> {
    let runner = JobRunner::new(store.clone());
    // R23/T171: a job defined by a `verbs` sequence runs through the codex-lang resolver
    // (`codex run`'s path), not a shell; a shell-command job runs as before
    if let Some(job) = store.get_job(name)?
        && !job.verbs.is_empty()
    {
        let outcome =
            codex_client::script::run_verbs(&job.verbs, false, false).map_err(|e| format!("{e}"));
        let run = runner.record_verb_result(name, outcome).map_err(|e| {
            CodexError::Coded(codex_proto::ErrorPayload::new(
                codex_proto::ErrorCode::Validation,
                format!("job '{name}': {e}"),
            ))
        })?;
        record_job_audit("job", name, &run);
        let mut output = String::new();
        output.push_str(&format!(
            "Job '{}' completed: {} ({} verb(s))\n",
            name,
            run.status,
            job.verbs.len()
        ));
        output.push_str(&format!("  duration: {}ms\n", run.duration_ms));
        if !run.stdout_tail.is_empty() {
            output.push_str(&format!("  stdout: {}\n", run.stdout_tail));
        }
        if !run.stderr_tail.is_empty() {
            output.push_str(&format!("  stderr: {}\n", run.stderr_tail));
        }
        return Ok(output);
    }
    let run = runner.run_and_record(name).await?;
    record_job_audit("job", name, &run);
    let mut output = String::new();
    output.push_str(&format!("Job '{}' completed: {}\n", name, run.status));
    output.push_str(&format!("  started:  {}\n", run.started_at));
    output.push_str(&format!("  finished: {}\n", run.finished_at));
    output.push_str(&format!("  exit:     {:?}\n", run.exit_code));
    output.push_str(&format!("  duration: {}ms\n", run.duration_ms));
    if !run.stdout_tail.is_empty() {
        output.push_str(&format!("  stdout: {}\n", run.stdout_tail));
    }
    if !run.stderr_tail.is_empty() {
        output.push_str(&format!("  stderr: {}\n", run.stderr_tail));
    }
    Ok(output)
}

async fn run_job_status(store: &JobStore, name: &str, json: bool) -> Result<String, CodexError> {
    let job = store.get_job(name)?.ok_or_else(|| CodexError::NotFound {
        path: format!("job.{name}"),
        candidates: Vec::new(),
    })?;
    let state = store.load_state()?;
    let last_run = state.last_runs.get(name);
    let next_run = state.next_runs.get(name);

    let output = if json {
        serde_json::to_string_pretty(&serde_json::json!({
            "job": job,
            "last_run": last_run,
            "next_run": next_run,
        }))
        .unwrap()
    } else {
        let mut s = String::new();
        s.push_str(&format!("Job: {}\n", job.name));
        s.push_str(&format!("  command:     {}\n", job.command));
        s.push_str(&format!("  enabled:     {}\n", job.enabled));
        s.push_str(&format!("  schedule:    {:?}\n", job.schedule));
        s.push_str(&format!("  timeout:     {}s\n", job.timeout));
        s.push_str(&format!("  max_output:  {}\n", job.max_output));
        s.push_str(&format!("  on_failure:  {}\n", job.on_failure));
        if let Some(user) = &job.user {
            s.push_str(&format!("  user:        {}\n", user));
        }
        if let Some(wd) = &job.working_dir {
            s.push_str(&format!("  working_dir: {}\n", wd.display()));
        }
        if let Some(desc) = &job.description {
            s.push_str(&format!("  description: {}\n", desc));
        }
        match last_run {
            Some(last) => {
                s.push_str(&format!(
                    "  last_run:    {} (exit {:?}, {}ms)\n",
                    last.run.status, last.run.exit_code, last.run.duration_ms
                ));
            }
            None => s.push_str("  last_run:    never\n"),
        }
        match next_run {
            Some(next) => s.push_str(&format!("  next_run:    {}\n", next.next_run)),
            None => s.push_str("  next_run:    not scheduled\n"),
        }
        s
    };
    Ok(output)
}

async fn run_job_enable(store: &JobStore, name: &str, enabled: bool) -> Result<String, CodexError> {
    let mut job = store.get_job(name)?.ok_or_else(|| CodexError::NotFound {
        path: format!("job.{name}"),
        candidates: Vec::new(),
    })?;
    job.enabled = enabled;
    store.upsert_job(job)?;
    let msg = format!(
        "Job '{}' {}",
        name,
        if enabled { "enabled" } else { "disabled" }
    );
    Ok(msg)
}

/// Append a job run to the hash-chained audit log (`op: job.run`, path `job.<name>`).
pub(crate) fn record_job_audit(agent: &str, name: &str, run: &codex_jobs::JobRun) {
    if let Ok(root) = super::audit::state_root() {
        let (result, code) = if run.status == "success" {
            ("ok", None)
        } else {
            ("error", Some(run.status.clone()))
        };
        let _ = codex_mcp::append_call(
            &root,
            agent,
            "job.run",
            Some(format!("job.{name}")),
            result,
            code,
            run.duration_ms,
            Vec::new(),
        );
    }
}

/// Create a default seed build job for `codex seed check`.
pub(crate) fn create_seed_build_job() -> Job {
    Job::new(
        "seed-build".to_string(),
        "codex seed check".to_string(),
        Schedule::Cron {
            expression: "@daily".to_string(),
        },
    )
}

/// Find the repository root containing `harvest/seed/build_types.py` (walk up from cwd).
fn find_seed_root() -> Option<PathBuf> {
    let mut dir = std::env::current_dir().ok()?;
    loop {
        if dir.join("harvest/seed/build_types.py").is_file() {
            return Some(dir);
        }
        if !dir.pop() {
            return None;
        }
    }
}

/// Run the `codex seed check` / `codex seed build --check` / `codex seed install` command.
///
/// Runs the M8.0 seed scripts with `--check` and reports the sha and elapsed time.
pub(crate) async fn run_seed(cmd: codex_client::cli::SeedCommand) -> Result<String, CodexError> {
    use codex_client::cli::SeedCommand;

    let (check, json) = match cmd {
        SeedCommand::Install { json } => return install_seed_job(json).await,
        SeedCommand::Check { json } => (true, json),
        SeedCommand::Build { check, json } => (check, json),
    };

    let Some(root) = find_seed_root() else {
        return Err(CodexError::Coded(codex_proto::ErrorPayload::new(
            codex_proto::ErrorCode::NotFound,
            "cannot find the seed build scripts (`harvest/seed/`) from the current directory",
        )));
    };

    let scripts = [
        "harvest/seed/build_types.py",
        "harvest/seed/build_pkg_seed.py",
    ];
    let mut entries = Vec::new();
    for script in scripts {
        let path = root.join(script);
        let start = std::time::Instant::now();
        let mut command = std::process::Command::new("python3");
        command.arg(&path);
        if check {
            command.arg("--check");
        }
        let output = command.current_dir(&root).output().map_err(|e| {
            CodexError::Coded(codex_proto::ErrorPayload::new(
                codex_proto::ErrorCode::Validation,
                format!("failed to run {}: {e}", script),
            ))
        })?;
        let elapsed_ms = start.elapsed().as_millis() as u64;
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let sha = extract_sha(&stdout);
        entries.push(serde_json::json!({
            "script": script,
            "exit_code": output.status.code(),
            "elapsed_ms": elapsed_ms,
            "sha256": sha,
            "stdout": stdout,
            "stderr": stderr,
        }));
    }

    let ok = entries.iter().all(|e| e["exit_code"] == 0);
    let report = serde_json::json!({
        "ok": ok,
        "check": check,
        "root": root.display().to_string(),
        "seeds": entries,
    });

    let output = if json {
        serde_json::to_string_pretty(&report).unwrap_or_else(|_| "{}".to_string())
    } else {
        let mut s = String::new();
        for entry in &entries {
            s.push_str(&format!(
                "{}: exit={} elapsed={}ms sha256={}\n",
                entry["script"].as_str().unwrap_or(""),
                entry["exit_code"],
                entry["elapsed_ms"],
                entry["sha256"].as_str().unwrap_or("-"),
            ));
        }
        s.push_str(&format!("ok: {ok}\n"));
        s
    };
    Ok(output)
}

fn extract_sha(text: &str) -> String {
    // Lines look like: "seed/types.json up to date: sha256 <hex> (N bytes)"
    text.split_whitespace()
        .enumerate()
        .find_map(|(index, token)| {
            if token == "sha256" {
                text.split_whitespace().nth(index + 1).map(str::to_string)
            } else {
                None
            }
        })
        .unwrap_or_default()
}

/// Install (upsert) the recurring `seed-build` job into `<config_home>/jobs.toml`.
async fn install_seed_job(json: bool) -> Result<String, CodexError> {
    let store = JobStore::new(codex_jobs::config_home());
    let job = create_seed_build_job();
    let name = job.name.clone();
    store.upsert_job(job)?;
    let path = store.jobs_path();
    let output = if json {
        serde_json::json!({
            "job": name,
            "command": "codex seed check",
            "schedule": "@daily",
            "path": path.display().to_string(),
        })
        .to_string()
    } else {
        format!(
            "Installed job '{}' (@daily → codex seed check) at {}\n",
            name,
            path.display()
        )
    };
    Ok(output)
}
