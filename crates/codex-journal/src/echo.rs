//! The submission echo (§21.15; C29, D50): the echo block of one submitted line — left gutter
//! (operation symbols), the main column (statement + output), right gutter (time, duration,
//! non-zero exit), redacted by the single scrubber.

use codex_redact::SecretScrubber;

/// `echo = "compact" | "full" | "off"` (§21.15).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EchoMode {
    Compact,
    Full,
    Off,
}

impl EchoMode {
    /// Parse a config value.
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "compact" => Some(EchoMode::Compact),
            "full" => Some(EchoMode::Full),
            "off" => Some(EchoMode::Off),
            _ => None,
        }
    }

    /// The config name.
    pub const fn name(self) -> &'static str {
        match self {
            EchoMode::Compact => "compact",
            EchoMode::Full => "full",
            EchoMode::Off => "off",
        }
    }
}

/// `gutter.time = "full" | "duration" | "off"` (§21.15, v3.9).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GutterTime {
    Full,
    Duration,
    Off,
}

impl GutterTime {
    /// Parse a config value.
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "full" => Some(GutterTime::Full),
            "duration" => Some(GutterTime::Duration),
            "off" => Some(GutterTime::Off),
            _ => None,
        }
    }
}

/// The glyph tier of the echo (the `ascii` profile swaps every non-ASCII mark).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EchoGlyphs {
    Unicode,
    Ascii,
}

impl EchoGlyphs {
    fn input(self) -> &'static str {
        match self {
            EchoGlyphs::Unicode => "›",
            EchoGlyphs::Ascii => ">",
        }
    }

    fn ok(self) -> &'static str {
        match self {
            EchoGlyphs::Unicode => "✔",
            EchoGlyphs::Ascii => "v",
        }
    }

    fn fail(self) -> &'static str {
        match self {
            EchoGlyphs::Unicode => "✖",
            EchoGlyphs::Ascii => "x",
        }
    }

    fn skipped(self) -> &'static str {
        match self {
            EchoGlyphs::Unicode => "⊘",
            EchoGlyphs::Ascii => "o",
        }
    }

    fn running(self) -> &'static str {
        match self {
            EchoGlyphs::Unicode => "⧗",
            EchoGlyphs::Ascii => ":",
        }
    }

    fn dot(self) -> &'static str {
        match self {
            EchoGlyphs::Unicode => "·",
            EchoGlyphs::Ascii => "-",
        }
    }

    fn dash(self) -> &'static str {
        match self {
            EchoGlyphs::Unicode => "—",
            EchoGlyphs::Ascii => "-",
        }
    }
}

/// One submitted line and its result, as the echo sees it.
#[derive(Debug, Clone)]
pub struct EchoInput {
    /// The step's `seq` (rendered `#12` in the compact line).
    pub seq: u64,
    /// The submission time text (`12:04:31`).
    pub time: String,
    /// The cwd (`~/codex-engine` as the prompt shows it).
    pub cwd: String,
    /// The command, verbatim.
    pub verb: String,
    /// The output rows.
    pub output: Vec<String>,
    /// The duration in milliseconds.
    pub dur_ms: u64,
    /// The exit code, when the step has one.
    pub exit: Option<i32>,
    /// The end clock, when the run took 60 s or longer.
    pub end_time: Option<String>,
    /// Whether the step was skipped.
    pub skipped: bool,
    /// Whether the step is still running (the `⧗` glyph, no result row yet).
    pub running: bool,
    /// The pid, shell and branch (full form only).
    pub pid: Option<u32>,
    pub shell: Option<String>,
    pub branch: Option<String>,
    /// The echo mode.
    pub mode: EchoMode,
    /// The gutter time setting.
    pub gutter: GutterTime,
    /// The widest the block may be (the right gutter right-aligns inside it).
    pub width: usize,
    /// How many output rows fit before the middle collapses.
    pub max_rows: usize,
    /// The glyph tier.
    pub glyphs: EchoGlyphs,
}

impl EchoInput {
    /// A compact echo input with sensible defaults (width 78, 12 output rows, Unicode glyphs).
    pub fn compact(seq: u64, time: &str, cwd: &str, verb: &str) -> Self {
        Self {
            seq,
            time: time.to_string(),
            cwd: cwd.to_string(),
            verb: verb.to_string(),
            output: Vec::new(),
            dur_ms: 0,
            exit: None,
            end_time: None,
            skipped: false,
            running: false,
            pid: None,
            shell: None,
            branch: None,
            mode: EchoMode::Compact,
            gutter: GutterTime::Full,
            width: 78,
            max_rows: 12,
            glyphs: EchoGlyphs::Unicode,
        }
    }
}

/// The rendered echo block and how many redactions the scrubber made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderedEcho {
    pub lines: Vec<String>,
    pub redactions: u32,
}

/// Render the echo block for one submitted line.
///
/// * left gutter: `›` on the input row, then `✔`/`✖`/`⊘`/`⧗` on the result row, `·` on
///   continuation rows;
/// * main column: the statement (scrubbed), output rows indented two spaces;
/// * right gutter (right-aligned, dim in the UI): `· 12:04:31` on the input row (full), the
///   duration `0.42s` on the return row, `exit n` only when non-zero, the end clock only when
///   the run took 60 s or more — omitted when zero-valued. `duration` drops the input time; `off`
///   drops the gutter.
/// * long output collapses its middle: `… 42 lines (z to expand)`.
/// * `off`: the raw prompt only.
pub fn render_echo(scrubber: &SecretScrubber, input: &EchoInput) -> RenderedEcho {
    let verb = scrubber.scrub(&input.verb);
    let mut redactions = u32::from(verb.found);
    if input.mode == EchoMode::Off {
        return RenderedEcho {
            lines: vec![verb.text],
            redactions,
        };
    }
    let glyphs = input.glyphs;
    let main_width = input.width.saturating_sub(4); // "› " + " · " gutter
    let mut lines: Vec<String> = Vec::new();

    // input row
    let mut statement = verb.text.clone();
    if input.mode == EchoMode::Compact {
        statement = format!("{statement}  {}  #{}", input.cwd, input.seq);
    } else {
        let mut full = format!("{statement}  {}  #{}", input.cwd, input.seq);
        if let Some(pid) = input.pid {
            full.push_str(&format!("  pid {pid}"));
        }
        if let Some(shell) = &input.shell {
            full.push_str(&format!("  {shell}"));
        }
        if let Some(branch) = &input.branch {
            full.push_str(&format!("  {branch}"));
        }
        statement = full;
    }
    let dot = glyphs.dot();
    let input_right = match input.gutter {
        GutterTime::Full => format!("{dot} {}", input.time),
        GutterTime::Duration | GutterTime::Off => String::new(),
    };
    lines.push(gutter_row(
        glyphs.input(),
        &statement,
        &input_right,
        main_width,
    ));

    if input.running {
        lines.push(gutter_row(glyphs.running(), "running", "", main_width));
    } else if input.skipped {
        lines.push(gutter_row(glyphs.skipped(), "skipped", "", main_width));
    } else {
        // result row
        let failed = input.exit.is_some_and(|code| code != 0);
        let glyph = if failed { glyphs.fail() } else { glyphs.ok() };
        let mut right = String::new();
        if input.gutter != GutterTime::Off {
            if input.dur_ms > 0 {
                right.push_str(&format!("{:.2}s", input.dur_ms as f64 / 1000.0));
            }
            if let Some(code) = input.exit
                && code != 0
            {
                if !right.is_empty() {
                    right.push_str(&format!(" {dot} "));
                }
                right.push_str(&format!("exit {code}"));
            }
            if let Some(end) = &input.end_time
                && input.gutter == GutterTime::Full
            {
                if !right.is_empty() {
                    right.push_str(&format!(" {dot} "));
                }
                right.push_str(&format!("{} {} {end}", input.time, glyphs.dash()));
            }
        }
        let summary = match (input.exit, failed) {
            (Some(0), _) => String::new(),
            (Some(code), _) => format!("exit {code}"),
            (None, _) => String::new(),
        };
        lines.push(gutter_row(glyph, &summary, &right, main_width));

        // output rows, with the middle collapsed when they exceed max_rows
        let mut output_lines: Vec<String> = Vec::new();
        for row in &input.output {
            let scrubbed = scrubber.scrub(row);
            if scrubbed.found {
                redactions += 1;
            }
            output_lines.push(scrubbed.text);
        }
        if output_lines.len() > input.max_rows && input.max_rows >= 3 {
            let keep = input.max_rows - 1;
            let head = keep / 2;
            let tail = keep - head;
            let hidden = output_lines.len() - head - tail;
            let marker = match glyphs {
                EchoGlyphs::Unicode => format!("… {hidden} lines (z to expand)"),
                EchoGlyphs::Ascii => format!("... {hidden} lines (z to expand)"),
            };
            let mut collapsed: Vec<String> = Vec::new();
            collapsed.extend(output_lines.iter().take(head).cloned());
            collapsed.push(marker);
            collapsed.extend(output_lines.iter().skip(output_lines.len() - tail).cloned());
            output_lines = collapsed;
        }
        let continuation = match glyphs {
            EchoGlyphs::Unicode => "·",
            EchoGlyphs::Ascii => "|",
        };
        for row in output_lines {
            let clipped: String = format!("  {row}").chars().take(main_width).collect();
            lines.push(gutter_row(continuation, &clipped, "", main_width));
        }
    }
    RenderedEcho { lines, redactions }
}

/// One row: `{glyph} {main padded}{right}` with the right gutter right-aligned inside `width`.
fn gutter_row(glyph: &str, main: &str, right: &str, main_width: usize) -> String {
    let main_clipped: String = main.chars().take(main_width).collect();
    let main_len = main_clipped.chars().count();
    if right.is_empty() {
        return format!("{glyph} {main_clipped}").trim_end().to_string();
    }
    let right_len = right.chars().count();
    let pad = main_width.saturating_sub(main_len + right_len).max(1);
    format!("{glyph} {main_clipped}{}{right}", " ".repeat(pad))
}
