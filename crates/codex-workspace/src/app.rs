//! The workspace state, the key dispatch and the idle deadline (§21.10; NFR17).

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use ratatui::layout::Rect;

use crate::bars::{BarsView, SegmentDef, compose, default_segments};
use crate::depth::{Depth, JOB_ALPHA, Layer};
use crate::find::{FindItem, FindModal};
use crate::glyph_tier::{GlyphTest, GlyphTier};
use crate::glyphs::GlyphProfile;
use crate::jobs::JobRow;
use crate::keys::{Action, Code, Key, Keymap, Mods, Preset, Resolution};
use crate::layout::{Direction, PaneKind, SplitDir, Workspace};
use crate::metrics::MetricSet;
use crate::micro::Engine;
use crate::mouse::{ClickTracker, HitList, MouseEvent, MouseKind, MouseMode};
use crate::prompt::Prompt;
use crate::theme::{ColorDepth, Glyphs, Theme, Themes};
use crate::views::{ViewId, ViewStrip};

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
    /// The glyph tier (nerd → unicode → ascii; §21.13.2).
    pub glyph_tier: GlyphTier,
    /// The `:glyphs test` state while the table is on screen (§21.18.2).
    pub glyph_test: Option<GlyphTest>,
    /// The layers' floats and their z-order (§21.16.1).
    pub depth_state: Depth,
    /// The hit list built during the last render (§21.17).
    pub hits: HitList,
    /// The click-on-release tracker (§21.17).
    pub clicks: ClickTracker,
    /// The mouse reporting mode (`auto` default).
    pub mouse: MouseMode,
    /// The view strip (§21.16.5).
    pub strip: ViewStrip,
    /// Bodies of the non-`work` views (sessions, jobs, metrics, planes).
    pub view_bodies: BTreeMap<ViewId, Vec<String>>,
    /// The plane view state (§10.6, M5.9): sidebar, tree, chain, edit modal.
    pub plan: crate::planview::PlanView,
    /// When the foreground job holding the prompt started (its scrim appears after 100 ms).
    pub job_started: Option<Instant>,
    /// The `depth.job_alpha` override (default 0.35).
    pub job_alpha_setting: Option<f32>,
    /// The current time (updated by keys, mouse and `tick`).
    pub now: Instant,
    /// The outcome of the last `run_command` (for tests and the CLI).
    pub last_command: Option<String>,
    /// Every `:command` that ran, in order, with its outcome (the live loop records them into
    /// the journal — T181).
    pub command_events: Vec<(String, Result<String, String>)>,
    /// The location cursor (§21.20): the graph location and the fs working directory, drawn in
    /// the prompt and the bars (T182).
    pub cursor: crate::cursor::LocationCursor,
    /// The home directory for the cursor's `~` abbreviation.
    pub home: std::path::PathBuf,
    /// The scroll offset of each view body (each view keeps its own state, §21.16.5).
    pub view_scroll: BTreeMap<ViewId, usize>,
    /// The focused row of the jobs sheet (pointer focus).
    pub sheet_selected: Option<usize>,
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
            glyph_tier: GlyphTier::Unicode,
            glyph_test: None,
            depth_state: Depth::new(),
            hits: HitList::new(),
            clicks: ClickTracker::new(),
            mouse: MouseMode::Auto,
            strip: ViewStrip::new(),
            view_bodies: BTreeMap::new(),
            plan: crate::planview::PlanView::from_process_env(
                codex_graph::env_card::CardStore::seed(),
                codex_proto::home::config_root(&codex_proto::home::env_lookup)
                    .map(|resolved| resolved.dir)
                    .unwrap_or_else(|| std::path::PathBuf::from(".")),
                codex_proto::home::config_root(&codex_proto::home::env_lookup)
                    .map(|resolved| resolved.dir)
                    .unwrap_or_else(|| std::path::PathBuf::from("."))
                    .join("config.toml"),
            ),
            job_started: None,
            job_alpha_setting: None,
            now: Instant::now(),
            last_command: None,
            command_events: Vec::new(),
            cursor: crate::cursor::LocationCursor::default(),
            home: std::env::var("HOME")
                .map(std::path::PathBuf::from)
                .unwrap_or_else(|_| std::path::PathBuf::from(".")),
            view_scroll: BTreeMap::new(),
            sheet_selected: None,
        }
    }

    /// The render profile: the ASCII tier when the tier or the theme says so, else Unicode.
    pub fn glyph_profile(&self) -> GlyphProfile {
        if self.theme.ascii_glyphs {
            GlyphProfile::Ascii
        } else {
            self.glyph_tier.profile()
        }
    }

    /// Switch the glyph tier (the theme's ASCII flag follows the tier).
    pub fn set_glyph_tier(&mut self, tier: GlyphTier) {
        self.glyph_tier = tier;
        let mut theme = self.theme.clone();
        match tier {
            GlyphTier::Ascii => {
                theme = theme.with_ascii_glyphs();
            }
            GlyphTier::Nerd | GlyphTier::Unicode => {
                theme.ascii_glyphs = false;
                theme.glyphs = Glyphs::UNICODE;
            }
        }
        self.theme = theme;
        self.dirty = true;
    }

    /// A foreground job took the prompt at `now` (§21.16.3).
    pub fn job_started(&mut self, now: Instant) {
        self.job_started = Some(now);
        self.now = now;
        self.dirty = true;
    }

    /// The foreground job finished: the grid returns to full strength at once.
    pub fn job_finished(&mut self) {
        self.job_started = None;
        self.dirty = true;
    }

    /// `depth.job_alpha` (default 0.35).
    pub fn job_alpha(&self) -> f32 {
        self.job_alpha_setting.unwrap_or(JOB_ALPHA)
    }

    /// Whether the foreground-job scrim is active at `now`: the job must hold the prompt and the
    /// wait must have outlasted 100 ms so a quick command does not flash (§21.16.3).
    pub fn job_scrim_active(&self, now: Instant) -> bool {
        self.job_started.is_some_and(|started| {
            now.saturating_duration_since(started)
                >= Duration::from_millis(crate::depth::JOB_SCRIM_DELAY_MS)
        })
    }

    /// Advance the clock (the interactive loop calls this each tick).
    pub fn tick(&mut self, now: Instant) {
        self.now = now;
    }

    /// Run a `:command` line from the prompt or a palette (`:glyphs test`, `:glyphs <tier>`,
    /// `:glyphs icons|boxes`, `:theme <name>`, `:view <name>`, `:work`).
    pub fn run_command(&mut self, line: &str) -> Result<String, String> {
        let trimmed = line.trim();
        let outcome: Result<String, String> = if trimmed == ":glyphs test" {
            let test = GlyphTest::start(self.glyph_tier);
            let proposed = test.proposed;
            self.glyph_test = Some(test);
            self.set_glyph_tier(proposed);
            Ok(format!("glyphs test: proposed {}", proposed.name()))
        } else if let Some(rest) = trimmed.strip_prefix(":glyphs ") {
            let rest = rest.trim();
            match rest {
                "icons" => match self.glyph_test_answer(true) {
                    Some(tier) => Ok(format!("glyphs: {}", tier.name())),
                    None => Err("no glyphs test is running".to_string()),
                },
                "boxes" => match self.glyph_test_answer(false) {
                    Some(tier) => Ok(format!("glyphs: {}", tier.name())),
                    None => Err("no glyphs test is running".to_string()),
                },
                other => match GlyphTier::parse(other) {
                    Some(tier) => {
                        self.glyph_test = None;
                        self.set_glyph_tier(tier);
                        Ok(format!("glyphs: {}", tier.name()))
                    }
                    None => Err(format!("unknown glyph tier: {other}")),
                },
            }
        } else if let Some(rest) = trimmed.strip_prefix(":theme ") {
            let name = rest.trim();
            match Theme::builtin(name) {
                Some(mut theme) => {
                    if self.glyph_tier == GlyphTier::Ascii {
                        theme = theme.with_ascii_glyphs();
                    }
                    self.theme = theme;
                    self.dirty = true;
                    Ok(format!("theme: {name}"))
                }
                None => Err(format!("unknown theme: {name}")),
            }
        } else if let Some(rest) = trimmed.strip_prefix(":view ") {
            match ViewId::parse(rest) {
                Some(view) => {
                    self.strip.set_active(view);
                    self.dirty = true;
                    Ok(format!("view: {}", view.name()))
                }
                None => Err(format!("unknown view: {}", rest.trim())),
            }
        } else if trimmed == ":work" {
            self.strip.set_active(ViewId::Work);
            self.dirty = true;
            Ok("view: work".to_string())
        } else if trimmed == ":git" || trimmed == ":lazygit" {
            // the git pane trigger: the live loop runs lazygit in the pane through the PTY relay
            Ok("git pane: lazygit".to_string())
        } else {
            Err(format!("unknown command: {trimmed}"))
        };
        match &outcome {
            Ok(line) => self.last_command = Some(line.clone()),
            Err(error) => self.last_command = Some(error.clone()),
        }
        self.command_events
            .push((trimmed.to_string(), outcome.clone()));
        self.dirty = true;
        outcome
    }

    /// Answer the `:glyphs test` question (icons seen or boxes seen): picks the tier, closes the
    /// table and returns the chosen tier (§21.18.2 "the user's answer is final").
    /// Route one key to the plane view; returns whether the key was consumed. `Ctrl+S` commits
    /// the staged plane edits through the write gate (§10.6) — the refusal is shown in the modal
    /// and `Ctrl+Y` consents to an outside-root write.
    pub fn handle_plan_key(&mut self, key: Key) -> bool {
        let action = self.plan.handle_key(&key);
        match action {
            crate::planview::PlanAction::None => true,
            crate::planview::PlanAction::Stage(staged) => {
                self.plan.message = self
                    .plan
                    .message
                    .clone()
                    .or_else(|| Some(format!("staged env.{}@{}", staged.var, staged.plane)));
                true
            }
            crate::planview::PlanAction::Cancel => {
                self.plan.staged.clear();
                self.plan.message = Some("cancelled: staged edits dropped".to_string());
                true
            }
            crate::planview::PlanAction::Message(text) => {
                self.plan.message = Some(text);
                true
            }
            crate::planview::PlanAction::Save => {
                self.save_plan_edits();
                true
            }
        }
    }

    /// Commit the staged plane edits through the write gate. A refusal is kept in the edit modal
    /// (nothing is silently dropped: the user sees the gate's error and can consent).
    pub fn save_plan_edits(&mut self) {
        if self.plan.staged.is_empty() {
            self.plan.message = Some("nothing staged".to_string());
            return;
        }
        let allow_outside = self
            .plan
            .edit
            .as_ref()
            .map(|edit| edit.consent)
            .unwrap_or(false);
        let root = self.plan.root.clone();
        match crate::planview::save_staged(&root, &self.plan.staged, allow_outside, "tui") {
            Ok(files) => {
                let names: Vec<String> = files
                    .iter()
                    .map(|file| file.display().to_string())
                    .collect();
                // the plane now holds the values the gate committed
                let edits = std::mem::take(&mut self.plan.staged);
                for edit in &edits {
                    self.plan.set.add(
                        &edit.plane,
                        &edit.var,
                        Some(&edit.value),
                        &format!("{} (env.{})", edit.file.display(), edit.var),
                    );
                }
                self.plan.edit = None;
                self.plan.reload();
                self.plan.message = Some(format!("saved through the gate: {}", names.join(", ")));
            }
            Err(refusal) => {
                if let Some(edit) = self.plan.edit.as_mut() {
                    edit.refusal = Some(refusal.clone());
                }
                self.plan.message = Some(format!("refused: {refusal}"));
            }
        }
    }

    /// Replace the plane view (the CLI builds it from a `--planes` fixture or the process env).
    pub fn set_plan(&mut self, plan: crate::planview::PlanView) {
        self.plan = plan;
        self.dirty = true;
    }

    pub fn glyph_test_answer(&mut self, icons: bool) -> Option<GlyphTier> {
        let test = self.glyph_test.as_mut()?;
        let chosen = test.answer(icons);
        self.glyph_test = None;
        self.set_glyph_tier(chosen);
        self.last_command = Some(format!("glyphs: {}", chosen.name()));
        Some(chosen)
    }

    /// Cancel the glyphs test, restoring the previous tier.
    pub fn glyph_test_cancel(&mut self) {
        if let Some(test) = self.glyph_test.take() {
            self.set_glyph_tier(test.previous);
        }
    }

    /// Add a floating job pane in the `dock` layer.
    pub fn add_job_float(
        &mut self,
        id: impl Into<String>,
        title: impl Into<String>,
        body: Vec<String>,
    ) {
        self.depth_state.add_float(id, title, Layer::Dock, body);
        self.dirty = true;
    }

    /// Switch the active view.
    pub fn switch_view(&mut self, view: ViewId) {
        self.strip.set_active(view);
        self.dirty = true;
    }

    /// Handle one pointer event: press/drag/release tracking, the hit list, the click-on-release
    /// rule and the raise/dismiss policy of §21.17.
    pub fn handle_mouse(&mut self, event: MouseEvent, now: Instant) -> Vec<Effect> {
        self.now = now;
        self.dirty = true;
        let mut effects = Vec::new();
        match event.kind {
            MouseKind::Down => {
                let hit = self
                    .hits
                    .hit_test(event.x, event.y)
                    .map(|hit| hit.id.clone());
                self.clicks.press(event.x, event.y, hit);
            }
            MouseKind::Drag => self.clicks.drag(event.x, event.y),
            MouseKind::Up => {
                let hit = self
                    .hits
                    .hit_test(event.x, event.y)
                    .map(|hit| hit.id.clone());
                if let Some(id) = self.clicks.release(hit) {
                    self.dispatch_click(&id, now, &mut effects);
                }
            }
            MouseKind::WheelUp | MouseKind::WheelDown => {
                let down = matches!(event.kind, MouseKind::WheelDown);
                if self.sheet_open {
                    let count = self.jobs.len();
                    if count > 0 {
                        let current = self.sheet_selected.unwrap_or(0);
                        let next = if down {
                            (current + 1).min(count - 1)
                        } else {
                            current.saturating_sub(1)
                        };
                        self.sheet_selected = Some(next);
                    }
                } else if self.find.open {
                    let counts: Vec<(crate::find::Section, usize)> = self
                        .find
                        .rows(&self.find_items)
                        .into_iter()
                        .map(|(section, rows)| (section, rows.len()))
                        .collect();
                    self.find.move_cursor(down, &counts);
                } else if self.strip.active != ViewId::Work {
                    // the wheel scrolls the view body (3 lines a notch, clamped to the body)
                    let view = self.strip.active;
                    let total = self.view_bodies.get(&view).map(Vec::len).unwrap_or(0);
                    let current = self.view_scroll.get(&view).copied().unwrap_or(0);
                    let next = if down {
                        (current + 3).min(total.saturating_sub(1))
                    } else {
                        current.saturating_sub(3)
                    };
                    self.view_scroll.insert(view, next);
                }
            }
        }
        effects
    }

    fn dispatch_click(&mut self, id: &str, now: Instant, _effects: &mut Vec<Effect>) {
        // a modal: a click inside it is the modal's own; a click outside it is the backdrop
        // action when the modal dismisses on outside clicks (§21.17 "Raising")
        let modal_open = self.find.open || self.sheet_open || self.glyph_test.is_some();
        if modal_open {
            // a click inside the modal focuses the clicked row/field (T182 pointer completeness)
            if let Some(rest) = id.strip_prefix("modal:find:") {
                if let Some((section, index)) = rest.split_once(':') {
                    if let Some(section) = crate::find::Section::from_id(section) {
                        self.find.active = section;
                    }
                    if let Ok(index) = index.parse::<usize>() {
                        self.find.cursor = index;
                    }
                    self.dirty = true;
                }
                return;
            }
            if let Some(rest) = id.strip_prefix("modal:jobs:") {
                if let Ok(index) = rest.parse::<usize>() {
                    self.sheet_selected = Some(index);
                    self.dirty = true;
                }
                return;
            }
            if id.starts_with("modal:") {
                return;
            }
            if self.glyph_test.is_some() {
                self.glyph_test_cancel();
                return;
            }
            if self.find.open {
                // find dismisses on an outside click: one Escape (pop the dot, else close)
                self.find.escape();
                return;
            }
            if self.sheet_open {
                self.sheet_open = false;
                return;
            }
            return;
        }
        // a dimmed grid swallows clicks while the foreground job scrim is up (§21.16.3)
        if self.job_scrim_active(now) && (id.starts_with("pane:") || id.starts_with("pane-area:")) {
            return;
        }
        if let Some(rest) = id.strip_prefix("float:") {
            self.depth_state.raise(rest);
        } else if let Some(rest) = id.strip_prefix("pane:") {
            if let Ok(pane) = rest.parse::<u32>() {
                self.workspace.set_focus(pane);
            }
        } else if let Some(rest) = id.strip_prefix("view:") {
            if let Ok(digit) = rest.parse::<u8>() {
                self.strip.select_digit(digit);
            } else if let Some(view) = ViewId::parse(rest) {
                self.strip.set_active(view);
            }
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
        self.now = now;
        self.dirty = true;
        let mut effects = Vec::new();
        // the glyphs test takes the keyboard while its table is on screen
        if self.glyph_test.is_some() {
            match key.code {
                Code::Char('i') | Code::Enter => {
                    self.glyph_test_answer(true);
                }
                Code::Char('a') => {
                    self.glyph_test_answer(false);
                }
                Code::Esc => self.glyph_test_cancel(),
                _ => {}
            }
            return effects;
        }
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
        // the plane view (M5.9): plain keys and its two chords go to it while the tab is active
        if self.strip.active == ViewId::Planes
            && crate::planview::is_plan_key(&key)
            && self.handle_plan_key(key)
        {
            return effects;
        }
        let host = self.host_focus();
        // the slot UI owns its navigation keys while the prompt pane has focus (§14.5):
        // Tab accepts the ghost or cycles the popup, arrows move the highlight, Esc steps back
        // (never the global next-pane binding)
        if !host
            && self.workspace.focus_kind() == PaneKind::Prompt
            && !key.mods.ctrl
            && !key.mods.alt
            && (matches!(key.code, Code::Tab | Code::BackTab | Code::Up | Code::Down)
                || (key.code == Code::Esc
                    && (self.prompt.popup_open || self.prompt.ghost.is_some())))
        {
            if let Some(effect) = self.handle_prompt_key(key) {
                effects.push(effect);
            }
            return effects;
        }
        // Ctrl+C at the prompt leaves the workspace cleanly (the journal footer is written on
        // quit); in a host pane it is the interrupt that always reaches the program (R47)
        if crate::keys::is_interrupt(key) && !host {
            effects.push(Effect::Quit);
            return effects;
        }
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
                Action::ViewDigit(digit) => {
                    self.strip.select_digit(digit);
                }
                Action::ViewNext => {
                    self.strip.next_view();
                }
                Action::ViewPrev => {
                    self.strip.prev_view();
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

    /// A submitted prompt line: `:commands` run in the workspace, anything else becomes an
    /// `Effect::Submit` for the caller (the session writer).
    fn submit_line(&mut self, line: String) -> Option<Effect> {
        if line.trim_start().starts_with(':') {
            let _ = self.run_command(&line);
            None
        } else {
            Some(Effect::Submit(line))
        }
    }

    fn handle_prompt_key(&mut self, key: Key) -> Option<Effect> {
        match key.code {
            Code::Char(ch) if !key.mods.ctrl && !key.mods.alt => {
                self.prompt.type_char(ch);
                None
            }
            Code::Char('e') if key.mods.ctrl => match self.prompt.raw() {
                crate::prompt::PromptOutcome::Submit(line) => self.submit_line(line),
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
            Code::BackTab => {
                self.prompt.move_highlight(false);
                None
            }
            Code::Up => {
                self.prompt.move_highlight(false);
                None
            }
            Code::Down => {
                self.prompt.move_highlight(true);
                None
            }
            Code::Char(' ') if key.mods.ctrl => {
                // Ctrl+Space reopens the popup for the current candidates
                self.prompt.reopen();
                None
            }
            Code::Right => {
                self.prompt.accept_ghost_component();
                None
            }
            Code::Enter => match self.prompt.enter() {
                crate::prompt::PromptOutcome::Submit(line) => self.submit_line(line),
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
