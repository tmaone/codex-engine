//! `codex tui` headless modes (M5.5, ORD-162): the rule table, the key table, the theme lint and
//! one rendered frame through the CLI binary.

use std::process::Command;

fn codex() -> Command {
    Command::new(env!("CARGO_BIN_EXE_codex"))
}

#[test]
fn tui_triggers_lists_the_five_builtin_rules_and_the_carried_ones() {
    let output = codex()
        .args(["tui", "--triggers"])
        .output()
        .expect("run codex tui --triggers");
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    for rule in [
        "ports.new_listener",
        "proc.exit",
        "search.progress",
        "git.state",
        "diff.pending",
    ] {
        assert!(text.contains(rule), "missing {rule}:\n{text}");
    }
    assert!(text.contains("suppress: name in ['codex', 'codexd']"));
    assert!(text.contains("carried rules: ports.conflict, mount.io, fs.busy, proc.net, disk.fill, index.lag, watch.changed"));
}

#[test]
fn tui_keys_lists_the_presets_and_segments() {
    let output = codex()
        .args(["tui", "--keys"])
        .output()
        .expect("run codex tui --keys");
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("preset codex:"));
    assert!(text.contains("preset tmux:"));
    assert!(text.contains("preset zellij:"));
    assert!(text.contains("segments: state fg loc dir tree dirsize git"));
}

#[test]
fn tui_theme_lint_passes_for_both_builtins() {
    let output = codex()
        .args(["tui", "--theme-lint"])
        .output()
        .expect("run codex tui --theme-lint");
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("catppuccin-mocha: AA ok"));
    assert!(text.contains("gruvbox-dark: AA ok"));
}

#[test]
fn tui_snapshot_renders_bars_and_panes_headlessly() {
    let output = codex()
        .args([
            "tui",
            "--snapshot",
            "90x24",
            "--theme",
            "gruvbox-dark",
            "--preset",
            "tmux",
        ])
        .output()
        .expect("run codex tui --snapshot");
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 24);
    assert!(text.contains("prompt"), "prompt pane header:\n{text}");
    assert!(text.contains("graph"), "graph pane header:\n{text}");
    assert!(text.contains("● idle"), "bottom bar state:\n{text}");
    assert!(text.contains("─"), "borders drawn");
}

#[test]
fn tui_snapshot_unknown_theme_falls_back_to_default() {
    let output = codex()
        .args(["tui", "--snapshot", "60x20", "--theme", "does-not-exist"])
        .output()
        .expect("run codex tui --snapshot");
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert_eq!(text.lines().count(), 20);
    assert!(text.contains("● idle"));
}
