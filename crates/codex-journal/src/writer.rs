//! The session writer (§22.3, §22.5): append-only JSONL after an 8 KiB card slot, the card
//! rewritten in place at close, the close footer with the BLAKE3 digest, `0600`/`0700`
//! permissions, per-record `prev_hash` chain.

use std::fs::{File, OpenOptions};
use std::io::{Seek, SeekFrom, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use crate::card::{CARD_BYTES, Card, Identity};
use crate::record::{Kind, Record};
use crate::time;

/// What the writer knows about the session at open.
#[derive(Debug, Clone)]
pub struct SessionMeta {
    /// The cwd at open.
    pub cwd: String,
    /// The identity (uid, user, host).
    pub identity: Identity,
    /// The project root, when inside one.
    pub project_root: Option<String>,
    /// The git branch, when known.
    pub git_branch: Option<String>,
}

impl SessionMeta {
    /// A meta with the cwd and no other context.
    pub fn at(cwd: impl Into<String>) -> Self {
        Self {
            cwd: cwd.into(),
            identity: Identity::default(),
            project_root: None,
            git_branch: None,
        }
    }
}

/// An open session file: appends records, rewrites the card in place, writes the footer at close.
#[derive(Debug)]
pub struct SessionWriter {
    path: PathBuf,
    file: File,
    id: String,
    seq: u64,
    records: Vec<Record>,
    offsets: Vec<u64>,
    offset: u64,
    last_hash: String,
    created_ms: u64,
    meta: SessionMeta,
    /// The card as last written (the open card, rewritten at close).
    card: Card,
    closed: bool,
    redactions: u32,
}

impl SessionWriter {
    /// Create a new session under `session_root/YYYY/MM/DD/<hhmm>-<ulid>.session`.
    ///
    /// The directory chain is `0700`, the file `0600`; the card slot is written and the file is
    /// fsynced once so the session exists from the first moment.
    pub fn create(session_root: &Path, meta: SessionMeta) -> Result<Self, String> {
        let created_ms = time::now_ms();
        let id = time::ulid(
            created_ms,
            &format!("{}-{}", std::process::id(), created_ms),
        );
        let dir = session_root.join(time::date_path(created_ms));
        make_private_dir(&dir)?;
        let path = dir.join(format!("{}-{id}.session", time::hhmm(created_ms)));
        let mut writer = Self::open_at(&path, id, created_ms, meta)?;
        writer.write_card_slot()?;
        writer.file.sync_all().map_err(|error| error.to_string())?;
        Ok(writer)
    }

    /// Create a session at an explicit path (tests, resume, rotation).
    pub fn create_at(path: &Path, id: &str, meta: SessionMeta) -> Result<Self, String> {
        let created_ms = time::now_ms();
        if let Some(parent) = path.parent() {
            make_private_dir(parent)?;
        }
        let mut writer = Self::open_at(path, id.to_string(), created_ms, meta)?;
        writer.write_card_slot()?;
        writer.file.sync_all().map_err(|error| error.to_string())?;
        Ok(writer)
    }

    fn open_at(
        path: &Path,
        id: String,
        created_ms: u64,
        meta: SessionMeta,
    ) -> Result<Self, String> {
        let file = OpenOptions::new()
            .create(true)
            .truncate(true)
            .read(true)
            .write(true)
            .open(path)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
        let mut card = Card::open(&id, created_ms, &meta.cwd, meta.identity.clone());
        card.project.root = meta.project_root.clone();
        card.project.git_branch = meta.git_branch.clone();
        card.location = Some(path.display().to_string());
        Ok(Self {
            path: path.to_path_buf(),
            file,
            id,
            seq: 0,
            records: Vec::new(),
            offsets: Vec::new(),
            offset: CARD_BYTES as u64,
            last_hash: String::new(),
            created_ms,
            meta,
            card,
            closed: false,
            redactions: 0,
        })
    }

    /// Re-open an existing session file so appends continue at the last `seq` (resume,
    /// rotation, the `codex session append` verb). A file that already carries a close footer is
    /// refused.
    pub fn reopen(path: &Path) -> Result<Self, String> {
        let bytes = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
        if bytes.len() < CARD_BYTES {
            return Err(format!("{}: shorter than the card slot", path.display()));
        }
        let card = Card::parse(&bytes[..CARD_BYTES])?;
        if card.status == "closed" {
            return Err(format!("{}: the session is closed", path.display()));
        }
        let mut records: Vec<Record> = Vec::new();
        let mut offsets: Vec<u64> = Vec::new();
        let mut last_hash = String::new();
        let mut offset = CARD_BYTES;
        let mut end_of_records = CARD_BYTES as u64;
        while offset < bytes.len() {
            let rest = &bytes[offset..];
            let (line, next_offset) = match rest.iter().position(|byte| *byte == b'\n') {
                Some(index) => (&rest[..=index], offset + index + 1),
                None => break,
            };
            let text = String::from_utf8_lossy(&line[..line.len() - 1]);
            if text.trim().is_empty() {
                offset = next_offset;
                continue;
            }
            if let Ok(value) = serde_json::from_str::<serde_json::Value>(text.trim()) {
                if value.get("end").is_some() && value.get("records").is_some() {
                    break;
                }
                if let Ok(record) = serde_json::from_value::<Record>(value)
                    && record.kind.is_known()
                {
                    offsets.push(offset as u64);
                    last_hash = blake3::hash(line).to_hex().to_string();
                    records.push(record);
                    end_of_records = next_offset as u64;
                }
            }
            offset = next_offset;
        }
        let seq = records.last().map(|record| record.seq).unwrap_or(0);
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .open(path)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        let mut writer = Self {
            path: path.to_path_buf(),
            file,
            id: card.id.clone(),
            seq,
            records,
            offsets,
            offset: end_of_records,
            last_hash,
            created_ms: time::parse_rfc3339(&card.created).unwrap_or(0),
            meta: SessionMeta {
                cwd: card.cwd_start.clone(),
                identity: card.identity.clone(),
                project_root: card.project.root.clone(),
                git_branch: card.project.git_branch.clone(),
            },
            card,
            closed: false,
            redactions: 0,
        };
        let _ = writer.file.seek(SeekFrom::Start(writer.offset));
        Ok(writer)
    }

    /// The session id.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// The card as last written (the open card; rewritten at close).
    pub fn card(&self) -> &Card {
        &self.card
    }

    /// The records appended so far.
    pub fn records(&self) -> &[Record] {
        &self.records
    }

    /// The session file path.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The creation time in milliseconds since the epoch.
    pub fn created_ms(&self) -> u64 {
        self.created_ms
    }

    /// How many records were appended.
    pub fn len(&self) -> usize {
        self.records.len()
    }

    /// Whether no record was appended yet.
    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    /// The current record byte offset (after the card slot).
    pub fn offset(&self) -> u64 {
        self.offset
    }

    /// Note how many redactions the scrubber made in this session (the card's `redactions`).
    pub fn add_redactions(&mut self, count: u32) {
        self.redactions = self.redactions.saturating_add(count);
    }

    /// Append a record; assigns `seq` and `ts`, links `prev_hash`, writes one JSON line and
    /// flushes. Returns the record.
    pub fn append(
        &mut self,
        kind: Kind,
        actor: &str,
        text: Option<String>,
    ) -> Result<Record, String> {
        let seq = self.seq + 1;
        let ts = time::format_rfc3339(time::now_ms());
        let mut record = Record::new(seq, ts, actor, kind);
        record.text = text;
        record.cwd = Some(self.meta.cwd.clone());
        record.prev_hash = if self.last_hash.is_empty() {
            None
        } else {
            Some(self.last_hash.clone())
        };
        self.append_record(record)
    }

    /// Append a prepared record (its `seq`/`ts` are kept when set; `prev_hash` is linked).
    pub fn append_record(&mut self, mut record: Record) -> Result<Record, String> {
        if self.closed {
            return Err("the session is closed".to_string());
        }
        if record.seq == 0 {
            record.seq = self.seq + 1;
        }
        if record.seq != self.seq + 1 {
            return Err(format!(
                "duplicate or non-sequential seq {} (expected {})",
                record.seq,
                self.seq + 1
            ));
        }
        if record.ts.is_empty() {
            record.ts = time::format_rfc3339(time::now_ms());
        }
        record.prev_hash = if self.last_hash.is_empty() {
            None
        } else {
            Some(self.last_hash.clone())
        };
        let mut line = serde_json::to_vec(&record).map_err(|error| error.to_string())?;
        line.push(b'\n');
        let start = self.offset;
        self.file
            .write_all(&line)
            .map_err(|error| error.to_string())?;
        self.offset += line.len() as u64;
        self.last_hash = blake3::hash(&line).to_hex().to_string();
        let _ = self.file.flush();
        self.seq = record.seq;
        self.offsets.push(start);
        self.records.push(record.clone());
        self.refresh_open_card()?;
        Ok(record)
    }

    /// Rewrite the card slot in place (same 8 KiB length) with the running card.
    fn refresh_open_card(&mut self) -> Result<(), String> {
        let card = self.card.build(&self.records, &self.offsets, None);
        let mut open_card = card;
        open_card.redactions = self.redactions;
        let slot = open_card.fit()?;
        self.write_slot(&slot)?;
        self.card = open_card;
        Ok(())
    }

    fn write_card_slot(&mut self) -> Result<(), String> {
        let mut card = self.card.clone();
        card.redactions = self.redactions;
        let slot = card.fit()?;
        self.write_slot(&slot)
    }

    fn write_slot(&mut self, slot: &[u8]) -> Result<(), String> {
        if slot.len() != CARD_BYTES {
            return Err(format!(
                "card slot is {} bytes, expected {CARD_BYTES}",
                slot.len()
            ));
        }
        self.file
            .seek(SeekFrom::Start(0))
            .map_err(|error| error.to_string())?;
        self.file
            .write_all(slot)
            .map_err(|error| error.to_string())?;
        self.file
            .seek(SeekFrom::Start(self.offset))
            .map_err(|error| error.to_string())?;
        Ok(())
    }

    /// Close the session: rewrite the card in place (status `closed`, closed time, duration,
    /// full outline), append the footer `{end, records, blake3}`, fsync. Returns the final card.
    pub fn close(mut self, outcome: &str) -> Result<Card, String> {
        let closed_ms = time::now_ms();
        let card = self.close_inner(outcome, closed_ms)?;
        self.closed = true;
        Ok(card)
    }

    fn close_inner(&mut self, outcome: &str, closed_ms: u64) -> Result<Card, String> {
        let mut card = self
            .card
            .build(&self.records, &self.offsets, Some(closed_ms));
        card.outcome = Some(outcome.to_string());
        card.redactions = self.redactions;
        card.digests.end = Some(self.offset);
        card.digests.records = Some(self.records.len() as u64);
        let start = CARD_BYTES as u64;
        let mut hasher = blake3::Hasher::new();
        if self.offset > start {
            // the record bytes are what the file holds between the slot and `end`
            let bytes = std::fs::read(&self.path).map_err(|error| error.to_string())?;
            hasher.update(&bytes[CARD_BYTES..self.offset as usize]);
        }
        let digest = hasher.finalize().to_hex().to_string();
        card.digests.records_blake3 = Some(digest.clone());
        let slot = card.fit()?;
        self.write_slot(&slot)?;
        let footer = serde_json::json!({
            "end": self.offset,
            "records": self.records.len() as u64,
            "blake3": digest,
        });
        let mut line = serde_json::to_vec(&footer).map_err(|error| error.to_string())?;
        line.push(b'\n');
        self.file
            .seek(SeekFrom::Start(self.offset))
            .map_err(|error| error.to_string())?;
        self.file
            .write_all(&line)
            .map_err(|error| error.to_string())?;
        self.file.flush().map_err(|error| error.to_string())?;
        self.file.sync_all().map_err(|error| error.to_string())?;
        self.card = card.clone();
        Ok(card)
    }
}

fn make_private_dir(dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|error| format!("{}: {error}", dir.display()))?;
    let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700));
    Ok(())
}
