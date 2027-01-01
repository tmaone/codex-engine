//! The host pane relay (§21.5; C17): a program in a PTY (`portable-pty`), rendered through a
//! VT emulator (`vt100` 0.18), keys forwarded when focused, clean exit and terminal restore,
//! and the handover fallback when the emulator cannot represent what the program emits.

use std::io::{Read, Write};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

use portable_pty::{Child, CommandBuilder, MasterPty, PtySize, native_pty_system};

/// The VT emulator screen of one host pane.
pub struct Screen {
    parser: vt100::Parser,
    rows: u16,
    cols: u16,
}

impl std::fmt::Debug for Screen {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Screen")
            .field("rows", &self.rows)
            .field("cols", &self.cols)
            .finish()
    }
}

impl Screen {
    /// A screen of `rows`×`cols`.
    pub fn new(rows: u16, cols: u16) -> Self {
        Self {
            parser: vt100::Parser::new(
                std::num::NonZeroU16::new(rows.max(1)).unwrap_or(std::num::NonZeroU16::MIN),
                std::num::NonZeroU16::new(cols.max(1)).unwrap_or(std::num::NonZeroU16::MIN),
                0,
            ),
            rows,
            cols,
        }
    }

    /// Feed program output bytes.
    pub fn feed(&mut self, bytes: &[u8]) {
        self.parser.process(bytes);
    }

    /// Resize the screen (the next frame reflows from the emulator's own buffer).
    pub fn resize(&mut self, rows: u16, cols: u16) {
        self.rows = rows;
        self.cols = cols;
        self.parser.screen_mut().set_size(
            std::num::NonZeroU16::new(rows.max(1)).unwrap_or(std::num::NonZeroU16::MIN),
            std::num::NonZeroU16::new(cols.max(1)).unwrap_or(std::num::NonZeroU16::MIN),
        );
    }

    /// The screen's current size.
    pub fn size(&self) -> (u16, u16) {
        (self.rows, self.cols)
    }

    /// The visible contents as text (rows joined with `\n`, trailing spaces kept for tests).
    pub fn contents(&self) -> String {
        let mut out = String::new();
        let screen = self.parser.screen();
        for row in 0..self.rows {
            let mut line = String::new();
            for col in 0..self.cols {
                match screen.cell(row, col) {
                    Some(cell) => line.push_str(cell.contents()),
                    None => line.push(' '),
                }
            }
            out.push_str(line.trim_end());
            out.push('\n');
        }
        out
    }

    /// The cursor position (row, col).
    pub fn cursor(&self) -> (u16, u16) {
        self.parser.screen().cursor_position()
    }

    /// Whether the screen is on the alternate buffer.
    pub fn alternate(&self) -> bool {
        self.parser.screen().alternate_screen()
    }
}

/// Detect a program output that the VT emulator cannot represent (§21.5 handover): mouse
/// reporting modes, the kitty keyboard protocol request, sixel/DCS graphics. Returns the reason.
///
/// These are not failures — the workspace suspends, hands the terminal to the program, and resumes
/// when it exits (the handover fallback).
pub fn handover_reason(bytes: &[u8]) -> Option<&'static str> {
    let text = String::from_utf8_lossy(bytes);
    if text.contains("\x1b[?1000h")
        || text.contains("\x1b[?1002h")
        || text.contains("\x1b[?1003h")
        || text.contains("\x1b[?1006h")
    {
        return Some("mouse reporting (?1000h/?1002h/?1003h/?1006h): hand the terminal over");
    }
    if text.contains("\x1b[>1u") || text.contains("\x1b[?1u") || text.contains("\x1b[>5u") {
        return Some("kitty keyboard protocol request: hand the terminal over");
    }
    if text.contains("\x1bPq") || text.contains("\x1bP0;") || text.contains("\x1bP9;") {
        return Some("sixel graphics (DCS): hand the terminal over");
    }
    None
}

/// A running host program in a PTY, with its output channel and writer.
pub struct PtySession {
    master: Box<dyn MasterPty + Send>,
    child: Box<dyn Child + Send + Sync>,
    writer: Box<dyn Write + Send>,
    output: Receiver<Vec<u8>>,
    cols: u16,
    rows: u16,
    exited: Option<u32>,
}

impl std::fmt::Debug for PtySession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PtySession")
            .field("rows", &self.rows)
            .field("cols", &self.cols)
            .field("exited", &self.exited)
            .finish()
    }
}

impl PtySession {
    /// Spawn `argv` in a PTY of `rows`×`cols`.
    pub fn spawn(argv: &[&str], rows: u16, cols: u16) -> Result<Self, String> {
        let Some((program, args)) = argv.split_first() else {
            return Err("an empty command cannot be spawned".to_string());
        };
        let pty_system = native_pty_system();
        let pair = pty_system
            .openpty(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|error| format!("openpty failed: {error}"))?;
        let mut command = CommandBuilder::new(program);
        for arg in args {
            command.arg(arg);
        }
        let child = pair
            .slave
            .spawn_command(command)
            .map_err(|error| format!("spawn failed: {error}"))?;
        drop(pair.slave);
        let reader = pair
            .master
            .try_clone_reader()
            .map_err(|error| format!("no pty reader: {error}"))?;
        let writer = pair
            .master
            .take_writer()
            .map_err(|error| format!("no pty writer: {error}"))?;
        let (tx, rx): (Sender<Vec<u8>>, Receiver<Vec<u8>>) = channel();
        std::thread::Builder::new()
            .name("codex-pty-reader".to_string())
            .spawn(move || pump(reader, tx))
            .map_err(|error| format!("no reader thread: {error}"))?;
        Ok(Self {
            master: pair.master,
            child,
            writer,
            output: rx,
            cols,
            rows,
            exited: None,
        })
    }

    /// Forward input bytes to the program (keys when the pane is focused).
    pub fn write_input(&mut self, bytes: &[u8]) -> Result<(), String> {
        self.writer
            .write_all(bytes)
            .and_then(|_| self.writer.flush())
            .map_err(|error| format!("pty write failed: {error}"))
    }

    /// Resize the PTY and the screen.
    pub fn resize(&mut self, rows: u16, cols: u16) -> Result<(), String> {
        self.rows = rows;
        self.cols = cols;
        self.master
            .resize(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|error| format!("pty resize failed: {error}"))
    }

    /// The current size.
    pub fn size(&self) -> (u16, u16) {
        (self.rows, self.cols)
    }

    /// Drain the output that arrived within `wait` into `screen`; returns the bytes read.
    /// Detects a handover request from the raw bytes.
    pub fn pump_into(
        &mut self,
        screen: &mut Screen,
        wait: Duration,
    ) -> (usize, Option<&'static str>) {
        let deadline = Instant::now() + wait;
        let mut total = 0usize;
        let mut handover = None;
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            match self
                .output
                .recv_timeout(remaining.min(Duration::from_millis(20)))
            {
                Ok(bytes) => {
                    total += bytes.len();
                    if handover.is_none() {
                        handover = handover_reason(&bytes);
                    }
                    screen.feed(&bytes);
                }
                Err(RecvTimeoutError::Timeout) => {
                    if Instant::now() >= deadline {
                        break;
                    }
                }
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
        (total, handover)
    }

    /// Whether the child has exited (reaping it), and its code.
    pub fn poll_exit(&mut self) -> Option<u32> {
        if let Some(code) = self.exited {
            return Some(code);
        }
        match self.child.try_wait() {
            Ok(Some(status)) => {
                let code = status.exit_code();
                self.exited = Some(code);
                Some(code)
            }
            _ => None,
        }
    }

    /// Wait for the child to exit, draining output into `screen` until it does (or `timeout`).
    /// Returns the exit code and whether a handover was requested.
    pub fn wait_with_screen(
        &mut self,
        screen: &mut Screen,
        timeout: Duration,
    ) -> (Option<u32>, Option<&'static str>) {
        let deadline = Instant::now() + timeout;
        let mut handover = None;
        loop {
            let (_, detected) = self.pump_into(screen, Duration::from_millis(30));
            if handover.is_none() {
                handover = detected;
            }
            if let Some(code) = self.poll_exit() {
                // drain what is left after exit
                let (_, detected) = self.pump_into(screen, Duration::from_millis(60));
                if handover.is_none() {
                    handover = detected;
                }
                return (Some(code), handover);
            }
            if Instant::now() >= deadline {
                return (None, handover);
            }
        }
    }

    /// Terminate the child (the pane is closed).
    pub fn kill(&mut self) {
        let _ = self.child.kill();
    }
}

fn pump(mut reader: Box<dyn Read + Send>, tx: Sender<Vec<u8>>) {
    let mut buffer = [0u8; 8192];
    loop {
        match reader.read(&mut buffer) {
            Ok(0) => break,
            Ok(n) => {
                if tx.send(buffer[..n].to_vec()).is_err() {
                    break;
                }
            }
            Err(_) => break,
        }
    }
}
