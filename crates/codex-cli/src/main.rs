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
//!
//! T204 (ORD-200): the verb seam. The front holds the light surfaces (REPL/eval/script/session,
//! `config`, `help`, `version`, `home path|size|prune|migrate`, `env`, `secret`, the `daemon` /
//! `service` control clients, the local reads); a verb that needs an engine crate is handed off —
//! `exec codexd <verb> <args…>`, inherited stdio, so the terminal, the exit code and the signals
//! pass through unchanged and the heavy code has one home (`codex-daemon`).

mod config_cmd;
mod contract_cmd;
mod ctx_cmd;
mod daemon_cmd;
mod dev_cmd;
mod elevated_cmd;
mod env_cmd;
mod eval_cmd;
mod fn_cmd;
mod fonts_cmd;
mod help;
mod home_cmd;
mod intent_cmd;
mod pkg_cmd;
mod provider_cmd;
mod repl_cmd;
mod secret_cmd;
mod segment;
mod service_cmd;
mod session_cmd;
mod slot_cmd;
mod theme_cmd;
mod toolchain_cmd;
mod type_cmd;
mod workspace_cmd;

pub(crate) use codex_client::cli;
pub(crate) use codex_client::cli_write as write;
pub(crate) use codex_client::exit::{finish, render_cli_error};
pub(crate) use codex_client::script as run;

use std::process::ExitCode;

use clap::Parser;

use crate::cli::{Cli, Command, FnCommand, HomeCommand};
use codex_client::host_graph::host_graph;

/// The verbs the engine owns (the front hands them off to `codexd`).
const ENGINE_VERBS: [&str; 19] = [
    "net", "models", "index", "switches", "embed", "recall", "job", "jobs", "answers", "cpu",
    "seed", "cron", "mount", "unmount", "dispatch", "mcp", "audit", "agents", "srv",
];

/// Whether argv (`["codex", verb, …]`) is a verb the engine owns: one of [`ENGINE_VERBS`] or the
/// `home attach|status|detach` set (`home path|size|prune|migrate` stay in the front).
fn engine_owned(argv: &[String]) -> bool {
    let Some(verb) = argv.get(1).map(String::as_str) else {
        return false;
    };
    if ENGINE_VERBS.contains(&verb) {
        return true;
    }
    // the engine-side local read: `codex get|tree node.*|jobs.*` (the front mounts no
    // codex-jobs / codex-netnode resolver; T204)
    if (verb == "get" || verb == "tree")
        && let Some(cell) = argv.get(2)
        && (cell.starts_with("node.")
            || cell == "node"
            || cell.starts_with("jobs.")
            || cell == "jobs"
            || cell.starts_with("srv.")
            || cell.starts_with("srv/")
            || cell == "srv")
    {
        return true;
    }
    verb == "home"
        && matches!(
            argv.get(2).map(String::as_str),
            Some("attach" | "status" | "detach")
        )
}

/// Hand the verb off to the engine: `exec codexd <verb> <args…>`, inherited stdio. The exec only
/// returns on failure (no `codexd` next to `codex`, or `$CODEXD` missing) — `E_DAEMON_DOWN` with
/// the build hint, exit 1.
fn hand_off(argv: &[String]) -> ExitCode {
    use std::os::unix::process::CommandExt;
    let exe = daemon_cmd::codexd_path();
    if !exe.is_file() {
        let message = format!(
            "E_DAEMON_DOWN: no `codexd` engine at {} for `codex {}`",
            exe.display(),
            argv.get(1).map(String::as_str).unwrap_or("")
        );
        return finish(Err(codex_proto::CodexError::Coded(
            codex_proto::ErrorPayload::new(codex_proto::ErrorCode::Validation, message).with_hint(
                "build the engine: `cargo build -p codex-daemon` (or set CODEXD)".to_string(),
            ),
        )));
    }
    let error = std::process::Command::new(&exe).args(&argv[1..]).exec();
    let message = format!(
        "E_DAEMON_DOWN: cannot exec `{}` for `codex {}`: {error}",
        exe.display(),
        argv.get(1).map(String::as_str).unwrap_or("")
    );
    finish(Err(codex_proto::CodexError::Coded(
        codex_proto::ErrorPayload::new(codex_proto::ErrorCode::Validation, message),
    )))
}

/// Run a future on a small current-thread runtime. Only the async commands (elevated) use it —
/// building a runtime around the whole dispatch panicked under `codex mcp` (nested runtime).
fn block_on<F: std::future::Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(future)
}

/// Whether `name` is a subcommand or alias clap knows (T174: path-as-command must not shadow
/// a registered command, and an unknown non-file argument keeps clap's own error, exit 2).
fn is_known_command(name: &str) -> bool {
    use clap::CommandFactory;
    Cli::command()
        .get_subcommands()
        .any(|sub| sub.get_name() == name || sub.get_all_aliases().any(|alias| alias == name))
}

/// What the pre-parse resolved: handled here (exit code), or the argv clap parses.
enum Prep {
    Done(ExitCode),
    Cli(Vec<String>),
}

fn usage_line(message: &str) -> codex_proto::CodexError {
    codex_proto::CodexError::Coded(codex_proto::ErrorPayload::new(
        codex_proto::ErrorCode::Validation,
        message.to_string(),
    ))
}

/// The pre-parse (T174/T175): the designed help pages, the domain/surface paths and the T174
/// path-as-command are resolved before clap parses subcommands; everything else goes to clap.
fn prepare(raw: Vec<String>) -> Prep {
    let (color, raw) = help::take_color_flag(raw);
    let on = help::color_enabled(color);
    if raw.is_empty() {
        return Prep::Done(eval_cmd::bare_default());
    }
    let first = raw[0].as_str();
    if first == "help" {
        let outcome: Result<String, codex_proto::CodexError> = match raw.get(1).map(String::as_str)
        {
            None => Ok(help::render_root(on)),
            Some("all") => Ok(help::render_all(on)),
            Some(name) => {
                if let Some(page) = help::render_domain_page(name, on) {
                    Ok(page)
                } else if let Some(surface) = help::surface(name) {
                    help::render_surface_help(surface, on)
                        .ok_or_else(|| usage_line(&format!("no help for `{name}`")))
                } else {
                    Err(usage_line(&format!(
                        "unknown domain `{name}`; try `codex help all`"
                    )))
                }
            }
        };
        return Prep::Done(finish(outcome));
    }
    if raw.len() == 1 && (first == "--help" || first == "-h") {
        print!("{}", help::render_root(on));
        return Prep::Done(ExitCode::SUCCESS);
    }
    if let Some(domain) = help::domain(first) {
        let rest = &raw[1..];
        let page = help::render_domain_page(domain.name, on).unwrap_or_default();
        if rest.is_empty() {
            // a domain with no verb: the domain page on stdout, exit 2 (usage)
            print!("{page}");
            return Prep::Done(ExitCode::from(2));
        }
        if rest[0] == "--help" || rest[0] == "-h" {
            print!("{page}");
            return Prep::Done(ExitCode::SUCCESS);
        }
        let words: Vec<&str> = raw
            .iter()
            .map(String::as_str)
            .take_while(|token| !token.starts_with('-'))
            .collect();
        if let Some((cmd, consumed)) = help::match_prefix(&words) {
            let tail = &raw[consumed..];
            if tail.first().is_some_and(|t| t == "--help" || t == "-h")
                && let Some(text) = help::render_leaf(cmd, on)
            {
                print!("{text}");
                return Prep::Done(ExitCode::SUCCESS);
            }
            let mut argv = vec!["codex".to_string()];
            argv.extend(cmd.old.split(' ').map(str::to_string));
            argv.extend(tail.iter().cloned());
            return Prep::Cli(argv);
        }
        // an unknown verb under a known domain: the domain page on stderr, exit 2
        eprint!("{page}");
        eprintln!(
            "codex: unknown verb `{}` for `{}` (see `codex help {}`)",
            rest[0], domain.name, domain.name
        );
        return Prep::Done(ExitCode::from(2));
    }
    if first == "--interactive" {
        // `codex --interactive [args…]` is the `i` surface (2-R101 §9.3: the workspace front);
        // `-i` is not a flag at all (§10.5)
        let rest = &raw[1..];
        if rest.first().is_some_and(|t| t == "--help" || t == "-h")
            && let Some(surface) = help::surface("i")
            && let Some(text) = help::render_surface_help(surface, on)
        {
            print!("{text}");
            return Prep::Done(ExitCode::SUCCESS);
        }
        let mut argv = vec!["codex".to_string(), "i".to_string()];
        argv.extend(rest.iter().cloned());
        return Prep::Cli(argv);
    }
    if let Some(surface) = help::surface(first) {
        let rest = &raw[1..];
        if rest.first().is_some_and(|t| t == "--help" || t == "-h")
            && let Some(text) = help::render_surface_help(surface, on)
        {
            print!("{text}");
            return Prep::Done(ExitCode::SUCCESS);
        }
        let mut argv = vec!["codex".to_string(), surface.canonical.to_string()];
        // `codex j session find …` — the surface followed by its own canonical name resolves to
        // the same verb (`codex j find …`)
        let start = if rest.len() > 1 && rest[0] == surface.canonical {
            1
        } else {
            0
        };
        argv.extend(rest[start..].iter().cloned());
        return Prep::Cli(argv);
    }
    if !first.starts_with('-')
        && !first.is_empty()
        && !is_known_command(first)
        && (std::path::Path::new(first).is_file() || repl_cmd::resolve_program(first).is_some())
    {
        // `codex <file> [args…]` — the root invocation (T202): `--inspect`, `-- args…`, `--check`,
        // and a bare name found on the `CODEX_PATH` search path
        return Prep::Done(repl_cmd::run_root(&raw));
    }
    if first == "-" || (first.starts_with('-') && first.len() > 1) {
        // the pythonic root invocation (T202): `-e`, `-`, `--check`, `-q`, `--prompt`,
        // `--workspace`, `--no-startup`, `--no-color`, `--inspect`, `--json`, `-V`, `-h`
        return Prep::Done(repl_cmd::run_root(&raw));
    }
    let mut argv = vec!["codex".to_string()];
    argv.extend(raw);
    Prep::Cli(argv)
}

fn main() -> ExitCode {
    let raw: Vec<String> = std::env::args().skip(1).collect();
    let argv = match prepare(raw) {
        Prep::Done(code) => return code,
        Prep::Cli(argv) => argv,
    };
    if engine_owned(&argv) {
        return hand_off(&argv);
    }
    let cli = Cli::parse_from(argv);
    let result = match cli.command {
        Command::Eval {
            expr,
            file,
            args,
            json,
            grant,
            prompt,
            no_startup,
            quiet,
            workspace,
        } => eval_cmd::run_eval(
            expr,
            file,
            args,
            json,
            grant,
            repl_cmd::ReplOptions {
                prompt,
                no_startup,
                quiet,
                json,
                workspace,
            },
        ),
        Command::Script { script, args, json } => eval_cmd::run_script_cmd(&script, &args, json),
        Command::Get { cell, json, pretty } => {
            // the pretty text chain stays on the env renderer; `--json` reads the graph's
            // `@chain` facet (T179)
            if !json && let Some(code) = env_cmd::maybe_get(&cell) {
                return ExitCode::from(u8::try_from(code).unwrap_or(1));
            }
            if let Some(seed_name) = type_cmd::seed_cell_arg(&cell) {
                type_cmd::run_seed_cell(seed_name, &cell, json, pretty)
            } else {
                let graph = host_graph();
                let cell = pkg_cmd::normalize_get_cell(&type_cmd::normalize_get_cell(&cell));
                codex_client::graph::get(&graph, &cell, json, pretty)
            }
        }
        Command::Tree {
            cell,
            depth,
            json,
            pretty,
        } => {
            let graph = host_graph();
            codex_client::graph::tree(&graph, &cell, depth, json, pretty)
        }
        Command::Type { arg, json } => type_cmd::run(&arg, json),
        Command::Pkg { command } => pkg_cmd::run(command),
        Command::Env(args) => {
            return ExitCode::from(u8::try_from(env_cmd::run(&args)).unwrap_or(1));
        }
        Command::Theme { command } => {
            return ExitCode::from(u8::try_from(theme_cmd::run(&command)).unwrap_or(1));
        }
        Command::Fonts { command } => {
            return ExitCode::from(u8::try_from(fonts_cmd::run(&command)).unwrap_or(1));
        }
        Command::Session { command } => {
            return ExitCode::from(u8::try_from(session_cmd::run(&command)).unwrap_or(1));
        }
        Command::I { args } => return finish(workspace_cmd::exec(&args)),
        Command::Cd { loc } => ctx_cmd::run_cd(loc.as_deref()),
        Command::Pushd { loc } => ctx_cmd::run_pushd(&loc),
        Command::Popd => ctx_cmd::run_popd(),
        Command::Import { cell, as_kw, alias } => {
            ctx_cmd::run_import(&cell, as_kw.as_deref(), alias.as_deref())
        }
        Command::Context { json } => ctx_cmd::run_context(json),
        Command::Set {
            addr,
            op,
            value,
            dry_run,
            json,
            break_link,
            allow_outside_state,
        } => write::run_set(
            &addr,
            &op,
            &value,
            dry_run,
            json,
            break_link,
            allow_outside_state,
        ),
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
        Command::Service { command } => service_cmd::run_command(command),
        Command::Daemon { command } => daemon_cmd::run_command(command),
        Command::Config { command } => config_cmd::run_config(command),
        Command::Secret { command } => secret_cmd::run_secret(command),
        Command::Elevated { command } => block_on(elevated_cmd::run_elevated(command)),
        Command::Contract { command } => contract_cmd::run_contract(command),
        Command::Slot { command } => slot_cmd::run_slot(command),
        Command::Plan { sentence, json } => slot_cmd::run_plan(&sentence, json),
        Command::Intent { command } => intent_cmd::run_intent(command),
        Command::Toolchain { command } => toolchain_cmd::run_toolchain(command),
        Command::Provider { command } => provider_cmd::run_provider(command),
        Command::Home { command } => match command {
            HomeCommand::Attach { .. }
            | HomeCommand::Status { .. }
            | HomeCommand::Detach { .. } => unreachable!("handed off to codexd"),
            HomeCommand::Path { json } => home_cmd::run_path(json),
            HomeCommand::Size { json } => home_cmd::run_size(json),
            HomeCommand::Prune {
                deep,
                dry_run,
                json,
            } => home_cmd::run_prune(deep, dry_run, json),
            HomeCommand::Migrate { prune, json } => home_cmd::run_migrate(prune, json),
        },
        Command::Dev { command } => dev_cmd::run_dev(command),
        Command::Container { command } => dev_cmd::run_container(command),
        // the engine verbs are handed off before clap parses (see `engine_owned`)
        Command::Net { .. }
        | Command::Dispatch { .. }
        | Command::Models { .. }
        | Command::Index { .. }
        | Command::Switches { .. }
        | Command::Embed { .. }
        | Command::Recall { .. }
        | Command::Audit { .. }
        | Command::Srv { .. }
        | Command::Jobs { .. }
        | Command::Answers { .. }
        | Command::Cpu { .. }
        | Command::Agents { .. }
        | Command::Mcp { .. }
        | Command::Job { .. }
        | Command::Cron { .. }
        | Command::Seed { .. }
        | Command::Mount { .. }
        | Command::Unmount { .. } => unreachable!("handed off to codexd"),
    };
    finish(result)
}
