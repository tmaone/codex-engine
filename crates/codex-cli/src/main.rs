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
mod config_cmd;
mod contract_cmd;
mod cron_cmd;
mod ctx_cmd;
mod daemon_cmd;
mod dev_cmd;
mod elevated_cmd;
mod embed_cmd;
mod env_cmd;
mod eval_cmd;
mod fn_cmd;
mod fonts_cmd;
mod help;
mod home_cmd;
mod index_cmd;
mod intent_cmd;
mod job_cmd;
mod literal;
mod mcp_cmd;
mod models_cmd;
mod mount_cmd;
mod net_cmd;
mod pkg_cmd;
mod provider_cmd;
mod recall_cmd;
mod repl_cmd;
mod run;
mod secret_cmd;
mod segment;
mod service_cmd;
mod session_cmd;
mod slot_cmd;
mod theme_cmd;
mod toolchain_cmd;
mod type_cmd;
mod workspace_cmd;
mod write;

use std::io::Write;
use std::process::ExitCode;

use clap::Parser;

use crate::cli::{AgentsCommand, Cli, Command, FnCommand, IndexCommand, SwitchesCommand};

/// The host graph plus the compiled-seed domains (`type`, `seed`), mounted alongside the
/// registered domains so `codex get 'type."x.ts"'` and `seed.version` use the existing get path.
fn host_graph() -> codex_graph::Graph {
    // T173: `CODEX_STARTUP_TIMING=1` prints where a cold `codex get` spends its time (stderr).
    let timing = std::env::var_os("CODEX_STARTUP_TIMING").is_some();
    macro_rules! timed {
        ($label:expr, $body:expr) => {{
            let started = std::time::Instant::now();
            let value = $body;
            if timing {
                eprintln!(
                    "startup: {:>28} {:>6.1} ms",
                    $label,
                    started.elapsed().as_secs_f64() * 1000.0
                );
            }
            value
        }};
    }
    let mut graph = timed!("Graph::host", codex_graph::Graph::host());
    timed!(
        "TypeResolver",
        graph.mount(Box::new(codex_ground::TypeResolver::new()))
    );
    timed!(
        "SeedResolver",
        graph.mount(Box::new(codex_ground::SeedResolver::new()))
    );
    timed!(
        "PkgResolver",
        graph.mount(Box::new(codex_pkg::PkgResolver::new()))
    );
    timed!(
        "CapabilityResolver",
        graph.mount(Box::new(codex_pkg::CapabilityResolver::new()))
    );
    timed!(
        "JobResolver",
        graph.mount(Box::new(codex_jobs::JobResolver::new(
            codex_jobs::JobStore::new(codex_jobs::config_home()),
        )))
    );
    timed!(
        "NetResolver",
        graph.mount(Box::new(codex_net::NetResolver::new()))
    );
    timed!(
        "IntentResolver",
        graph.mount(Box::new(codex_intent::IntentResolver::new(
            codex_intent::IntentStore::from_env(),
        )))
    );
    timed!(
        "ToolchainResolver",
        graph.mount(Box::new(codex_toolchain::ToolchainResolver::from_env()))
    );
    timed!(
        "ToolResolver",
        graph.mount(Box::new(codex_toolchain::ToolResolver::from_env()))
    );
    timed!(
        "DevResolver",
        graph.mount(Box::new(codex_dev::DevResolver::from_env()))
    );
    timed!(
        "ContainerResolver",
        graph.mount(Box::new(codex_dev::ContainerResolver::from_env()))
    );
    timed!(
        "ProviderResolver",
        graph.mount(Box::new(codex_graph::ProviderResolver::from_env()))
    );
    timed!(
        "ModelsResolver",
        graph.mount(Box::new(codex_graph::ModelsResolver::new()))
    );
    timed!(
        "NodeResolver",
        graph.mount(Box::new(codex_graph::NodeResolver::new(Box::new(
            codex_netnode::RemoteBackend::from_env(),
        ))))
    );
    graph
}

/// Run a future on a small current-thread runtime. Only the async commands (job, cron,
/// elevated, seed) use it — building a runtime around the whole dispatch panicked under
/// `codex mcp` (nested runtime).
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
        Command::Embed { texts, json, tiny } => embed_cmd::run(&texts, json, tiny),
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
            IndexCommand::SemanticBuild {
                units,
                json,
                tiny,
                limit,
            } => index_cmd::run_semantic_build(&units, json, tiny, limit),
            IndexCommand::SemanticStatus { json, tiny } => {
                index_cmd::run_semantic_status(json, tiny)
            }
            IndexCommand::SemanticRollback { json } => index_cmd::run_semantic_rollback(json),
        },
        Command::Switches { command } => match command {
            SwitchesCommand::Derive { limit, json } => index_cmd::run_switches_derive(limit, json),
            SwitchesCommand::List { json } => index_cmd::run_switches_list(json),
        },
        Command::Recall {
            query,
            json,
            limit,
            route,
            mode,
        } => recall_cmd::run(&query, json, limit, route, mode),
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
        Command::Service { command } => service_cmd::run_command(command),
        Command::Daemon { command } => daemon_cmd::run_command(command),
        Command::Config { command } => config_cmd::run_config(command),
        Command::Secret { command } => secret_cmd::run_secret(command),
        Command::Job { command } => block_on(job_cmd::run_job(command)),
        Command::Cron { command } => block_on(cron_cmd::run_cron(command)),
        Command::Elevated { command } => block_on(elevated_cmd::run_elevated(command)),
        Command::Seed { command } => block_on(job_cmd::run_seed(command)),
        Command::Contract { command } => contract_cmd::run_contract(command),
        Command::Slot { command } => slot_cmd::run_slot(command),
        Command::Plan { sentence, json } => slot_cmd::run_plan(&sentence, json),
        Command::Intent { command } => intent_cmd::run_intent(command),
        Command::Toolchain { command } => toolchain_cmd::run_toolchain(command),
        Command::Provider { command } => provider_cmd::run_provider(command),
        Command::Net { command } => net_cmd::run_net(command),
        Command::Home { command } => match command {
            crate::cli::HomeCommand::Attach {
                set,
                from,
                path,
                no_mount,
                json,
            } => home_cmd::run_attach(&set, &from, &path, no_mount, json),
            crate::cli::HomeCommand::Status { set, json } => {
                home_cmd::run_status(set.as_deref(), json)
            }
            crate::cli::HomeCommand::Detach { set, json } => home_cmd::run_detach(&set, json),
            crate::cli::HomeCommand::Path { json } => home_cmd::run_path(json),
            crate::cli::HomeCommand::Size { json } => home_cmd::run_size(json),
            crate::cli::HomeCommand::Prune {
                deep,
                dry_run,
                json,
            } => home_cmd::run_prune(deep, dry_run, json),
            crate::cli::HomeCommand::Migrate { prune, json } => home_cmd::run_migrate(prune, json),
        },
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
        } => mount_cmd::run_mount(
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
        ),
        Command::Unmount { target, json } => mount_cmd::run_unmount(&target, json),
        Command::Dispatch {
            peer,
            script,
            overlay,
            json,
        } => net_cmd::run_net(crate::cli::NetCommand::Dispatch {
            peer,
            script,
            overlay,
            json,
        }),
        Command::Dev { command } => dev_cmd::run_dev(command),
        Command::Container { command } => dev_cmd::run_container(command),
        Command::Models { command } => {
            let (result, code) = models_cmd::run_models_with_code(command);
            if code == 0 {
                result
            } else {
                let _ = finish(result);
                return ExitCode::from(code);
            }
        }
    };
    finish(result)
}

/// Print a command's output on stdout (exit 0) or its rendered error on stderr (exit 1).
pub(crate) fn finish(result: Result<String, codex_proto::CodexError>) -> ExitCode {
    match result {
        Ok(output) => {
            let mut stdout = std::io::stdout().lock();
            if stdout.write_all(output.as_bytes()).is_err() {
                return ExitCode::from(1);
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            let rendered = render_cli_error(&error);
            let mut stderr = std::io::stderr().lock();
            let _ = stderr.write_all(rendered.as_bytes());
            ExitCode::from(1)
        }
    }
}

/// CLI error rendering: script identifiers stay outside the session (Round-14 C87-21), so an
/// unbound identifier that names the session context (`ctx`) or a bound session/user alias
/// reports the spec's `E_UNBOUND_IDENT` wire code at the CLI boundary while `codex-lang`
/// remains unchanged. Plain unbound identifiers keep `E_NOT_FOUND` (the prior run tests).
pub(crate) fn render_cli_error(error: &codex_proto::CodexError) -> String {
    let rendered = codex_client::display::render_error(error);
    let payload = error.to_payload();
    for custom in [
        "E_UPGRADE_CHECK",
        "E_UPGRADE_ROLLED_BACK",
        "E_DAEMON_DOWN",
        "E_PROTOCOL_MISMATCH",
        "E_DAEMON_IO",
        "E_WORKSPACE_DOWN",
    ] {
        if let Some(rest) = payload.message.strip_prefix(&format!("{custom}: ")) {
            let mut out = format!("{custom}: {rest}\n");
            if let Some(hint) = &payload.hint {
                out.push_str(&format!("  hint: {hint}\n"));
            }
            return out;
        }
    }
    let unbound_name = payload
        .message
        .strip_prefix("unbound identifier `")
        .and_then(|rest| rest.strip_suffix('`'));
    let unbound = unbound_name.is_some_and(session_bound_identifier)
        && matches!(
            payload.code,
            codex_proto::ErrorCode::NotFound | codex_proto::ErrorCode::Validation
        );
    if unbound {
        if let Some(rest) = rendered.strip_prefix("E_NOT_FOUND: ") {
            return format!("E_UNBOUND_IDENT: {rest}");
        }
        if let Some(rest) = rendered.strip_prefix("E_VALIDATION: ") {
            return format!("E_UNBOUND_IDENT: {rest}");
        }
    }
    rendered
}

/// Whether an unbound script identifier names the session context or a bound alias — the
/// Round-14 case the CLI reports as `E_UNBOUND_IDENT`.
fn session_bound_identifier(name: &str) -> bool {
    if name == "ctx" || name.starts_with("ctx.") {
        return true;
    }
    let store = codex_graph::SessionStore::discover();
    let Ok(state) = store.load() else {
        return false;
    };
    if state.aliases.contains_key(name) || state.imports.contains_key(name) {
        return true;
    }
    let first = name.split('.').next().unwrap_or(name);
    if first != name && (state.aliases.contains_key(first) || state.imports.contains_key(first)) {
        return true;
    }
    store
        .user_aliases()
        .map(|aliases| aliases.contains_key(name) || aliases.contains_key(first))
        .unwrap_or(false)
}
