//! The three-pane viewport (M5, R24 — absorbed into M5.9): sidebar · list · detail.
//!
//! The plane view (§10.6) is the first tenant: the sidebar of planes + definitions, the centre
//! list (the grouped variable tree), the detail pane (the chain block). Below 60 columns the
//! viewport collapses to the centre list alone.

use ratatui::layout::Rect;

/// The sidebar's column width at and above the three-pane threshold.
pub const SIDEBAR_WIDTH: u16 = 26;
/// The narrowest terminal that still shows three panes.
pub const THREE_PANE_MIN_WIDTH: u16 = 80;
/// The share of the remaining width the detail pane takes (2/5 of what the sidebar leaves).
pub const DETAIL_SHARE: f32 = 0.42;

/// Which panes of the viewport are on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Viewport {
    /// The sidebar (planes and definitions).
    pub sidebar: bool,
    /// The centre list.
    pub list: bool,
    /// The detail pane (chains, cards, edit preview).
    pub detail: bool,
}

impl Default for Viewport {
    fn default() -> Self {
        Self::three_pane()
    }
}

impl Viewport {
    /// All three panes.
    pub fn three_pane() -> Self {
        Self {
            sidebar: true,
            list: true,
            detail: true,
        }
    }

    /// One pane only.
    pub fn single() -> Self {
        Self {
            sidebar: false,
            list: true,
            detail: false,
        }
    }

    /// Whether this is the three-pane layout.
    pub fn is_three_pane(&self) -> bool {
        self.sidebar && self.list && self.detail
    }

    /// The three rects (`[sidebar, list, detail]`) inside `area`; `None` for a pane that is off or
    /// collapsed because the terminal is narrower than [`THREE_PANE_MIN_WIDTH`].
    pub fn rects(&self, area: Rect) -> [Option<Rect>; 3] {
        let area = Rect::new(area.x, area.y, area.width, area.height);
        if area.width < THREE_PANE_MIN_WIDTH || !self.sidebar || !self.detail {
            let rect = if self.list || self.sidebar || self.detail {
                Some(area)
            } else {
                None
            };
            let list = if self.list { rect } else { None };
            return [None, list, None];
        }
        let sidebar_width = SIDEBAR_WIDTH.min(area.width / 3);
        let sidebar = Rect::new(area.x, area.y, sidebar_width, area.height);
        let rest_x = area.x + sidebar_width + 1;
        let rest_width = area.width.saturating_sub(sidebar_width + 1);
        let detail_width = ((rest_width as f32 * DETAIL_SHARE) as u16)
            .max(24)
            .min(rest_width.saturating_sub(24));
        let list_width = rest_width.saturating_sub(detail_width + 1);
        let list = Rect::new(rest_x, area.y, list_width, area.height);
        let detail = Rect::new(rest_x + list_width + 1, area.y, detail_width, area.height);
        [Some(sidebar), Some(list), Some(detail)]
    }
}
