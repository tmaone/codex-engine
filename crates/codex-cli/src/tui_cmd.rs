//! `codex tui` — the terminal workspace entry (M5.5, ORD-162; §21).
//!
//! Headless modes (used by the acceptance tests and CI): `--triggers` (the rule table),
//! `--keys` (the keymap table), `--theme-lint` (WCAG check of the built-in themes), and
//! `--snapshot WxH` (one frame drawn to a TestBackend and printed). With none of these the
//! workspace runs interactively on the real terminal (crossterm + the idle deadline).

use codex_tui::app::App;
use codex_tui::bars::default_segments;
use codex_tui::micro::{BUILTINS, CARRIED_RULES};
use codex_tui::render_to_text;
use codex_tui::theme::ColorDepth;

/// Run `codex tui`.
pub(crate) fn run(
    triggers: bool,
    keys: bool,
    theme_lint: bool,
    snapshot: Option<String>,
    theme: Option<String>,
    preset: Option<String>,
) -> i32 {
    if triggers {
        for rule in &BUILTINS {
            println!(
                "{} | when: {} | show: {} | dock {} | {} | ttl {:?} | refresh {:.2}s | priority {} | cooldown {}s | suppress: {}",
                rule.id,
                rule.when,
                rule.show,
                rule.dock,
                rule.size,
                rule.ttl,
                rule.refresh_secs,
                rule.priority,
                rule.cooldown_secs,
                rule.suppress_when
            );
        }
        println!("carried rules: {}", CARRIED_RULES.join(", "));
        return 0;
    }
    if keys {
        println!(
            "preset codex: Ctrl+F find · Ctrl+Tab next · Alt+hjkl focus · Alt+Shift+hjkl resize · Alt+z zoom · Ctrl+Space recall · Ctrl+Shift+P palette · Ctrl+Shift+J jobs · Ctrl+Shift+O handover · Ctrl+\\ quote · Ctrl+g lock · Ctrl+Shift+Q quit · Esc close/prompt · ? help"
        );
        println!(
            "preset tmux: Ctrl+b prefix · o next · h/j/k/l focus · H/J/K/L resize · z zoom · f find · q quit"
        );
        println!(
            "preset zellij: Ctrl+g prefix · Ctrl+g g lock · o next · h/j/k/l focus · f find · q quit"
        );
        println!(
            "segments: {}",
            default_segments()
                .iter()
                .map(|s| s.id)
                .collect::<Vec<_>>()
                .join(" ")
        );
        return 0;
    }
    if theme_lint {
        let mut failed = false;
        for name in ["catppuccin-mocha", "gruvbox-dark"] {
            let Some(theme) = codex_tui::Theme::builtin(name) else {
                continue;
            };
            let findings = theme.lint();
            if findings.is_empty() {
                println!("{name}: AA ok");
            } else {
                failed = true;
                for finding in findings {
                    println!("{name}: {finding}");
                }
            }
        }
        return i32::from(failed);
    }
    if let Some(size) = snapshot {
        let (width, height) = parse_size(&size).unwrap_or((100, 30));
        let mut app = build_app(theme.as_deref(), preset.as_deref());
        app.set_value("state", "● idle");
        app.set_value("dir", "/Users/mds/codex-engine");
        app.set_value("clock", "--:--");
        match render_to_text(&mut app, width, height) {
            Ok(lines) => {
                for line in lines {
                    println!("{line}");
                }
                0
            }
            Err(error) => {
                eprintln!("codex tui: {error}");
                1
            }
        }
    } else {
        let app = build_app(theme.as_deref(), preset.as_deref());
        match codex_tui::interactive::run(app) {
            Ok(()) => 0,
            Err(error) => {
                eprintln!("codex tui: {error}");
                1
            }
        }
    }
}

fn parse_size(size: &str) -> Option<(u16, u16)> {
    let (width, height) = size.split_once('x').or_else(|| size.split_once('X'))?;
    Some((width.parse().ok()?, height.parse().ok()?))
}

fn build_app(theme: Option<&str>, preset: Option<&str>) -> App {
    let mut app = App::new();
    if let Some(name) = theme
        && let Some(theme) = codex_tui::Theme::builtin(name)
    {
        app.theme = theme;
    }
    if let Some(name) = preset
        && let Some(preset) = codex_tui::keys::Preset::parse(name)
    {
        app = app.with_preset(preset);
    }
    app.depth = ColorDepth::detect(
        std::env::var("COLORTERM").ok().as_deref(),
        std::env::var("TERM").ok().as_deref(),
        std::env::var("NO_COLOR")
            .map(|value| !value.is_empty())
            .unwrap_or(false),
    );
    app
}
