//! `codex` — the single multicall binary (§29.1). M0 verbs: `get` and `tree` (M0-DoR D4, ORD-004).
//!
//! Wires the CLI over `codex-graph` (`Graph::host()`: `env`, `fs`, `bin` provided, the rest
//! absent) and `codex-proto` (cell paths, facet requests, the §17.3 error codes).
//!
//! ## Output choices (M0-DoR D4, §5; recorded in the ORD-004 `## RESULT`)
//!
//! - `codex get <cell>[@{facet},{facet}…] [--json [--pretty]]`: default facet `@value`.
//!   `--json` is one object with sorted keys `cell · epoch · facets · kind · type · value`;
//!   `facets` carries the requested facets only, values in the proto JSON form (`{"$path": …}`
//!   for a path), a `null` facet as `null` plus the R10 reason under `facets.desc` when `desc`
//!   was not itself requested. `kind` is `null` for an absent domain (R1). Text mode prints the
//!   value (a list one item per line).
//! - `codex tree <cell> [--depth N] [--json [--pretty]]`: depth default 1 (0 = the cell only);
//!   children sorted by cell path; `size`/`mtime` from the cell's stat facets when present;
//!   at most 256 children per listing and `truncated: true` when more exist.
//! - Errors (`E_PARSE`, `E_NOT_FOUND`, `E_NO_FACET`, `E_UNKNOWN_DOMAIN`, …) are one line
//!   `CODE: message` on stderr, optional `  at line:col`, `  hint: …`, `  candidates: …` lines,
//!   exit 1. clap's own usage errors keep clap's exit code 2; `--help` / `--version` exit 0.

mod addr;
mod audit_cmd;
mod cli;
mod fn_cmd;
mod get;
mod index_cmd;
mod literal;
mod mcp_cmd;
mod recall_cmd;
mod render;
mod run;
mod tree;
mod write;

use std::io::Write;
use std::process::ExitCode;

use clap::Parser;

use crate::cli::{AgentsCommand, Cli, Command, FnCommand, IndexCommand};
fn main() -> ExitCode {
    let cli = Cli::parse();
    let result = match cli.command {
        Command::Get { cell, json, pretty } => {
            let graph = codex_graph::Graph::host();
            get::run(&graph, &cell, json, pretty)
        }
        Command::Tree {
            cell,
            depth,
            json,
            pretty,
        } => {
            let graph = codex_graph::Graph::host();
            tree::run(&graph, &cell, depth, json, pretty)
        }
        Command::Set {
            addr,
            op,
            value,
            dry_run,
            json,
            break_link,
        } => write::run_set(&addr, &op, &value, dry_run, json, break_link),
        Command::Rollback {
            addr,
            file,
            steps,
            dry_run,
            json,
        } => write::run_rollback(addr.as_deref(), file.as_deref(), steps, dry_run, json),
        Command::Run {
            script,
            args,
            json,
            dry_run,
        } => run::run_script(&script, &args, json, dry_run),
        Command::Fn { command } => match command {
            FnCommand::List { json } => fn_cmd::run_list(json),
        },
        Command::Index { command } => match command {
            IndexCommand::Rebuild { json } => index_cmd::run_rebuild(json),
            IndexCommand::Status { json } => index_cmd::run_status(json),
        },
        Command::Recall {
            query,
            json,
            limit,
            route,
        } => recall_cmd::run(&query, json, limit, route),
        Command::Audit {
            since,
            path,
            json,
            verify,
        } => audit_cmd::run_audit(since.as_deref(), path.as_deref(), json, verify),
        Command::Agents { command } => match command {
            AgentsCommand::Init { id } => audit_cmd::run_agents_init(&id),
            AgentsCommand::List { json } => audit_cmd::run_agents_list(json),
        },
        Command::Mcp { read_only, agent } => mcp_cmd::run(read_only, agent),
    };
    match result {
        Ok(output) => {
            let mut stdout = std::io::stdout().lock();
            if stdout.write_all(output.as_bytes()).is_err() {
                return ExitCode::from(1);
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            let mut stderr = std::io::stderr().lock();
            let _ = stderr.write_all(render::render_error(&error).as_bytes());
            ExitCode::from(1)
        }
    }
}
