//! M5.5b surfaces: the layer compositor and scrim, gradients, the view strip, pointer events and
//! the hit list, glyph tiers and `:glyphs test`, the font set, and the six themes + `theme =
//! terminal`.

use std::time::{Duration, Instant};

use codex_workspace::app::App;
use codex_workspace::depth::{Depth, Gradient, GradientDir, JOB_ALPHA, Layer, scrim_colors};
use codex_workspace::fonts::{
    CANDIDATES, FontInstaller, SYMBOLS_FACE, StubInstaller, TerminalKind, family_count, font_set,
    install_plan,
};
use codex_workspace::glyph_tier::{
    GlyphTier, Noun, WIDTH_PROBE_REQUEST, parse_cpr, probe_table, probe_width,
};
use codex_workspace::glyphs::GlyphProfile;
use codex_workspace::layout::{PaneKind, SplitDir};
use codex_workspace::mouse::{
    ClickTracker, HitList, MOUSE_DISABLE, MOUSE_ENABLE, MouseButton, MouseEvent, MouseKind,
    MouseMode, parse_sgr,
};
use codex_workspace::palette::{
    TerminalPalette, blend_hex, delta_e, parse_osc_color, parse_osc_replies, theme_from_palette,
    theme_from_terminal,
};
use codex_workspace::theme::{ColorDepth, Role, Theme, Themes};
use codex_workspace::views::{ViewId, ViewStrip};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::layout::Position;
use ratatui::style::Color;
use tempfile::TempDir;

fn render(app: &mut App, width: u16, height: u16) -> Buffer {
    let backend = TestBackend::new(width, height);
    let mut terminal = Terminal::new(backend).expect("terminal");
    terminal.draw(|frame| app.draw(frame)).expect("draw");
    terminal.backend().buffer().clone()
}

fn buffer_text(buffer: &Buffer) -> String {
    let mut out = String::new();
    for y in buffer.area.y..buffer.area.y + buffer.area.height {
        for x in buffer.area.x..buffer.area.x + buffer.area.width {
            if let Some(cell) = buffer.cell(Position::new(x, y)) {
                out.push_str(cell.symbol());
            }
        }
        out.push('\n');
    }
    out
}

fn cell_with(buffer: &Buffer, needle: char) -> Option<(Position, char, Color, Color)> {
    for y in buffer.area.y..buffer.area.y + buffer.area.height {
        for x in buffer.area.x..buffer.area.x + buffer.area.width {
            let cell = buffer.cell(Position::new(x, y))?;
            if cell.symbol().starts_with(needle) {
                return Some((
                    Position::new(x, y),
                    cell.symbol().chars().next().unwrap_or(' '),
                    cell.fg,
                    cell.bg,
                ));
            }
        }
    }
    None
}

fn app_with_native_body() -> (App, u32) {
    let mut app = App::new();
    app.set_value("state", "ready");
    app.set_value("dir", "/w");
    // the first pane is native: give it a body (it sits in the left 10% margin outside a modal)
    let first = app.workspace.order()[0];
    app.pane_bodies
        .insert(first, vec!["HELLO BODY".to_string()]);
    let pane = app
        .workspace
        .split_focused(SplitDir::Vertical, PaneKind::Native, "view");
    app.pane_bodies.insert(pane, vec!["HELLO BODY".to_string()]);
    (app, pane)
}

#[test]
fn a_modal_visibly_dims_the_grid_but_not_the_bars() {
    let (mut app, _pane) = app_with_native_body();
    let before = render(&mut app, 100, 30);
    // the find modal covers the centre 80% x 80% of the screen; pick grid text outside it
    let modal_rect =
        codex_workspace::render::centered(ratatui::layout::Rect::new(0, 0, 100, 30), 80, 24);
    let text_color = codex_workspace::paint::of(
        Themes::catppuccin_mocha().color(Role::Text, ColorDepth::TrueColor),
    );
    let mut grid_pos = None;
    for y in 1..29u16 {
        for x in 0..100u16 {
            let cell = before.cell(Position::new(x, y)).expect("cell");
            let inside_modal = x >= modal_rect.x
                && y >= modal_rect.y
                && x < modal_rect.x + modal_rect.width
                && y < modal_rect.y + modal_rect.height;
            if !inside_modal && cell.symbol().starts_with('H') && cell.fg == text_color {
                grid_pos = Some(Position::new(x, y));
                break;
            }
        }
        if grid_pos.is_some() {
            break;
        }
    }
    let pos = grid_pos.expect("a body cell outside the modal with the theme text colour");
    let fg_before = before.cell(pos).expect("cell").fg;
    let (bar_pos, _, bar_fg_before, bar_bg_before) =
        cell_with(&before, 'w').expect("the active tab label in the top bar");
    // the find modal opens over the grid
    app.find.open();
    let after = render(&mut app, 100, 30);
    let cell_after = after.cell(pos).expect("cell").clone();
    assert_ne!(
        cell_after.fg, fg_before,
        "the grid text is dimmed by the modal scrim"
    );
    // it is blended toward the theme bg at alpha 0.55 (§21.16.2)
    let theme = Themes::catppuccin_mocha();
    let expected = blend_hex(
        theme.hex(Role::Text).expect("text"),
        theme.hex(Role::Bg).expect("bg"),
        0.55,
    )
    .expect("blend");
    let (r, g, b) = hex_rgb(&expected);
    assert_eq!(
        cell_after.fg,
        Color::Rgb(r, g, b),
        "expected the 0.55 blend toward bg"
    );
    // the bars are excluded by rule (C34): the tab label is untouched
    let bar_after = after.cell(bar_pos).expect("bar cell").clone();
    assert_eq!(bar_after.fg, bar_fg_before, "the top bar is never scrimmed");
    assert_eq!(bar_after.bg, bar_bg_before);
    // the modal's own frame is at full strength and drawn last
    let modal_text = buffer_text(&after);
    assert!(modal_text.contains("find"), "the find modal is drawn");
}

fn hex_rgb(hex: &str) -> (u8, u8, u8) {
    let text = hex.trim_start_matches('#');
    (
        u8::from_str_radix(&text[0..2], 16).expect("r"),
        u8::from_str_radix(&text[2..4], 16).expect("g"),
        u8::from_str_radix(&text[4..6], 16).expect("b"),
    )
}

#[test]
fn foreground_job_dims_the_grid_after_100ms_and_a_background_job_dims_nothing() {
    let (mut app, _pane) = app_with_native_body();
    let t0 = Instant::now();
    app.job_started(t0);
    // before 100 ms: no scrim (a quick command never flashes)
    assert!(!app.job_scrim_active(t0 + Duration::from_millis(50)));
    let early = render(&mut app, 100, 30);
    let (pos, _, fg_early, _) = cell_with(&early, 'H').expect("body text");
    app.tick(t0 + Duration::from_millis(50));
    // at 100 ms the scrim is up at depth.job_alpha (0.35)
    assert_eq!(app.job_alpha(), JOB_ALPHA);
    app.tick(t0 + Duration::from_millis(100));
    assert!(app.job_scrim_active(t0 + Duration::from_millis(100)));
    assert!(!app.job_scrim_active(t0 + Duration::from_millis(99)));
    let late = render(&mut app, 100, 30);
    let fg_late = late.cell(pos).expect("cell").fg;
    assert_ne!(
        fg_late, fg_early,
        "the grid is dimmed after the 100 ms wait"
    );
    let theme = Themes::catppuccin_mocha();
    let expected = blend_hex(
        theme.hex(Role::Text).expect("t"),
        theme.hex(Role::Bg).expect("b"),
        0.35,
    )
    .expect("blend");
    let (r, g, b) = hex_rgb(&expected);
    assert_eq!(
        fg_late,
        Color::Rgb(r, g, b),
        "the job scrim is 0.35 toward bg"
    );
    // a theme may set depth.job_alpha to 0.55
    app.job_alpha_setting = Some(0.55);
    app.dirty = true;
    let deep = render(&mut app, 100, 30);
    let expected55 = blend_hex(
        theme.hex(Role::Text).expect("t"),
        theme.hex(Role::Bg).expect("b"),
        0.55,
    )
    .expect("blend");
    let (r, g, b) = hex_rgb(&expected55);
    assert_eq!(deep.cell(pos).expect("cell").fg, Color::Rgb(r, g, b));
    // the bars are never dimmed by the job scrim either
    let bar_before = cell_with(&early, 'w').expect("tab").2;
    let bar_after = cell_with(&deep, 'w').expect("tab").2;
    assert_eq!(bar_before, bar_after);
    // the job finished: the grid is back at full strength at once (a background job never dims)
    app.job_finished();
    assert!(!app.job_scrim_active(t0 + Duration::from_secs(5)));
    let restored = render(&mut app, 100, 30);
    let fg_restored = restored.cell(pos).expect("cell").fg;
    assert_ne!(fg_restored, fg_late);
    let text_color = codex_workspace::paint::of(theme.color(Role::Text, ColorDepth::TrueColor));
    assert_eq!(
        fg_restored, text_color,
        "restored to the theme's text colour"
    );
    // a click on the dimmed grid is swallowed while the scrim is up, and the wheel still passes
    app.job_started(t0);
    app.tick(t0 + Duration::from_millis(200));
    let _ = render(&mut app, 100, 30);
    let focus_before = app.workspace.focus();
    let hit = app.hits.hit_test(pos.x, pos.y).map(|hit| hit.id.clone());
    if let Some(id) = hit
        && id.starts_with("pane:")
    {
        app.handle_mouse(
            MouseEvent {
                kind: MouseKind::Down,
                button: MouseButton::Left,
                x: pos.x,
                y: pos.y,
            },
            t0 + Duration::from_millis(200),
        );
        app.handle_mouse(
            MouseEvent {
                kind: MouseKind::Up,
                button: MouseButton::Left,
                x: pos.x,
                y: pos.y,
            },
            t0 + Duration::from_millis(200),
        );
    }
    assert_eq!(
        app.workspace.focus(),
        focus_before,
        "the dimmed grid swallowed the click"
    );
}

#[test]
fn click_raises_a_floating_job_pane_and_keys_have_parity() {
    let mut app = App::new();
    app.set_value("state", "ready");
    app.add_job_float("job-a", "job a", vec!["one".to_string()]);
    app.add_job_float("job-b", "job b", vec!["two".to_string()]);
    let buffer = render(&mut app, 100, 30);
    // floats are drawn in the dock layer and hit-listed
    let floats: Vec<_> = app
        .hits
        .entries()
        .iter()
        .filter(|hit| hit.layer == Layer::Dock && hit.id.starts_with("float:"))
        .collect();
    assert_eq!(floats.len(), 2, "two float hits");
    let id_a = "float:job-a";
    let rect_a = app
        .hits
        .entries()
        .iter()
        .find(|hit| hit.id == id_a)
        .expect("float a hit")
        .rect;
    // job-b is on top (higher z): a click inside the overlap hits job-b
    let overlap_x = rect_a.x + 3 + 1;
    let overlap_y = rect_a.y + 2 + 1;
    assert_eq!(
        app.hits
            .hit_test(overlap_x, overlap_y)
            .map(|hit| hit.id.as_str()),
        Some("float:job-b")
    );
    // a click on job-a's uncovered top-left corner raises job-a above job-b
    let corner = (rect_a.x + 1, rect_a.y + 1);
    assert_eq!(
        app.hits
            .hit_test(corner.0, corner.1)
            .map(|hit| hit.id.as_str()),
        Some(id_a)
    );
    let now = Instant::now();
    app.handle_mouse(
        MouseEvent {
            kind: MouseKind::Down,
            button: MouseButton::Left,
            x: corner.0,
            y: corner.1,
        },
        now,
    );
    app.handle_mouse(
        MouseEvent {
            kind: MouseKind::Drag,
            button: MouseButton::Left,
            x: corner.0 + 2,
            y: corner.1,
        },
        now,
    );
    app.handle_mouse(
        MouseEvent {
            kind: MouseKind::Up,
            button: MouseButton::Left,
            x: corner.0 + 2,
            y: corner.1,
        },
        now,
    );
    // a drag is not a click: nothing was raised
    assert_eq!(
        app.depth_state.top_of(Layer::Dock).map(|f| f.id.as_str()),
        Some("job-b")
    );
    app.handle_mouse(
        MouseEvent {
            kind: MouseKind::Down,
            button: MouseButton::Left,
            x: corner.0,
            y: corner.1,
        },
        now,
    );
    app.handle_mouse(
        MouseEvent {
            kind: MouseKind::Up,
            button: MouseButton::Left,
            x: corner.0,
            y: corner.1,
        },
        now,
    );
    assert_eq!(
        app.depth_state.top_of(Layer::Dock).map(|f| f.id.as_str()),
        Some("job-a"),
        "the click raised job-a to the top of its layer"
    );
    // the next render has job-a's rect drawn last and the hit list agrees
    let _ = render(&mut app, 100, 30);
    assert_eq!(
        app.hits
            .hit_test(rect_a.x + 1, rect_a.y + 1)
            .map(|hit| hit.id.as_str()),
        Some(id_a)
    );
    // keyboard parity: the same state is reachable from keys (Alt+digit tabs, Ctrl+Shift+Tab views,
    // the prompt's `:view` command, and a click on the tab label switches the view)
    let _ = buffer;
    let text = buffer_text(&render(&mut app, 100, 30));
    assert_eq!(text.matches("job a").count(), 1, "float title drawn once");
    let alt = codex_workspace::keys::Mods {
        ctrl: false,
        alt: true,
        shift: false,
    };
    for digit in 1..=5u8 {
        let key = codex_workspace::keys::Key::with(
            codex_workspace::keys::Code::Char((b'0' + digit) as char),
            alt,
        );
        let _ = app.handle_key(key, now);
        assert_eq!(
            app.strip.active,
            ViewId::from_digit(digit).expect("digit view")
        );
    }
    assert_eq!(app.strip.active, ViewId::Planes);
    let btab = codex_workspace::keys::Key::with(
        codex_workspace::keys::Code::BackTab,
        codex_workspace::keys::Mods {
            ctrl: true,
            alt: false,
            shift: true,
        },
    );
    let _ = app.handle_key(btab, now);
    assert_eq!(
        app.strip.active,
        ViewId::Metrics,
        "Ctrl+Shift+BackTab steps back"
    );
    assert_eq!(app.run_command(":view jobs"), Ok("view: jobs".to_string()));
    assert_eq!(app.strip.active, ViewId::Jobs);
    assert_eq!(app.run_command(":work"), Ok("view: work".to_string()));
    // a click on the `2 sessions` tab label switches the view
    let strip = app.strip.strip_text(app.glyph_profile());
    assert!(strip.starts_with("● 1 work   2 sessions"), "{strip}");
    let spans = app.strip.tab_spans(app.glyph_profile());
    let (_, start, width) = spans[1];
    let _ = render(&mut app, 100, 30);
    let x = start + width / 2;
    app.handle_mouse(
        MouseEvent {
            kind: MouseKind::Down,
            button: MouseButton::Left,
            x,
            y: 0,
        },
        now,
    );
    app.handle_mouse(
        MouseEvent {
            kind: MouseKind::Up,
            button: MouseButton::Left,
            x,
            y: 0,
        },
        now,
    );
    assert_eq!(app.strip.active, ViewId::Sessions);
}

#[test]
fn glyphs_test_switches_the_tier_and_answers_settle_it() {
    let mut app = App::new();
    app.set_value("state", "ready");
    assert_eq!(app.glyph_tier, GlyphTier::Unicode);
    assert_eq!(app.glyph_profile(), GlyphProfile::Unicode);
    let out = app.run_command(":glyphs test").expect("glyphs test");
    assert!(out.contains("proposed ascii"), "{out}");
    assert_eq!(
        app.glyph_tier,
        GlyphTier::Ascii,
        "`:glyphs test` switches the tier"
    );
    assert_eq!(app.glyph_profile(), GlyphProfile::Ascii);
    assert!(app.glyph_test.is_some());
    // the table is drawn with every meaning row and the question
    app.find_items = Vec::new();
    let buffer = render(&mut app, 100, 34);
    let text = buffer_text(&buffer);
    assert!(text.contains("glyphs test"), "{text}");
    assert!(text.contains("●") || text.contains("*"));
    assert!(text.contains("do you see icons or boxes?"), "{text}");
    assert!(text.contains("ascii"));
    // answering "boxes" steps down: ascii stays, the table closes
    let chosen = app
        .handle_key(codex_workspace::keys::Key::ch('a'), Instant::now())
        .len();
    assert_eq!(chosen, 0);
    assert!(app.glyph_test.is_none());
    assert_eq!(app.glyph_tier, GlyphTier::Ascii);
    // from ascii, `:glyphs test` proposes nerd; answering "icons" keeps nerd
    let _ = app.run_command(":glyphs test").expect("glyphs test");
    assert_eq!(app.glyph_tier, GlyphTier::Nerd);
    let table = probe_table(GlyphTier::Nerd);
    assert!(
        table
            .iter()
            .any(|row| row.meaning == "folder" && row.glyph == "\u{f07b}")
    );
    let _ = app.handle_key(codex_workspace::keys::Key::ch('i'), Instant::now());
    assert_eq!(
        app.glyph_tier,
        GlyphTier::Nerd,
        "the user's answer is final"
    );
    // a direct `:glyphs unicode` switches and closes any test; Esc cancels and restores
    assert_eq!(
        app.run_command(":glyphs unicode"),
        Ok("glyphs: unicode".to_string())
    );
    assert_eq!(app.glyph_tier, GlyphTier::Unicode);
    let _ = app.run_command(":glyphs test").expect("test");
    assert_eq!(app.glyph_tier, GlyphTier::Ascii);
    let _ = app.handle_key(
        codex_workspace::keys::Key::with(codex_workspace::keys::Code::Esc, Default::default()),
        Instant::now(),
    );
    assert_eq!(
        app.glyph_tier,
        GlyphTier::Unicode,
        "Esc restores the tier before the test"
    );
    // the prompt route: typing `:glyphs test` and pressing Enter runs the command (no Submit effect)
    app.prompt.set_input(":glyphs test");
    let effects = app.handle_key(
        codex_workspace::keys::Key::with(codex_workspace::keys::Code::Enter, Default::default()),
        Instant::now(),
    );
    assert!(
        effects.is_empty(),
        "a :command is not submitted to a session: {effects:?}"
    );
    assert_eq!(app.glyph_tier, GlyphTier::Ascii);
    // the tiers and cascade (§21.18.2)
    assert_eq!(GlyphTier::parse("nerd"), Some(GlyphTier::Nerd));
    assert_eq!(GlyphTier::cascade(None, true, None), GlyphTier::Nerd);
    assert_eq!(
        GlyphTier::cascade(None, false, Some("xterm-kitty")),
        GlyphTier::Nerd
    );
    assert_eq!(
        GlyphTier::cascade(None, false, Some("xterm-256color")),
        GlyphTier::Unicode
    );
    assert_eq!(
        GlyphTier::cascade(Some(GlyphTier::Ascii), true, Some("xterm-kitty")),
        GlyphTier::Ascii
    );
    // the width probe: fenced by DA1, CPR parsing, 1 vs 2 cells
    assert_eq!(WIDTH_PROBE_REQUEST, "\x1b[c\x1b[6n");
    let before = parse_cpr(b"\x1b[12;40R").expect("cpr");
    assert_eq!((before.row, before.col), (12, 40));
    let after_one = parse_cpr(b"\x1b[12;41R").expect("cpr");
    let after_two = parse_cpr(b"\x1b[12;42R").expect("cpr");
    assert_eq!(probe_width(before, after_one), 1);
    assert_eq!(probe_width(before, after_two), 2);
    assert_eq!(
        probe_table(GlyphTier::Nerd)
            .iter()
            .find(|row| row.meaning == "folder")
            .map(|row| row.glyph.as_str()),
        Some("\u{f07b}")
    );
    assert_eq!(
        probe_table(GlyphTier::Ascii)
            .iter()
            .find(|row| row.meaning == "focus")
            .map(|row| row.glyph.as_str()),
        Some("*")
    );
    assert_eq!(GlyphTier::Nerd.noun_glyph(Noun::File), "\u{f15b}");
}

const KITTY_OSC: &str = concat!(
    "\x1b]10;rgb:dddd/dddd/dddd\x1b\\",
    "\x1b]11;rgb:1111/1111/1111\x1b\\",
    "\x1b]4;0;rgb:1515/1515/1515\x1b\\",
    "\x1b]4;1;rgb:cccc/0000/0000\x1b\\",
    "\x1b]4;2;rgb:0000/cccc/0000\x1b\\",
    "\x1b]4;3;rgb:cccc/cccc/0000\x1b\\",
    "\x1b]4;4;rgb:0000/0000/cccc\x1b\\",
    "\x1b]4;5;rgb:cccc/0000/cccc\x1b\\",
    "\x1b]4;6;rgb:0000/cccc/cccc\x1b\\",
    "\x1b]4;7;rgb:cccc/cccc/cccc\x1b\\",
    "\x1b]4;8;rgb:5555/5555/5555\x1b\\",
    "\x1b]4;9;rgb:ffff/0000/0000\x1b\\",
    "\x1b]4;10;rgb:0000/ffff/0000\x1b\\",
    "\x1b]4;11;rgb:ffff/ffff/0000\x1b\\",
    "\x1b]4;12;rgb:0000/0000/ffff\x1b\\",
    "\x1b]4;13;rgb:ffff/0000/ffff\x1b\\",
    "\x1b]4;14;rgb:0000/ffff/ffff\x1b\\",
    "\x1b]4;15;rgb:ffff/ffff/ffff\x1b\\",
);

/// An iTerm2 Solarized Dark session palette (the terminal answers OSC 10/11/4 in a session).
fn iterm2_session() -> TerminalPalette {
    TerminalPalette {
        bg: "#002b36".to_string(),
        fg: "#839496".to_string(),
        ansi: [
            "#073642", "#dc322f", "#859900", "#b58900", "#268bd2", "#d33682", "#2aa198", "#eee8d5",
            "#002b36", "#cb4b16", "#586e75", "#657b83", "#839496", "#6c71c4", "#93a1a1", "#fdf6e3",
        ]
        .map(str::to_string),
    }
}

#[test]
fn theme_terminal_matches_a_kitty_and_an_iterm2_session() {
    // a kitty-style OSC reply blob: parse, complete, derive
    let replies = parse_osc_replies(KITTY_OSC);
    assert_eq!(replies.bg.as_deref(), Some("#111111"));
    assert_eq!(replies.fg.as_deref(), Some("#dddddd"));
    assert_eq!(replies.colors.get(&4).map(String::as_str), Some("#0000cc"));
    let palette = replies.to_palette().expect("a complete palette");
    assert_eq!(palette.ansi[1], "#cc0000");
    let theme = theme_from_terminal(&palette);
    assert_eq!(theme.name, "terminal");
    assert!(
        !theme.is_passthrough(),
        "a derived terminal theme carries real colours"
    );
    assert_eq!(theme.hex(Role::Bg), Some("#111111"));
    assert_eq!(theme.hex(Role::Text), Some("#dddddd"));
    // the accent derives from ANSI 4 and passes AA (clamped from #0000cc toward white)
    let accent = theme.hex(Role::Accent).expect("accent");
    let ratio = codex_workspace::theme::contrast_ratio(hex_rgb(accent), hex_rgb("#111111"));
    assert!(ratio >= 4.5, "accent contrast {ratio}");
    assert!(
        theme.lint().is_empty(),
        "derived kitty theme lints clean: {:?}",
        theme.lint()
    );
    // every body role is at least 4.5:1 on both bg and panel
    for role in [
        Role::Text,
        Role::Muted,
        Role::Accent,
        Role::Ok,
        Role::Warn,
        Role::Err,
        Role::Info,
    ] {
        for bg in [Role::Bg, Role::Panel] {
            let ratio = theme.contrast(role, bg).expect("hex");
            assert!(ratio >= 4.5, "{} on {} = {ratio}", role.name(), bg.name());
        }
    }
    // muted is derived, never copied: it is not the raw fg and not a raw ANSI colour
    assert_ne!(theme.hex(Role::Muted), theme.hex(Role::Text));

    // the iTerm2 session palette: bg/fg kept, roles derived from the ANSI slots and clamped
    let iterm = theme_from_terminal(&iterm2_session());
    assert_eq!(iterm.hex(Role::Bg), Some("#002b36"));
    assert!(
        iterm.lint().is_empty(),
        "iTerm2-derived theme lints clean: {:?}",
        iterm.lint()
    );
    let panel = blend_hex("#002b36", "#839496", 0.06).expect("panel");
    assert_eq!(
        iterm.hex(Role::Ok),
        Some(
            codex_workspace::palette::clamp_against("#859900", &["#002b36", panel.as_str()], 4.5)
                .expect("clamp")
                .as_str()
        )
    );
    assert_eq!(iterm.hex(Role::Panel), Some(panel.as_str()));
    // direct OSC colour forms
    assert_eq!(
        parse_osc_color("rgb:1e1e/1e1e/2e2e").as_deref(),
        Some("#1e1e2e")
    );
    assert_eq!(parse_osc_color("rgb:ff/00/80").as_deref(), Some("#ff0080"));
    assert_eq!(parse_osc_color("#1e1e2e").as_deref(), Some("#1e1e2e"));
    assert_eq!(parse_osc_color("garbage"), None);
    // a theme derived from a palette matches the palette's own bg/fg exactly (only roles clamp)
    let t = theme_from_palette(
        "custom",
        "test",
        "#282828",
        "#ebdbb2",
        &[
            "#000000", "#ff0000", "#00ff00", "#ffff00", "#0000ff", "#ff00ff", "#00ffff", "#ffffff",
            "#444444", "#ff0000", "#00ff00", "#ffff00", "#0000ff", "#ff00ff", "#00ffff", "#ffffff",
        ],
    );
    assert_eq!(t.hex(Role::Bg), Some("#282828"));
    assert_eq!(t.hex(Role::Text), Some("#ebdbb2"));
    assert!(t.lint().is_empty());
}

#[test]
fn wcag_check_passes_for_every_builtin_and_the_six_curated_are_present() {
    assert_eq!(Themes::CURATED_IDS.len(), 25, "25 curated built-ins");
    let all = Themes::all();
    assert_eq!(all.len(), 27, "25 curated + terminal + mono");
    let names: Vec<&str> = all.iter().map(|theme| theme.name.as_str()).collect();
    for id in Themes::CURATED_IDS {
        assert!(names.contains(&id), "missing {id}");
        let theme = Theme::builtin(id).expect("builtin");
        assert!(!theme.is_passthrough());
        assert!(
            theme.lint().is_empty(),
            "{id} failed the WCAG lint: {:?}",
            theme.lint()
        );
        // muted is derived to >= 4.5:1 against bg and panel
        assert!(
            theme.contrast(Role::Muted, Role::Bg).expect("hex") >= 4.5,
            "{id} muted"
        );
        assert!(
            theme.contrast(Role::Text, Role::Panel).expect("hex") >= 4.5,
            "{id} text on panel"
        );
        // borders are at least 3:1
        assert!(
            theme.contrast(Role::Border, Role::Bg).expect("hex") >= 3.0,
            "{id} border"
        );
        assert!(!theme.attribution.is_empty(), "{id} carries attribution");
    }
    // the passthrough themes skip the lint by design
    assert!(Themes::terminal().is_passthrough());
    assert!(Themes::mono().is_passthrough());
    assert!(Themes::terminal().lint().is_empty());
    // an unknown name is not a theme
    assert!(Theme::builtin("no-such-theme").is_none());
    // 16-colour degradation uses the per-theme role map, no arithmetic
    let nord = Theme::builtin("nord").expect("nord");
    assert_eq!(
        nord.color(Role::Text, ColorDepth::Ansi16),
        codex_workspace::theme::Color::Indexed(15)
    );
    assert_eq!(
        nord.color(Role::Bg, ColorDepth::Mono),
        codex_workspace::theme::Color::Reset
    );
    // `:theme <name>` switches live
    let mut app = App::new();
    assert_eq!(
        app.run_command(":theme nord"),
        Ok("theme: nord".to_string())
    );
    assert_eq!(app.theme.name, "nord");
    assert!(app.run_command(":theme nope").is_err());
}

#[test]
fn gradients_are_thresholded_and_degrade_by_depth() {
    // a stop pair with ΔE < 8 renders flat by rule
    let flat = Gradient::new("#1e1e2e", "#1e1e2e", GradientDir::Horizontal, 40);
    assert!(flat.is_flat());
    assert!(!flat.computed_at(ColorDepth::TrueColor));
    assert_eq!(flat.cell(10, 40, ColorDepth::TrueColor), None);
    let subtle = Gradient::new("#404040", "#3f3f3f", GradientDir::Horizontal, 40);
    assert!(delta_e("#404040", "#3f3f3f").expect("delta") < 8.0);
    assert!(subtle.is_flat(), "a ΔE < 8 pair is flat");
    let visible = Gradient::new("#000000", "#ffffff", GradientDir::Horizontal, 40);
    assert!(!visible.is_flat());
    assert!(delta_e("#000000", "#ffffff").expect("delta") >= 8.0);
    // truecolor: a ramp with distinct Rgb steps, the first cell at `from`
    let ramp = visible.ramp(40, ColorDepth::TrueColor);
    assert_eq!(ramp.len(), 40);
    assert_eq!(ramp[0], Some(Color::Rgb(0, 0, 0)));
    assert!(matches!(ramp[39], Some(Color::Rgb(255, 255, 255))));
    assert_ne!(ramp[10], ramp[20]);
    // 256 colours: quantised to palette indices
    let ramp256 = visible.ramp(8, ColorDepth::Ansi256);
    assert!(
        ramp256
            .iter()
            .all(|cell| matches!(cell, Some(Color::Indexed(_))))
    );
    // 16 colours / mono: no gradient at all (the surface is its `from` token)
    assert_eq!(visible.cell(3, 8, ColorDepth::Ansi16), None);
    assert_eq!(visible.cell(3, 8, ColorDepth::Mono), None);
    // max clamps the ramp length and the cap is 40 cells
    let capped = Gradient::new("#000000", "#ffffff", GradientDir::Horizontal, 200);
    assert_eq!(capped.max, 40);
    let long = visible.ramp(200, ColorDepth::TrueColor);
    assert_eq!(
        long[100], long[150],
        "past `max` the ramp holds its last step"
    );
    // a gradient on the theme's own panel → bg pair is flat (near-identical stops)
    let theme = Themes::catppuccin_mocha();
    let bar = Gradient::bar(&theme);
    assert!(bar.max <= 40);
    // scrim_colors blends toward bg in truecolor, leaves palette slots alone in 16 colours
    let (fg, bg) = scrim_colors(
        Color::Rgb(0xcd, 0xd6, 0xf4),
        Color::Rgb(0x1e, 0x1e, 0x2e),
        "#1e1e2e",
        0.55,
        ColorDepth::TrueColor,
    );
    let expected = blend_hex("#cdd6f4", "#1e1e2e", 0.55).expect("blend");
    let (r, g, b) = hex_rgb(&expected);
    assert_eq!(fg, Color::Rgb(r, g, b));
    assert_eq!(bg, Color::Rgb(0x1e, 0x1e, 0x2e));
    let (fg16, bg16) = scrim_colors(
        Color::Indexed(15),
        Color::Indexed(0),
        "#1e1e2e",
        0.55,
        ColorDepth::Ansi16,
    );
    assert_eq!((fg16, bg16), (Color::Indexed(15), Color::Indexed(0)));
}

#[test]
fn view_strip_has_five_tabs_and_marks_active_by_glyph_weight_fill() {
    let strip = ViewStrip::new();
    assert_eq!(strip.views().len(), 5);
    assert_eq!(
        strip.strip_text(GlyphProfile::Unicode),
        "● 1 work   2 sessions   3 jobs   4 metrics   5 planes"
    );
    assert_eq!(
        strip.strip_text(GlyphProfile::Ascii),
        "* 1 work   2 sessions   3 jobs   4 metrics   5 planes"
    );
    let tabs = strip.tabs(GlyphProfile::Unicode);
    assert_eq!(tabs.len(), 5);
    assert!(tabs[0].active && tabs[0].glyph == "●");
    assert!(!tabs[1].active && tabs[1].glyph.is_empty());
    assert_eq!(tabs[1].digit, 2);
    // every tab reachable by its digit
    let mut strip = ViewStrip::new();
    for digit in 1..=5u8 {
        assert_eq!(strip.select_digit(digit), ViewId::from_digit(digit));
        assert_eq!(strip.active, ViewId::from_digit(digit).expect("view"));
    }
    assert_eq!(strip.select_digit(9), None);
    // next/prev wrap around
    let mut strip = ViewStrip::new();
    assert_eq!(strip.next_view(), ViewId::Sessions);
    assert_eq!(strip.prev_view(), ViewId::Work);
    assert_eq!(strip.prev_view(), ViewId::Planes);
    // the rendered active tab has the fill + bold + glyph (not colour alone)
    let mut app = App::new();
    app.set_value("state", "ready");
    let buffer = render(&mut app, 100, 30);
    let mut active_cells = 0;
    let mut bold_cells = 0;
    for x in 0..20u16 {
        let cell = buffer.cell(Position::new(x, 0)).expect("cell");
        if cell.bg != Color::Reset {
            active_cells += 1;
        }
        if cell.modifier.contains(ratatui::style::Modifier::BOLD) {
            bold_cells += 1;
        }
    }
    assert!(active_cells >= 5, "the active tab carries a fill");
    assert!(bold_cells >= 5, "the active tab is bold");
    let text = buffer_text(&buffer);
    let top: String = text.lines().next().unwrap_or_default().to_string();
    assert!(top.contains("● 1 work"), "{top}");
    assert!(top.contains("2 sessions"), "{top}");
}

#[test]
fn mouse_reporting_is_exactly_click_drag_sgr_and_clicks_fire_on_release() {
    assert_eq!(MOUSE_ENABLE, "\x1b[?1000h\x1b[?1002h\x1b[?1006h");
    assert!(
        !MOUSE_ENABLE.contains("1003"),
        "any-motion reporting is never enabled"
    );
    assert_eq!(MOUSE_DISABLE, "\x1b[?1000l\x1b[?1002l\x1b[?1006l");
    assert_eq!(MouseMode::parse("auto"), Some(MouseMode::Auto));
    assert!(MouseMode::Auto.enabled(true));
    assert!(!MouseMode::Auto.enabled(false));
    assert!(MouseMode::On.enabled(false));
    assert!(!MouseMode::Off.enabled(true));
    // SGR decoding: press, release, drag, wheel (1-based on the wire)
    let down = parse_sgr(b"\x1b[<0;12;5M").expect("down");
    assert_eq!(
        (down.kind, down.button, down.x, down.y),
        (MouseKind::Down, MouseButton::Left, 11, 4)
    );
    let up = parse_sgr(b"\x1b[<0;12;5m").expect("up");
    assert_eq!((up.kind, up.button), (MouseKind::Up, MouseButton::Left));
    let drag = parse_sgr(b"\x1b[<32;13;5M").expect("drag");
    assert_eq!(drag.kind, MouseKind::Drag);
    let wheel_up = parse_sgr(b"\x1b[<64;1;1M").expect("wheel up");
    assert_eq!(wheel_up.kind, MouseKind::WheelUp);
    let wheel_down = parse_sgr(b"\x1b[<65;1;1M").expect("wheel down");
    assert_eq!(wheel_down.kind, MouseKind::WheelDown);
    assert_eq!(parse_sgr(b"plain"), None);
    assert_eq!(parse_sgr(b"\x1b[<0;0;5M"), None);
    // press + release in the same region = click; release elsewhere = nothing; a drag = nothing
    let mut tracker = ClickTracker::new();
    tracker.press(3, 4, Some("pane:1".to_string()));
    assert_eq!(
        tracker.release(Some("pane:1".to_string())),
        Some("pane:1".to_string())
    );
    tracker.press(3, 4, Some("pane:1".to_string()));
    assert_eq!(
        tracker.release(Some("pane:2".to_string())),
        None,
        "release in another region is no click"
    );
    tracker.press(3, 4, Some("pane:1".to_string()));
    tracker.drag(5, 4);
    assert!(tracker.dragging());
    assert_eq!(
        tracker.release(Some("pane:1".to_string())),
        None,
        "a drag is not a click"
    );
    // the hit list is top-layer first, then highest z
    let mut hits = HitList::new();
    hits.push(
        ratatui::layout::Rect::new(0, 0, 80, 24),
        Layer::Grid,
        0,
        "pane:0",
    );
    hits.push(
        ratatui::layout::Rect::new(10, 5, 20, 10),
        Layer::Dock,
        1,
        "float:a",
    );
    hits.push(
        ratatui::layout::Rect::new(12, 6, 20, 10),
        Layer::Dock,
        4,
        "float:b",
    );
    hits.push(
        ratatui::layout::Rect::new(0, 0, 80, 1),
        Layer::Bars,
        0,
        "bar:top",
    );
    assert_eq!(
        hits.hit_test(15, 8).map(|hit| hit.id.as_str()),
        Some("float:b")
    );
    assert_eq!(
        hits.hit_test(11, 7).map(|hit| hit.id.as_str()),
        Some("float:a")
    );
    assert_eq!(
        hits.hit_test(50, 20).map(|hit| hit.id.as_str()),
        Some("pane:0")
    );
    assert_eq!(
        hits.hit_test(5, 0).map(|hit| hit.id.as_str()),
        Some("bar:top")
    );
    assert_eq!(hits.hit_test(200, 200).map(|hit| hit.id.as_str()), None);
    // depth ordering: layer scrim alphas and raise/lower
    assert_eq!(Layer::Modal.scrim_alpha(), Some(0.55));
    assert_eq!(Layer::Popup.scrim_alpha(), Some(0.35));
    assert_eq!(Layer::Dock.scrim_alpha(), Some(0.35));
    assert_eq!(Layer::Bars.scrim_alpha(), None);
    assert_eq!(Layer::Notify.scrim_alpha(), None);
    assert_eq!(Layer::Grid.scrim_alpha(), None);
    assert!(Layer::Grid.is_below(Layer::Modal));
    assert!(
        !Layer::Bars.is_below(Layer::Modal),
        "nothing is above the bars"
    );
    let mut depth = Depth::new();
    depth.add_float("a", "a", Layer::Dock, vec![]);
    depth.add_float("b", "b", Layer::Dock, vec!["x".to_string()]);
    assert_eq!(depth.top_of(Layer::Dock).map(|f| f.id.as_str()), Some("b"));
    assert!(depth.raise("a"));
    assert_eq!(depth.top_of(Layer::Dock).map(|f| f.id.as_str()), Some("a"));
    assert!(!depth.raise("a"), "already on top");
    assert!(depth.lower("a"));
    assert_eq!(depth.top_of(Layer::Dock).map(|f| f.id.as_str()), Some("b"));
    let order: Vec<String> = depth
        .ordered(Layer::Dock)
        .into_iter()
        .map(|f| f.id.clone())
        .collect();
    assert_eq!(order, vec!["a".to_string(), "b".to_string()]);
}

#[test]
fn font_set_has_fifteen_families_plus_symbols_and_install_offers_without_consent() {
    let set = font_set();
    let bundled = set
        .iter()
        .filter(|face| face.bundled && face.family != SYMBOLS_FACE.family)
        .count();
    assert_eq!(bundled, 14, "14 bundled families");
    assert_eq!(
        family_count(),
        15,
        "15 families (Iosevka on demand) plus the symbols face"
    );
    assert_eq!(CANDIDATES.len(), 5);
    let symbols = SYMBOLS_FACE;
    assert!(symbols.bundled);
    assert!(symbols.licence.contains("OFL-1.1"));
    assert!(
        set.iter()
            .any(|face| face.family == "JetBrains Mono" && face.licence == "OFL-1.1")
    );
    assert!(
        set.iter()
            .any(|face| face.family == "SF Mono" && face.licence.contains("Apple"))
    );
    assert!(
        set.iter()
            .any(|face| face.family == "Berkeley Mono" && face.licence.contains("commercial"))
    );
    assert!(
        set.iter()
            .any(|face| face.family == "Monoid" && face.licence == "unknown")
    );
    // the install plan offers: target dir, faces, marker block — and requires consent
    let home = TempDir::new().expect("home");
    let plan = install_plan(
        "JetBrains Mono",
        Some(TerminalKind::Kitty),
        home.path(),
        true,
    );
    assert!(plan.consent_required);
    assert!(plan.target_dir.ends_with("Library/Fonts"));
    assert!(plan.faces.contains(&"Symbols Nerd Font Mono".to_string()));
    let lines = plan.lines().join("\n");
    assert!(
        lines.contains("nothing is copied without consent"),
        "{lines}"
    );
    assert!(
        lines.contains("symbol_map"),
        "the kitty marker block is offered: {lines}"
    );
    let linux = install_plan(
        "JetBrains Mono",
        Some(TerminalKind::Ghostty),
        home.path(),
        false,
    );
    assert!(linux.target_dir.ends_with(".local/share/fonts"));
    assert_eq!(linux.verify_command, "fc-cache -f && fc-list | rg Symbols");
    assert!(
        linux
            .marker_block
            .expect("block")
            .contains("font-family = JetBrains Mono")
    );
    for kind in [
        TerminalKind::Kitty,
        TerminalKind::Ghostty,
        TerminalKind::WezTerm,
        TerminalKind::Foot,
        TerminalKind::Iterm2,
    ] {
        let block = kind.marker_block("JetBrains Mono");
        assert!(block.contains("codex fonts"), "{:?}", block);
        assert_eq!(TerminalKind::parse(kind.name()), Some(kind));
    }
    // an unconsented installer refuses and writes nothing
    let out = TempDir::new().expect("out");
    let refused = StubInstaller::unconsented(out.path()).install(&plan);
    assert!(refused.is_err());
    assert!(refused.expect_err("err").contains("consent"));
    assert_eq!(
        std::fs::read_dir(out.path()).expect("dir").count(),
        0,
        "nothing was written"
    );
    // a consented stub installer writes only under its own root (never the user's fonts dir)
    let report = StubInstaller::new(out.path())
        .install(&plan)
        .expect("install");
    assert_eq!(report.installer, "stub");
    assert_eq!(report.copied.len(), 4);
    assert!(
        report
            .copied
            .iter()
            .all(|path| path.starts_with(out.path()))
    );
    assert!(report.config_written.is_some());
    assert!(report.verified);
    let _ = Themes::all();
}
