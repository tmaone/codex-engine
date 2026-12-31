//! Live wiring for the interactive workspace (T181, ORD-177; §21, §22): the bars are computed
//! from the real state (`dir`, `loc`, `clock`, `state`, `fg`, `tree`), the graph pane is drawn
//! from the graph's cells for the current location, the views read the live session store, the
//! journal records every submitted step, and the three metric widgets sample at their cadences
//! inside the loop.
//!
//! The harness ([`run_harness`]) drives the same state machine headlessly — the documented
//! driver for tests and CI.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use codex_graph::Graph;
use codex_journal::catalog;
use codex_journal::record::Kind;
use codex_journal::store;
use codex_journal::writer::{SessionMeta, SessionWriter};
use codex_proto::{CellPath, DataValue, Facet};

use crate::app::{App, Effect};
use crate::cursor::{LocationCursor, abbreviate_home};
use crate::jobs::sheet_lines;
use crate::keys::{Code, Key, Mods};
use crate::metrics::{MetricKind, Sampler, SysSampler};
use crate::prompt::{Candidate, MAX_POPUP};
use crate::pty::{PtySession, Screen};
use crate::render_to_text;
use crate::views::ViewId;

/// The live workspace bindings: the cwd, the session root, the journal writer and the metric
/// sampler, shared by the real terminal loop and the harness.
pub struct Live {
    cwd: String,
    session_root: Option<PathBuf>,
    writer: Option<SessionWriter>,
    graph: Option<Graph>,
    sampler: Box<dyn Sampler>,
    /// The last lines submitted at the prompt (echoed under the graph pane's cells).
    recent: Vec<String>,
    /// A virtual clock (ms) for the harness; `None` reads the wall clock.
    virtual_clock: Option<u64>,
    /// The last error seen while recording or closing the journal.
    pub last_error: Option<String>,
    /// A host program running in the workspace's native pane through the PTY relay (`:git`
    /// starts `lazygit`; T182).
    host: Option<HostRun>,
    /// The last `:command` line recorded, for [`Live::post_command`].
    last_command_line: Option<String>,
    /// The prompt text the last slot offer was computed for (recompute only on change).
    last_slot_input: Option<String>,
}

/// The native pane the git pane runs in.
const HOST_PANE: u32 = 1;

/// A host program running in a pane: its PTY session and the emulated screen.
struct HostRun {
    program: String,
    session: PtySession,
    screen: Screen,
    rows: u16,
    cols: u16,
}

impl std::fmt::Debug for Live {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Live")
            .field("cwd", &self.cwd)
            .field("session_root", &self.session_root)
            .field("session", &self.writer.as_ref().map(SessionWriter::id))
            .field("recent", &self.recent.len())
            .field("last_error", &self.last_error)
            .field(
                "host",
                &self.host.as_ref().map(|host| host.program.as_str()),
            )
            .finish()
    }
}

impl Live {
    /// Start the live bindings: open a journal session under `session_root` (when given) and
    /// take the graph and the production metric sampler.
    pub fn start(
        cwd: impl Into<String>,
        session_root: Option<PathBuf>,
        graph: Option<Graph>,
    ) -> Self {
        let cwd = cwd.into();
        let mut live = Self {
            cwd: cwd.clone(),
            session_root: None,
            writer: None,
            graph,
            sampler: Box::new(SysSampler::new()),
            recent: Vec::new(),
            virtual_clock: None,
            last_error: None,
            host: None,
            last_command_line: None,
            last_slot_input: None,
        };
        if let Some(root) = session_root {
            match SessionWriter::create(&root, SessionMeta::at(cwd)) {
                Ok(writer) => {
                    let _ = store::write_from_writer(&root, &writer);
                    live.session_root = Some(root);
                    live.writer = Some(writer);
                }
                Err(error) => live.last_error = Some(error),
            }
        }
        live
    }

    /// Use a scripted sampler instead of `SysSampler` (tests, the harness).
    pub fn with_sampler(mut self, sampler: Box<dyn Sampler>) -> Self {
        self.sampler = sampler;
        self
    }

    /// Use a virtual clock (ms) instead of the wall clock.
    pub fn with_clock(mut self, ms: u64) -> Self {
        self.virtual_clock = Some(ms);
        self
    }

    /// Set the virtual clock (ms).
    pub fn set_clock(&mut self, ms: u64) {
        self.virtual_clock = Some(ms);
    }

    /// The virtual clock, when one is set.
    pub fn clock_ms(&self) -> Option<u64> {
        self.virtual_clock
    }

    /// The current time in ms: the virtual clock when set, else the wall clock.
    fn now_ms(&self) -> u64 {
        self.virtual_clock
            .unwrap_or_else(codex_journal::time::now_ms)
    }

    /// The open session id, when a journal session was started.
    pub fn session_id(&self) -> Option<&str> {
        self.writer.as_ref().map(SessionWriter::id)
    }

    /// The open session's journal path.
    pub fn session_path(&self) -> Option<&Path> {
        self.writer.as_ref().map(SessionWriter::path)
    }

    /// The cwd the workspace is showing.
    pub fn cwd(&self) -> &str {
        &self.cwd
    }

    /// Wire the initial state: bar values, the graph pane body, the views, the three metric
    /// widgets.
    pub fn wire(&mut self, app: &mut App) {
        // the location cursor (§21.20): the fs notation in the bars and the prompt prefix
        let profile = app.glyph_profile();
        let home = app.home.clone();
        let cursor = LocationCursor::at(self.cwd.clone());
        app.cursor = cursor.clone();
        app.set_value("dir", abbreviate_home(Path::new(&self.cwd), &home));
        app.set_value("loc", cursor.loc_segment(profile, &home));
        app.set_value("clock", clock_text(self.now_ms()));
        app.set_value("state", self.state_text(app));
        app.set_value("fg", self.foreground_text(app));
        let tree = self.tree_summary();
        if !tree.is_empty() {
            app.set_value("tree", tree);
        }
        for kind in [MetricKind::Cpu, MetricKind::Mem, MetricKind::DiskIo] {
            app.metrics.attach(kind);
        }
        self.refresh(app);
        self.refresh_slots(app);
        app.dirty = true;
    }

    /// Refresh the graph pane body and the live views.
    pub fn refresh(&mut self, app: &mut App) {
        let mut lines = self.graph_lines();
        if !self.recent.is_empty() {
            if !lines.is_empty() {
                lines.push(String::new());
            }
            lines.extend(self.recent.iter().cloned());
        }
        lines.push(format!("session {}", self.session_id().unwrap_or("none")));
        app.pane_bodies.insert(1, lines);
        self.refresh_sessions(app);
        let jobs = sheet_lines(&app.jobs);
        app.view_bodies.insert(
            ViewId::Jobs,
            if jobs.is_empty() {
                vec![format!("no jobs ({} running)", app.running_jobs)]
            } else {
                jobs
            },
        );
        let metrics: Vec<String> = app
            .metrics
            .widgets
            .iter()
            .map(|widget| {
                format!(
                    "{} · {} · {} samples",
                    widget.kind.title(),
                    widget.view.name(),
                    widget.samples
                )
            })
            .collect();
        app.view_bodies.insert(
            ViewId::Metrics,
            if metrics.is_empty() {
                vec!["no metric widgets open".to_string()]
            } else {
                metrics
            },
        );
        app.dirty = true;
    }

    /// Refresh the sessions view from the live catalog (closed sessions from the catalog
    /// lines, running sessions from their card slots).
    fn refresh_sessions(&mut self, app: &mut App) {
        let Some(root) = &self.session_root else {
            app.view_bodies.insert(
                ViewId::Sessions,
                vec!["no session root (set CODEX_SESSION_DIR or CODEX_STATE_DIR)".to_string()],
            );
            return;
        };
        let cards = catalog::list(root);
        let lines: Vec<String> = if cards.is_empty() {
            vec![format!("no sessions in {}", root.display())]
        } else {
            cards
                .iter()
                .map(|card| {
                    format!(
                        "@{} {:<6} {} steps · {} · {}",
                        card.id.chars().take(8).collect::<String>(),
                        card.status,
                        card.steps,
                        card.summary_short,
                        card.cwd
                    )
                })
                .collect()
        };
        app.view_bodies.insert(ViewId::Sessions, lines);
    }

    /// The graph pane body: the graph's children of the current location, one line each.
    fn graph_lines(&self) -> Vec<String> {
        let Some(graph) = &self.graph else {
            return vec![format!("{} (no graph)", self.cwd)];
        };
        let escaped = self.cwd.replace('"', "\\\"");
        let Ok(path) = format!("fs.\"{escaped}\"").parse::<CellPath>() else {
            return vec![format!("{} (unaddressable path)", self.cwd)];
        };
        let mut lines = vec![self.cwd.clone()];
        match graph.children(&path) {
            Ok(children) => {
                for cell in children.iter().take(200) {
                    let name = segment_name(&cell.path);
                    let size = cell
                        .facets
                        .value(Facet::Size)
                        .and_then(data_value_int)
                        .unwrap_or(0);
                    let dir = cell.kind == Some(codex_proto::CellKind::Directory);
                    lines.push(if dir {
                        format!("{name}/")
                    } else {
                        format!("{name} {size}")
                    });
                }
                if children.is_empty() {
                    lines.push("(empty)".to_string());
                }
            }
            Err(error) => lines.push(format!("(cannot list: {error})")),
        }
        lines
    }

    /// The `tree` segment: `<n> entries` for the current location.
    fn tree_summary(&self) -> String {
        let Some(graph) = &self.graph else {
            return String::new();
        };
        let escaped = self.cwd.replace('"', "\\\"");
        let Ok(path) = format!("fs.\"{escaped}\"").parse::<CellPath>() else {
            return String::new();
        };
        graph
            .children(&path)
            .map(|children| format!("{} entries", children.len()))
            .unwrap_or_default()
    }

    fn state_text(&self, app: &App) -> String {
        let glyph = app.glyph_profile().focus();
        if app.running_jobs > 0 {
            format!("{glyph} running")
        } else {
            format!("{glyph} idle")
        }
    }

    fn foreground_text(&self, app: &App) -> String {
        app.workspace
            .pane(app.workspace.focus())
            .map(|pane| pane.tabs.active_title().to_string())
            .unwrap_or_else(|| "prompt".to_string())
    }

    /// One tick (at most 1 Hz): the clock and state values, the sessions view, then a metric
    /// sample pass when a widget is due (cpu/mem 1 s, disk io 5 s — the widgets' own cadences).
    pub fn tick(&mut self, app: &mut App, _now: Instant) {
        let clock = clock_text(self.now_ms());
        app.set_value("clock", clock);
        let state = self.state_text(app);
        app.set_value("state", state);
        if app.strip.active == ViewId::Sessions {
            self.refresh_sessions(app);
        }
        let ms = self.now_ms();
        if app.metrics.sample_due(ms, app.metrics.last_ms) {
            app.metrics.sample(&mut *self.sampler, ms);
            app.dirty = true;
        }
    }

    /// A prompt line was submitted: record a `prompt` step in the journal and echo it.
    pub fn submit(&mut self, app: &mut App, line: &str) {
        let line = line.trim();
        if line.is_empty() {
            return;
        }
        self.recent.push(format!("› {line}"));
        if self.recent.len() > 8 {
            let drop = self.recent.len() - 8;
            self.recent.drain(..drop);
        }
        self.record(Kind::Prompt, line.to_string(), app);
        app.set_value("state", self.state_text(app));
    }

    /// A `:command` ran: record the `eval` and its `output` (or `error`).
    pub fn command(&mut self, app: &mut App, line: &str, outcome: &Result<String, String>) {
        self.last_command_line = Some(line.to_string());
        self.record(Kind::Eval, line.to_string(), app);
        match outcome {
            Ok(text) => self.record(Kind::Output, text.trim().to_string(), app),
            Err(error) => self.record(Kind::Error, error.clone(), app),
        }
    }

    /// Offer slot candidates for the prompt's current word (T184; §14.5): the command slot
    /// reads the graph's `bin` children (`installed`), a path slot reads the directory's
    /// children (`from cell`). One strong candidate becomes ghost text, two or more open the
    /// popup (≤ 5 rows with the `n/5` counter); no candidates → no ghost and no popup.
    pub fn refresh_slots(&mut self, app: &mut App) {
        if self.host.is_some() {
            return;
        }
        let input = app.prompt.input.clone();
        if self.last_slot_input.as_deref() == Some(input.as_str()) {
            return;
        }
        self.last_slot_input = Some(input.clone());
        let candidates = self.slot_candidates(&input, app);
        app.prompt.offer(candidates);
        app.dirty = true;
    }

    fn slot_candidates(&self, input: &str, app: &App) -> Vec<Candidate> {
        if input.trim().is_empty() || input.trim_start().starts_with(':') {
            return Vec::new();
        }
        let (head, word) = match input.rsplit_once(' ') {
            Some((head, word)) => (Some(format!("{head} ")), word),
            None => (None, input),
        };
        if word.is_empty() {
            return Vec::new();
        }
        if word.contains('/') {
            return self.path_candidates(word, app);
        }
        if head.is_some() {
            return Vec::new();
        }
        // the command slot: the graph's `bin` children with this prefix
        let Some(graph) = &self.graph else {
            return Vec::new();
        };
        let Ok(root) = "bin".parse::<CellPath>() else {
            return Vec::new();
        };
        let Ok(children) = graph.children(&root) else {
            return Vec::new();
        };
        let mut out: Vec<Candidate> = children
            .iter()
            .filter_map(|cell| {
                let name = segment_name(&cell.path);
                if name.starts_with(word) {
                    Some(Candidate::new(
                        &format!("{name} "),
                        "command",
                        "installed",
                        &format!("bin.{name}"),
                    ))
                } else {
                    None
                }
            })
            .collect();
        out.sort_by(|a, b| a.text.cmp(&b.text));
        out.truncate(MAX_POPUP);
        out
    }

    fn path_candidates(&self, word: &str, app: &App) -> Vec<Candidate> {
        let (dir_part, name_prefix) = word.rsplit_once('/').unwrap_or(("", word));
        let dir = if dir_part.is_empty() { "." } else { dir_part };
        let base = if let Some(rest) = dir.strip_prefix("~/") {
            app.home.join(rest)
        } else if dir == "~" {
            app.home.clone()
        } else if dir.starts_with('/') {
            PathBuf::from(dir)
        } else {
            PathBuf::from(&self.cwd).join(dir)
        };
        let Ok(entries) = std::fs::read_dir(&base) else {
            return Vec::new();
        };
        let mut names: Vec<String> = entries
            .flatten()
            .filter_map(|entry| entry.file_name().into_string().ok())
            .filter(|name| name.starts_with(name_prefix))
            .collect();
        names.sort();
        names.truncate(MAX_POPUP);
        let slot_dir = &word[..word.len() - name_prefix.len()];
        names
            .into_iter()
            .map(|name| {
                let full = base.join(&name);
                let suffix = if full.is_dir() { "/" } else { "" };
                Candidate::new(
                    &format!("{slot_dir}{name}{suffix}"),
                    "path",
                    "from cell",
                    &format!("fs.{}", full.display()),
                )
            })
            .collect()
    }

    /// The git pane trigger (T182): run `lazygit` in the workspace's native pane through the PTY
    /// relay when it is on PATH; absent → a recorded message, never a panic.
    pub fn git_pane(&mut self, app: &mut App) -> bool {
        if self.host.is_some() {
            self.recent
                .push("lazygit is already running in the pane".to_string());
            self.refresh(app);
            return true;
        }
        let Some(program) = which_on_path("lazygit") else {
            self.recent.push(
                "lazygit not found on PATH — install lazygit to open the git pane".to_string(),
            );
            self.refresh(app);
            return false;
        };
        let cols = app.area.width.saturating_sub(2).clamp(40, 160);
        let rows = app.area.height.saturating_sub(6).clamp(8, 60);
        match PtySession::spawn(&[program.to_string_lossy().as_ref()], rows, cols) {
            Ok(session) => {
                self.host = Some(HostRun {
                    program: "lazygit".to_string(),
                    session,
                    screen: Screen::new(rows, cols),
                    rows,
                    cols,
                });
                self.recent.push("git pane: lazygit running".to_string());
                self.pump_host(app);
                true
            }
            Err(error) => {
                self.recent
                    .push(format!("git pane: cannot spawn lazygit: {error}"));
                self.refresh(app);
                false
            }
        }
    }

    /// Whether a host program is running in the pane.
    pub fn host_active(&self) -> bool {
        self.host.is_some()
    }

    /// The host pane size (rows, cols).
    pub fn host_size(&self) -> Option<(u16, u16)> {
        self.host.as_ref().map(|host| (host.rows, host.cols))
    }

    /// Forward input bytes to the running host program.
    pub fn host_input(&mut self, bytes: &[u8]) {
        if let Some(host) = self.host.as_mut() {
            let _ = host.session.write_input(bytes);
        }
    }

    /// Pump the host program's output into its screen and the native pane's body. An exited
    /// program records its code once; the pane keeps its last screen.
    pub fn pump_host(&mut self, app: &mut App) {
        let Some(host) = self.host.as_mut() else {
            return;
        };
        let (bytes, _) = host
            .session
            .pump_into(&mut host.screen, Duration::from_millis(10));
        let exited = host.session.poll_exit();
        let contents = host.screen.contents();
        let program = host.program.clone();
        let mut body: Vec<String> = contents
            .lines()
            .map(|line| line.trim_end().to_string())
            .collect();
        if bytes > 0 {
            app.dirty = true;
        }
        if let Some(code) = exited {
            body.push(format!("{program} exited (code {code})"));
            self.host = None;
            app.dirty = true;
        }
        app.pane_bodies.insert(HOST_PANE, body);
    }

    /// After a `:command` ran: `:git` / `:lazygit` starts the git pane.
    pub fn post_command(&mut self, app: &mut App) {
        if matches!(
            self.last_command_line.as_deref(),
            Some(":git") | Some(":lazygit")
        ) {
            self.last_command_line = None;
            self.git_pane(app);
        }
    }

    fn record(&mut self, kind: Kind, text: String, app: &mut App) {
        let Some(writer) = self.writer.as_mut() else {
            return;
        };
        if let Err(error) = writer.append(kind, "user", Some(text)) {
            self.last_error = Some(error);
        }
        if let Some(root) = &self.session_root {
            let _ = store::write_from_writer(root, writer);
        }
        self.refresh(app);
    }

    /// Close the journal: the card is rewritten, the close footer written, the catalog line and
    /// the derived store updated.
    pub fn close(mut self, outcome: &str) {
        let Some(writer) = self.writer.take() else {
            return;
        };
        let path = writer.path().to_path_buf();
        match writer.close(outcome) {
            Ok(card) => {
                if let Some(root) = &self.session_root {
                    let _ = catalog::append_card_lite(root, &card, &path);
                    let _ = store::write_from_path(root, &path);
                }
            }
            Err(error) => self.last_error = Some(error),
        }
    }
}

fn segment_name(path: &CellPath) -> String {
    match &path.segments.last().map(|segment| &segment.kind) {
        Some(codex_proto::SegmentKind::Key(name)) => name.clone(),
        _ => String::new(),
    }
}

fn data_value_int(value: &DataValue) -> Option<i64> {
    match value {
        DataValue::Int(number) => Some(*number),
        _ => None,
    }
}

/// Look a program up on `$PATH`: the first executable file of that name.
pub fn which_on_path(program: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        let candidate = dir.join(program);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

/// The bytes a key sends to a host program (the VT input encoding).
pub fn key_bytes(key: Key) -> Vec<u8> {
    match key.code {
        Code::Char(ch) => {
            let mut buf = [0u8; 4];
            ch.encode_utf8(&mut buf).as_bytes().to_vec()
        }
        Code::Enter => b"\r".to_vec(),
        Code::Tab => b"\t".to_vec(),
        Code::Backspace => b"\x7f".to_vec(),
        Code::Esc => b"\x1b".to_vec(),
        Code::Up => b"\x1b[A".to_vec(),
        Code::Down => b"\x1b[B".to_vec(),
        Code::Right => b"\x1b[C".to_vec(),
        Code::Left => b"\x1b[D".to_vec(),
        Code::BackTab => b"\x1b[Z".to_vec(),
    }
}

/// `HH:MM` for the clock segment.
pub fn clock_text(ms: u64) -> String {
    let raw = codex_journal::time::hhmm(ms);
    if raw.len() == 4 {
        format!("{}:{}", &raw[..2], &raw[2..])
    } else {
        raw
    }
}

/// A harness step: the script grammar of [`run_harness`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// Type these keys (each char is a literal key, with `\n`, `\t`, `\e`, `\b` escapes).
    Keys(String),
    /// Advance the clock by `ms` and tick the loop.
    Tick(u64),
    /// Run a `:command`.
    Command(String),
    /// Quit the workspace (as `Ctrl+Shift+Q` would).
    Quit,
}

/// Parse a harness script: steps separated by `;`, each `keys:<text>`, `tick:<ms>` or
/// `cmd:<line>`.
pub fn parse_harness(script: &str) -> Vec<Step> {
    let mut steps = Vec::new();
    for token in script.split(';') {
        let token = token.trim();
        if token.is_empty() {
            continue;
        }
        if let Some(text) = token.strip_prefix("keys:") {
            steps.push(Step::Keys(text.to_string()));
        } else if let Some(ms) = token.strip_prefix("tick:") {
            if let Ok(ms) = ms.trim().parse::<u64>() {
                steps.push(Step::Tick(ms));
            }
        } else if let Some(line) = token.strip_prefix("cmd:") {
            steps.push(Step::Command(line.trim().to_string()));
        } else if token == "quit" {
            steps.push(Step::Quit);
        }
    }
    steps
}

fn harness_keys(text: &str) -> Vec<Key> {
    let plain = Mods {
        ctrl: false,
        alt: false,
        shift: false,
    };
    let mut keys = Vec::new();
    let mut chars = text.chars();
    while let Some(ch) = chars.next() {
        // named tokens in braces: `{down}`, `{up}`, `{tab}`, `{enter}`, `{esc}`, `{backtab}`,
        // `{space}`, `{ctrl-space}`, `{ctrl-e}` (the slot-UI navigation keys)
        if ch == '{' {
            let mut name = String::new();
            for next in chars.by_ref() {
                if next == '}' {
                    break;
                }
                name.push(next);
            }
            let key = match name.as_str() {
                "down" => Key::with(Code::Down, plain),
                "up" => Key::with(Code::Up, plain),
                "tab" => Key::with(Code::Tab, plain),
                "backtab" => Key::with(Code::BackTab, plain),
                "enter" => Key::with(Code::Enter, plain),
                "esc" => Key::with(Code::Esc, plain),
                "space" => Key::with(Code::Char(' '), plain),
                "ctrl-space" => Key::with(
                    Code::Char(' '),
                    Mods {
                        ctrl: true,
                        alt: false,
                        shift: false,
                    },
                ),
                "ctrl-e" => Key::with(
                    Code::Char('e'),
                    Mods {
                        ctrl: true,
                        alt: false,
                        shift: false,
                    },
                ),
                "right" => Key::with(Code::Right, plain),
                "left" => Key::with(Code::Left, plain),
                other => {
                    for octet in other.chars() {
                        keys.push(Key::with(Code::Char(octet), plain));
                    }
                    continue;
                }
            };
            keys.push(key);
            continue;
        }
        let code = match ch {
            '\\' => match chars.next() {
                Some('n') => Code::Enter,
                Some('t') => Code::Tab,
                Some('e') => Code::Esc,
                Some('b') => Code::Backspace,
                Some(other) => Code::Char(other),
                None => Code::Char('\\'),
            },
            '\n' => Code::Enter,
            '\t' => Code::Tab,
            other => Code::Char(other),
        };
        keys.push(Key::with(
            code,
            Mods {
                ctrl: false,
                alt: false,
                shift: false,
            },
        ));
    }
    keys
}

/// Run a harness script against a wired app and live bindings; returns whether the script quit
/// the workspace. The same `handle_key` / `tick` / `submit` paths as the terminal loop run.
pub fn run_harness(app: &mut App, live: &mut Live, script: &str) -> bool {
    let mut quit = false;
    for step in parse_harness(script) {
        match step {
            Step::Keys(text) => {
                if live.host_active() {
                    let mut bytes = Vec::new();
                    for key in harness_keys(&text) {
                        bytes.extend(key_bytes(key));
                    }
                    live.host_input(&bytes);
                    live.pump_host(app);
                    continue;
                }
                for key in harness_keys(&text) {
                    let effects = app.handle_key(key, Instant::now());
                    for effect in effects {
                        match effect {
                            Effect::Quit => {
                                quit = true;
                                break;
                            }
                            Effect::Submit(line) => live.submit(app, &line),
                            Effect::PassThrough(_) | Effect::Handover => {}
                        }
                    }
                    let events = std::mem::take(&mut app.command_events);
                    for (line, outcome) in events {
                        live.command(app, &line, &outcome);
                    }
                    live.refresh_slots(app);
                    if quit {
                        break;
                    }
                }
            }
            Step::Tick(ms) => {
                let next = live.clock_ms().unwrap_or_else(codex_journal::time::now_ms) + ms;
                live.set_clock(next);
                live.tick(app, Instant::now());
                live.pump_host(app);
            }
            Step::Command(line) => {
                let command = format!(":{}", line.trim_start_matches(':'));
                let _ = app.run_command(&command);
                let events = std::mem::take(&mut app.command_events);
                for (line, outcome) in events {
                    live.command(app, &line, &outcome);
                }
                live.post_command(app);
                live.pump_host(app);
                live.refresh_slots(app);
            }
            Step::Quit => {
                quit = true;
            }
        }
        if quit {
            break;
        }
    }
    quit
}

/// Render a frame of `width`×`height` after a harness run (the harness output).
pub fn harness_screen(app: &mut App, width: u16, height: u16) -> Result<Vec<String>, String> {
    render_to_text(app, width, height)
}

/// The deadline the live loop waits on: the frame deadline, never more than 1 s apart.
pub fn next_wait(app: &App, now: Instant) -> Duration {
    app.next_deadline(now).unwrap_or(Duration::from_secs(1))
}
