//! T211 (ORD-207) — the `srv/cpu` sessions: a leased job with a PTY on the node that runs it
//! (2-R102 §3.2: c9 `run`, back9 `fore`).
//!
//! A session is opened by `SESSION_OPEN` (argv + cwd + env + lease), driven by `SESSION_INPUT`
//! and `SESSION_POLL` (the output since the last poll), ended by `SESSION_CLOSE` or by the lease
//! expiry, and listed by `SESSION_LIST`. The process runs as this node's engine user inside a
//! PTY (`portable-pty`); its transcript is kept in the session and written to the jobs ledger
//! (`codex_jobs::session`) so it lands as the graph cell `jobs.<id>.result`.

use std::io::{Read, Write};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use portable_pty::{Child, CommandBuilder, MasterPty, PtySize, native_pty_system};
use serde_json::{Value, json};

use codex_jobs::session::{SessionSummary, TRANSCRIPT_MAX, trim_transcript};

/// The default lease of a session (seconds) when the caller does not name one.
pub const DEFAULT_LEASE_SECS: u64 = 300;
/// The longest lease a caller may ask for (seconds).
pub const MAX_LEASE_SECS: u64 = 86_400;
/// The default PTY size.
pub const DEFAULT_ROWS: u16 = 24;
/// The default PTY columns.
pub const DEFAULT_COLS: u16 = 80;

/// The shared transcript buffer the reader thread appends to.
type Output = Arc<Mutex<Vec<u8>>>;

/// One live (or ended) session on this node.
pub struct Session {
    /// The session id (`s-<8 hex>`); the job id of the ledger record.
    pub id: String,
    /// Who opened the session.
    pub principal: String,
    /// The argv of the session.
    pub argv: Vec<String>,
    /// The working directory.
    pub cwd: String,
    /// The lease in seconds.
    pub lease_secs: u64,
    /// When the session opened (unix seconds).
    pub started: u64,
    /// When the lease expires (unix seconds).
    pub expires: u64,
    /// `running | exited | expired | closed`.
    pub state: String,
    /// The exit code once the process ended.
    pub exit: Option<i32>,
    /// Whether the lease ended the session.
    pub expired: bool,
    /// The node's name for the ledger provenance.
    pub node: String,
    /// When the session opened (RFC 3339 UTC).
    pub created: String,
    /// When the record last changed (RFC 3339 UTC).
    pub updated: String,
    master: Box<dyn MasterPty + Send>,
    child: Box<dyn Child + Send + Sync>,
    writer: Box<dyn Write + Send>,
    output: Output,
    /// How many bytes of the transcript the caller has consumed.
    consumed: usize,
}

impl std::fmt::Debug for Session {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Session")
            .field("id", &self.id)
            .field("argv", &self.argv)
            .field("state", &self.state)
            .field("exit", &self.exit)
            .field("lease_secs", &self.lease_secs)
            .finish()
    }
}

impl Session {
    /// Open a session: spawn `argv` in a PTY at `cwd` with `env`, under a lease of `lease_secs`.
    #[allow(clippy::too_many_arguments)]
    pub fn open(
        id: &str,
        node: &str,
        principal: &str,
        argv: &[String],
        cwd: &str,
        env: &[(String, String)],
        lease_secs: u64,
        rows: u16,
        cols: u16,
        now: u64,
    ) -> Result<Self, String> {
        let Some((program, args)) = argv.split_first() else {
            return Err("an empty argv cannot be spawned".to_string());
        };
        let pty_system = native_pty_system();
        let pair = pty_system
            .openpty(PtySize {
                rows: rows.max(1),
                cols: cols.max(1),
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|error| format!("openpty failed: {error}"))?;
        let mut command = CommandBuilder::new(program);
        for arg in args {
            command.arg(arg);
        }
        command.cwd(cwd);
        for (key, value) in env {
            command.env(key, value);
        }
        let mut child = pair
            .slave
            .spawn_command(command)
            .map_err(|error| format!("`{program}` did not run: {error}"))?;
        drop(pair.slave);
        let mut reader = pair
            .master
            .try_clone_reader()
            .map_err(|error| format!("no pty reader: {error}"))?;
        let writer = pair
            .master
            .take_writer()
            .map_err(|error| format!("no pty writer: {error}"))?;
        let output: Output = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&output);
        std::thread::Builder::new()
            .name(format!("codex-session-{id}"))
            .spawn(move || {
                let mut buffer = [0u8; 8192];
                loop {
                    match reader.read(&mut buffer) {
                        Ok(0) => break,
                        Ok(count) => {
                            if let Ok(mut sink) = sink.lock() {
                                sink.extend_from_slice(&buffer[..count]);
                                if sink.len() > TRANSCRIPT_MAX * 2 {
                                    let excess = sink.len() - TRANSCRIPT_MAX * 2;
                                    sink.drain(..excess);
                                }
                            }
                        }
                        Err(_) => break,
                    }
                }
            })
            .map_err(|error| format!("no reader thread: {error}"))?;
        let _ = &mut child;
        let now_text = codex_jobs::action::now_rfc3339();
        Ok(Self {
            id: id.to_string(),
            principal: principal.to_string(),
            argv: argv.to_vec(),
            cwd: cwd.to_string(),
            lease_secs,
            started: now,
            expires: now.saturating_add(lease_secs),
            state: "running".to_string(),
            exit: None,
            expired: false,
            node: node.to_string(),
            created: now_text.clone(),
            updated: now_text,
            master: pair.master,
            child,
            writer,
            output,
            consumed: 0,
        })
    }

    /// The whole transcript so far (bounded to its tail).
    pub fn transcript(&self) -> String {
        let bytes = self
            .output
            .lock()
            .map(|buffer| buffer.clone())
            .unwrap_or_default();
        trim_transcript(&String::from_utf8_lossy(&bytes))
    }

    /// Check the child: a finished process becomes `exited` with its code.
    pub fn pump(&mut self) {
        if self.state != "running" {
            return;
        }
        if let Ok(Some(status)) = self.child.try_wait() {
            self.state = "exited".to_string();
            self.exit = Some(status.exit_code() as i32);
            self.updated = codex_jobs::action::now_rfc3339();
        }
    }

    /// End the session when the lease has run out. Returns whether it expired.
    pub fn check_lease(&mut self, now: u64) -> bool {
        self.pump();
        if self.state == "running" && now >= self.expires {
            let _ = self.child.kill();
            let deadline = Instant::now() + Duration::from_millis(500);
            while Instant::now() < deadline {
                if let Ok(Some(status)) = self.child.try_wait() {
                    self.exit = Some(status.exit_code() as i32);
                    break;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            self.state = "expired".to_string();
            self.expired = true;
            self.updated = codex_jobs::action::now_rfc3339();
            return true;
        }
        false
    }

    /// The output the caller has not consumed yet (or all of it when `all` is set).
    pub fn poll(&mut self, all: bool) -> Value {
        self.pump();
        let bytes = self
            .output
            .lock()
            .map(|buffer| buffer.clone())
            .unwrap_or_default();
        let from = if all { 0 } else { self.consumed };
        let from = from.min(bytes.len());
        let slice = &bytes[from..];
        self.consumed = bytes.len();
        json!({
            "session": self.id,
            "state": self.state,
            "exit": self.exit,
            "expired": self.expired,
            "output": String::from_utf8_lossy(slice).to_string(),
            "seq": bytes.len(),
            "done": self.state != "running",
            "lease_secs": self.lease_secs,
            "expires": self.expires,
        })
    }

    /// Write input to the PTY.
    pub fn input(&mut self, data: &str) -> Result<usize, String> {
        if self.state != "running" {
            return Err(format!("the session is {} (not running)", self.state));
        }
        self.writer
            .write_all(data.as_bytes())
            .and_then(|_| self.writer.flush())
            .map_err(|error| format!("pty write failed: {error}"))?;
        Ok(data.len())
    }

    /// Close the session: kill a running child, settle the exit code, return the summary.
    pub fn close(&mut self) -> SessionSummary {
        self.pump();
        if self.state == "running" {
            let _ = self.child.kill();
            let deadline = Instant::now() + Duration::from_millis(500);
            while Instant::now() < deadline {
                if let Ok(Some(status)) = self.child.try_wait() {
                    self.exit = Some(status.exit_code() as i32);
                    break;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            self.state = "closed".to_string();
        }
        self.updated = codex_jobs::action::now_rfc3339();
        self.summary()
    }

    /// The session's summary (the ledger record and the replies).
    pub fn summary(&self) -> SessionSummary {
        let state = match self.state.as_str() {
            "exited" | "closed" => "done".to_string(),
            "expired" => "cancelled".to_string(),
            other => other.to_string(),
        };
        SessionSummary {
            id: self.id.clone(),
            node: self.node.clone(),
            argv: self.argv.clone(),
            cwd: self.cwd.clone(),
            lease_secs: self.lease_secs,
            state,
            exit: self.exit,
            expired: self.expired,
            transcript: self.transcript(),
            created: self.created.clone(),
            updated: self.updated.clone(),
        }
    }

    /// The listing row of the session (`SESSION_LIST`).
    pub fn list_json(&self) -> Value {
        json!({
            "session": self.id,
            "principal": self.principal,
            "argv": self.argv,
            "cwd": self.cwd,
            "state": self.state,
            "exit": self.exit,
            "expired": self.expired,
            "lease_secs": self.lease_secs,
            "started": self.started,
            "expires": self.expires,
        })
    }

    /// The PTY's current size (for a resize later).
    pub fn size(&self) -> (u16, u16) {
        (DEFAULT_ROWS, DEFAULT_COLS)
    }

    /// The master PTY (kept so the pty stays open while the session is alive).
    pub fn master(&self) -> &dyn MasterPty {
        self.master.as_ref()
    }
}
