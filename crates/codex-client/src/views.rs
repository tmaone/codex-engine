//! The shared view model (2-R101 §9.3 — "complement"): the display layer the workspace and the
//! CLI's human output read so the same data is shown the same way. The themes, fonts, session
//! echo and plane view live in their own modules; this one holds the small glyph helpers and the
//! find-row data model every surface ranks.

/// Fold a rendered line to the ASCII glyph tier (`--ascii` / no UTF-8 locale): the punctuation
/// and block glyphs the view draws map to an ASCII stand-in, any other non-ASCII to `?`.
pub fn fold_ascii(text: &str) -> String {
    text.chars()
        .map(|ch| match ch {
            '·' => '|',
            '—' => '-',
            '…' => '.',
            '▸' => '>',
            '●' => '*',
            '░' => '-',
            ch if ch.is_ascii() => ch,
            _ => '?',
        })
        .collect()
}

/// The four sections of the find modal, in their fixed order (§21.9).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Section {
    /// Executables on `$PATH` (and a switch table for a dotted command).
    #[default]
    Executables,
    /// Every `comp.*` and every config cell.
    Configs,
    /// Paths & files: the path dictionary, then a bounded fs walk of the cwd.
    PathsFiles,
    /// Session cards (§22).
    Sessions,
}

impl Section {
    /// The sections in their fixed order.
    pub const ALL: [Section; 4] = [
        Section::Executables,
        Section::Configs,
        Section::PathsFiles,
        Section::Sessions,
    ];

    /// The section title as drawn.
    pub const fn title(self) -> &'static str {
        match self {
            Section::Executables => "executables",
            Section::Configs => "configs",
            Section::PathsFiles => "paths & files",
            Section::Sessions => "sessions",
        }
    }

    /// The section's click id (`executables`, `configs`, `paths-files`, `sessions`).
    pub const fn id(self) -> &'static str {
        match self {
            Section::Executables => "executables",
            Section::Configs => "configs",
            Section::PathsFiles => "paths-files",
            Section::Sessions => "sessions",
        }
    }

    /// Parse a click id back to a section.
    pub fn from_id(id: &str) -> Option<Section> {
        Section::ALL
            .iter()
            .copied()
            .find(|section| section.id() == id)
    }
}

/// One item the modal can find.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FindItem {
    /// The section.
    pub section: Section,
    /// The row title (`rg`, `comp.ripgrep → ripgrep.toml`).
    pub title: String,
    /// The detail column (`/opt/homebrew/bin/rg`, `toml`).
    pub detail: String,
    /// The dot target the row narrows to (`bin.rg`, `comp.ripgrep`).
    pub dot: String,
    /// The text the fuzzy matcher scores (title + detail + description).
    pub haystack: String,
}

impl FindItem {
    /// A find item.
    pub fn new(section: Section, title: &str, detail: &str, dot: &str) -> Self {
        Self {
            section,
            title: title.to_string(),
            detail: detail.to_string(),
            dot: dot.to_string(),
            haystack: format!("{title} {detail}"),
        }
    }

    /// Extend the haystack with description text.
    pub fn with_haystack(mut self, extra: &str) -> Self {
        self.haystack.push(' ');
        self.haystack.push_str(extra);
        self
    }
}
