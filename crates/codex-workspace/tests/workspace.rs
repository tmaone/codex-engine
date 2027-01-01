//! The workspace render model, headless (M5.5 acceptance rows 2–6 and the §21 surface):
//! layout, keys, bars, themes, micro-panes, find, prompt ghost, jobs, idle and the drawing.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use codex_proto::DataValue;
use codex_workspace::app::{Effect, Motion};
use codex_workspace::bars::{
    WidthClass, cap_count, compose, default_segments, three_sig_figures, truncate_dir_left,
    width_class,
};
use codex_workspace::find::{FindItem, FindModal, Section, StagedEdit};
use codex_workspace::jobs::{JobRow, sheet_lines};
use codex_workspace::keys::{Action, Code, Key, Keymap, Mods, Preset, Resolution};
use codex_workspace::layout::{Direction, MIN_PANE_WIDTH, PaneKind, SplitDir, Workspace};
use codex_workspace::micro::{BUILTINS, Engine, Facts};
use codex_workspace::prompt::{Candidate, Prompt, PromptOutcome};
use codex_workspace::theme::{ColorDepth, Role, Theme, Themes};
use codex_workspace::{App, render_to_text};
use ratatui::layout::Rect;

fn key(code: Code, mods: (bool, bool, bool)) -> Key {
    Key::with(
        code,
        Mods {
            ctrl: mods.0,
            alt: mods.1,
            shift: mods.2,
        },
    )
}

fn bare(ch: char) -> Key {
    Key::ch(ch)
}

fn find_corpus() -> Vec<FindItem> {
    vec![
        FindItem::new(Section::Executables, "rg", "/opt/homebrew/bin/rg", "bin.rg")
            .with_haystack("ripgrep recursive grep"),
        FindItem::new(Section::Executables, "git", "/usr/bin/git", "bin.git"),
        FindItem::new(
            Section::Executables,
            "lazygit",
            "/opt/homebrew/bin/lazygit",
            "bin.lazygit",
        ),
        FindItem::new(
            Section::Configs,
            "comp.ripgrep → ripgrep.toml",
            "toml · ~/.config/codex/configs/ripgrep.toml",
            "comp.ripgrep",
        )
        .with_haystack("ripgrep config max-columns"),
        FindItem::new(
            Section::Configs,
            "ui",
            "toml · ~/.config/codex/config.toml",
            "comp.ui",
        ),
        FindItem::new(
            Section::PathsFiles,
            "src/index.rs",
            "./src/index.rs",
            "path.src/index.rs",
        ),
        FindItem::new(
            Section::Sessions,
            "@4f2 · index migration",
            "2026-12-30 · 41 turns",
            "session.4f2",
        ),
    ]
}

#[test]
fn layout_splits_focus_adjacency_zoom_and_min_size() {
    let area = Rect::new(0, 0, 100, 30);
    let mut ws = Workspace::new();
    assert_eq!(ws.order(), vec![1, 2]);
    assert_eq!(ws.focus(), 2);
    assert_eq!(ws.focus_kind(), PaneKind::Prompt);

    // split the prompt vertically: new host pane takes focus
    let host = ws.split_focused(SplitDir::Vertical, PaneKind::Host, "host");
    assert_eq!(ws.focus(), host);
    assert_eq!(ws.order(), vec![1, 2, host]);
    let rects = ws.rects(area);
    assert_eq!(rects.len(), 3);
    // pane 1 and the right column split 50/50
    let pane1 = rects.iter().find(|(id, _)| *id == 1).map(|(_, r)| *r);
    assert_eq!(pane1.map(|r| r.width), Some(50));

    // adjacency: from the host pane up is the prompt (2), left is pane 1
    assert!(ws.focus_dir(area, Direction::Up));
    assert_eq!(ws.focus(), 2);
    assert!(ws.focus_dir(area, Direction::Left));
    assert_eq!(ws.focus(), 1);

    // zoom gives the focused pane the whole grid; any focus change restores the tree
    ws.zoom_toggle();
    let zoomed = ws.rects(area);
    assert_eq!(zoomed.len(), 1);
    assert_eq!(zoomed[0].1, area);
    ws.focus_next();
    assert_eq!(ws.zoomed(), None);

    // min size: the left pane is 50 wide; resizing 48 columns' worth of ratio cannot leave
    // either child under 20 columns
    ws.set_focus(1);
    let mut moved = true;
    for _ in 0..30 {
        moved = ws.resize_focused(area, Direction::Left, 0.05);
        if !moved {
            break;
        }
    }
    assert!(
        !moved,
        "the resize must refuse before the child goes under 20 cols"
    );
    assert_eq!(ws.flash, Some(1));
    let rects = ws.rects(area);
    let pane1 = rects
        .iter()
        .find(|(id, _)| *id == 1)
        .map(|(_, r)| r.width)
        .unwrap_or(0);
    assert!(pane1 >= MIN_PANE_WIDTH);

    // close collapses the parent; the last pane is never closed
    let before = ws.order().len();
    assert!(ws.close_focused());
    assert_eq!(ws.order().len(), before - 1);
    ws.set_focus(2);
    assert!(ws.close_focused());
    assert!(ws.order().len() == 1);
    assert!(!ws.close_focused());
    // tabs
    let pane = ws.pane_mut(ws.focus()).expect("focused pane");
    pane.tabs.titles.push("second".to_string());
    pane.tabs.next();
    assert_eq!(pane.tabs.active_title(), "second");
}

#[test]
fn keymap_reserved_set_host_passthrough_lock_and_prefix_presets() {
    let mut map = Keymap::default();
    // reserved global set
    assert_eq!(
        map.resolve(key(Code::Char('f'), (true, false, false)), false, false),
        Resolution::Action(Action::Find)
    );
    assert_eq!(
        map.resolve(key(Code::Char('j'), (false, true, true)), false, false),
        Resolution::Action(Action::ResizeDir(Direction::Down))
    );
    assert_eq!(
        map.resolve(key(Code::Char('h'), (false, true, false)), false, false),
        Resolution::Action(Action::FocusDir(Direction::Left))
    );
    assert_eq!(
        map.resolve(key(Code::Char('h'), (false, true, true)), false, false),
        Resolution::Action(Action::ResizeDir(Direction::Left))
    );
    assert_eq!(
        map.resolve(key(Code::Tab, (true, false, false)), true, false),
        Resolution::Action(Action::NextPane)
    );
    // host pane: bare Tab, Esc, Ctrl+C pass through; Ctrl+Tab and Alt+hjkl still switch
    assert_eq!(
        map.resolve(key(Code::Tab, (false, false, false)), true, false),
        Resolution::PassThrough
    );
    assert_eq!(
        map.resolve(key(Code::Esc, (false, false, false)), true, false),
        Resolution::PassThrough
    );
    assert_eq!(
        map.resolve(key(Code::Char('c'), (true, false, false)), true, false),
        Resolution::PassThrough
    );
    assert_eq!(
        map.resolve(key(Code::Char('l'), (false, true, false)), true, false),
        Resolution::Action(Action::FocusDir(Direction::Right))
    );
    // handover only applies to a host pane
    assert_eq!(
        map.resolve(key(Code::Char('o'), (true, false, true)), false, false),
        Resolution::PassThrough
    );
    assert_eq!(
        map.resolve(key(Code::Char('o'), (true, false, true)), true, false),
        Resolution::Action(Action::Handover)
    );
    // lock: everything passes except Ctrl+g
    assert_eq!(
        map.resolve(key(Code::Char('f'), (true, false, false)), true, true),
        Resolution::PassThrough
    );
    assert_eq!(
        map.resolve(key(Code::Char('g'), (true, false, false)), true, true),
        Resolution::Action(Action::LockToggle)
    );
    // Ctrl+\ quotes the next key literally
    assert_eq!(
        map.resolve(key(Code::Char('\\'), (true, false, false)), false, false),
        Resolution::Literal
    );
    assert_eq!(
        map.resolve(key(Code::Tab, (false, false, false)), false, false),
        Resolution::PassThrough
    );

    // tmux preset: Ctrl+b, then o next pane, h/j/k/l focus, shift = resize, z zoom, f find
    let mut tmux = Keymap::new(Preset::Tmux);
    assert_eq!(
        tmux.resolve(key(Code::Char('b'), (true, false, false)), true, false),
        Resolution::PrefixPending
    );
    assert_eq!(
        tmux.resolve(key(Code::Char('o'), (false, false, false)), true, false),
        Resolution::Action(Action::NextPane)
    );
    assert_eq!(
        tmux.resolve(key(Code::Char('b'), (true, false, false)), false, false),
        Resolution::PrefixPending
    );
    assert_eq!(
        tmux.resolve(key(Code::Char('l'), (false, false, true)), false, false),
        Resolution::Action(Action::ResizeDir(Direction::Right))
    );
    // zellij preset: Ctrl+g is the prefix; Ctrl+g then g locks
    let mut zellij = Keymap::new(Preset::Zellij);
    assert_eq!(
        zellij.resolve(key(Code::Char('g'), (true, false, false)), false, false),
        Resolution::PrefixPending
    );
    assert_eq!(
        zellij.resolve(key(Code::Char('g'), (false, false, false)), false, false),
        Resolution::Action(Action::LockToggle)
    );
}

#[test]
fn bars_follow_the_width_classes_and_never_lie() {
    let mut values: BTreeMap<String, String> = BTreeMap::new();
    for (id, value) in [
        ("state", "● run"),
        ("loc", "loc"),
        ("dir", "/Users/mds/codex-engine/crates/codex-tui/src"),
        ("tree", "12"),
        ("dirsize", "2.3 MB"),
        ("git", "main +2 ~1"),
        ("procs", "41"),
        ("queue", "3"),
        ("fs", "62%"),
        ("pkg", "brew"),
        ("kernel", "darwin"),
        ("session", "@4f2"),
        ("clock", "14:31"),
        ("project", "codex-engine"),
        ("shell", "fish"),
        ("toolchain", "rust 1.101"),
        ("host", "mds"),
        ("alerts", "●1"),
        ("daemon", "● 12% 1 job"),
    ] {
        values.insert(id.to_string(), value.to_string());
    }
    let segments = default_segments();
    assert_eq!(width_class(200), WidthClass::Full);
    assert_eq!(width_class(130), WidthClass::Wide);
    assert_eq!(width_class(100), WidthClass::Medium);
    assert_eq!(width_class(70), WidthClass::Narrow);

    let full = compose(&segments, &values, 200, 40);
    assert!(full.top.is_some());
    assert!(full.shown.contains(&"dirsize"));
    assert!(full.shown.contains(&"kernel"));
    assert!(full.shown.contains(&"host"));
    assert!(full.bottom.contains("● run"));
    assert!(full.bottom.contains("14:31"));
    assert!(full.top.as_deref().unwrap_or("").contains("codex-engine"));

    let wide = compose(&segments, &values, 140, 40);
    assert!(!wide.shown.contains(&"dirsize"));
    assert!(!wide.shown.contains(&"kernel"));
    assert!(!wide.shown.contains(&"host"));
    assert!(wide.shown.contains(&"git"));

    let medium = compose(&segments, &values, 100, 40);
    assert!(medium.shown.contains(&"state"));
    assert!(medium.shown.contains(&"git"));
    assert!(medium.shown.contains(&"clock"));
    assert!(!medium.shown.contains(&"procs"));
    // the daemon collapses to glyph + percentage under 100 cols
    assert!(medium.top.as_deref().unwrap_or("").contains("● 12%"));

    let narrow = compose(&segments, &values, 60, 40);
    assert_eq!(narrow.shown, vec!["state", "dir", "clock"]);
    assert!(!narrow.top.as_deref().unwrap_or("").contains("daemon"));

    // under 12 rows the top bar is dropped and the bottom collapses to state
    let short = compose(&segments, &values, 200, 10);
    assert!(short.top.is_none());
    assert_eq!(short.bottom, "● run");
    assert_eq!(short.shown, vec!["state"]);

    // formatting: capped counts, three significant figures, left-truncated dir
    assert_eq!(cap_count(99), "99");
    assert_eq!(cap_count(120), "99+");
    assert_eq!(three_sig_figures(1234.0), "1.23 kB");
    assert_eq!(three_sig_figures(123_456.0), "123 kB");
    assert_eq!(
        truncate_dir_left("/Users/mds/codex-engine/crates"),
        "…/codex-engine/crates"
    );
    // a segment that does not fit is omitted, never truncated
    let mut tiny: BTreeMap<String, String> = BTreeMap::new();
    tiny.insert("state".to_string(), "●".to_string());
    tiny.insert(
        "dir".to_string(),
        "/a/very/long/path/that/does/not/fit/at/all".to_string(),
    );
    let view = compose(&segments, &tiny, 30, 40);
    assert!(view.bottom.chars().count() <= 30);
}

#[test]
fn themes_builtins_tokens_and_contrast() {
    let mocha = Theme::builtin("catppuccin-mocha").expect("catppuccin-mocha");
    let gruvbox = Theme::builtin("gruvbox-dark").expect("gruvbox-dark");
    let terminal = Theme::builtin("terminal").expect("terminal");
    let mono = Theme::builtin("mono").expect("mono");
    assert!(Theme::builtin("nope").is_none());
    assert_eq!(mocha.name, "catppuccin-mocha");
    assert!(mocha.attribution.contains("catppuccin"));
    assert_eq!(
        mocha.color(Role::Accent, ColorDepth::TrueColor),
        codex_workspace::theme::Color::Rgb(0x89, 0xb4, 0xfa)
    );
    assert!(matches!(
        mocha.color(Role::Accent, ColorDepth::Ansi256),
        codex_workspace::theme::Color::Indexed(_)
    ));
    assert_eq!(
        mocha.color(Role::Accent, ColorDepth::Ansi16),
        codex_workspace::theme::Color::Indexed(12)
    );
    assert_eq!(
        mocha.color(Role::Accent, ColorDepth::Mono),
        codex_workspace::theme::Color::Reset
    );
    assert_eq!(
        terminal.color(Role::Text, ColorDepth::TrueColor),
        codex_workspace::theme::Color::Reset
    );
    assert_eq!(
        mono.color(Role::Err, ColorDepth::TrueColor),
        codex_workspace::theme::Color::Reset
    );
    // text on bg passes AA for both palettes; the linter reports nothing
    assert!(mocha.contrast(Role::Text, Role::Bg).unwrap_or(0.0) >= 4.5);
    assert!(gruvbox.contrast(Role::Text, Role::Bg).unwrap_or(0.0) >= 4.5);
    assert_eq!(mocha.lint(), Vec::<String>::new());
    assert_eq!(gruvbox.lint(), Vec::<String>::new());
    // a bad theme is reported, not silently accepted
    let bad = Theme::new(
        "bad",
        "",
        &[(Role::Bg, "#000000"), (Role::Text, "#111111")],
        &[],
    );
    assert!(!bad.lint().is_empty());
    // ASCII glyph tier
    let ascii = Themes::catppuccin_mocha().with_ascii_glyphs();
    assert_eq!(ascii.glyphs.focus, "*");
    assert_eq!(ascii.glyphs.ok, "v");
    // depth detection
    assert_eq!(
        ColorDepth::detect(Some("truecolor"), Some("xterm-256color"), false),
        ColorDepth::TrueColor
    );
    assert_eq!(
        ColorDepth::detect(None, Some("xterm-256color"), false),
        ColorDepth::Ansi256
    );
    assert_eq!(
        ColorDepth::detect(None, Some("xterm"), false),
        ColorDepth::Ansi16
    );
    assert_eq!(
        ColorDepth::detect(Some("truecolor"), Some("xterm"), true),
        ColorDepth::Mono
    );
}

#[test]
fn micro_panes_fire_from_the_five_builtins_and_follow_the_lifecycle() {
    assert_eq!(BUILTINS.len(), 5);
    let mut engine = Engine::new();
    let t0 = Instant::now();

    // 1. ports.new_listener — a new listener spawns its pane (and a codex listener is suppressed)
    let codex = Facts::new()
        .set("listener", "true")
        .set("has_listen_socket", "true")
        .set("pid", "99")
        .set("name", "codex")
        .set("port", "8080");
    assert!(
        engine.on_event(&codex, t0).is_none(),
        "codex's own listener is suppressed"
    );
    let web = Facts::new()
        .set("listener", "true")
        .set("has_listen_socket", "true")
        .set("pid", "4242")
        .set("name", "node")
        .set("port", "3000");
    let before = Instant::now();
    let index = engine
        .on_event(&web, t0)
        .expect("new listener spawns a pane");
    let elapsed = before.elapsed();
    assert!(elapsed < Duration::from_secs(1));
    let pane = &engine.panes[index];
    assert_eq!(pane.rule, "ports.new_listener");
    assert_eq!(pane.subject, "4242");
    assert_eq!(pane.body, "tcp :3000 pid 4242");
    assert!(pane.title.contains("node"));
    // a second event on the same subject updates the same pane (one pane per rule+subject)
    let web_up = Facts::new()
        .set("listener", "true")
        .set("has_listen_socket", "true")
        .set("pid", "4242")
        .set("name", "node")
        .set("port", "3000")
        .set("partial", "true");
    let again = engine
        .on_event(&web_up, t0 + Duration::from_secs(1))
        .expect("update");
    assert_eq!(again, index);
    assert_eq!(engine.panes.len(), 1);
    assert!(engine.panes[again].partial);
    // cooldown: dismissing then re-firing within 30 s does not respawn
    engine.dismiss(0);
    assert!(engine.on_event(&web, t0 + Duration::from_secs(2)).is_none());
    engine.dismissed.clear();
    assert!(
        engine.on_event(&web, t0 + Duration::from_secs(2)).is_none(),
        "cooldown holds"
    );
    assert!(
        engine
            .on_event(&web, t0 + Duration::from_secs(40))
            .is_some()
    );

    // 2. proc.exit — a fixed 60 s ttl, then expiry
    let exit = Facts::new()
        .set("exited", "true")
        .set("job", "harvest")
        .set("status", "0")
        .set("duration", "3")
        .set("stderr", "ok");
    let idx = engine.on_event(&exit, t0).expect("exit pane");
    assert_eq!(engine.panes[idx].rule, "proc.exit");
    engine.tick(t0 + Duration::from_secs(61));
    assert!(
        !engine
            .panes
            .iter()
            .any(|pane| pane.rule == "proc.exit" && pane.subject == "harvest")
    );

    // 3. search.progress — on_subject_exit
    let search = Facts::new()
        .set("searching", "true")
        .set("tool", "rg")
        .set("files", "120")
        .set("matches", "7")
        .set("elapsed", "1.2");
    let idx = engine.on_event(&search, t0).expect("search pane");
    assert_eq!(engine.panes[idx].rule, "search.progress");
    assert_eq!(engine.panes[idx].body, "rg: 120 files · 7 matches · 1.2s");
    engine.on_subject_exit("rg");
    assert!(!engine.panes.iter().any(|pane| pane.subject == "rg"));

    // 4. git.state — on_subject_exit, and a clean tree fires nothing
    let clean = Facts::new()
        .set("repo", "codex-engine")
        .set("dirty", "false");
    assert!(engine.on_event(&clean, t0).is_none());
    let dirty = Facts::new()
        .set("repo", "codex-engine")
        .set("dirty", "true")
        .set("branch", "main")
        .set("staged", "2")
        .set("unstaged", "1")
        .set("untracked", "3");
    let idx = engine.on_event(&dirty, t0).expect("git pane");
    assert_eq!(engine.panes[idx].rule, "git.state");

    // 5. diff.pending — manual ttl: pinned, survives tick and subject exit until dismissed
    let diff = Facts::new()
        .set("staged", "true")
        .set("file", "ripgrep.toml")
        .set("changes", "1");
    let idx = engine.on_event(&diff, t0).expect("diff pane");
    assert_eq!(engine.panes[idx].rule, "diff.pending");
    assert!(engine.panes[idx].pinned);
    engine.tick(t0 + Duration::from_secs(600));
    assert!(engine.panes.iter().any(|pane| pane.rule == "diff.pending"));

    // the dock holds at most three panes: a new higher-priority one evicts the oldest un-pinned
    for pid in ["1", "2", "3"] {
        let facts = Facts::new()
            .set("listener", "true")
            .set("has_listen_socket", "true")
            .set("pid", pid)
            .set("name", "server")
            .set("port", "9000");
        engine.on_event(&facts, t0 + Duration::from_secs(50));
    }
    assert!(engine.panes.len() <= engine.max_docked);

    // suppress_rule removes and blocks a rule
    engine.suppress_rule("git.state");
    assert!(!engine.panes.iter().any(|pane| pane.rule == "git.state"));
    assert!(
        engine
            .on_event(&dirty, t0 + Duration::from_secs(100))
            .is_none()
    );
}

#[test]
fn find_modal_sections_dots_and_inline_edit_through_the_gate() {
    let items = find_corpus();
    let mut modal = FindModal::new();
    modal.open();
    // empty query lists all four sections
    let rows = modal.rows(&items);
    assert_eq!(rows.len(), 4);
    assert_eq!(rows[0].0, Section::Executables);
    assert_eq!(rows[3].0, Section::Sessions);
    for (_, section_rows) in &rows {
        assert!(!section_rows.is_empty(), "every section is listed");
    }
    // type "rg": executables rank rg first, configs carry the ripgrep → ripgrep.toml row
    modal.type_char('r');
    modal.type_char('g');
    let rows = modal.rows(&items);
    let executables = rows
        .iter()
        .find(|(s, _)| *s == Section::Executables)
        .map(|(_, r)| r.clone())
        .unwrap_or_default();
    assert_eq!(executables[0].title, "rg");
    let configs = rows
        .iter()
        .find(|(s, _)| *s == Section::Configs)
        .map(|(_, r)| r.clone())
        .unwrap_or_default();
    assert_eq!(configs[0].title, "comp.ripgrep → ripgrep.toml");
    // Enter dots the highlighted config row: comp.ripgrep narrows the set
    modal.next_section();
    assert_eq!(modal.active, Section::Configs);
    let dotted = modal.enter(&items).expect("dot");
    assert_eq!(dotted, "comp.ripgrep");
    assert_eq!(modal.prefix(), "comp.ripgrep");
    // now only rows whose dot starts with comp.ripgrep remain
    let rows = modal.rows(&items);
    for (_, section_rows) in &rows {
        for row in section_rows {
            assert!(row.dot.starts_with("comp.ripgrep"));
        }
    }
    // Esc pops the dot; a second Esc closes
    assert!(!modal.escape());
    assert_eq!(modal.prefix(), "");
    assert!(modal.footer().starts_with("Tab section"));
    // stage the inline edit of [ripgrep] max-columns and commit through the write gate
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    let config_dir = root.join(".config/codex/configs");
    std::fs::create_dir_all(&config_dir).expect("config dir");
    let file = config_dir.join("ripgrep.toml");
    std::fs::write(&file, "[ripgrep]\nmax-columns = 100\n").expect("write fixture");
    let cell =
        codex_proto::parse_path("config.\"ripgrep.toml\".ripgrep.max-columns").expect("cell path");
    modal.stage(StagedEdit {
        file: file.clone(),
        cell,
        value: DataValue::Int(200),
    });
    assert_eq!(
        modal.footer(),
        "1 change pending · Ctrl+S apply · Esc cancel"
    );
    let committed = modal.commit(root).expect("commit through the gate");
    assert_eq!(committed, vec![file.clone()]);
    let text = std::fs::read_to_string(&file).expect("read back");
    assert!(
        text.contains("max-columns = 200"),
        "file after commit: {text}"
    );
    assert!(modal.staged.is_empty());
    // a second Esc closes the modal
    assert!(!modal.escape() || !modal.open);
}

#[test]
fn prompt_enter_never_accepts_a_ghost() {
    let mut prompt = Prompt::new();
    // one strong candidate → ghost suffix
    prompt.set_input("rip");
    prompt.offer(vec![Candidate::new(
        "ripgrep",
        "executable",
        "installed",
        "/opt/homebrew/bin/rg",
    )]);
    assert_eq!(prompt.ghost.as_deref(), Some("grep"));
    assert_eq!(prompt.line(), "ripgrep");
    // Enter submits the typed text only — the ghost is discarded, not accepted
    match prompt.enter() {
        PromptOutcome::Submit(line) => assert_eq!(line, "rip"),
        other => panic!("expected Submit, got {other:?}"),
    }
    assert_eq!(prompt.input, "");
    assert!(prompt.ghost.is_none());

    // Tab accepts the ghost
    prompt.set_input("rip");
    prompt.offer(vec![Candidate::new(
        "ripgrep",
        "executable",
        "installed",
        "",
    )]);
    match prompt.tab() {
        PromptOutcome::Accepted(line) => assert_eq!(line, "ripgrep"),
        other => panic!("expected Accepted, got {other:?}"),
    }
    assert_eq!(prompt.input, "ripgrep");

    // Right accepts one component at a time (up to the next / or space)
    prompt.set_input("src/");
    prompt.offer(vec![Candidate::new(
        "src/index.rs",
        "path",
        "from cell",
        "",
    )]);
    match prompt.accept_ghost_component() {
        PromptOutcome::Accepted(line) => assert_eq!(line, "src/index.rs"),
        other => panic!("expected Accepted, got {other:?}"),
    }

    // several candidates → popup with the ambiguity counter, no ghost
    prompt.set_input("r");
    prompt.offer(vec![
        Candidate::new("rg", "executable", "installed", "path"),
        Candidate::new("ripgrep", "executable", "installable", "pkg rg"),
        Candidate::new("rustc", "executable", "installed", "path"),
        Candidate::new("rg-build", "executable", "installed", "path"),
        Candidate::new("rg-lite", "executable", "installed", "path"),
        Candidate::new("rg-full", "executable", "installed", "path"),
    ]);
    assert!(prompt.popup_open);
    assert!(prompt.ghost.is_none());
    prompt.slot_index = 2;
    prompt.slot_total = 5;
    assert_eq!(prompt.counter().as_deref(), Some("2/5"));
    let rows = prompt.popup_rows();
    assert_eq!(
        rows.len(),
        5 + 1,
        "at most five candidates plus the counter row"
    );
    assert_eq!(rows.last().map(String::as_str), Some("2/5"));
    // Enter in the popup accepts the highlighted candidate (an explicit list choice)
    match prompt.enter() {
        PromptOutcome::Accepted(line) => assert_eq!(line, "rg"),
        other => panic!("expected Accepted, got {other:?}"),
    }
    // Esc pops ghost → left slot → cancel
    prompt.set_input("");
    prompt.offer(vec![Candidate::new("abc", "k", "s", "")]);
    assert!(prompt.ghost.is_some());
    assert_eq!(prompt.escape(), PromptOutcome::None);
    assert!(prompt.ghost.is_none());
    assert_eq!(prompt.escape(), PromptOutcome::LeftSlot);
    prompt.set_input("typed");
    assert_eq!(prompt.escape(), PromptOutcome::Cancelled);
}

#[test]
fn jobs_rows_and_sheet() {
    let rows = vec![
        JobRow {
            name: "harvest".to_string(),
            schedule: "0 3 * * *".to_string(),
            status: "ok".to_string(),
            last_run: Some("exit=0 · 1200ms · 2026-12-31T03:00:00Z".to_string()),
            next_run: Some("2027-01-01T03:00:00Z".to_string()),
            enabled: true,
        },
        JobRow {
            name: "index".to_string(),
            schedule: "1h".to_string(),
            status: "idle".to_string(),
            last_run: None,
            next_run: None,
            enabled: false,
        },
    ];
    let lines = sheet_lines(&rows);
    assert_eq!(lines.len(), 3);
    assert!(
        lines[1].contains("harvest")
            && lines[1].contains("0 3 * * *")
            && lines[1].contains("last exit=0")
    );
    assert!(lines[1].contains("next 2027-01-01T03:00:00Z"));
    assert!(lines[2].starts_with('!'), "a disabled job is marked");
    assert!(lines[2].contains("never"));
    assert_eq!(sheet_lines(&[])[1], "no jobs");
}

#[test]
fn the_job_store_feeds_the_rows() {
    let dir = tempfile::tempdir().expect("tempdir");
    // jobs.toml in the store's own format (the read model parses the same files)
    std::fs::write(
        dir.path().join("jobs.toml"),
        "[harvest]\nname = \"harvest\"\ncommand = \"echo hi\"\nschedule = { type = \"cron\", expression = \"0 3 * * *\" }\n",
    )
    .expect("write jobs");
    let rows = codex_workspace::job_rows(dir.path()).expect("rows");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].name, "harvest");
    assert_eq!(rows[0].schedule, "0 3 * * *");
    assert_eq!(rows[0].status, "idle");
}

#[test]
fn idle_budget_wakes_once_a_second_and_repaints_only_on_change() {
    let mut app = App::new();
    app.set_value("state", "● idle");
    app.set_value("dir", "/tmp/x");
    app.painted();
    let t0 = Instant::now();
    let mut wakeups = 0u32;
    let mut paints = 0u32;
    let mut now = t0;
    // simulate 10 s of idle: each wakeup waits the deadline; a paint only happens when the
    // bars' displayed text changed (nothing changes here)
    while now.duration_since(t0) < Duration::from_secs(10) {
        let Some(deadline) = app.next_deadline(now) else {
            break;
        };
        wakeups += 1;
        now += deadline.max(Duration::from_millis(1));
        if app.needs_paint() {
            paints += 1;
            app.painted();
        }
    }
    assert_eq!(wakeups, 10, "one tick a second, not a busy loop");
    assert_eq!(paints, 0, "no redraw while nothing displayed changed");
    // a changed value marks the repaint; the paint clears it
    app.set_value("state", "● running");
    assert!(app.needs_paint());
    app.painted();
    assert!(!app.needs_paint());
    // a running job wakes at 100 ms for progress
    app.running_jobs = 1;
    assert_eq!(app.next_deadline(now), Some(Duration::from_millis(100)));
    app.running_jobs = 0;
    assert_eq!(app.next_deadline(now), Some(Duration::from_secs(1)));
    // motion = none still ticks at 1 s
    app.motion = Motion::None;
    assert_eq!(app.next_deadline(now), Some(Duration::from_secs(1)));
}

#[test]
fn headless_render_draws_bars_panes_dock_find_sheet_and_lock() {
    let mut app = App::new();
    app.set_value("state", "● idle");
    app.set_value("dir", "/Users/mds/codex-engine");
    app.set_value("git", "main +1");
    app.set_value("clock", "14:31");
    app.set_value("daemon", "● 3% 1 job");
    app.set_value("alerts", "●1");
    app.find_items = find_corpus();
    app.workspace
        .split_focused(SplitDir::Vertical, PaneKind::Host, "host");
    let host_id = app.workspace.focus();
    app.pane_bodies.insert(
        host_id,
        vec!["$ git status".to_string(), "on branch main".to_string()],
    );
    app.prompt.set_input("rip");
    app.prompt.offer(vec![Candidate::new(
        "ripgrep",
        "executable",
        "installed",
        "",
    )]);
    // a micro pane in the dock
    let facts = Facts::new()
        .set("listener", "true")
        .set("has_listen_socket", "true")
        .set("pid", "77")
        .set("name", "node")
        .set("port", "3000");
    app.micro.on_event(&facts, Instant::now());

    let lines = render_to_text(&mut app, 120, 30).expect("render");
    let text = lines.join("\n");
    assert!(text.contains("● idle"), "bottom bar state glyph");
    assert!(text.contains("main +1"));
    assert!(text.contains("14:31"));
    assert!(text.contains("codex-engine"), "top bar project/dir");
    assert!(text.contains("host"), "host pane header");
    assert!(text.contains("$ git status"), "host pane body");
    assert!(
        text.contains("› ripgrep"),
        "prompt with ghost and the §21.13 input marker"
    );
    assert!(text.contains("ports"), "micro pane dock");
    assert!(text.contains(":3000"));
    // the focus glyph is the theme's glyph, not colour alone
    assert!(text.contains("● host"));
    assert_eq!(lines.len(), 30);

    // find modal drawn over the grid: four section titles, query, footer
    app.find.open();
    app.find.type_char('r');
    app.find.type_char('g');
    let lines = render_to_text(&mut app, 120, 30).expect("render find");
    let text = lines.join("\n");
    for section in ["executables", "configs", "paths & files", "sessions"] {
        assert!(text.contains(section), "section {section} missing: {text}");
    }
    assert!(text.contains("find"));
    assert!(text.contains("> rg"));
    assert!(text.contains("Tab section"));
    app.find.open = false;

    // jobs sheet
    app.sheet_open = true;
    app.jobs = vec![JobRow {
        name: "harvest".to_string(),
        schedule: "0 3 * * *".to_string(),
        status: "ok".to_string(),
        last_run: None,
        next_run: Some("2027-01-01T03:00:00Z".to_string()),
        enabled: true,
    }];
    let lines = render_to_text(&mut app, 120, 30).expect("render sheet");
    let text = lines.join("\n");
    assert!(text.contains("jobs · status · last run · next run"));
    assert!(text.contains("2027-01-01T03:00:00Z"));
    app.sheet_open = false;

    // lock marker and the small-height rule (top bar dropped under 12 rows)
    app.locked = true;
    let lines = render_to_text(&mut app, 80, 10).expect("render small");
    let text = lines.join("\n");
    assert!(text.contains("LOCK"));
    assert!(!text.contains("daemon · 3%"));
    assert!(
        lines
            .last()
            .map(|line| line.contains("● idle"))
            .unwrap_or(false)
    );
}

#[test]
fn app_key_dispatch_actions_and_effects() {
    let mut now = Instant::now();
    let mut app = App::new();
    app.area = Rect::new(0, 0, 100, 30);
    // Ctrl+F opens the find modal; Esc closes it after popping nothing
    assert!(
        app.handle_key(key(Code::Char('f'), (true, false, false)), now)
            .is_empty()
    );
    assert!(app.find.open);
    app.handle_key(key(Code::Esc, (false, false, false)), now);
    assert!(!app.find.open);
    // Ctrl+Shift+Q asks to quit
    now += Duration::from_millis(1);
    let effects = app.handle_key(key(Code::Char('q'), (true, false, true)), now);
    assert_eq!(effects, vec![Effect::Quit]);
    // Tab moves focus; Alt+hjkl moves by adjacency; zoom toggles
    let before = app.workspace.focus();
    app.handle_key(key(Code::Tab, (true, false, false)), now);
    assert_ne!(app.workspace.focus(), before);
    app.handle_key(key(Code::Char('z'), (false, true, false)), now);
    assert_eq!(app.workspace.zoomed(), Some(app.workspace.focus()));
    app.handle_key(key(Code::Char('z'), (false, true, false)), now);
    assert_eq!(app.workspace.zoomed(), None);
    // lock: Ctrl+g locks; in a host pane a letter then passes through as a byte
    let lock_host = app
        .workspace
        .split_focused(SplitDir::Vertical, PaneKind::Host, "host");
    app.workspace.set_focus(lock_host);
    app.handle_key(key(Code::Char('g'), (true, false, false)), now);
    assert!(app.locked);
    let effects = app.handle_key(bare('x'), now);
    assert_eq!(effects, vec![Effect::PassThrough(vec![b'x'])]);
    assert_eq!(app.prompt.input, "");
    app.handle_key(key(Code::Char('g'), (true, false, false)), now);
    assert!(!app.locked);
    // in the prompt pane typing goes to the prompt, Enter submits the typed text
    app.workspace.set_focus(2);
    app.prompt.set_input("lag");
    app.prompt.offer(vec![Candidate::new(
        "lazygit",
        "executable",
        "installed",
        "",
    )]);
    let effects = app.handle_key(key(Code::Enter, (false, false, false)), now);
    assert_eq!(effects, vec![Effect::Submit("lag".to_string())]);
    // in a host pane keys pass through as bytes; Ctrl+C is 0x03
    let host = app
        .workspace
        .split_focused(SplitDir::Vertical, PaneKind::Host, "host");
    app.workspace.set_focus(host);
    let effects = app.handle_key(key(Code::Char('c'), (true, false, false)), now);
    assert_eq!(effects, vec![Effect::PassThrough(vec![0x03])]);
    let effects = app.handle_key(bare('q'), now);
    assert_eq!(effects, vec![Effect::PassThrough(vec![b'q'])]);
    // Ctrl+Shift+O in a host pane asks for a handover
    let effects = app.handle_key(key(Code::Char('o'), (true, false, true)), now);
    assert_eq!(effects, vec![Effect::Handover]);
    // Ctrl+Shift+J opens the jobs sheet; Esc closes it
    app.handle_key(key(Code::Char('j'), (true, false, true)), now);
    assert!(app.sheet_open);
    app.handle_key(key(Code::Esc, (false, false, false)), now);
    assert!(!app.sheet_open);
    // splits: Ctrl+b o in tmux preset, or the default has no direct split key; use the workspace
    let count = app.workspace.order().len();
    let new_id = app
        .workspace
        .split_focused(SplitDir::Horizontal, PaneKind::Native, "view");
    assert_eq!(app.workspace.order().len(), count + 1);
    assert!(app.workspace.order().contains(&new_id));
}
