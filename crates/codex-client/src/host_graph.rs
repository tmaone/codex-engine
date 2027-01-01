//! The host graph the local read path (`codex get`, `codex tree`) and the script host run on:
//! `Graph::host()` plus the compiled-seed and registered resolvers (`type`, `seed`, `pkg`,
//! `capability`, `net`, `intent`, `toolchain`, `tool`, `dev`, `container`, `provider`, `models`).
//!
//! T204 (ORD-200): the front no longer links the heavy crates — the `jobs` and `node` resolvers
//! (codex-jobs, codex-netnode) are not mounted here; those domains are served by the engine
//! (`codexd`) where the heavy crates live. `models` stays: its resolver reads the light
//! `codex-model-domain` tables.

/// The host graph (`type`, `seed`), mounted alongside the
/// registered domains so `codex get 'type."x.ts"'` and `seed.version` use the existing get path.
pub fn host_graph() -> codex_graph::Graph {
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
    graph
}
