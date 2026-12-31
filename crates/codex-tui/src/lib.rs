//! `codex-tui` — the terminal workspace (M5.5, ORD-162; spec §21; D31–D38, D116, R44–R56, R181).
//!
//! A render model over the graph: pane tree + layers + keymap + focus/resize
//! ([`layout`], [`keys`]), the host pane relay ([`pty`]), the micro-pane engine + built-in
//! triggers ([`micro`]), the two bars from the segment registry ([`bars`]), the find modal
//! ([`find`]), the prompt with ghost text and popup ([`prompt`]), theme tokens ([`theme`]), job
//! rows and the sheet ([`jobs`]), the application state ([`app`]) and the ratatui drawing
//! ([`render`]).
//!
//! Everything is testable through ratatui's `TestBackend`; nothing here opens a real terminal.

pub mod app;
pub mod bars;
pub mod cursor;
pub mod depth;
pub mod find;
pub mod fonts;
pub mod glyph_tier;
pub mod glyphs;
pub mod grammar;
pub mod hist;
pub mod interactive;
pub mod jobs;
pub mod keys;
pub mod layout;
pub mod live;
pub mod metrics;
pub mod micro;
pub mod mouse;
pub mod palette;
pub mod planview;
pub mod prompt;
pub mod pty;
pub mod render;
pub mod session;
pub mod theme;
pub mod themes_data;
pub mod viewport;
pub mod views;

pub use app::{App, Effect, Motion};
pub use bars::{BarsView, SegmentDef, WidthClass, compose, default_segments};
pub use cursor::Notation as CursorNotation;
pub use cursor::{LocationCursor, Notation};
pub use depth::{Depth, Float, Gradient, GradientDir, JOB_ALPHA, Layer, scrim_colors};
pub use find::{FindItem, FindModal, Section, StagedEdit};
pub use fonts::{
    FontFamily, FontInstaller, InstallPlan, NerdTierOffer, StubInstaller, TerminalKind, font_set,
    install_plan_with_tier, nerd_tier_offer,
};
pub use glyph_tier::{GlyphTest, GlyphTier, Noun, ProbeRow, probe_table};
pub use glyphs::{BorderFamily, BorderToken, GlyphProfile};
pub use hist::HistRing;
pub use jobs::{JobRow, job_rows, sheet_lines};
pub use keys::{Action, Code, Key, Keymap, Mods, Preset, Resolution};
pub use layout::{Direction, Node, Pane, PaneId, PaneKind, SplitDir, Tabs, Workspace};
pub use live::Live;
pub use metrics::{MetricKind, MetricSet, MetricView, MetricWidget, Sample, Sampler, SysSampler};
pub use micro::{BUILTINS, CARRIED_RULES, Engine, Facts, MicroPane, Trigger};
pub use mouse::{
    ClickTracker, Hit, HitList, MOUSE_DISABLE, MOUSE_ENABLE, MouseEvent, MouseKind, MouseMode,
};
pub use planview::{PlanAction, PlanView, StagedPlaneEdit};
pub use prompt::{Candidate, Prompt, PromptOutcome};
pub use pty::{PtySession, Screen, handover_reason};
pub use theme::{ColorDepth, Glyphs, Role, Theme, Themes};
pub use viewport::Viewport;
pub use views::{Tab, ViewId, ViewStrip};

/// Render an [`App`] to a `TestBackend` of `width`×`height` and return the screen text as lines
/// (trailing spaces trimmed). Used by the acceptance tests and `codex tui --snapshot`.
pub fn render_to_text(app: &mut App, width: u16, height: u16) -> Result<Vec<String>, String> {
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    let backend = TestBackend::new(width, height);
    let mut terminal =
        Terminal::new(backend).map_err(|error| format!("test terminal failed: {error}"))?;
    terminal
        .draw(|frame| app.draw(frame))
        .map_err(|error| format!("draw failed: {error}"))?;
    app.painted();
    let buffer = terminal.backend().buffer();
    let mut lines = Vec::new();
    for row in 0..height {
        let mut line = String::new();
        for col in 0..width {
            let cell = buffer.cell((col, row));
            match cell {
                Some(cell) => line.push_str(cell.symbol()),
                None => line.push(' '),
            }
        }
        lines.push(line.trim_end().to_string());
    }
    Ok(lines)
}
