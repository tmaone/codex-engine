//! The Codex Engine write gate's planning half (`codex-write`, §24.2 steps 1–5, §24.4 W1–W7,
//! §24.8 refusals, §29.1 crate name): **read-only**.
//!
//! [`plan_write`] takes a [`WriteTarget`] (file + cell + `@secret`), an [`Op`], a value and
//! [`PlanOptions`] (`root`, `--break-link`, `--allow-outside-state`, `--reveal`), and returns a
//! [`WritePlan`]: the resolved file, the chosen adapter, the anchored [`Patch`], the exact bytes
//! the commit would write, the hashes, the warnings and the file metadata. Nothing is written:
//! no lock, no temporary file, no snapshot, no metadata — the commit is T105.
//!
//! The pipeline of §24.2:
//!
//! 1. **resolve** — `~` expansion, absolute path, no `..`; canonicalization (an in-root symlink
//!    is followed; escape outside `root` is `E_UNSAFE_PATH`, V45); W7 (`stat`: regular file, no
//!    hard link unless `--break-link`, size cap); the §24.8 refusal table ([`Refusals`]).
//! 2. **recognize** — the adapter registry: extension hint (`.fish`/`.toml`/`.json`) then a unique
//!    `Strong` sniff; no adapter is `E_UNSUPPORTED_FORMAT` naming the format and its read-only
//!    status.
//! 3. **plan** — `adapter.plan` (the adapter's `E_TYPE` becomes `E_VALIDATION`: the §24.8
//!    "value fails the node's declared type" row).
//! 4. **validate** — splice at a fresh `resolve_range`; `adapter.validate` (W1, W3, W4, W5, W6
//!    and the adapter's W2); the gate's request-level W2 (read-back type-strict, the cell's type
//!    unchanged, the op's effect visible); the W7 length cap; the result hash.
//! 5. **render** — [`render_plan`] (text for `--dry-run`) and [`WritePlan::to_json`] (sorted-key
//!    JSON).
//!
//! # What a "root" is in M1
//!
//! `PlanOptions::root` is the allowed tree for this target (e.g. `~/.config/fish`). The target is
//! canonicalized and must lie inside the canonical root; `allow_outside_state` (the CLI's
//! `--allow-outside-state`) is the explicit escape hatch that skips that containment check while
//! the rest of the refusal table still applies. M1 never creates files: a missing target is
//! `E_NOT_FOUND`.
//!
//! # `@secret`
//!
//! A target marked `@secret` is refused `E_SECRET_MASKED` unless `PlanOptions::allow_secret` is
//! set (the TUI's `--reveal`); M1 carries the flag as a stub.
//!
//! # Not here
//!
//! `E_BUSY` (the lock) and `E_CONFLICT` (the re-plan against a changed file) belong to the commit
//! (T105). The CLI wiring is T107.

mod commit;
mod gate;
mod history;
mod meta;
mod refusals;
mod render;
mod rollback;
mod select;
mod state;
mod sys;

pub(crate) use codex_formats::coded_payload;
pub use codex_formats::{ByteRange, Op, Patch, Warning};
pub use commit::{
    CommitOptions, CommitOutcome, CommitRecord, CommitRequest, commit_plan, commit_request,
    lock_key, lock_path, sweep_stale_tmp,
};
pub use gate::{PlanOptions, WritePlan, WriteTarget, plan_write};
pub use history::{
    CommitLogEntry, HistoryEntry, RING_DEPTH, commits_for, history, prev, ring_history,
};
pub use meta::FileMeta;
pub use refusals::{RefusalRequest, Refusals, elevation_command};
pub use render::render_plan;
pub use rollback::{
    RollbackIntent, RollbackPreview, rollback_cell, rollback_cell_intent, rollback_file,
    rollback_file_preview,
};
pub use select::adapter_for;
pub use state::StateDir;

use codex_proto::{CodexError, ErrorCode, ErrorPayload};

/// Lowercase hex of arbitrary bytes.
pub(crate) fn bytes_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

/// A coded error with no hint.
pub(crate) fn error(code: ErrorCode, message: impl Into<String>) -> CodexError {
    CodexError::Coded(ErrorPayload::new(code, message))
}

/// A coded error with a hint.
pub(crate) fn error_hint(
    code: ErrorCode,
    message: impl Into<String>,
    hint: impl Into<String>,
) -> CodexError {
    CodexError::Coded(ErrorPayload::new(code, message).with_hint(hint))
}
