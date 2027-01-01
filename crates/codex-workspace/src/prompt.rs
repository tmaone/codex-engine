//! The prompt and its slot UI (§14.5; R181, D116): ghost text that Enter never accepts, the popup
//! of at most five candidates with the `2/5` counter, nested slot stepping and the raw escape.

/// One completion candidate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    /// The completion text.
    pub text: String,
    /// The kind (`path`, `flag`, `value`, …).
    pub kind: String,
    /// The source (`installed` · `installable` · `from cell` · `inherited`).
    pub source: String,
    /// The evidence the popup shows beside it.
    pub evidence: String,
}

impl Candidate {
    /// A candidate with kind and source.
    pub fn new(text: &str, kind: &str, source: &str, evidence: &str) -> Self {
        Self {
            text: text.to_string(),
            kind: kind.to_string(),
            source: source.to_string(),
            evidence: evidence.to_string(),
        }
    }
}

/// What a key at the prompt produced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PromptOutcome {
    /// Nothing to do.
    None,
    /// The line was submitted: the **typed** text only — a ghost is never part of it.
    Submit(String),
    /// The ghost or the highlighted candidate was accepted into the line.
    Accepted(String),
    /// The slot was left unfilled (`satisfiable: false`) — the chain waits.
    LeftSlot,
    /// `?` returned to the sentence.
    Escape,
    /// The line was cancelled.
    Cancelled,
}

/// The prompt state: typed input, the ghost, the popup and the slot counter.
#[derive(Debug, Clone)]
pub struct Prompt {
    /// Whether a single strong candidate may be offered as ghost text (`prompt.ghost` in
    /// `workspace.toml`; ORD-196). The popup is unaffected.
    pub ghost_enabled: bool,
    /// The typed input.
    pub input: String,
    /// The slot's candidates (the popup list, at most five visible).
    pub candidates: Vec<Candidate>,
    /// The highlighted candidate.
    pub highlighted: Option<usize>,
    /// The ghost text (the suffix the resolver offers; only when one strong candidate exists).
    pub ghost: Option<String>,
    /// The popup is open.
    pub popup_open: bool,
    /// Extra popup lines (evidence for the highlighted candidate).
    pub popup_evidence: Option<String>,
    /// The ambiguous slot's position among the unresolved slots (the `2/5` counter).
    pub slot_index: usize,
    /// The number of unresolved slots.
    pub slot_total: usize,
    /// The ghost was drawn (for tests and the renderer).
    pub ghost_drawn: bool,
}

/// The most candidates the popup shows at once (§14.5: at most five with a `2/5` counter).
pub const MAX_POPUP: usize = 5;

impl Default for Prompt {
    fn default() -> Self {
        Self {
            ghost_enabled: true,
            input: String::new(),
            candidates: Vec::new(),
            highlighted: None,
            ghost: None,
            popup_open: false,
            popup_evidence: None,
            slot_index: 0,
            slot_total: 0,
            ghost_drawn: false,
        }
    }
}

impl Prompt {
    /// A new empty prompt.
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the current line.
    pub fn set_input(&mut self, input: impl Into<String>) {
        self.input = input.into();
    }

    /// The slot counter text (`2/5`), when a slot is active.
    pub fn counter(&self) -> Option<String> {
        if self.slot_total == 0 {
            None
        } else {
            let index = self.slot_index.min(self.slot_total).max(1);
            Some(format!("{index}/{}", self.slot_total))
        }
    }

    /// Offer candidates for the current slot: one strong candidate becomes ghost text, more than
    /// one opens the popup instead (the top two close → no ghost).
    pub fn offer(&mut self, candidates: Vec<Candidate>) {
        self.candidates = candidates;
        self.highlighted = None;
        self.popup_evidence = None;
        self.popup_open = false;
        self.ghost = None;
        self.ghost_drawn = false;
        // the counter reflects only the current offer (a slot with no candidates has none)
        self.slot_total = 0;
        self.slot_index = 0;
        match self.candidates.len() {
            0 => {}
            1 => {
                let text = self.candidates[0].text.clone();
                if self.ghost_enabled
                    && let Some(suffix) = text.strip_prefix(self.input.as_str())
                    && !suffix.is_empty()
                {
                    self.ghost = Some(suffix.to_string());
                    self.ghost_drawn = true;
                }
            }
            _ => {
                self.popup_open = true;
                self.highlighted = Some(0);
                self.popup_evidence = Some(self.candidates[0].evidence.clone());
                // the counter is the highlighted position among the shown candidates (`1/5`)
                self.slot_total = self.candidates.len().min(MAX_POPUP);
                self.slot_index = 1;
            }
        }
    }

    /// `Ctrl+Space`: reopen the popup for the current candidates (after `Esc` closed it).
    pub fn reopen(&mut self) {
        if self.candidates.is_empty() {
            return;
        }
        if self.ghost.is_some() {
            return;
        }
        if !self.popup_open {
            self.popup_open = true;
            self.highlighted = Some(0);
            self.popup_evidence = Some(self.candidates[0].evidence.clone());
            self.slot_total = self.candidates.len().min(MAX_POPUP);
            self.slot_index = 1;
        }
    }

    /// The line as drawn: the typed input, then the ghost in the muted token.
    pub fn line(&self) -> String {
        match &self.ghost {
            Some(ghost) => format!("{}{ghost}", self.input),
            None => self.input.clone(),
        }
    }

    /// The popup rows visible (at most [`MAX_POPUP`]), with the counter row.
    pub fn popup_rows(&self) -> Vec<String> {
        if !self.popup_open {
            return Vec::new();
        }
        let mut rows: Vec<String> = self
            .candidates
            .iter()
            .take(MAX_POPUP)
            .enumerate()
            .map(|(index, candidate)| {
                let marker = if Some(index) == self.highlighted {
                    "▸"
                } else {
                    " "
                };
                format!(
                    "{marker} {}  {} · {}",
                    candidate.text, candidate.kind, candidate.source
                )
            })
            .collect();
        if let Some(counter) = self.counter() {
            rows.push(counter);
        }
        rows
    }

    /// Type a character: it goes into the input; the ghost is recomputed against the new input
    /// (and dropped when it no longer matches).
    pub fn type_char(&mut self, ch: char) {
        self.input.push(ch);
        if let Some(ghost) = &self.ghost {
            if let Some(suffix) = ghost.strip_prefix(ch) {
                // the typed character consumed the ghost's first character: keep the rest of
                // the ghost, never push it into the typed input (R181: Enter takes only typed)
                if suffix.is_empty() {
                    self.ghost = None;
                    self.ghost_drawn = false;
                } else {
                    self.ghost = Some(suffix.to_string());
                }
            } else {
                self.ghost = None;
                self.ghost_drawn = false;
            }
        }
    }

    /// Backspace one character.
    pub fn backspace(&mut self) {
        self.input.pop();
        self.ghost = None;
        self.ghost_drawn = false;
    }

    /// Accept the ghost into the input.
    pub fn accept_ghost(&mut self) -> PromptOutcome {
        if let Some(ghost) = self.ghost.take() {
            self.input.push_str(&ghost);
            self.ghost_drawn = false;
            return PromptOutcome::Accepted(self.input.clone());
        }
        PromptOutcome::None
    }

    /// Move the popup highlight.
    pub fn move_highlight(&mut self, down: bool) {
        if !self.popup_open || self.candidates.is_empty() {
            return;
        }
        let count = self.candidates.len().min(MAX_POPUP);
        let current = self.highlighted.unwrap_or(0);
        let next = if down {
            (current + 1) % count
        } else {
            (current + count - 1) % count
        };
        self.highlighted = Some(next);
        self.popup_evidence = Some(self.candidates[next].evidence.clone());
        self.slot_total = count;
        self.slot_index = next + 1;
    }

    /// `Tab`: accept the ghost when it is the single strong candidate, else open/cycle the popup
    /// (§14.5: Tab = accept-or-menu).
    pub fn tab(&mut self) -> PromptOutcome {
        if self.ghost.is_some() && !self.popup_open {
            return self.accept_ghost();
        }
        if self.popup_open && !self.candidates.is_empty() {
            self.move_highlight(true);
            return PromptOutcome::None;
        }
        PromptOutcome::None
    }

    /// `Right` (not Alt/Ctrl): accept the ghost to its next component boundary (`/` or space).
    pub fn accept_ghost_component(&mut self) -> PromptOutcome {
        let Some(ghost) = self.ghost.clone() else {
            return PromptOutcome::None;
        };
        let boundary = ghost
            .find(['/', ' ', ','])
            .map(|index| index + 1)
            .unwrap_or(ghost.len());
        self.input.push_str(&ghost[..boundary]);
        let rest = &ghost[boundary..];
        self.ghost = if rest.is_empty() {
            self.ghost_drawn = false;
            None
        } else {
            Some(rest.to_string())
        };
        PromptOutcome::Accepted(self.input.clone())
    }

    /// `Enter` at the popup: accept the **highlighted candidate** (an explicit list choice);
    /// `Enter` with only a ghost: submit the **typed** line — the ghost is never accepted.
    pub fn enter(&mut self) -> PromptOutcome {
        if self.popup_open && !self.candidates.is_empty() {
            let index = self.highlighted.unwrap_or(0).min(self.candidates.len() - 1);
            let chosen = self.candidates[index].text.clone();
            self.input = chosen;
            self.popup_open = false;
            self.ghost = None;
            self.ghost_drawn = false;
            return PromptOutcome::Accepted(self.input.clone());
        }
        // The invariant (R181, D116): Enter takes what was typed; the ghost is discarded.
        self.ghost = None;
        self.ghost_drawn = false;
        self.popup_open = false;
        if self.input.trim().is_empty() {
            return PromptOutcome::None;
        }
        let line = self.input.clone();
        self.input.clear();
        PromptOutcome::Submit(line)
    }

    /// `Esc`: popup → ghost → bare slot; a second `Esc` with nothing open cancels the line.
    pub fn escape(&mut self) -> PromptOutcome {
        if self.popup_open {
            self.popup_open = false;
            self.ghost = None;
            self.ghost_drawn = false;
            return PromptOutcome::None;
        }
        if self.ghost.is_some() {
            self.ghost = None;
            self.ghost_drawn = false;
            return PromptOutcome::None;
        }
        if self.input.is_empty() {
            PromptOutcome::LeftSlot
        } else {
            self.input.clear();
            PromptOutcome::Cancelled
        }
    }

    /// `Ctrl+E`: insert the raw typed value, bypassing candidates.
    pub fn raw(&mut self) -> PromptOutcome {
        self.ghost = None;
        self.ghost_drawn = false;
        self.popup_open = false;
        let line = self.input.clone();
        self.input.clear();
        PromptOutcome::Submit(line)
    }
}
