//! The workspace state, the key dispatch and the idle deadline (§21.10; NFR17).

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use ratatui::layout::Rect;

use crate::bars::{BarsView, SegmentDef, compose, default_segments};
use crate::find::{FindItem, FindModal};
use crate::jobs::JobRow;
use crate::keys::{Action, Code, Key, Keymap, Mods, Preset, Resolution};
use crate::layout::{Direction, PaneKind, SplitDir, Workspace};
use crate::metrics::MetricSet;
use crate::micro::Engine;
use crate::prompt::Prompt;
use crate::theme::{ColorDepth, Theme, Themes};

/// The motion setting (§21.10: `full` | `reduced` | `none`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motion {
    Full,
    Reduced,
    None,
}

impl Motion {
    /// Parse a config value.
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "full" => Some(Motion::Full),
            "reduced" => Some(Motion::Reduced),
            "none" => Some(Motion::None),
            _ => None,
        }
    }
}

/// A side effect of a key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    /// Bytes for the focused host program.
    PassThrough(Vec<u8>),
    /// Leave the workspace.
    Quit,
    /// Suspend the workspace and hand the terminal to the host pane (§21.5).
    Handover,
    /// A line was submitted at the prompt.
    Submit(String),
}

/// The workspace application state.
#[derive(Debug)]
pub struct App {
    /// The layout tree.
    pub workspace: Workspace,
    /// The theme.
    pub theme: Theme,
    /// The colour depth.
    pub depth: ColorDepth,
    /// The keymap.
    pub keymap: Keymap,
    /// `Ctrl+g` lock: every key goes to the focused program.
    pub locked: bool,
    /// The segment definitions.
    pub segments: Vec<SegmentDef>,
    /// The segment values by id.
    pub values: BTreeMap<String, String>,
    /// The prompt.
    pub prompt: Prompt,
    /// The find modal.
    pub find: FindModal,
    /// The find data.
    pub find_items: Vec<FindItem>,
    /// The micro-pane engine.
    pub micro: Engine,
    /// The job rows.
    pub jobs: Vec<JobRow>,
    /// The jobs sheet is open.
    pub sheet_open: bool,
    /// The handover request for a host pane, when one was raised.
    pub handover: Option<String>,
    /// A repaint is needed (input, event or a changed value).
    pub dirty: bool,
    /// Frames painted.
    pub frames: u64,
    /// The last input time.
    pub last_input: Instant,
    /// Running jobs (drives the 100 ms class).
    pub running_jobs: usize,
    /// Motion setting.
    pub motion: Motion,
    /// The last grid area (updated on every paint).
    pub area: Rect,
    /// Pane body lines drawn inside a pane (host screens, native views).
    pub pane_bodies: BTreeMap<u32, Vec<String>>,
    /// The last painted snapshot of the bars (the redraw-on-change check).
    pub last_bars: Option<String>,
    /// The write-gate root for `Ctrl+S` commits of staged find edits.
    pub find_stage_root: std::path::PathBuf,
    /// The metric widget dock (§21.14): cpu, mem, disk io — sampled only while open.
    pub metrics: MetricSet,
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}

impl App {
    /// A new workspace: default theme, the `codex` keymap, the default segments.
    pub fn new() -> Self {
        Self {
            workspace: Workspace::new(),
            theme: Theme::builtin("catppuccin-mocha").unwrap_or_else(Themes::terminal),
            depth: ColorDepth::TrueColor,
            keymap: Keymap::default(),
            locked: false,
            segments: default_segments(),
            values: BTreeMap::new(),
            prompt: Prompt::new(),
            find: FindModal::new(),
            find_items: Vec::new(),
            micro: Engine::new(),
            jobs: Vec::new(),
            sheet_open: false,
            handover: None,
            dirty: true,
            frames: 0,
            last_input: Instant::now(),
            running_jobs: 0,
            motion: Motion::Full,
            area: Rect::new(0, 0, 80, 24),
            pane_bodies: BTreeMap::new(),
            last_bars: None,
            find_stage_root: std::path::PathBuf::from("."),
            metrics: MetricSet::new(),
        }
    }

    /// Use a preset keymap.
    pub fn with_preset(mut self, preset: Preset) -> Self {
        self.keymap = Keymap::new(preset);
        self
    }

    /// Set a segment value; a changed value marks a repaint, an equal one does not (§21.7.1).
    pub fn set_value(&mut self, id: &str, value: impl Into<String>) {
        let value = value.into();
        if self.values.get(id) != Some(&value) {
            self.values.insert(id.to_string(), value);
            self.dirty = true;
        }
    }

    /// The composed bars for the current area.
    pub fn bars_view(&self) -> BarsView {
        compose(
            &self.segments,
            &self.values,
            self.area.width,
            self.area.height,
        )
    }

    /// A frame was painted: clear `dirty` and count it.
    pub fn painted(&mut self) {
        self.frames += 1;
        self.dirty = false;
        let view = self.bars_view();
        self.last_bars = Some(format!("{:?}|{:?}", view.top, view.bottom));
    }

    /// Whether a paint is needed: an explicit dirty flag, or a bar whose displayed text changed
    /// (the redraw-on-change rule of §21.7.1).
    pub fn needs_paint(&self) -> bool {
        if self.dirty {
            return true;
        }
        let view = self.bars_view();
        self.last_bars
            .as_deref()
            .is_none_or(|last| last != format!("{:?}|{:?}", view.top, view.bottom))
    }

    /// The next loop deadline (§21.10): `None` when nothing is due.
    ///
    /// * input/events set `dirty` → 0 (paint now);
    /// * a running job → 100 ms (progress);
    /// * idle → 1 s (the tick that re-reads changed values); the loop then repaints only when a
    ///   displayed value actually differs.
    pub fn next_deadline(&self, now: Instant) -> Option<Duration> {
        if self.needs_paint() {
            return Some(Duration::ZERO);
        }
        if self.running_jobs > 0 {
            return Some(Duration::from_millis(100));
        }
        if self.motion == Motion::None {
            return Some(Duration::from_secs(1));
        }
        let _ = now;
        Some(Duration::from_secs(1))
    }

    fn host_focus(&self) -> bool {
        self.workspace.focus_kind() == PaneKind::Host
    }

    /// Handle one key. Returns the effects it produced.
    pub fn handle_key(&mut self, key: Key, now: Instant) -> Vec<Effect> {
        self.last_input = now;
        self.dirty = true;
        let mut effects = Vec::new();
        // the find modal takes the keyboard while it is open
        if self.find.open {
            self.handle_find_key(key);
            return effects;
        }
        // the jobs sheet: Esc / Ctrl+Shift+J closes
        if self.sheet_open {
            if matches!(key.code, Code::Esc) || is_jobs_sheet(key) {
                self.sheet_open = false;
            }
            return effects;
        }
        let host = self.host_focus();
        match self.keymap.resolve(key, host, self.locked) {
            Resolution::PassThrough => {
                if host {
                    effects.push(Effect::PassThrough(key_bytes(key)));
                } else if let Some(effect) = self.handle_prompt_key(key) {
                    effects.push(effect);
                }
            }
            Resolution::PrefixPending | Resolution::Literal => {}
            Resolution::Action(action) => match action {
                Action::NextPane => self.workspace.focus_next(),
                Action::PrevPane => self.workspace.focus_prev(),
                Action::FocusDir(dir) => {
                    self.workspace.focus_dir(self.area, dir);
                }
                Action::ResizeDir(dir) => {
                    self.workspace.resize_focused(self.area, dir, 0.05);
                }
                Action::Zoom => self.workspace.zoom_toggle(),
                Action::Find => self.find.open(),
                Action::JobsSheet => self.sheet_open = true,
                Action::Handover => effects.push(Effect::Handover),
                Action::LockToggle => self.locked = !self.locked,
                Action::Quit => effects.push(Effect::Quit),
                Action::SplitHorizontal => {
                    self.workspace
                        .split_focused(SplitDir::Horizontal, PaneKind::Native, "view");
                }
                Action::SplitVertical => {
                    self.workspace
                        .split_focused(SplitDir::Vertical, PaneKind::Host, "host");
                }
                Action::CloseOrPrompt => {
                    if !self.workspace.close_focused() {
                        let order = self.workspace.order();
                        if let Some(prompt) = order.iter().find(|id| {
                            self.workspace.pane(**id).map(|pane| pane.kind)
                                == Some(PaneKind::Prompt)
                        }) {
                            self.workspace.set_focus(*prompt);
                        }
                    }
                }
                Action::QuoteNext
                | Action::RecallPalette
                | Action::CommandPalette
                | Action::Help => {}
            },
        }
        effects
    }

    fn handle_find_key(&mut self, key: Key) {
        let mods = key.mods;
        match (key.code, mods.ctrl, mods.shift) {
            (Code::Esc, ..) => {
                self.find.escape();
            }
            (Code::Tab, false, _) => self.find.next_section(),
            (Code::BackTab, ..) => self.find.prev_section(),
            (Code::Enter, false, _) => {
                let _ = self.find.enter(&self.find_items);
            }
            (Code::Up, ..) => self.find.move_cursor(false, &self.section_counts()),
            (Code::Down, ..) => self.find.move_cursor(true, &self.section_counts()),
            (Code::Backspace, ..) => self.find.backspace(),
            (Code::Char('s'), true, _) => {
                let root = self.find_stage_root.clone();
                let _ = self.find.commit(&root);
            }
            (Code::Char(ch), false, false) => self.find.type_char(ch),
            _ => {}
        }
    }

    fn section_counts(&self) -> Vec<(crate::find::Section, usize)> {
        self.find
            .rows(&self.find_items)
            .into_iter()
            .map(|(section, rows)| (section, rows.len()))
            .collect()
    }

    fn handle_prompt_key(&mut self, key: Key) -> Option<Effect> {
        match key.code {
            Code::Char(ch) if !key.mods.ctrl && !key.mods.alt => {
                self.prompt.type_char(ch);
                None
            }
            Code::Char('e') if key.mods.ctrl => match self.prompt.raw() {
                crate::prompt::PromptOutcome::Submit(line) => Some(Effect::Submit(line)),
                _ => None,
            },
            Code::Backspace => {
                self.prompt.backspace();
                None
            }
            Code::Tab => {
                self.prompt.tab();
                None
            }
            Code::Right => {
                self.prompt.accept_ghost_component();
                None
            }
            Code::Enter => match self.prompt.enter() {
                crate::prompt::PromptOutcome::Submit(line) => Some(Effect::Submit(line)),
                _ => None,
            },
            Code::Esc => {
                let _ = self.prompt.escape();
                None
            }
            _ => None,
        }
    }
}

fn is_jobs_sheet(key: Key) -> bool {
    key.code == Code::Char('j')
        && key.mods
            == Mods {
                ctrl: true,
                alt: false,
                shift: true,
            }
}

/// Encode a key as the bytes a program expects (basic xterm encoding).
pub fn key_bytes(key: Key) -> Vec<u8> {
    match key.code {
        Code::Char('c') if key.mods.ctrl => vec![0x03],
        Code::Char('d') if key.mods.ctrl => vec![0x04],
        Code::Char('g') if key.mods.ctrl => vec![0x07],
        Code::Char('a') if key.mods.ctrl => vec![0x01],
        Code::Char('e') if key.mods.ctrl => vec![0x05],
        Code::Char('u') if key.mods.ctrl => vec![0x15],
        Code::Char('l') if key.mods.ctrl => vec![0x0c],
        Code::Char(ch) if key.mods.alt => {
            let mut out = vec![0x1b];
            let mut buf = [0u8; 4];
            out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
            out
        }
        Code::Char(ch) => {
            let mut buf = [0u8; 4];
            ch.encode_utf8(&mut buf).as_bytes().to_vec()
        }
        Code::Tab => vec![0x09],
        Code::BackTab => b"\x1b[Z".to_vec(),
        Code::Enter => vec![0x0d],
        Code::Esc => vec![0x1b],
        Code::Backspace => vec![0x7f],
        Code::Left => b"\x1b[D".to_vec(),
        Code::Right => b"\x1b[C".to_vec(),
        Code::Up => b"\x1b[A".to_vec(),
        Code::Down => b"\x1b[B".to_vec(),
    }
}

/// Direction helper for the app layer.
pub fn direction_delta(dir: Direction) -> f32 {
    match dir {
        Direction::Left | Direction::Up => -0.05,
        Direction::Right | Direction::Down => 0.05,
    }
}
