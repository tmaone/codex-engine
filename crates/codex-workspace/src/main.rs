//! `codex-workspace` — the workspace front's binary (2-R101 §9.3; ORD-196 / T200).
//!
//! It is the terminal workspace (the old `codex tui` surface) as its own binary on PATH beside
//! `codex`: a client of `codex-client` (the local graph reader, the shared themes/fonts/session
//! view model), never of the engine crates. `codex i` and `codex --interactive` exec it; `codex
//! tui` stays a hidden alias for a while.
//!
//! Start (`2-R101 §10.1`): it loads `~/.config/codex/workspace.toml` (its UI config, generated
//! fully defaulted by `--init`) and runs `~/.config/codex/workspace.codex` (the workspace
//! startup program) before the workspace opens. A command-line flag beats the file, the file
//! beats the built-in defaults.
//!
//! Headless modes (used by the acceptance tests and CI): `--triggers` (the rule table), `--keys`
//! (the keymap table), `--theme-lint` (WCAG check of the built-in themes), `--snapshot WxH` (one
//! frame drawn to a TestBackend and printed), `--bench-frames N`, `--harness <script>`,
//! `--show-config` (the effective UI config), `--init` (write the defaulted `workspace.toml`).
//! With none of these the workspace runs interactively on the real terminal (crossterm + the
//! idle deadline).

use std::path::PathBuf;
use std::process::{Command, ExitCode, Stdio};

use codex_workspace::app::App;
use codex_workspace::bars::default_segments;
use codex_workspace::config::{STARTUP_FILE, WorkspaceConfig};
use codex_workspace::glyph_tier::GlyphTier;
use codex_workspace::micro::{BUILTINS, CARRIED_RULES};
use codex_workspace::render_to_text;
use codex_workspace::views::ViewId;
use codex_workspace::{Live, metrics};

/// What the command line asked for (the flags of the old `codex tui`, plus the config surface
/// of ORD-196: `--init`, `--show-config`, `--no-startup`, `--verbose`).
#[derive(Debug, Default)]
struct Options {
    triggers: bool,
    keys: bool,
    theme_lint: bool,
    snapshot: Option<String>,
    theme: Option<String>,
    preset: Option<String>,
    widgets: Option<String>,
    ascii: bool,
    view: Option<String>,
    glyph_tier: Option<String>,
    glyphs_test: bool,
    planes: Option<PathBuf>,
    cards: Option<PathBuf>,
    harness: Option<String>,
    bench_frames: Option<u32>,
    init: bool,
    force: bool,
    show_config: bool,
    no_startup: bool,
    verbose: bool,
}

/// Parse the argv (flags of the form `--flag` and `--key value` / `--key=value`).
fn parse(argv: &[String]) -> Result<Options, String> {
    let mut options = Options::default();
    let mut index = 0;
    while index < argv.len() {
        let arg = argv[index].as_str();
        let (name, inline) = match arg.split_once('=') {
            Some((name, value)) if name.starts_with("--") => (name, Some(value.to_string())),
            _ => (arg, None),
        };
        let value = |options_index: &mut usize| -> Result<String, String> {
            if let Some(inline) = &inline {
                return Ok(inline.clone());
            }
            *options_index += 1;
            argv.get(*options_index)
                .cloned()
                .ok_or_else(|| format!("`{name}` needs a value"))
        };
        match name {
            "--triggers" => options.triggers = true,
            "--keys" => options.keys = true,
            "--theme-lint" => options.theme_lint = true,
            "--ascii" => options.ascii = true,
            "--glyphs-test" => options.glyphs_test = true,
            "--init" => options.init = true,
            "--force" | "-f" => options.force = true,
            "--show-config" | "--config" => options.show_config = true,
            "--no-startup" => options.no_startup = true,
            "--verbose" | "-v" => options.verbose = true,
            "--snapshot" => options.snapshot = Some(value(&mut index)?),
            "--theme" => options.theme = Some(value(&mut index)?),
            "--preset" => options.preset = Some(value(&mut index)?),
            "--widgets" => options.widgets = Some(value(&mut index)?),
            "--view" => options.view = Some(value(&mut index)?),
            "--glyph-tier" => options.glyph_tier = Some(value(&mut index)?),
            "--planes" => options.planes = Some(PathBuf::from(value(&mut index)?)),
            "--cards" => options.cards = Some(PathBuf::from(value(&mut index)?)),
            "--harness" => options.harness = Some(value(&mut index)?),
            "--bench-frames" => {
                let raw = value(&mut index)?;
                let frames = raw
                    .parse::<u32>()
                    .map_err(|_| format!("`--bench-frames` needs a number, got `{raw}`"))?;
                options.bench_frames = Some(frames);
            }
            "--help" | "-h" => {
                print!("{}", help_text());
                return Err(String::new());
            }
            "--version" | "-V" => {
                println!("codex-workspace {}", env!("CARGO_PKG_VERSION"));
                return Err(String::new());
            }
            other => return Err(format!("unknown option `{other}` (see --help)")),
        }
        index += 1;
    }
    Ok(options)
}

fn help_text() -> String {
    let mut out = String::new();
    out.push_str(
        "codex-workspace — the workspace front: panes, bars, graphs, find, themes\n\n\
         USAGE\n  \
         codex-workspace [options]\n  \
         codex i [options]            (the same binary, from the `codex` front)\n\n\
         OPTIONS\n  \
         --init [--force]     write the fully-defaulted workspace.toml\n  \
         --show-config        print the effective UI config and exit\n  \
         --no-startup         skip the workspace.codex startup program\n  \
         --verbose            name the config file and startup program used\n  \
         --snapshot WxH       draw one frame headlessly and print it\n  \
         --harness <script>   run the live workspace on a script (keys:<text>; tick:<ms>; cmd:<line>; quit)\n  \
         --triggers           print the micro-pane rule table\n  \
         --keys               print the keymap and segment tables\n  \
         --theme-lint         check the built-in themes against the WCAG lint\n  \
         --bench-frames N     measure the frame budget (avg/p95/max ms)\n  \
         --theme <name>       theme override (catppuccin-mocha, gruvbox-dark, terminal, mono, …)\n  \
         --preset <name>      keymap preset: codex, tmux, zellij\n  \
         --glyph-tier <t>     nerd, unicode, ascii\n  \
         --ascii              the ASCII glyph/border profile\n  \
         --view <name>        work, sessions, jobs, metrics, planes\n  \
         --widgets <list>     comma-separated metric widgets: cpu, mem, disk\n  \
         --glyphs-test        run `:glyphs test` before the snapshot\n  \
         --planes <fixture>   a plane set fixture (JSON) for the planes view\n  \
         --cards <dir>        discovery cards directory for the planes view\n  \
         --help, --version\n\n\
         FILES\n  \
         ~/.config/codex/workspace.toml   the workspace UI config (`--init` writes it)\n  \
         ~/.config/codex/workspace.codex  the startup program run when the workspace opens\n\n\
         ENV\n  \
         CODEX_CONFIG_HOME    the config root (default ~/.config/codex)\n  \
         CODEX                the `codex` binary the startup program runs through\n  \
         NO_COLOR, COLORTERM, TERM   the colour depth when `theme.depth = \"auto\"`\n",
    );
    out
}

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let options = match parse(&argv) {
        Ok(options) => options,
        Err(message) => {
            if message.is_empty() {
                return ExitCode::SUCCESS;
            }
            eprintln!("codex-workspace: {message}");
            return ExitCode::from(2);
        }
    };
    if options.init {
        let Some(path) = WorkspaceConfig::default_path() else {
            eprintln!("codex-workspace: cannot locate the config root (HOME is unset)");
            return ExitCode::from(1);
        };
        match WorkspaceConfig::write_default(&path, options.force) {
            Ok(written) => {
                println!("{written}");
                return ExitCode::SUCCESS;
            }
            Err(error) => {
                eprintln!("codex-workspace: {error}");
                return ExitCode::from(1);
            }
        }
    }
    let config = match WorkspaceConfig::load_default() {
        Ok(config) => config,
        Err(error) => {
            eprintln!("codex-workspace: {error}");
            return ExitCode::from(1);
        }
    };
    if options.show_config {
        print!("{}", effective_config(&config));
        return ExitCode::SUCCESS;
    }
    let code = run(options, &config);
    ExitCode::from(u8::try_from(code).unwrap_or(1))
}

/// The effective config as `table.key = value` lines — what the binary would apply.
fn effective_config(config: &WorkspaceConfig) -> String {
    let quote = |value: &str| format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""));
    let list = |items: &[String]| {
        format!(
            "[{}]",
            items
                .iter()
                .map(|item| quote(item))
                .collect::<Vec<_>>()
                .join(", ")
        )
    };
    let mut out = String::new();
    out.push_str(&format!("layout.split = {}\n", quote(&config.layout_split)));
    out.push_str(&format!("panes.graph = {}\n", config.panes_graph));
    out.push_str(&format!("panes.prompt = {}\n", config.panes_prompt));
    out.push_str(&format!("bars.top = {}\n", config.bars_top));
    out.push_str(&format!(
        "bars.segments = {}\n",
        list(&config.bars_segments)
    ));
    out.push_str(&format!("widgets.dock = {}\n", list(&config.widgets_dock)));
    out.push_str(&format!("views.start = {}\n", quote(&config.views_start)));
    out.push_str(&format!("theme.name = {}\n", quote(&config.theme_name)));
    out.push_str(&format!("theme.glyphs = {}\n", quote(&config.theme_glyphs)));
    out.push_str(&format!("theme.depth = {}\n", quote(&config.theme_depth)));
    out.push_str(&format!("theme.motion = {}\n", quote(&config.theme_motion)));
    out.push_str(&format!(
        "keymaps.preset = {}\n",
        quote(&config.keymaps_preset)
    ));
    out.push_str(&format!("prompt.ghost = {}\n", config.prompt_ghost));
    out
}

/// Run a build helper of the crate (the old `codex tui` headless modes) over the configured app.
fn run(options: Options, config: &WorkspaceConfig) -> i32 {
    let Options {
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
        harness,
        bench_frames,
        init: _,
        force: _,
        show_config: _,
        no_startup,
        verbose,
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
        for theme in codex_workspace::theme::Themes::all() {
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
    if let Some(frames) = bench_frames {
        return run_frame_bench(
            frames,
            snapshot.as_deref(),
            theme.as_deref(),
            preset.as_deref(),
        );
    }
    if let Some(script) = harness {
        return run_harness_mode(
            &script,
            snapshot.as_deref(),
            theme.as_deref(),
            preset.as_deref(),
            ascii,
            view.as_deref(),
            config,
            no_startup,
            verbose,
        );
    }
    if let Some(size) = snapshot {
        let (width, height) = parse_size(&size).unwrap_or((100, 30));
        let mut app = match build_app(config, theme.as_deref(), preset.as_deref(), verbose) {
            Ok(app) => app,
            Err(error) => {
                eprintln!("codex-workspace: {error}");
                return 1;
            }
        };
        if ascii {
            app.theme = app.theme.with_ascii_glyphs();
        }
        app.set_value("dir", "/Users/mds/codex-engine");
        app.set_value("clock", "--:--");
        if let Some(tier) = glyph_tier.as_deref() {
            match GlyphTier::parse(tier) {
                Some(tier) => app.set_glyph_tier(tier),
                None => {
                    eprintln!(
                        "codex-workspace: unknown glyph tier `{tier}` (nerd, unicode, ascii)"
                    );
                    return 2;
                }
            }
        }
        if let Some(fixture) = planes.as_deref() {
            let text = match std::fs::read_to_string(fixture) {
                Ok(text) => text,
                Err(error) => {
                    eprintln!("codex-workspace: {}: {error}", fixture.display());
                    return 1;
                }
            };
            let set: codex_graph::planes::PlaneSet = match serde_json::from_str(&text) {
                Ok(set) => set,
                Err(error) => {
                    eprintln!("codex-workspace: {}: {error}", fixture.display());
                    return 1;
                }
            };
            let mut store = codex_graph::env_card::CardStore::seed();
            if let Some(dir) = cards.as_deref()
                && let Err(error) = store.load_dir(dir)
            {
                eprintln!("codex-workspace: {error}");
                return 1;
            }
            let root_dir = fixture
                .parent()
                .map(std::path::Path::to_path_buf)
                .unwrap_or_else(|| PathBuf::from("."));
            let config_file = root_dir.join("config.toml");
            let mut plan =
                codex_workspace::planview::PlanView::new(set, store, root_dir, config_file);
            plan.ascii = ascii;
            app.set_plan(plan);
            if view.is_none() {
                app.switch_view(ViewId::Planes);
            }
        }
        if let Some(view_name) = view.as_deref() {
            match ViewId::parse(view_name) {
                Some(view) => app.switch_view(view),
                None => {
                    eprintln!(
                        "codex-workspace: unknown view `{view_name}` (work, sessions, jobs, metrics, planes)"
                    );
                    return 2;
                }
            }
        }
        if glyphs_test && let Err(error) = app.run_command(":glyphs test") {
            eprintln!("codex-workspace: {error}");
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
                match metrics::MetricKind::parse(name) {
                    Some(kind) => {
                        app.metrics.attach(kind);
                    }
                    None => {
                        eprintln!("codex-workspace: unknown widget `{name}` (cpu, mem, disk)");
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
                eprintln!("codex-workspace: {error}");
                1
            }
        }
    } else {
        // the live workspace: the config, then the startup program, then the bars, the graph
        // pane, the views and the journal
        let mut app = match build_app(config, theme.as_deref(), preset.as_deref(), verbose) {
            Ok(app) => app,
            Err(error) => {
                eprintln!("codex-workspace: {error}");
                return 1;
            }
        };
        if let Err(code) = run_startup(no_startup, verbose) {
            return code;
        }
        if let Some(view_name) = view.as_deref() {
            match ViewId::parse(view_name) {
                Some(view) => app.switch_view(view),
                None => {
                    eprintln!(
                        "codex-workspace: unknown view `{view_name}` (work, sessions, jobs, metrics, planes)"
                    );
                    return 2;
                }
            }
        }
        let live = live_bindings();
        match codex_workspace::interactive::run_live(app, live) {
            Ok(()) => 0,
            Err(error) => {
                eprintln!("codex-workspace: {error}");
                1
            }
        }
    }
}

/// The live bindings for the workspace: the cwd, the session root and the local graph reader.
fn live_bindings() -> Live {
    let cwd = std::env::current_dir()
        .map(|path| path.display().to_string())
        .unwrap_or_else(|_| "/".to_string());
    Live::start(cwd, Some(session_root()), Some(codex_client::graph::host()))
}

/// The session root: `CODEX_SESSION_DIR`, `$CODEX_STATE_DIR/sessions`,
/// `~/.local/state/codex/sessions` (§22.3).
fn session_root() -> PathBuf {
    if let Ok(dir) = std::env::var("CODEX_SESSION_DIR")
        && !dir.is_empty()
    {
        return PathBuf::from(dir);
    }
    if let Ok(state) = std::env::var("CODEX_STATE_DIR")
        && !state.is_empty()
    {
        return PathBuf::from(state).join("sessions");
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(home).join(".local/state/codex/sessions")
}

/// Run the workspace startup program `~/.config/codex/workspace.codex` (2-R101 §10.1): the
/// codex-language program customising the workspace when it opens. It runs through the `codex`
/// language front (one evaluator, not a second copy in the UI crate): `$CODEX` overrides the
/// binary, the default is the sibling `codex` beside this binary. A missing program is silent
/// (`--no-startup` skips it; `--verbose` names the one used); a failing program reports its
/// exit code and stops the start with that code.
fn run_startup(no_startup: bool, verbose: bool) -> Result<(), i32> {
    if no_startup {
        if verbose {
            eprintln!("codex-workspace: startup program skipped (--no-startup)");
        }
        return Ok(());
    }
    let Some(root) = WorkspaceConfig::config_root() else {
        return Ok(());
    };
    let path = root.join(STARTUP_FILE);
    if !path.is_file() {
        if verbose {
            eprintln!("codex-workspace: no startup program at {}", path.display());
        }
        return Ok(());
    }
    let codex = codex_binary();
    if verbose {
        eprintln!(
            "codex-workspace: startup program {} (via {})",
            path.display(),
            codex.display()
        );
    }
    if !codex.is_file() {
        eprintln!(
            "codex-workspace: the startup program {} needs the `codex` front at {} (set CODEX, or pass --no-startup)",
            path.display(),
            codex.display()
        );
        return Err(2);
    }
    match Command::new(&codex)
        .arg(&path)
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .status()
    {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => {
            let code = status.code().unwrap_or(1);
            eprintln!(
                "codex-workspace: the startup program {} failed (exit {code}); fix it or pass --no-startup",
                path.display()
            );
            Err(code)
        }
        Err(error) => {
            eprintln!(
                "codex-workspace: cannot run the startup program {}: {error}",
                path.display()
            );
            Err(1)
        }
    }
}

/// Where the `codex` language front lives: `$CODEX` overrides; the default is the sibling
/// `codex` beside this binary; else `codex` on `PATH`.
fn codex_binary() -> PathBuf {
    if let Some(explicit) = std::env::var_os("CODEX")
        && !explicit.is_empty()
    {
        return PathBuf::from(explicit);
    }
    match std::env::current_exe() {
        Ok(exe) => {
            let sibling = exe.with_file_name("codex");
            if sibling.is_file() {
                sibling
            } else {
                PathBuf::from("codex")
            }
        }
        Err(_) => PathBuf::from("codex"),
    }
}

/// `codex-workspace --harness <script> [--snapshot WxH]`: the documented headless harness — the live
/// workspace state machine driven by a script (`keys:<text>; tick:<ms>; cmd:<line>; quit`),
/// journaling into the session root, printing the final frame.
#[allow(clippy::too_many_arguments)]
fn run_harness_mode(
    script: &str,
    size: Option<&str>,
    theme: Option<&str>,
    preset: Option<&str>,
    ascii: bool,
    view: Option<&str>,
    config: &WorkspaceConfig,
    no_startup: bool,
    verbose: bool,
) -> i32 {
    let (width, height) = size.and_then(parse_size).unwrap_or((90, 24));
    let mut app = match build_app(config, theme, preset, verbose) {
        Ok(app) => app,
        Err(error) => {
            eprintln!("codex-workspace: {error}");
            return 1;
        }
    };
    if let Err(code) = run_startup(no_startup, verbose) {
        return code;
    }
    if ascii {
        app.theme = app.theme.with_ascii_glyphs();
    }
    if let Some(view_name) = view {
        match ViewId::parse(view_name) {
            Some(view) => app.switch_view(view),
            None => {
                eprintln!(
                    "codex-workspace: unknown view `{view_name}` (work, sessions, jobs, metrics, planes)"
                );
                return 2;
            }
        }
    }
    let mut live = live_bindings();
    live.wire(&mut app);
    let _ = codex_workspace::live::run_harness(&mut app, &mut live, script);
    match codex_workspace::live::harness_screen(&mut app, width, height) {
        Ok(lines) => {
            for line in lines {
                println!("{line}");
            }
            live.close("ok");
            0
        }
        Err(error) => {
            live.close("error");
            eprintln!("codex-workspace: {error}");
            1
        }
    }
}

fn parse_size(size: &str) -> Option<(u16, u16)> {
    let (width, height) = size.split_once('x').or_else(|| size.split_once('X'))?;
    Some((width.parse().ok()?, height.parse().ok()?))
}

/// The app from the config (the file's values or the defaults), with the command-line flags
/// overriding it.
fn build_app(
    config: &WorkspaceConfig,
    theme: Option<&str>,
    preset: Option<&str>,
    verbose: bool,
) -> Result<App, String> {
    let mut app = App::new();
    config.apply(&mut app)?;
    if verbose && let Some(path) = WorkspaceConfig::default_path() {
        let state = if path.is_file() { "read" } else { "absent" };
        eprintln!(
            "codex-workspace: workspace.toml {state} ({})",
            path.display()
        );
    }
    if let Some(name) = theme
        && let Some(theme) = codex_workspace::Theme::builtin(name)
    {
        app.theme = theme;
    }
    if let Some(name) = preset
        && let Some(preset) = codex_workspace::keys::Preset::parse(name)
    {
        app = app.with_preset(preset);
    }
    Ok(app)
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

impl metrics::Sampler for SnapshotSampler {
    fn sample(&mut self, want: metrics::Want) -> metrics::Sample {
        let value = [10.0f32, 18.0, 26.0, 34.0, 30.0, 22.0, 15.0, 12.0];
        let current = value[self.step % value.len()];
        self.step += 1;
        let mut sample = metrics::Sample::default();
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

/// `codex-workspace --bench-frames N [--snapshot WxH]`: measure the frame budget of the wired
/// workspace — render N frames and report avg/p95/max milliseconds (the §21 NFR frame budget).
fn run_frame_bench(
    frames: u32,
    size: Option<&str>,
    theme: Option<&str>,
    preset: Option<&str>,
) -> i32 {
    let (width, height) = size.and_then(parse_size).unwrap_or((120, 40));
    let mut app = App::new();
    let _ = codex_workspace::config::WorkspaceConfig::load_default()
        .and_then(|config| config.apply(&mut app));
    if let Some(name) = theme
        && let Some(theme) = codex_workspace::Theme::builtin(name)
    {
        app.theme = theme;
    }
    if let Some(name) = preset
        && let Some(preset) = codex_workspace::keys::Preset::parse(name)
    {
        app = app.with_preset(preset);
    }
    let mut live = Live::start(
        std::env::current_dir()
            .map(|path| path.display().to_string())
            .unwrap_or_else(|_| "/".to_string()),
        None,
        Some(codex_client::graph::host()),
    );
    live.wire(&mut app);
    let frames = frames.max(1);
    let mut timings = Vec::with_capacity(frames as usize);
    for _ in 0..frames {
        let start = std::time::Instant::now();
        match render_to_text(&mut app, width, height) {
            Ok(_) => timings.push(start.elapsed().as_secs_f64() * 1000.0),
            Err(error) => {
                eprintln!("codex-workspace: {error}");
                return 1;
            }
        }
    }
    timings.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let avg = timings.iter().sum::<f64>() / timings.len() as f64;
    let p95 = timings[(timings.len() * 95 / 100).min(timings.len() - 1)];
    let max = timings[timings.len() - 1];
    println!(
        "frame budget: {frames} frames at {width}x{height} — avg {avg:.2} ms, p95 {p95:.2} ms, max {max:.2} ms (budget 16.7 ms)"
    );
    live.close("ok");
    0
}
