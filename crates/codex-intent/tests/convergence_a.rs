//! T170 convergence A — the on-demand runner layer of the ensure chain (§15.4) and the intent
//! leases (§28.2: TTL + fencing token; two intents writing the same path serialize).

use std::path::Path;

use codex_intent::{
    Engine, IntentStore, Registry, acquire_plan_lease, build, parse, plan_lease_keys, release_lease,
};
use std::sync::atomic::{AtomicUsize, Ordering};

/// A temp directory that cleans itself up (the crate has no `tempfile` dev-dependency).
struct TempDir {
    path: std::path::PathBuf,
}

impl TempDir {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(1);
        let path = std::env::temp_dir().join(format!(
            "codex-intent-conv-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::create_dir_all(&path).expect("tempdir");
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

fn script(dir: &Path, name: &str) {
    let path = dir.join(name);
    std::fs::write(&path, "#!/bin/sh\nexit 0\n").expect("write script");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    }
}

#[test]
fn the_ensure_chain_is_present_on_demand_package_manager_cannot() {
    // a PATH with `nix` (an on-demand runner) and no jq, no brew
    let bin = TempDir::new();
    script(bin.path(), "nix");
    let registry = Registry::with_path(&bin.path().display().to_string());
    let capability = registry.resolve("format.json");
    assert_eq!(capability.state, codex_intent::CapabilityState::Ensure);
    let chosen = capability.chosen().expect("chosen candidate");
    assert_eq!(chosen.tool, "jq");
    let install = chosen.install.as_ref().expect("install spec");
    assert!(install.is_on_demand());
    assert_eq!(install.manager, "nix run");
    assert_eq!(install.package, "jq");
    assert_eq!(install.argv, vec!["nix", "run", "nixpkgs#jq", "-c"]);
    // the chain, in order, with what is available: present → on-demand → package-manager → cannot
    let links: Vec<&str> = capability
        .chain
        .iter()
        .map(|link| link.link.as_str())
        .collect();
    assert_eq!(
        links,
        vec!["present", "on-demand", "package-manager", "cannot"]
    );
    let available: Vec<bool> = capability.chain.iter().map(|link| link.available).collect();
    assert_eq!(
        available,
        vec![false, true, false, false],
        "{:?}",
        capability.chain
    );
    assert_eq!(capability.chain[1].detail, "nix run (jq)");
    assert!(
        capability
            .why()
            .contains("on-demand `ensure` step through nix run (jq)"),
        "{}",
        capability.why()
    );
}

#[test]
fn the_runner_order_is_nix_run_then_uvx_then_npx_and_the_package_manager_is_the_last_resort() {
    // uvx beats npx; both beat nothing; the package manager alone is used when no runner exists
    let bin = TempDir::new();
    script(bin.path(), "uvx");
    script(bin.path(), "npx");
    script(bin.path(), "brew");
    let registry = Registry::with_path(&bin.path().display().to_string());
    let capability = registry.resolve("format.json");
    let chosen = capability.chosen().expect("chosen");
    assert_eq!(chosen.install.as_ref().expect("install").manager, "uvx");
    assert_eq!(
        chosen.install.as_ref().expect("install").argv,
        vec!["uvx", "jq"]
    );
    // nix run wins when present (it is first in `ON_DEMAND_RUNNERS`)
    let bin2 = TempDir::new();
    script(bin2.path(), "nix");
    script(bin2.path(), "uvx");
    let registry = Registry::with_path(&bin2.path().display().to_string());
    let capability = registry.resolve("format.json");
    assert_eq!(
        capability
            .chosen()
            .expect("chosen")
            .install
            .as_ref()
            .expect("install")
            .manager,
        "nix run"
    );
    assert_eq!(codex_intent::CapabilityState::Ensure, capability.state);
    // a runner-only host without nix: npx
    let bin3 = TempDir::new();
    script(bin3.path(), "npx");
    let registry = Registry::with_path(&bin3.path().display().to_string());
    let capability = registry.resolve("format.json");
    let install = capability
        .chosen()
        .expect("chosen")
        .install
        .clone()
        .expect("install");
    assert_eq!(install.manager, "npx");
    assert_eq!(install.argv, vec!["npx", "--yes", "jq"]);
    // no runner at all: the package manager from the registry (brew), the chain records it
    let empty = TempDir::new();
    script(empty.path(), "brew");
    let registry = Registry::with_path(&empty.path().display().to_string());
    let capability = registry.resolve("format.json");
    let install = capability
        .chosen()
        .expect("chosen")
        .install
        .clone()
        .expect("install");
    assert_eq!(install.manager, "brew");
    assert!(!install.is_on_demand());
    let available: Vec<bool> = capability.chain.iter().map(|link| link.available).collect();
    assert_eq!(
        available,
        vec![false, false, true, false],
        "{:?}",
        capability.chain
    );
    // nothing at all: the chain ends at `cannot`
    let bare = TempDir::new();
    let registry = Registry::with_path(&bare.path().display().to_string());
    let capability = registry.resolve("format.json");
    assert_eq!(capability.state, codex_intent::CapabilityState::Cannot);
    let available: Vec<bool> = capability.chain.iter().map(|link| link.available).collect();
    assert_eq!(
        available,
        vec![false, false, false, true],
        "{:?}",
        capability.chain
    );
}

#[test]
fn the_ensure_step_names_the_on_demand_runner() {
    let home = TempDir::new();
    std::fs::create_dir_all(home.path().join("src")).expect("src");
    std::fs::create_dir_all(home.path().join("dst")).expect("dst");
    std::fs::write(home.path().join("src/a.txt"), "hi\n").expect("file");
    let bin = TempDir::new();
    script(bin.path(), "nix");
    let registry = Registry::with_path(&bin.path().display().to_string());
    let parsed = parse("move ~/src to ~/dst");
    let plan = build("intent-runners", &parsed, home.path(), &registry, 0, 0);
    let ensure: Vec<_> = plan
        .steps
        .iter()
        .filter(|step| step.op == codex_intent::StepOp::Ensure)
        .collect();
    assert_eq!(ensure.len(), 1, "{:?}", plan.steps);
    let step = ensure[0];
    assert_eq!(
        step.tool.as_deref(),
        Some("nix run"),
        "the runner is the tool"
    );
    assert_eq!(step.argv, vec!["nix", "run", "nixpkgs#rsync", "-c"]);
    assert!(
        step.description
            .contains("ensure `rsync` on demand via nix run (rsync)"),
        "{}",
        step.description
    );
    assert!(
        step.compensable,
        "nothing installed — nothing to compensate"
    );
    assert!(step.undo.is_none(), "an on-demand run has no uninstall");
    // the capability entry records the chain in order
    let capability = plan
        .capabilities
        .iter()
        .find(|capability| capability.capability == "move.files")
        .expect("move.files capability");
    let links: Vec<&str> = capability
        .chain
        .iter()
        .map(|link| link.link.as_str())
        .collect();
    assert_eq!(
        links,
        vec!["present", "on-demand", "package-manager", "cannot"]
    );
    assert!(capability.chain[1].available);
    assert!(capability.chain[1].detail.contains("nix run"));
}

#[test]
fn two_intents_writing_the_same_path_serialize_on_the_lease() {
    let home = TempDir::new();
    std::fs::create_dir_all(home.path().join("src")).expect("src");
    std::fs::create_dir_all(home.path().join("dst")).expect("dst");
    std::fs::write(home.path().join("src/a.txt"), "hi\n").expect("file");
    let bin = TempDir::new();
    let registry = Registry::with_path(&bin.path().display().to_string());
    let parsed = parse("move ~/src to ~/dst");
    let plan_a = build("intent-a", &parsed, home.path(), &registry, 0, 0);
    let plan_b = build("intent-b", &parsed, home.path(), &registry, 0, 0);
    let keys = plan_lease_keys(&plan_a);
    assert!(
        keys.iter()
            .any(|key| key.starts_with("write:") && key.ends_with("/dst")),
        "the write set names the destination: {keys:?}"
    );
    assert_eq!(plan_lease_keys(&plan_a), plan_lease_keys(&plan_b));
    // the first intent acquires the lease; the second is blocked by its holder
    let first = acquire_plan_lease(&plan_a, "plan-a", 30).expect("first lease");
    assert!(first.token >= 1);
    assert_eq!(first.holder, "plan-a");
    assert_eq!(first.ttl_secs, 30);
    assert_eq!(first.expires_at, first.acquired_at + 30);
    assert!(
        first
            .keys
            .contains(&format!("write:{}/dst", home.path().display()))
    );
    let block = acquire_plan_lease(&plan_b, "plan-b", 30).expect_err("second intent is blocked");
    assert_eq!(block.holder, "plan-a");
    assert_eq!(block.token, first.token);
    assert_eq!(block.expires_at, first.expires_at);
    assert_eq!(*block.lease, first);
    assert!(
        block.keys.iter().any(|key| key.ends_with("/dst")),
        "{:?}",
        block.keys
    );
    // a different destination does not collide
    let other = parse("move ~/src to ~/elsewhere");
    let plan_c = build("intent-c", &other, home.path(), &registry, 0, 0);
    let lease_c = acquire_plan_lease(&plan_c, "plan-c", 30).expect("other destination");
    assert!(lease_c.token > first.token, "fencing tokens are monotonic");
    release_lease(lease_c.token);
    // releasing the first frees the path: the second acquires with a higher token
    release_lease(first.token);
    let second = acquire_plan_lease(&plan_b, "plan-b", 30).expect("freed after release");
    assert!(second.token > first.token);
    release_lease(second.token);
    // a zero TTL lease expires at once and is pruned by the next acquisition
    let stale = acquire_plan_lease(&plan_a, "plan-stale", 0).expect("ttl 0");
    assert_eq!(stale.expires_at, stale.acquired_at);
    let fresh = acquire_plan_lease(&plan_b, "plan-b", 5).expect("expired lease pruned");
    release_lease(fresh.token);
}

#[test]
fn engine_run_is_blocked_by_the_holder_and_records_blocked_by() {
    let home = TempDir::new();
    std::fs::create_dir_all(home.path().join("src")).expect("src");
    std::fs::create_dir_all(home.path().join("dst")).expect("dst");
    std::fs::write(home.path().join("src/a.txt"), "hi\n").expect("file");
    let store = IntentStore::new(home.path().join("state/intents"));
    let bin = TempDir::new();
    script(bin.path(), "brew");
    let engine = Engine {
        home: home.path().to_path_buf(),
        store,
        registry: Registry::with_path(&bin.path().display().to_string()),
    };
    let record_a = engine
        .plan("move ~/src to ~/dst", "user:test", 0)
        .expect("plan a");
    let record_b = engine
        .plan("move ~/src to ~/dst", "user:test", 0)
        .expect("plan b");
    let plan_a = record_a.plan.clone().expect("plan a");
    assert!(plan_a.questions.is_empty(), "{:?}", plan_a.questions);
    // another holder (the first intent's run) owns the path
    let held = acquire_plan_lease(&plan_a, &plan_a.id, 30).expect("held lease");
    let error = engine
        .run(&record_b.id, &codex_graph::Graph::host())
        .expect_err("blocked run");
    let payload = error.to_payload();
    assert_eq!(payload.code, codex_proto::ErrorCode::Busy);
    assert!(
        payload.message.contains("blocked_by"),
        "{}",
        payload.message
    );
    assert!(payload.message.contains(&plan_a.id), "{}", payload.message);
    let blocked = engine.load(&record_b.id).expect("record b");
    assert_eq!(blocked.blocked_by.as_deref(), Some(plan_a.id.as_str()));
    let lease = blocked
        .lease
        .clone()
        .expect("the refused lease is recorded");
    assert_eq!(lease.holder, plan_a.id);
    assert_eq!(lease.token, held.token);
    release_lease(held.token);
}
