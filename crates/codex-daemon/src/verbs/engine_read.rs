//! `codexd get <cell> [--json] [--pretty]` and `codexd tree <cell> [--depth N] [--json] [--pretty]`
//! — the engine-side local read (ORD-200 / T204). The front mounts the light resolvers only
//! (`codex_client::host_graph`); the `jobs` and `node` domains need `codex-jobs` / `codex-netnode`,
//! so a read whose root is one of those is handed off to this verb, which mounts them here.

use std::process::ExitCode;

use codex_client::exit::finish;

/// The roots the engine resolves (the resolvers the front does not mount).
pub const ENGINE_ROOTS: [&str; 3] = ["node", "jobs", "srv"];

/// Whether a cell address (`node.a.caps@type`, `jobs.list`, …) targets an engine-rooted domain.
pub fn engine_rooted(cell: &str) -> bool {
    let root = cell.split(['@', '.', '[', '/']).next().unwrap_or(cell);
    ENGINE_ROOTS.contains(&root)
}

fn engine_graph() -> codex_graph::Graph {
    let mut graph = codex_client::host_graph::host_graph();
    graph.mount(Box::new(codex_jobs::JobResolver::with_actions(
        codex_jobs::JobStore::new(codex_jobs::config_home()),
        codex_jobs::action_root(),
    )));
    graph.mount(Box::new(codex_graph::NodeResolver::new(Box::new(
        codex_netnode::RemoteBackend::from_env(),
    ))));
    graph.mount(Box::new(codex_netnode::srv::SrvResolver::new()));
    graph
}

/// `codexd get <cell> …` / `codexd tree <cell> …` (the args after the verb).
pub fn run(verb: &str, args: &[String]) -> ExitCode {
    let mut cell: Option<String> = None;
    let mut json = false;
    let mut pretty = false;
    let mut depth: u32 = 1;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--json" => json = true,
            "--pretty" => pretty = true,
            "--depth" => {
                index += 1;
                match args.get(index).and_then(|value| value.parse::<u32>().ok()) {
                    Some(value) => depth = value,
                    None => {
                        eprintln!("codexd {verb}: `--depth` needs a number");
                        return ExitCode::from(2);
                    }
                }
            }
            other if other.starts_with('-') => {
                eprintln!("codexd {verb}: unknown flag `{other}`");
                return ExitCode::from(2);
            }
            other => {
                if cell.is_none() {
                    cell = Some(other.to_string());
                } else {
                    eprintln!("codexd {verb}: one cell only");
                    return ExitCode::from(2);
                }
            }
        }
        index += 1;
    }
    let Some(cell) = cell else {
        eprintln!("usage: codexd {verb} <cell> [--json] [--pretty]");
        return ExitCode::from(2);
    };
    let graph = engine_graph();
    if verb == "tree" {
        finish(codex_client::graph::tree(
            &graph, &cell, depth, json, pretty,
        ))
    } else {
        finish(codex_client::graph::get(&graph, &cell, json, pretty))
    }
}
