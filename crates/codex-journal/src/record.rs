//! Session records: the closed vocabulary of kinds and the JSON shape of one step (§22.2).

use serde::{Deserialize, Serialize};

/// The closed vocabulary of record kinds (§22.2). A reader that meets an unknown kind skips it
/// and says so; a writer never invents one without a format bump.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    SessionOpen,
    SessionClose,
    Prompt,
    Eval,
    Output,
    Call,
    Result,
    Plan,
    Refuse,
    Confirm,
    Commit,
    Undo,
    Exec,
    HostStart,
    HostExit,
    Note,
    Annotate,
    Error,
    /// A preamble checkpoint record (counts, latest outline, current summary).
    Preamble,
    /// Any other kind: skipped by the reader, kept verbatim by the raw layer.
    #[serde(other)]
    Unknown,
}

impl Kind {
    /// Every known kind, in the vocabulary order.
    pub const ALL: [Kind; 19] = [
        Kind::SessionOpen,
        Kind::SessionClose,
        Kind::Prompt,
        Kind::Eval,
        Kind::Output,
        Kind::Call,
        Kind::Result,
        Kind::Plan,
        Kind::Refuse,
        Kind::Confirm,
        Kind::Commit,
        Kind::Undo,
        Kind::Exec,
        Kind::HostStart,
        Kind::HostExit,
        Kind::Note,
        Kind::Annotate,
        Kind::Error,
        Kind::Preamble,
    ];

    /// The wire name.
    pub fn as_str(&self) -> &'static str {
        match self {
            Kind::SessionOpen => "session_open",
            Kind::SessionClose => "session_close",
            Kind::Prompt => "prompt",
            Kind::Eval => "eval",
            Kind::Output => "output",
            Kind::Call => "call",
            Kind::Result => "result",
            Kind::Plan => "plan",
            Kind::Refuse => "refuse",
            Kind::Confirm => "confirm",
            Kind::Commit => "commit",
            Kind::Undo => "undo",
            Kind::Exec => "exec",
            Kind::HostStart => "host_start",
            Kind::HostExit => "host_exit",
            Kind::Note => "note",
            Kind::Annotate => "annotate",
            Kind::Error => "error",
            Kind::Preamble => "preamble",
            Kind::Unknown => "unknown",
        }
    }

    /// Whether the kind is one of the known vocabulary.
    pub fn is_known(&self) -> bool {
        *self != Kind::Unknown
    }

    /// Parse a kind name (`prompt`, `eval`, `output`, `commit`, …).
    pub fn parse(name: &str) -> Option<Kind> {
        Self::ALL
            .iter()
            .find(|kind| kind.as_str() == name.trim().to_ascii_lowercase())
            .copied()
    }
}

/// One step of a session (§22.2): the common fields plus the kind's own text and outcome.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Record {
    /// Monotonic per session, from 1.
    pub seq: u64,
    /// RFC 3339 with milliseconds.
    pub ts: String,
    /// `user`, `agent:<id>` or `system`.
    pub actor: String,
    /// The record kind.
    pub kind: Kind,
    /// The cwd at this step (may change during the session).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
    /// Duration in milliseconds, where the kind has a duration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dur_ms: Option<u64>,
    /// Ids of plans/commits/jobs this step points at.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub refs: Vec<String>,
    /// The step's text: the prompt, the command, the output digest line or the note.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// `prompt` mode: `prompt`, `modal` or `script`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<String>,
    /// The cell addressed (`eval`) or the target file (`plan`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    /// The step's outcome (`ok`, `error`, `refused`, …).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<String>,
    /// An error code, where the step failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error_code: Option<String>,
    /// `context_sig` (the capture feature map, §22.2) when captured.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_sig: Option<serde_json::Value>,
    /// The digest of the previous record (BLAKE3 hex), chaining the log (Round-14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prev_hash: Option<String>,
}

impl Record {
    /// A record skeleton of `kind` by `actor` at `ts`.
    pub fn new(seq: u64, ts: impl Into<String>, actor: impl Into<String>, kind: Kind) -> Self {
        Self {
            seq,
            ts: ts.into(),
            actor: actor.into(),
            kind,
            cwd: None,
            dur_ms: None,
            refs: Vec::new(),
            text: None,
            mode: None,
            target: None,
            outcome: None,
            error_code: None,
            context_sig: None,
            prev_hash: None,
        }
    }

    /// Attach text.
    pub fn with_text(mut self, text: impl Into<String>) -> Self {
        self.text = Some(text.into());
        self
    }

    /// Attach an outcome.
    pub fn with_outcome(mut self, outcome: impl Into<String>) -> Self {
        self.outcome = Some(outcome.into());
        self
    }

    /// Attach a cwd.
    pub fn with_cwd(mut self, cwd: impl Into<String>) -> Self {
        self.cwd = Some(cwd.into());
        self
    }

    /// Attach a duration.
    pub fn with_dur(mut self, dur_ms: u64) -> Self {
        self.dur_ms = Some(dur_ms);
        self
    }

    /// Attach a target.
    pub fn with_target(mut self, target: impl Into<String>) -> Self {
        self.target = Some(target.into());
        self
    }
}
