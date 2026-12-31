//! Views and the tab strip (§21.16.5; R79): `work`, `sessions`, `jobs`, `metrics`, `planes`; the
//! active tab is marked by fill, weight and a glyph (never colour alone); `Alt+1…9`, `Ctrl+Tab` /
//! `Ctrl+Shift+Tab`, `:work` / `:view <name>` or a click switch.

use crate::glyphs::GlyphProfile;

/// The program's views (§21.16.5). `work` is first and never closable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum ViewId {
    #[default]
    Work,
    Sessions,
    Jobs,
    Metrics,
    Planes,
}

impl ViewId {
    /// Every view, in tab order.
    pub const ALL: [ViewId; 5] = [
        ViewId::Work,
        ViewId::Sessions,
        ViewId::Jobs,
        ViewId::Metrics,
        ViewId::Planes,
    ];

    /// The view's name (`work`, `sessions`, `jobs`, `metrics`, `planes`).
    pub const fn name(self) -> &'static str {
        match self {
            ViewId::Work => "work",
            ViewId::Sessions => "sessions",
            ViewId::Jobs => "jobs",
            ViewId::Metrics => "metrics",
            ViewId::Planes => "planes",
        }
    }

    /// The digit printed in the strip (`Alt+1` selects the first tab).
    pub const fn digit(self) -> u8 {
        match self {
            ViewId::Work => 1,
            ViewId::Sessions => 2,
            ViewId::Jobs => 3,
            ViewId::Metrics => 4,
            ViewId::Planes => 5,
        }
    }

    /// Parse a view name (`work`, `sessions`, …).
    pub fn parse(name: &str) -> Option<ViewId> {
        ViewId::ALL
            .iter()
            .copied()
            .find(|view| view.name() == name.trim().to_ascii_lowercase())
    }

    /// The view for an `Alt+digit` key; `0` maps to the tenth (none here); `None` beyond the set.
    pub fn from_digit(digit: u8) -> Option<ViewId> {
        ViewId::ALL
            .iter()
            .copied()
            .find(|view| view.digit() == digit)
    }

    /// The index in `ALL`.
    pub fn index(self) -> usize {
        ViewId::ALL
            .iter()
            .position(|view| *view == self)
            .unwrap_or(0)
    }
}

/// One tab of the strip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tab {
    pub view: ViewId,
    pub digit: u8,
    pub label: &'static str,
    pub active: bool,
    /// The glyph before an active label (`●`, `*` in ASCII); empty on inactive tabs.
    pub glyph: &'static str,
}

/// The tab strip state: the views and the active one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViewStrip {
    pub active: ViewId,
    /// The views in strip order; extras opened by a command may be appended.
    views: Vec<ViewId>,
}

impl Default for ViewStrip {
    fn default() -> Self {
        Self::new()
    }
}

impl ViewStrip {
    /// The default strip: the five spec views.
    pub fn new() -> Self {
        Self {
            active: ViewId::Work,
            views: ViewId::ALL.to_vec(),
        }
    }

    /// The views in strip order.
    pub fn views(&self) -> &[ViewId] {
        &self.views
    }

    /// Switch the active view.
    pub fn set_active(&mut self, view: ViewId) -> bool {
        if self.active == view {
            return false;
        }
        self.active = view;
        true
    }

    /// `Alt+digit`: switch to the tab printed with that digit. Returns the new view when the
    /// digit names one.
    pub fn select_digit(&mut self, digit: u8) -> Option<ViewId> {
        let view = self
            .views
            .iter()
            .copied()
            .find(|view| view.digit() == digit)
            .or_else(|| ViewId::from_digit(digit))?;
        self.set_active(view);
        Some(view)
    }

    /// `Ctrl+Tab`: the next view, wrapping.
    pub fn next_view(&mut self) -> ViewId {
        let index = self
            .views
            .iter()
            .position(|view| *view == self.active)
            .unwrap_or(0);
        let next = self.views[(index + 1) % self.views.len()];
        self.active = next;
        next
    }

    /// `Ctrl+Shift+Tab`: the previous view, wrapping.
    pub fn prev_view(&mut self) -> ViewId {
        let index = self
            .views
            .iter()
            .position(|view| *view == self.active)
            .unwrap_or(0);
        let prev = self.views[(index + self.views.len() - 1) % self.views.len()];
        self.active = prev;
        prev
    }

    /// The tabs with their active state and glyph.
    pub fn tabs(&self, profile: GlyphProfile) -> Vec<Tab> {
        self.views
            .iter()
            .map(|view| {
                let active = *view == self.active;
                Tab {
                    view: *view,
                    digit: view.digit(),
                    label: view.name(),
                    active,
                    glyph: if active { profile.focus() } else { "" },
                }
            })
            .collect()
    }

    /// The plain strip text in a glyph profile:
    /// `● 1 work   2 sessions   3 jobs   4 metrics   5 planes`.
    pub fn strip_text(&self, profile: GlyphProfile) -> String {
        self.tabs(profile)
            .iter()
            .map(|tab| {
                if tab.active {
                    format!("{} {} {}", tab.glyph, tab.digit, tab.label)
                } else {
                    format!("{} {}", tab.digit, tab.label)
                }
            })
            .collect::<Vec<_>>()
            .join("   ")
    }

    /// The column span of one tab in the plain strip text, for hit-testing: returns
    /// `(digit, start_col, width)` for each tab.
    pub fn tab_spans(&self, profile: GlyphProfile) -> Vec<(u8, u16, u16)> {
        let mut spans = Vec::new();
        let mut col = 0u16;
        for tab in self.tabs(profile) {
            let text = if tab.active {
                format!("{} {} {}", tab.glyph, tab.digit, tab.label)
            } else {
                format!("{} {}", tab.digit, tab.label)
            };
            let width = text.chars().count() as u16;
            spans.push((tab.digit, col, width));
            col += width + 3; // the three-space separator
        }
        spans
    }
}
