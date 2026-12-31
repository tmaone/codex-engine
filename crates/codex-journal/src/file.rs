//! Reading session files (§22.3): the 8 KiB card, the JSONL records, the optional close footer,
//! the torn tail, corrupt-line and seq handling.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::card::{CARD_BYTES, Card};
use crate::record::Record;

/// The close footer written at `session.close`: `{end, records, blake3}` (§22.3 Round-14).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Footer {
    /// Byte offset of the end of the records.
    pub end: u64,
    /// Number of records.
    pub records: u64,
    /// BLAKE3 hex of the record bytes.
    pub blake3: String,
}

/// A parsed session file, with the reader's honesty flags.
#[derive(Debug, Clone, PartialEq)]
pub struct SessionFile {
    pub card: Card,
    /// The records that parsed (unknown kinds and corrupt lines excluded).
    pub records: Vec<Record>,
    pub footer: Option<Footer>,
    /// Byte offsets (in the file) at which a corrupt line was met.
    pub corrupt_at: Vec<u64>,
    /// The last line had no newline and did not parse (discarded).
    pub torn_tail: bool,
    /// A `seq` went backwards or skipped.
    pub seq_gaps: Vec<u64>,
    /// Records whose kind was not in the closed vocabulary (skipped, counted).
    pub unknown_kinds: usize,
    /// The file byte size.
    pub size: u64,
}

impl SessionFile {
    /// Whether the file is incomplete (no footer — normal for an open or crashed session).
    pub fn incomplete(&self) -> bool {
        self.footer.is_none()
    }

    /// Verify the footer digest over the record bytes (when a footer is present) and the
    /// `end` offset.
    pub fn verify(&self, path: &Path) -> Result<bool, String> {
        let Some(footer) = &self.footer else {
            return Ok(false);
        };
        let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
        let start = CARD_BYTES;
        let end = usize::try_from(footer.end).map_err(|error| error.to_string())?;
        if end < start || end > bytes.len() {
            return Ok(false);
        }
        let digest = blake3::hash(&bytes[start..end]);
        Ok(
            digest.to_hex().as_str() == footer.blake3
                && footer.records == self.records.len() as u64,
        )
    }
}

/// Read a session file: card, records, footer; a torn tail is discarded, a corrupt middle line
/// is flagged and skipped, an unknown kind is skipped and counted.
pub fn read_session(path: &Path) -> Result<SessionFile, String> {
    let bytes = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let size = bytes.len() as u64;
    if bytes.len() < CARD_BYTES {
        return Err(format!(
            "{}: shorter than the {CARD_BYTES}-byte card slot",
            path.display()
        ));
    }
    let card = Card::parse(&bytes[..CARD_BYTES])?;
    let mut records = Vec::new();
    let mut corrupt_at = Vec::new();
    let mut seq_gaps = Vec::new();
    let mut unknown_kinds = 0usize;
    let mut torn_tail = false;
    let mut footer: Option<Footer> = None;
    let mut offset = CARD_BYTES;
    let mut last_seq = 0u64;
    while offset < bytes.len() {
        let rest = &bytes[offset..];
        let (line, next_offset, terminated) = match rest.iter().position(|byte| *byte == b'\n') {
            Some(index) => (&rest[..index], offset + index + 1, true),
            None => (rest, bytes.len(), false),
        };
        let text = String::from_utf8_lossy(line);
        let trimmed = text.trim();
        if trimmed.is_empty() {
            offset = next_offset;
            continue;
        }
        match serde_json::from_str::<serde_json::Value>(trimmed) {
            Ok(value) => {
                if value.get("end").is_some() && value.get("records").is_some() {
                    if let Ok(parsed) = serde_json::from_value::<Footer>(value) {
                        footer = Some(parsed);
                    }
                } else {
                    match serde_json::from_value::<Record>(value) {
                        Ok(record) => {
                            if record.kind.is_known() {
                                if record.seq != last_seq + 1 {
                                    seq_gaps.push(record.seq);
                                }
                                last_seq = record.seq;
                                records.push(record);
                            } else {
                                unknown_kinds += 1;
                            }
                        }
                        Err(_) => {
                            if terminated {
                                corrupt_at.push(offset as u64);
                            } else {
                                torn_tail = true;
                            }
                        }
                    }
                }
            }
            Err(_) => {
                if terminated {
                    corrupt_at.push(offset as u64);
                } else {
                    torn_tail = true;
                }
            }
        }
        offset = next_offset;
    }
    Ok(SessionFile {
        card,
        records,
        footer,
        corrupt_at,
        torn_tail,
        seq_gaps,
        unknown_kinds,
        size,
    })
}
