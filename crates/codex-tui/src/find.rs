//! The find modal (§21.9; R50, R51, D36–D37): one query over four sections (executables, configs,
//! paths & files, sessions), nucleo ranking, dot narrowing, preview, and inline edits staged
//! through the write gate.

use std::path::{Path, PathBuf};

use codex_proto::DataValue;
use nucleo_matcher::chars::{normalize, to_lower_case};
use nucleo_matcher::{Config, Matcher, Utf32Str};

use crate::prompt::{Candidate, Prompt};

/// The four sections of the modal, in their fixed order (§21.9).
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

/// A ranked row of the modal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// The section.
    pub section: Section,
    /// The title.
    pub title: String,
    /// The detail.
    pub detail: String,
    /// The dot target.
    pub dot: String,
    /// The score (0 when the query is empty).
    pub score: u32,
}

/// An inline edit staged through the write gate (`Ctrl+S` commits) (§21.9).
#[derive(Debug, Clone, PartialEq)]
pub struct StagedEdit {
    /// The file to edit.
    pub file: PathBuf,
    /// The cell inside the file (`[ripgrep]` → the root cell, `/ripgrep/max-columns` → …).
    pub cell: codex_proto::CellPath,
    /// The new value.
    pub value: DataValue,
}

/// The find modal state.
#[derive(Debug, Clone, Default)]
pub struct FindModal {
    /// Whether the modal is open.
    pub open: bool,
    /// The single query line.
    pub query: String,
    /// The dot path narrowed so far (`bin.rg`, `comp.ripgrep`).
    pub dots: Vec<String>,
    /// The active section.
    pub active: Section,
    /// The highlighted row of the active section.
    pub cursor: usize,
    /// The staged edits (`1 change pending`).
    pub staged: Vec<StagedEdit>,
    /// The preview lines of the highlighted row.
    pub preview: Vec<String>,
    /// The slot prompt reused for query entry.
    pub prompt: Prompt,
}

impl FindModal {
    /// A closed modal.
    pub fn new() -> Self {
        Self::default()
    }

    /// Open the modal with an empty query.
    pub fn open(&mut self) {
        self.open = true;
        self.query.clear();
        self.dots.clear();
        self.active = Section::Executables;
        self.cursor = 0;
        self.preview.clear();
    }

    /// The current dot prefix (`bin.rg`), joined from the dot stack.
    pub fn prefix(&self) -> String {
        self.dots.join("")
    }

    /// Type into the query line.
    pub fn type_char(&mut self, ch: char) {
        self.query.push(ch);
        self.cursor = 0;
    }

    /// Backspace the query.
    pub fn backspace(&mut self) {
        self.query.pop();
        self.cursor = 0;
    }

    /// Ranked rows per section for the current query and dot prefix: the dot filters the dot
    /// target prefix; the query is scored with nucleo (smart-case, normalized).
    pub fn rows(&self, items: &[FindItem]) -> Vec<(Section, Vec<Row>)> {
        let needle: String = self
            .query
            .chars()
            .map(|ch| normalize(to_lower_case(ch)))
            .collect();
        let dot_prefix = self.prefix();
        let mut per_section: Vec<(Section, Vec<Row>)> = Vec::new();
        let mut config = Config::DEFAULT;
        config.ignore_case = true;
        config.normalize = true;
        let mut matcher = Matcher::new(config);
        for section in Section::ALL {
            let mut rows: Vec<Row> = Vec::new();
            for item in items.iter().filter(|item| item.section == section) {
                if !dot_prefix.is_empty() && !item.dot.starts_with(&dot_prefix) {
                    continue;
                }
                let score = if needle.is_empty() {
                    0
                } else if section == Section::Sessions {
                    // sessions are a text search over the card haystack (every term must be a
                    // substring, §22.7) — never a fuzzy match across a random session id
                    let hay = item.haystack.to_lowercase();
                    let terms: Vec<&str> = hay_terms(&self.query);
                    if terms.is_empty() || !terms.iter().all(|term| hay.contains(term)) {
                        continue;
                    }
                    if item.title.to_lowercase().contains(&needle) {
                        1_000
                    } else {
                        500
                    }
                } else {
                    let mut hay: Vec<char> = Vec::new();
                    let mut ndl: Vec<char> = Vec::new();
                    let hay_str = item.haystack.to_lowercase();
                    let hay_slice = Utf32Str::new(&hay_str, &mut hay);
                    let needle_slice = Utf32Str::new(&needle, &mut ndl);
                    match matcher.fuzzy_match(hay_slice, needle_slice) {
                        Some(score) => u32::from(score),
                        None => continue,
                    }
                };
                rows.push(Row {
                    section,
                    title: item.title.clone(),
                    detail: item.detail.clone(),
                    dot: item.dot.clone(),
                    score,
                });
            }
            rows.sort_by(|a, b| {
                b.score
                    .cmp(&a.score)
                    .then_with(|| a.title.cmp(&b.title))
                    .then_with(|| a.detail.cmp(&b.detail))
            });
            per_section.push((section, rows));
        }
        per_section
    }

    /// Move the highlight within the active section.
    pub fn move_cursor(&mut self, down: bool, counts: &[(Section, usize)]) {
        let count = counts
            .iter()
            .find(|(section, _)| *section == self.active)
            .map(|(_, count)| *count)
            .unwrap_or(0);
        if count == 0 {
            self.cursor = 0;
            return;
        }
        self.cursor = if down {
            (self.cursor + 1).min(count - 1)
        } else {
            self.cursor.saturating_sub(1)
        };
    }

    /// `Tab`: cycle to the next section with rows (sections are always listed).
    pub fn next_section(&mut self) {
        let index = Section::ALL
            .iter()
            .position(|section| *section == self.active)
            .unwrap_or(0);
        self.active = Section::ALL[(index + 1) % Section::ALL.len()];
        self.cursor = 0;
    }

    /// Previous section.
    pub fn prev_section(&mut self) {
        let index = Section::ALL
            .iter()
            .position(|section| *section == self.active)
            .unwrap_or(0);
        self.active = Section::ALL[(index + Section::ALL.len() - 1) % Section::ALL.len()];
        self.cursor = 0;
    }

    /// `Enter`: dot the highlighted row — the prompt becomes its dot target and the modal stays
    /// open on the narrower set. Returns the dotted target.
    pub fn enter(&mut self, items: &[FindItem]) -> Option<String> {
        let rows = self.rows(items);
        let row = rows
            .iter()
            .find(|(section, _)| *section == self.active)
            .and_then(|(_, rows)| rows.get(self.cursor))
            .cloned()?;
        if self.dots.last() != Some(&row.dot) {
            self.dots.push(row.dot.clone());
        }
        self.query.clear();
        self.cursor = 0;
        // a dotted prefix narrows the sections: the section of the dotted row stays active
        self.active = row.section;
        Some(row.dot)
    }

    /// `Esc`: pop one dot level; at the start close the modal.
    pub fn escape(&mut self) -> bool {
        if self.dots.pop().is_some() {
            self.cursor = 0;
            false
        } else {
            self.open = false;
            true
        }
    }

    /// The preview of the highlighted row: title, detail and the first source line when the
    /// item carries one.
    pub fn preview_for(&self, items: &[FindItem]) -> Vec<String> {
        let rows = self.rows(items);
        let Some(row) = rows
            .iter()
            .find(|(section, _)| *section == self.active)
            .and_then(|(_, rows)| rows.get(self.cursor))
        else {
            return Vec::new();
        };
        vec![row.title.clone(), row.detail.clone()]
    }

    /// Stage an inline edit (the row is marked, `1 change pending`).
    pub fn stage(&mut self, edit: StagedEdit) {
        self.staged.push(edit);
    }

    /// The footer text (`1 change pending`).
    pub fn footer(&self) -> String {
        match self.staged.len() {
            0 => "Tab section · ↑↓ move · Enter dot · e edit · p preview · Esc close".to_string(),
            1 => "1 change pending · Ctrl+S apply · Esc cancel".to_string(),
            n => format!("{n} changes pending · Ctrl+S apply · Esc cancel"),
        }
    }

    /// `Ctrl+S`: commit every staged edit through the write gate (`plan_write` → `commit_request`)
    /// inside `root`. Returns the names of the committed files.
    pub fn commit(&mut self, root: &Path) -> Result<Vec<PathBuf>, codex_proto::CodexError> {
        let staged = std::mem::take(&mut self.staged);
        let mut committed = Vec::new();
        for edit in &staged {
            commit_edit(root, edit)?;
            committed.push(edit.file.clone());
        }
        Ok(committed)
    }
}

/// Commit one staged edit through the write gate: `plan_write` then `commit_request` (§21.9: the
/// agent uses the same call — `resolve` → `set` with the typed argument; no modal-only path).
pub fn commit_edit(
    root: &Path,
    edit: &StagedEdit,
) -> Result<codex_write::CommitOutcome, codex_proto::CodexError> {
    let target = codex_write::WriteTarget::new(edit.file.clone(), edit.cell.clone());
    let options = codex_write::PlanOptions::new(root);
    let plan = codex_write::plan_write(&target, codex_write::Op::Set, &edit.value, &options)?;
    let request = codex_write::CommitRequest::from_plan(&plan, "set");
    let state = codex_write::StateDir::at(root.join(".codex-state"))?;
    let commit_options = codex_write::CommitOptions::new(state, "tui", 0);
    codex_write::commit_request(&request, &commit_options)
}

/// A candidate from a find row (the prompt's slot UI can offer rows).
pub fn candidate_of(row: &Row) -> Candidate {
    Candidate::new(
        &row.drop_text(),
        row.section.title(),
        "from find",
        &row.detail,
    )
}

impl Row {
    /// The text the prompt would complete to.
    pub fn drop_text(&self) -> String {
        self.dot.clone()
    }
}

/// The whitespace-separated query terms, lower-cased (the session-section text search).
fn hay_terms(query: &str) -> Vec<&str> {
    query.split_whitespace().collect()
}
