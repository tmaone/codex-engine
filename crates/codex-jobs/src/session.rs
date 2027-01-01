//! T211 (ORD-207) — a session is a leased job with a PTY (2-R102 §3.2: `srv/cpu`, c9 `run`,
//! back9 `fore`). The session's ledger record is a [`JobRecord`] of the jobs ledger
//! (`jobs.<id>` in the graph) — **not digested and not cached**: a session is not reproducible
//! work, its id is `s-<8 hex>` and its `result` carries the session summary and the transcript.

use std::path::Path;

use serde_json::{Value, json};

use crate::action::{JobRecord, Ledger, Provenance, now_rfc3339};

/// The transcript bound kept in the ledger (bytes; the tail is kept).
pub const TRANSCRIPT_MAX: usize = 64 * 1024;

/// The session id: `s-` + the first 8 hex of the BLAKE3 of `session:<seq>:<now>`.
pub fn session_id(seq: u64, now: u64) -> String {
    let hex = blake3::hash(format!("session:{seq}:{now}").as_bytes())
        .to_hex()
        .to_string();
    format!("s-{}", &hex[..8])
}

/// The tail of a transcript within [`TRANSCRIPT_MAX`] bytes (cut on a char boundary).
pub fn trim_transcript(text: &str) -> String {
    if text.len() <= TRANSCRIPT_MAX {
        return text.to_string();
    }
    let mut start = text.len() - TRANSCRIPT_MAX;
    while start < text.len() && !text.is_char_boundary(start) {
        start += 1;
    }
    text[start..].to_string()
}

/// The summary of one session: what the ledger record and the `SESSION_*` replies carry.
#[derive(Debug, Clone, PartialEq)]
pub struct SessionSummary {
    /// The session id (`s-<8 hex>`).
    pub id: String,
    /// The node that runs it.
    pub node: String,
    /// The argv of the session (empty = the node's shell).
    pub argv: Vec<String>,
    /// The working directory.
    pub cwd: String,
    /// The lease in seconds.
    pub lease_secs: u64,
    /// `running | done | cancelled`.
    pub state: String,
    /// The exit code once the process ended.
    pub exit: Option<i32>,
    /// Whether the lease ended the session.
    pub expired: bool,
    /// The transcript (bounded by [`TRANSCRIPT_MAX`]).
    pub transcript: String,
    /// When the session opened (RFC 3339 UTC).
    pub created: String,
    /// When the record last changed (RFC 3339 UTC).
    pub updated: String,
}

impl SessionSummary {
    /// A fresh summary of an opening session.
    pub fn opening(id: &str, node: &str, argv: &[String], cwd: &str, lease_secs: u64) -> Self {
        let now = now_rfc3339();
        Self {
            id: id.to_string(),
            node: node.to_string(),
            argv: argv.to_vec(),
            cwd: cwd.to_string(),
            lease_secs,
            state: "running".to_string(),
            exit: None,
            expired: false,
            transcript: String::new(),
            created: now.clone(),
            updated: now,
        }
    }

    /// The summary as a JSON value.
    pub fn to_json(&self) -> Value {
        json!({
            "session": self.id,
            "node": self.node,
            "argv": self.argv,
            "cwd": self.cwd,
            "lease_secs": self.lease_secs,
            "state": self.state,
            "exit": self.exit,
            "expired": self.expired,
            "transcript": self.transcript,
            "created": self.created,
            "updated": self.updated,
        })
    }

    /// The ledger record of the session: the job id is the session id; no digest, no cache.
    pub fn record(&self) -> JobRecord {
        let mut toolchain = std::collections::BTreeMap::new();
        if let Some(program) = self.argv.first() {
            toolchain.insert("program".to_string(), program.clone());
        }
        JobRecord {
            id: self.id.clone(),
            digest: String::new(),
            bundle: "session".to_string(),
            args: self.argv.clone(),
            deterministic: false,
            needs: Vec::new(),
            capability_class: "cpu.run".to_string(),
            state: match self.state.as_str() {
                "running" => "running".to_string(),
                "done" => "done".to_string(),
                _ => "cancelled".to_string(),
            },
            cached: false,
            result: self.to_json(),
            provenance: Some(Provenance {
                node: self.node.clone(),
                capability: "cpu.run".to_string(),
                toolchain,
                time: self.updated.clone(),
            }),
            error: None,
            created: self.created.clone(),
            updated: self.updated.clone(),
        }
    }
}

/// Write a session summary into the jobs ledger (`<action_root>/ledger.json`) so the transcript
/// is a graph cell (`jobs.<id>.result`).
pub fn save(root: &Path, summary: &SessionSummary) -> Result<(), String> {
    Ledger::new(root)
        .put(summary.record())
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_session_record_is_a_ledger_job_without_digest_or_cache() {
        let id = session_id(1, 1_700_000_000);
        assert!(id.starts_with("s-"), "{id}");
        assert_eq!(id.len(), 10);
        let summary = SessionSummary {
            id: id.clone(),
            node: "alice".to_string(),
            argv: vec!["/bin/echo".to_string(), "hi".to_string()],
            cwd: "/tmp".to_string(),
            lease_secs: 30,
            state: "done".to_string(),
            exit: Some(0),
            expired: false,
            transcript: "hi\r\n".to_string(),
            created: "2027-01-01T00:00:00Z".to_string(),
            updated: "2027-01-01T00:00:01Z".to_string(),
        };
        let record = summary.record();
        assert_eq!(record.id, id);
        assert!(record.digest.is_empty(), "a session is not digested");
        assert!(!record.cached, "a session is not cached");
        assert_eq!(record.capability_class, "cpu.run");
        assert_eq!(record.state, "done");
        assert_eq!(record.result["transcript"], "hi\r\n");
        assert_eq!(record.result["exit"], 0);
        assert_eq!(record.provenance.expect("provenance").node, "alice");
        // the record round-trips through the ledger
        let dir = tempfile::tempdir().expect("tempdir");
        save(dir.path(), &summary).expect("save");
        let got = Ledger::new(dir.path())
            .get(&id)
            .expect("get")
            .expect("record");
        assert_eq!(got.result["transcript"], "hi\r\n");
        assert_eq!(got.field("state"), Some(Value::String("done".to_string())));
    }

    #[test]
    fn the_transcript_is_bounded_to_its_tail() {
        let long = "a".repeat(TRANSCRIPT_MAX + 10);
        let trimmed = trim_transcript(&long);
        assert_eq!(trimmed.len(), TRANSCRIPT_MAX);
        assert_eq!(trim_transcript("short"), "short");
    }
}
