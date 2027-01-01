//! `codex-workspace` — the workspace front (the `codex-workspace` binary; M5.5, ORD-162; spec §21;
//! 2-R101 §9.3; ORD-196). It was `codex-tui` until T200: the same render model, now its own
//! binary and its own crate, a **client** of `codex-client` (the local graph reader, the shared
//! themes/fonts/session/plane view model) and never of the engine crates.
//!
//! A render model over the graph: pane tree + layers + keymap + focus/resize
//! ([`layout`], [`keys`]), the host pane relay ([`pty`]), the micro-pane engine + built-in
//! triggers ([`micro`]), the two bars from the segment registry ([`bars`]), the find modal
//! ([`find`]), the prompt with ghost text and popup ([`prompt`]), theme tokens ([`theme`] — the
//! theme table lives in `codex-client`, this crate paints it), job rows and the sheet
//! ([`jobs`]), the application state ([`app`]) and the ratatui drawing ([`render`]).
//!
//! Everything is testable through ratatui's `TestBackend`; nothing here opens a real terminal.
//! The binary's own entry (`--init`, the UI config, the startup program, the headless modes) is
//! in `main.rs`.

pub mod app;
pub mod bars;
pub mod config;
pub mod cursor;
pub mod depth;
pub mod find;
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
pub mod paint;
pub mod planview;
pub mod prompt;
pub mod pty;
pub mod render;
pub mod viewport;
pub mod views;

// The shared view model lives in `codex-client` (2-R101 §9.3): the themes, the font set, the
// session echo and the plane edits. Re-exported at the crate root so `codex_workspace::theme::…`
// (and every internal `crate::theme::…` path) keeps naming the same thing.
pub use codex_client::{fonts, palette, session, theme, themes_data};

pub use app::{App, Effect, Motion};
pub use bars::{BarsView, SegmentDef, WidthClass, compose, default_segments};
pub use config::WorkspaceConfig;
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
/// (trailing spaces trimmed). Used by the acceptance tests and `codex-workspace --snapshot`.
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
