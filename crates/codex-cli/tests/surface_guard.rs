//! ORD-196 (T200) — the surface guard: the front `codex` links no terminal UI (no `ratatui`, no
//! `codex-tui`, no `codex-workspace`); the workspace front links no engine runtime crate; the
//! CLI's read/RPC/display paths come from `codex-client` (no surface re-implements the graph
//! read, and no surface imports the workspace crate).
//!
//! The carried leaks are pinned here so a *new* one fails the guard: `codex-cli` still links
//! the daemon-verb crates until ORD-200 moves the verbs to `codexd` (netnode, models, index,
//! jobs, cron, vfs, mcp), and `codex-workspace` reaches `codex-models` (and `ort`) only through
//! `codex-graph`, which uses nothing but `codex_models::domain` (to be split out in ORD-200).

use std::path::PathBuf;
use std::process::Command;

/// The workspace root (`crates/codex-cli` → the repo root).
fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(std::path::Path::parent)
        .expect("repo root")
        .to_path_buf()
}

/// The normal (non-dev, non-build) dependency lines of a package: `name vX.Y.Z (…)`.
fn tree(package: &str) -> Vec<String> {
    let output = Command::new("cargo")
        .args([
            "tree",
            "--manifest-path",
            root().join("Cargo.toml").to_str().expect("path"),
            "-p",
            package,
            "-e",
            "normal",
            "--prefix",
            "none",
        ])
        .output()
        .expect("run cargo tree");
    assert!(
        output.status.success(),
        "cargo tree -p {package}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(|line| {
            line.split_whitespace()
                .next()
                .unwrap_or_default()
                .to_string()
        })
        .filter(|name| !name.is_empty())
        .collect()
}

#[test]
fn the_codex_front_links_no_terminal_ui() {
    let deps = tree("codex-cli");
    for forbidden in ["ratatui", "crossterm", "codex-tui", "codex-workspace"] {
        assert!(
            !deps.iter().any(|name| name == forbidden),
            "codex-cli links `{forbidden}` — the workspace is its own binary (2-R101 §9.3); \
             deps: {deps:?}"
        );
    }
    // the shared client is there: the read path and the RPC come from codex-client
    assert!(deps.iter().any(|name| name == "codex-client"));
}

#[test]
fn the_workspace_front_links_no_engine_runtime() {
    let deps = tree("codex-workspace");
    for forbidden in [
        "codex-daemon",
        "codex-netnode",
        "codex-index",
        "codex-cron",
        "codex-vfs",
        "codex-mcp",
        "codex-jobs",
        "iroh",
        "libp2p",
        "tantivy",
    ] {
        assert!(
            !deps.iter().any(|name| name == forbidden),
            "codex-workspace links the engine crate `{forbidden}`; deps: {deps:?}"
        );
    }
    assert!(deps.iter().any(|name| name == "codex-client"));
    // carried to ORD-200: codex-graph → codex-models (only `codex_models::domain` is used)
    assert!(
        deps.iter().any(|name| name == "codex-graph"),
        "the workspace reads the local graph"
    );
}

#[test]
fn no_surface_module_imports_the_workspace_crate_or_ratatui() {
    let src = root().join("crates/codex-cli/src");
    let mut offenders = Vec::new();
    let mut entries: Vec<PathBuf> = std::fs::read_dir(&src)
        .expect("codex-cli/src")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "rs"))
        .collect();
    entries.sort();
    for path in entries {
        let text = std::fs::read_to_string(&path).expect("read source");
        for needle in ["ratatui::", "use codex_workspace", "codex_tui::"] {
            if text.contains(needle) {
                offenders.push(format!("{}: {needle}", path.display()));
            }
        }
    }
    assert!(
        offenders.is_empty(),
        "the `codex` front must reach the workspace by exec only: {offenders:?}"
    );
}

#[test]
fn the_cli_manifest_declares_no_workspace_or_ui_dependency() {
    let manifest =
        std::fs::read_to_string(root().join("crates/codex-cli/Cargo.toml")).expect("manifest");
    let deps: Vec<&str> = manifest
        .lines()
        .filter(|line| line.starts_with("codex-") || line.starts_with("ratatui"))
        .collect();
    for line in &deps {
        for forbidden in ["codex-tui", "codex-workspace", "ratatui", "crossterm"] {
            assert!(
                !line.starts_with(forbidden),
                "codex-cli/Cargo.toml declares `{line}`"
            );
        }
    }
}
