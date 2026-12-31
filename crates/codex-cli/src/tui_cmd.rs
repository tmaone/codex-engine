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

/// The `codex tui` options (headless modes and the interactive defaults).
#[derive(Debug, Default)]
pub(crate) struct TuiOptions {
    pub triggers: bool,
    pub keys: bool,
    pub theme_lint: bool,
    pub snapshot: Option<String>,
    pub theme: Option<String>,
    pub preset: Option<String>,
    pub widgets: Option<String>,
    pub ascii: bool,
    pub view: Option<String>,
    pub glyph_tier: Option<String>,
    pub glyphs_test: bool,
    pub planes: Option<std::path::PathBuf>,
    pub cards: Option<std::path::PathBuf>,
}

/// Run `codex tui`.
pub(crate) fn run(options: TuiOptions) -> i32 {
    let TuiOptions {
        triggers,
        keys,
        theme_lint,
        snapshot,
        theme,
        preset,
        widgets,
        ascii,
        view,
        glyph_tier,
        glyphs_test,
        planes,
        cards,
    } = options;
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
        for theme in codex_tui::theme::Themes::all() {
            if theme.is_passthrough() {
                println!("{}: passthrough", theme.name);
                continue;
            }
            let findings = theme.lint();
            if findings.is_empty() {
                println!("{}: AA ok", theme.name);
            } else {
                failed = true;
                for finding in findings {
                    println!("{}: {finding}", theme.name);
                }
            }
        }
        return i32::from(failed);
    }
    if let Some(size) = snapshot {
        let (width, height) = parse_size(&size).unwrap_or((100, 30));
        let mut app = build_app(theme.as_deref(), preset.as_deref());
        if ascii {
            app.theme = app.theme.with_ascii_glyphs();
        }
        app.set_value("dir", "/Users/mds/codex-engine");
        app.set_value("clock", "--:--");
        if let Some(tier) = glyph_tier.as_deref() {
            match codex_tui::glyph_tier::GlyphTier::parse(tier) {
                Some(tier) => app.set_glyph_tier(tier),
                None => {
                    eprintln!("codex tui: unknown glyph tier `{tier}` (nerd, unicode, ascii)");
                    return 2;
                }
            }
        }
        if let Some(fixture) = planes.as_deref() {
            let text = match std::fs::read_to_string(fixture) {
                Ok(text) => text,
                Err(error) => {
                    eprintln!("codex tui: {}: {error}", fixture.display());
                    return 1;
                }
            };
            let set: codex_graph::planes::PlaneSet = match serde_json::from_str(&text) {
                Ok(set) => set,
                Err(error) => {
                    eprintln!("codex tui: {}: {error}", fixture.display());
                    return 1;
                }
            };
            let mut store = codex_graph::env_card::CardStore::seed();
            if let Some(dir) = cards.as_deref()
                && let Err(error) = store.load_dir(dir)
            {
                eprintln!("codex tui: {error}");
                return 1;
            }
            let root_dir = fixture
                .parent()
                .map(std::path::Path::to_path_buf)
                .unwrap_or_else(|| std::path::PathBuf::from("."));
            let config = root_dir.join("config.toml");
            let mut plan = codex_tui::planview::PlanView::new(set, store, root_dir, config);
            plan.ascii = ascii;
            app.set_plan(plan);
            if view.is_none() {
                app.switch_view(codex_tui::views::ViewId::Planes);
            }
        }
        if let Some(view_name) = view.as_deref() {
            match codex_tui::views::ViewId::parse(view_name) {
                Some(view) => app.switch_view(view),
                None => {
                    eprintln!(
                        "codex tui: unknown view `{view_name}` (work, sessions, jobs, metrics, planes)"
                    );
                    return 2;
                }
            }
        }
        if glyphs_test && let Err(error) = app.run_command(":glyphs test") {
            eprintln!("codex tui: {error}");
            return 1;
        }
        // the state value uses the focus glyph of the tier actually in effect
        let idle = app.glyph_profile().focus();
        app.set_value("state", format!("{idle} idle"));
        if let Some(list) = widgets.as_deref() {
            for name in list
                .split(',')
                .map(str::trim)
                .filter(|name| !name.is_empty())
            {
                match codex_tui::metrics::MetricKind::parse(name) {
                    Some(kind) => {
                        app.metrics.attach(kind);
                    }
                    None => {
                        eprintln!("codex tui: unknown widget `{name}` (cpu, mem, disk)");
                        return 2;
                    }
                }
            }
            // a deterministic scripted sample set for the snapshot (no platform dependence)
            let mut sampler = SnapshotSampler::new();
            for step in 0..4u64 {
                app.metrics.sample(&mut sampler, step * 1000);
            }
        }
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

/// A deterministic sampler for headless snapshots: a fixed rising series so the widget and its
/// sparkline render the same on every run.
struct SnapshotSampler {
    step: usize,
}

impl SnapshotSampler {
    fn new() -> Self {
        Self { step: 0 }
    }
}

impl codex_tui::metrics::Sampler for SnapshotSampler {
    fn sample(&mut self, want: codex_tui::metrics::Want) -> codex_tui::metrics::Sample {
        let value = [10.0f32, 18.0, 26.0, 34.0, 30.0, 22.0, 15.0, 12.0];
        let current = value[self.step % value.len()];
        self.step += 1;
        let mut sample = codex_tui::metrics::Sample::default();
        if want.cpu {
            sample.cpu_total = Some(current);
            sample.cpu_cores = vec![current, 100.0 - current];
        }
        if want.mem {
            sample.mem_used = Some(8 * 1024 * 1024 * 1024);
            sample.mem_total = Some(16 * 1024 * 1024 * 1024);
        }
        if want.disk {
            sample.disk_read = Some(4 * 1024 * 1024);
            sample.disk_written = Some(1024 * 1024);
        }
        sample
    }

    fn name(&self) -> &'static str {
        "snapshot"
    }
}
