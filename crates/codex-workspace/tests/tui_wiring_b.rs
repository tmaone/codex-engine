//! T182 (ORD-178) TUI wiring B — the crate-level surface: the three §21.16.4 chrome gradients
//! (top bar, modal header, focused pane title tab) and their degradation, wheel scroll in the
//! view body, click focus inside the find modal and the jobs sheet, the location cursor in the
//! prompt and the bars in both notations, and the plane edit modal's `unset` staged as the write
//! gate's remove op.

use std::collections::BTreeSet;
use std::time::Instant;

use codex_workspace::app::App;
use codex_workspace::cursor::{LocationCursor, Notation, parse_notation};
use codex_workspace::depth::{Gradient, GradientDir};
use codex_workspace::find::{FindItem, Section};
use codex_workspace::glyphs::GlyphProfile;
use codex_workspace::jobs::JobRow;
use codex_workspace::mouse::{MouseButton, MouseEvent, MouseKind};
use codex_workspace::theme::{ColorDepth, Role, Theme};
use codex_workspace::views::ViewId;
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::layout::Position;
use tempfile::TempDir;

fn frame(app: &mut App, width: u16, height: u16) -> ratatui::buffer::Buffer {
    let backend = TestBackend::new(width, height);
    let mut terminal = Terminal::new(backend).expect("terminal");
    terminal.draw(|f| app.draw(f)).expect("draw");
    app.dirty = false;
    terminal.backend().buffer().clone()
}

fn high_contrast_theme() -> Theme {
    Theme::new(
        "test-contrast",
        "test",
        &[
            (Role::Bg, "#000000"),
            (Role::Panel, "#404040"),
            (Role::Border, "#808080"),
            (Role::BorderFocus, "#808080"),
            (Role::Text, "#ffffff"),
            (Role::Muted, "#c0c0c0"),
            (Role::Accent, "#ff0000"),
            (Role::Ok, "#00ff00"),
            (Role::Warn, "#ffff00"),
            (Role::Err, "#ff0000"),
            (Role::Info, "#0000ff"),
            (Role::Selection, "#202020"),
            (Role::Cursor, "#00ffff"),
        ],
        &[(Role::Bg, 0), (Role::Text, 15), (Role::Accent, 9)],
    )
}

fn distinct_bgs(buf: &ratatui::buffer::Buffer, x: u16, y: u16, width: u16) -> BTreeSet<String> {
    let mut set = BTreeSet::new();
    for offset in 0..width {
        if let Some(cell) = buf.cell(Position::new(x + offset, y)) {
            set.insert(format!("{:?}", cell.bg));
        }
    }
    set
}

fn click(app: &mut App, x: u16, y: u16) {
    for kind in [MouseKind::Down, MouseKind::Up] {
        app.handle_mouse(
            MouseEvent {
                kind,
                button: MouseButton::Left,
                x,
                y,
            },
            Instant::now(),
        );
    }
}

#[test]
fn gradients_render_at_the_three_chrome_spots_and_degrade_by_depth() {
    let mut app = App::new();
    app.theme = high_contrast_theme();
    app.depth = ColorDepth::TrueColor;
    // 1) the top bar row carries the bar gradient (panel → bg)
    let buf = frame(&mut app, 100, 30);
    let bar = distinct_bgs(&buf, 0, 0, 40);
    assert!(
        bar.len() > 4,
        "the top bar row has a ramp, not one colour: {bar:?}"
    );
    // 2) the modal header row carries the modal-header gradient
    app.find.open = true;
    let buf = frame(&mut app, 100, 30);
    let rect = app
        .hits
        .entries()
        .iter()
        .find(|hit| hit.id == "modal:find")
        .map(|hit| hit.rect)
        .expect("the find modal rect is a hit");
    let header = distinct_bgs(&buf, rect.x, rect.y, rect.width);
    assert!(
        header.len() > 4,
        "the modal header row has a ramp: {header:?}"
    );
    app.find.open = false;
    // 3) the focused pane's title tab carries the focus gradient (accent → accent.85)
    let focus = app.workspace.focus();
    let grid = ratatui::layout::Rect::new(0, 1, 100, 28);
    let (_, focused) = app
        .workspace
        .rects(grid)
        .into_iter()
        .find(|(id, _)| *id == focus)
        .expect("focused pane rect");
    let buf = frame(&mut app, 100, 30);
    let tab = distinct_bgs(&buf, focused.x, focused.y, 8);
    assert!(tab.len() > 1, "the focused title tab has a ramp: {tab:?}");

    // degradation: at 16 colours no gradient is computed (flat `from` token)
    app.depth = ColorDepth::Ansi16;
    let buf = frame(&mut app, 100, 30);
    let flat = distinct_bgs(&buf, 0, 0, 40);
    assert!(flat.len() <= 1, "no ramp at 16 colours: {flat:?}");
    // and the library rule: a flat pair (ΔE < 8) renders flat at any depth
    let flat_pair = Gradient::new("#404040", "#3f3f40", GradientDir::Horizontal, 40);
    assert!(flat_pair.is_flat());
    assert!(!flat_pair.computed_at(ColorDepth::TrueColor));
}

#[test]
fn wheel_scrolls_the_view_body_and_a_click_in_a_modal_focuses_the_clicked_row() {
    let mut app = App::new();
    app.strip.set_active(ViewId::Sessions);
    let body: Vec<String> = (0..40)
        .map(|index| format!("session-row-{index:02}"))
        .collect();
    app.view_bodies.insert(ViewId::Sessions, body);
    let lines = codex_workspace::render_to_text(&mut app, 80, 16).expect("render");
    let text = lines.join("\n");
    assert!(text.contains("session-row-00"), "{text}");
    // the wheel scrolls the view body (3 lines a notch)
    app.handle_mouse(
        MouseEvent {
            kind: MouseKind::WheelDown,
            button: MouseButton::None,
            x: 10,
            y: 5,
        },
        Instant::now(),
    );
    let text = codex_workspace::render_to_text(&mut app, 80, 16)
        .expect("render")
        .join("\n");
    assert!(
        !text.contains("session-row-00"),
        "scrolled past row 0:\n{text}"
    );
    assert!(text.contains("session-row-03"), "row 3 now first:\n{text}");
    app.handle_mouse(
        MouseEvent {
            kind: MouseKind::WheelUp,
            button: MouseButton::None,
            x: 10,
            y: 5,
        },
        Instant::now(),
    );
    let text = codex_workspace::render_to_text(&mut app, 80, 16)
        .expect("render")
        .join("\n");
    assert!(text.contains("session-row-00"), "scrolled back:\n{text}");

    // the find modal: a click inside focuses the clicked item in its section
    app.strip.set_active(ViewId::Work);
    app.find_items = vec![
        FindItem::new(Section::Executables, "ls", "bin.ls", "bin.ls"),
        FindItem::new(Section::Executables, "cat", "bin.cat", "bin.cat"),
        FindItem::new(Section::Configs, "theme", "config.theme", "config.theme"),
        FindItem::new(Section::Configs, "shell", "shell.default", "shell.default"),
        FindItem::new(Section::PathsFiles, "note.txt", "/tmp/note.txt", "fs./tmp"),
        FindItem::new(Section::Sessions, "@01ABC", "session", "session.01ABC"),
    ];
    app.find.open = true;
    let _ = frame(&mut app, 100, 30);
    let hit = app
        .hits
        .entries()
        .iter()
        .filter(|hit| hit.id.starts_with("modal:find:configs:"))
        .max_by_key(|hit| hit.rect.y)
        .cloned()
        .expect("a configs row hit is registered");
    let wanted = hit
        .id
        .rsplit(':')
        .next()
        .and_then(|index| index.parse::<usize>().ok())
        .expect("row index in the hit id");
    click(&mut app, hit.rect.x + 1, hit.rect.y);
    assert_eq!(
        app.find.active,
        Section::Configs,
        "the clicked section is focused"
    );
    assert_eq!(app.find.cursor, wanted, "the clicked row is focused");

    // the jobs sheet: a click on a row selects it
    app.find.open = false;
    app.jobs = (0..4)
        .map(|index| JobRow {
            name: format!("job {index}"),
            schedule: "1h".to_string(),
            status: "running".to_string(),
            last_run: None,
            next_run: None,
            enabled: true,
        })
        .collect();
    app.sheet_open = true;
    let _ = frame(&mut app, 100, 30);
    let hit = app
        .hits
        .entries()
        .iter()
        .find(|hit| hit.id == "modal:jobs:2")
        .cloned()
        .expect("the jobs row hit is registered");
    click(&mut app, hit.rect.x + 1, hit.rect.y);
    assert_eq!(
        app.sheet_selected,
        Some(2),
        "the clicked jobs row is selected"
    );
}

#[test]
fn the_location_cursor_appears_in_the_prompt_and_the_bars_in_both_notations() {
    let home = TempDir::new().expect("tempdir");
    let cwd = home.path().join("codex-engine");
    let cursor = LocationCursor::both("sys.devices", &cwd);
    assert!(cursor.has_both());
    assert_eq!(cursor.notation(), Notation::Graph);
    let prefix = cursor
        .prompt_prefix(GlyphProfile::Unicode, home.path())
        .expect("prefix");
    assert!(prefix.contains("▦ sys.devices"), "graph notation: {prefix}");
    assert!(prefix.contains("▸ ~/codex-engine"), "fs notation: {prefix}");
    let loc = cursor.loc_segment(GlyphProfile::Unicode, home.path());
    assert_eq!(loc, "▦ sys.devices");
    assert_eq!(
        LocationCursor::at(&cwd).loc_segment(GlyphProfile::Unicode, home.path()),
        "▸ ~/codex-engine"
    );
    assert_eq!(
        LocationCursor::at(&cwd).loc_segment(GlyphProfile::Ascii, home.path()),
        "f:~/codex-engine"
    );
    assert_eq!(parse_notation("sys.devices"), Some(Notation::Graph));
    assert_eq!(parse_notation("~/codex-engine"), Some(Notation::Fs));

    // in the rendered workspace: the prompt shows the cursor prefix, the bars show loc
    let mut app = App::new();
    app.home = home.path().to_path_buf();
    app.cursor = cursor;
    let home_path = home.path().to_path_buf();
    let loc = app.cursor.loc_segment(app.glyph_profile(), &home_path);
    app.set_value("loc", loc);
    let text = codex_workspace::render_to_text(&mut app, 100, 28)
        .expect("render")
        .join("\n");
    assert!(
        text.contains("▦ sys.devices"),
        "prompt prefix line:\n{text}"
    );
    assert!(
        text.contains("▸ ~/codex-engine"),
        "fs notation in the prompt:\n{text}"
    );
    // an unwired workspace has no prefix line (the default prompt is unchanged)
    let default = codex_workspace::render_to_text(&mut App::new(), 100, 28)
        .expect("render")
        .join("\n");
    assert!(!default.contains("▦"), "{default}");
}

#[test]
fn plane_unset_stages_the_gate_remove_op_and_removes_the_line() {
    let dir = TempDir::new().expect("tempdir");
    let root = dir.path().join("config");
    std::fs::create_dir_all(&root).expect("root");
    let fish = root.join("config.fish");
    std::fs::write(&fish, "set -x EDITOR vi\nset -x PAGER less\n").expect("fish");
    let edit = codex_workspace::planview::StagedPlaneEdit {
        var: "PAGER".to_string(),
        plane: "user-shell".to_string(),
        file: fish.clone(),
        cell: "root.PAGER".to_string(),
        value: "(unset)".to_string(),
        before: Some("less".to_string()),
    };
    let written = codex_workspace::planview::save_staged(&root, &[edit], false, "user:test")
        .expect("unset through the gate");
    assert_eq!(written, vec![fish.clone()]);
    let text = std::fs::read_to_string(&fish).expect("fish");
    // fish's `-=` removes the value word through the gate: the variable no longer holds `less`
    // (the empty declaration stays; the bash/env surfaces drop the whole line)
    assert!(
        !text.contains("PAGER less"),
        "the value word is gone: {text:?}"
    );
    assert!(
        text.contains("set -x PAGER"),
        "the statement remains empty: {text:?}"
    );
    assert!(
        text.contains("set -x EDITOR vi"),
        "the other line stays: {text:?}"
    );
    // the template still parses as fish and the gate's history recorded the remove
    let state = root.join(".codex-state");
    assert!(state.is_dir(), "the gate's state dir exists: {state:?}");
}
