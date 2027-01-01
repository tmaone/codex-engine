//! The engine's one-shot verbs (ORD-200 / T204, 2-R101 §2–§4, §9.2): the verbs that need the
//! heavy crates — `net`, `models`, `index`, `switches`, `embed`, `recall`, `job`, `seed`, `cron`,
//! `mount`, `unmount`, `mcp`, `audit`, `agents`, and the `home attach|status|detach` set.
//!
//! The front `codex` keeps the verb names in its help and `exec`s `codexd <verb> <args…>` with
//! inherited stdio; the engine parses the *same* clap tree (`codex_client::cli::Cli`) and calls
//! the verb. `codexd <verb>` also works on its own — no engine has to be running: the verb opens
//! the socket for state like every other client.

pub(crate) mod answers;
pub(crate) mod audit;
pub(crate) mod cpu;
pub(crate) mod cron;
pub(crate) mod embed;
pub mod engine_read;
pub(crate) mod home;
pub(crate) mod index;
pub(crate) mod job;
pub(crate) mod jobs;
pub(crate) mod mcp;
pub(crate) mod models;
mod models_config;
pub(crate) mod mount;
pub(crate) mod net;
pub(crate) mod recall;
pub(crate) mod srv;

use std::process::ExitCode;

use clap::Parser;
use codex_client::cli::{AgentsCommand, Cli, Command, HomeCommand, IndexCommand, SwitchesCommand};
use codex_client::exit::finish;

/// The top-level verbs the engine owns (the front hands these off).
pub const VERBS: [&str; 20] = [
    "net", "models", "index", "switches", "embed", "recall", "job", "jobs", "answers", "cpu",
    "seed", "cron", "mount", "unmount", "dispatch", "mcp", "audit", "agents", "home", "srv",
];

/// Whether `verb` is an engine verb (`codexd <verb>`).
pub fn is_verb(verb: &str) -> bool {
    VERBS.contains(&verb)
}

/// Run one future on a small current-thread runtime (the async verbs: job, seed, cron).
fn block_on<F: std::future::Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("tokio runtime")
        .block_on(future)
}

/// Dispatch `codexd <verb> <args…>` (the args after the binary name) and return the exit code.
pub fn dispatch(args: &[String]) -> ExitCode {
    let mut argv = vec!["codexd".to_string()];
    argv.extend(args.iter().cloned());
    let cli = match Cli::try_parse_from(argv) {
        Ok(cli) => cli,
        Err(error) => {
            let code = if error.use_stderr() { 2 } else { 0 };
            let _ = error.print();
            return ExitCode::from(code);
        }
    };
    match cli.command {
        Command::Net { command } => finish(net::run_net(command)),
        Command::Dispatch {
            peer,
            script,
            overlay,
            json,
        } => finish(net::run_net(codex_client::cli::NetCommand::Dispatch {
            peer,
            script,
            overlay,
            json,
        })),
        Command::Models { command } => {
            let (result, code) = models::run_models_with_code(command);
            if code == 0 {
                finish(result)
            } else {
                let _ = finish(result);
                ExitCode::from(code)
            }
        }
        Command::Index { command } => finish(match command {
            IndexCommand::Rebuild { json } => index::run_rebuild(json),
            IndexCommand::Status { json } => index::run_status(json),
            IndexCommand::SemanticBuild {
                units,
                json,
                tiny,
                limit,
            } => index::run_semantic_build(&units, json, tiny, limit),
            IndexCommand::SemanticStatus { json, tiny } => index::run_semantic_status(json, tiny),
            IndexCommand::SemanticRollback { json } => index::run_semantic_rollback(json),
        }),
        Command::Switches { command } => finish(match command {
            SwitchesCommand::Derive { limit, json } => index::run_switches_derive(limit, json),
            SwitchesCommand::List { json } => index::run_switches_list(json),
        }),
        Command::Embed { texts, json, tiny } => finish(embed::run(&texts, json, tiny)),
        Command::Srv { command } => finish(srv::run(command)),
        Command::Jobs { command } => finish(jobs::run(command)),
        Command::Answers { command } => finish(answers::run(command)),
        Command::Cpu {
            command,
            target,
            cwd,
            lease,
            json,
            command_line,
        } => finish(cpu::run(command, target, cwd, lease, json, command_line)),
        Command::Recall {
            query,
            json,
            limit,
            route,
            mode,
        } => finish(recall::run(&query, json, limit, route, mode)),
        Command::Job { command } => finish(block_on(job::run_job(command))),
        Command::Seed { command } => finish(block_on(job::run_seed(command))),
        Command::Cron { command } => finish(block_on(cron::run_cron(command))),
        Command::Mount {
            target,
            mountpoint,
            mountpoint_flag,
            share,
            source,
            domain,
            root,
            rw,
            driver,
            ro,
            list,
            plan,
            json,
        } => finish(mount::run_mount(
            target,
            mountpoint_flag.or(mountpoint),
            share,
            ro,
            list,
            plan,
            json,
            source,
            domain,
            root,
            rw,
            driver,
        )),
        Command::Unmount { target, json } => finish(mount::run_unmount(&target, json)),
        Command::Mcp { read_only, agent } => finish(mcp::run(read_only, agent)),
        Command::Audit {
            since,
            path,
            json,
            verify,
        } => finish(audit::run_audit(
            since.as_deref(),
            path.as_deref(),
            json,
            verify,
        )),
        Command::Agents { command } => finish(match command {
            AgentsCommand::Init { id } => audit::run_agents_init(&id),
            AgentsCommand::List { json } => audit::run_agents_list(json),
        }),
        Command::Home { command } => match command {
            HomeCommand::Attach {
                set,
                from,
                path,
                no_mount,
                json,
            } => finish(home::run_attach(&set, &from, &path, no_mount, json)),
            HomeCommand::Status { set, json } => finish(home::run_status(set.as_deref(), json)),
            HomeCommand::Detach { set, json } => finish(home::run_detach(&set, json)),
            HomeCommand::Path { .. }
            | HomeCommand::Size { .. }
            | HomeCommand::Prune { .. }
            | HomeCommand::Migrate { .. } => {
                eprintln!(
                    "codexd: `home path|size|prune|migrate` is a local verb of the `codex` front"
                );
                ExitCode::from(2)
            }
        },
        _ => {
            eprintln!("codexd: not an engine verb (see `codexd help`)");
            ExitCode::from(2)
        }
    }
}
