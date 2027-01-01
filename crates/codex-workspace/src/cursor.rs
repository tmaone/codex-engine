//! The location cursor and its two notations (§21.20; SR-09 draft: graph dots, fs slashes).
//!
//! A location is either a **graph** address — dot-separated segments, `sys.devices` — or an
//! **fs** path — slash-separated, `~/codex-engine`. Both are one value in the prompt: a graph
//! location is the working target when one is mounted; an fs location is the working directory.
//! The prompt prefix is one of three shapes (§21.20) and the plain-REPL tree block names both
//! when both are active.

use std::path::{Path, PathBuf};

use crate::glyphs::GlyphProfile;

/// Which notation a location is written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Notation {
    /// Graph dots (`sys.devices`, `pkg.casks`).
    Graph,
    /// Fs slashes (`/Users/mds/codex-engine`, `~/x`).
    Fs,
}

/// A resolved location: exactly one side is set, or (in the prompt) both.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LocationCursor {
    /// The graph location (`sys.devices`), when one is active.
    pub graph: Option<String>,
    /// The filesystem working directory.
    pub fs: Option<PathBuf>,
}

impl LocationCursor {
    /// An fs-only cursor at `fs`.
    pub fn at(fs: impl Into<PathBuf>) -> Self {
        Self {
            graph: None,
            fs: Some(fs.into()),
        }
    }

    /// A cursor with both locations.
    pub fn both(graph: &str, fs: impl Into<PathBuf>) -> Self {
        Self {
            graph: Some(graph.to_string()),
            fs: Some(fs.into()),
        }
    }

    /// Whether the cursor carries both notations.
    pub fn has_both(&self) -> bool {
        self.graph.is_some() && self.fs.is_some()
    }

    /// The notation to type next (graph when one is active, else fs).
    pub fn notation(&self) -> Notation {
        if self.graph.is_some() {
            Notation::Graph
        } else {
            Notation::Fs
        }
    }

    /// The prompt prefix for the cursor (§21.20): the active location only —
    /// `▸ ~/codex-engine ❯`, `▦ sys.devices ❯`, or the bare `❯` when nothing is active. A graph
    /// location in a chat REPL is `▦ sys.devices ❯`; combined, the graph location comes first and
    /// the fs directory follows after the separator.
    pub fn prefix(&self, profile: GlyphProfile, home: &Path) -> String {
        let ascii = profile == GlyphProfile::Ascii;
        let (g_mark, f_mark, chevron, sep) = if ascii {
            ("g", "f", ">", " / ")
        } else {
            ("▦", "▸", "❯", " · ")
        };
        match (&self.graph, &self.fs) {
            (None, None) => chevron.to_string(),
            (Some(graph), None) => format!("{g_mark} {graph} {chevron}"),
            (None, Some(fs)) => format!("{f_mark} {} {chevron}", abbreviate_home(fs, home)),
            (Some(graph), Some(fs)) => format!(
                "{g_mark} {graph}{sep}{f_mark} {} {chevron}",
                abbreviate_home(fs, home)
            ),
        }
    }

    /// The prompt's location prefix: `None` when the cursor is empty (an unwired workspace), so
    /// the default prompt stays the bare input line.
    pub fn prompt_prefix(&self, profile: GlyphProfile, home: &Path) -> Option<String> {
        if self.graph.is_none() && self.fs.is_none() {
            return None;
        }
        Some(self.prefix(profile, home))
    }

    /// The plain-REPL tree block: where you are, with a child count when known. A graph location
    /// names the graph address; an fs-only cursor names the directory.
    pub fn tree_block(
        &self,
        profile: GlyphProfile,
        home: &Path,
        children: Option<usize>,
    ) -> Vec<String> {
        let ascii = profile == GlyphProfile::Ascii;
        let (g_mark, f_mark) = if ascii {
            ("g ", "f ")
        } else {
            ("▦ ", "▸ ")
        };
        let count = match children {
            Some(n) => format!("  {n} children"),
            None => String::new(),
        };
        match (&self.graph, &self.fs) {
            (Some(graph), _) => vec![format!("{g_mark}{graph}{count}")],
            (None, Some(fs)) => vec![format!("{f_mark}{}{count}", abbreviate_home(fs, home))],
            (None, None) => Vec::new(),
        }
    }

    /// The `loc` segment of the bottom bar: the shortest true notation of where you are.
    pub fn loc_segment(&self, profile: GlyphProfile, home: &Path) -> String {
        let ascii = profile == GlyphProfile::Ascii;
        match (&self.graph, &self.fs) {
            (Some(graph), _) => {
                if ascii {
                    format!("g:{graph}")
                } else {
                    format!("▦ {graph}")
                }
            }
            (None, Some(fs)) => {
                if ascii {
                    format!("f:{}", abbreviate_home(fs, home))
                } else {
                    format!("▸ {}", abbreviate_home(fs, home))
                }
            }
            (None, None) => String::new(),
        }
    }

    /// Add the other side: another notation for the same place (graph ↔ fs).
    pub fn with_fs(mut self, fs: impl Into<PathBuf>) -> Self {
        self.fs = Some(fs.into());
        self
    }

    /// Clear the graph side (back to fs-only).
    pub fn without_graph(mut self) -> Self {
        self.graph = None;
        self
    }
}

/// `~` for the home prefix, anything else unchanged.
pub fn abbreviate_home(path: &Path, home: &Path) -> String {
    match path.strip_prefix(home) {
        Ok(rest) if rest.as_os_str().is_empty() => "~".to_string(),
        Ok(rest) => format!("~/{}", rest.display()),
        Err(_) => path.display().to_string(),
    }
}

/// The notation a typed string is written in, if it is a location at all: a bare dot-form
/// identifier (`sys.devices`, `pkg.casks`) is a graph location; anything with `/`, `~`, a leading
/// `.` or `..`, or a bare name with no dot is a filesystem path; an empty string is not a location.
pub fn parse_notation(text: &str) -> Option<Notation> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    if text.starts_with('/') || text.starts_with('~') || text == "." || text == ".." {
        return Some(Notation::Fs);
    }
    if text.contains('/') && !is_graph_address(text) {
        return Some(Notation::Fs);
    }
    if is_graph_address(text) {
        return Some(Notation::Graph);
    }
    Some(Notation::Fs)
}

/// Whether `text` is a graph address: dot-separated lowercase identifier segments, at least one
/// dot, no slashes or whitespace (`sys.devices`, `pkg.casks`, `fn@s`, `shell.default`).
pub fn is_graph_address(text: &str) -> bool {
    if !text.contains('.') || text.contains('/') || text.contains(' ') || text.contains('~') {
        return false;
    }
    text.split('.').all(|segment| {
        !segment.is_empty()
            && segment
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
    })
}

/// Resolve a typed location into the cursor it selects (§21.20: one cursor, two notations):
/// a graph address becomes `graph`; a filesystem path is expanded (`~`, `.`, `..`) against `cwd`
/// and `home`.
pub fn resolve_location(text: &str, cwd: &Path, home: &Path) -> Option<LocationCursor> {
    let text = text.trim();
    match parse_notation(text)? {
        Notation::Graph => Some(LocationCursor {
            graph: Some(text.to_string()),
            fs: None,
        }),
        Notation::Fs => {
            let expanded = if text == "~" {
                home.to_path_buf()
            } else if let Some(rest) = text.strip_prefix("~/") {
                home.join(rest)
            } else if text.starts_with('/') {
                PathBuf::from(text)
            } else {
                cwd.join(text)
            };
            let normalized = normalize(&expanded);
            Some(LocationCursor {
                fs: Some(normalized),
                ..LocationCursor::default()
            })
        }
    }
}

/// Collapse `.` and `..` components lexically (no filesystem access).
pub fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// The canonical text of a location in its own notation: graph → `sys.devices`; fs → the path
/// (home-abbreviated when `home` is given).
pub fn notation_text(cursor: &LocationCursor, home: Option<&Path>) -> Option<String> {
    match (&cursor.graph, &cursor.fs) {
        (Some(graph), _) => Some(graph.clone()),
        (None, Some(fs)) => Some(match home {
            Some(home) => abbreviate_home(fs, home),
            None => fs.display().to_string(),
        }),
        (None, None) => None,
    }
}
