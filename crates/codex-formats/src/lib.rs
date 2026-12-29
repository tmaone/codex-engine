//! `codex-formats` — the adapter layer of Codex Engine (spec §7.3, §24.1, §24.3, §24.4; §29.1).
//!
//! This crate is the format contract of the write path: the shared write types ([`Op`],
//! [`Anchor`], [`Patch`], [`Caps`], [`Document`]) and the [`Adapter`] trait every format adapter
//! implements. T101 ships the core and a complete **JSON adapter** ([`JsonAdapter`]); the TOML and
//! fish adapters (T102, T103) plug into the same trait without touching `codex-write`.
//!
//! # The adapter contract (§7.3)
//!
//! An adapter never rewrites a file: [`Adapter::parse`] produces a [`Document`] that owns the
//! original bytes, a [`DataValue`] view of the document and a **CST-lite** (node kinds + byte
//! ranges) of the same bytes; [`Adapter::plan`] turns a target [`CellPath`], an [`Op`] and a value
//! into a [`Patch`] — a structural [`Anchor`], the exact replacement bytes for the anchored range
//! and the `blake3` hashes of the file before and after — and [`Adapter::validate`] runs the
//! adapter-side checks of W1–W6 (§24.4) on the bytes the committer is about to write. Offsets are
//! never carried across calls: a `Patch` stores the anchor, and [`resolve_range`] recomputes the
//! byte range from a fresh parse, returning `E_ANCHOR_GONE` when the structure moved away.
//!
//! # Errors
//!
//! Adapter functions return [`Error`], which is `codex_proto::ErrorPayload` — the §17.3 envelope
//! payload (`code`, `message`, `path`, `span`, `hint`, `candidates`) every later stage converts
//! into a response envelope. T101's order names `codex_proto::CodexError` as the error type, but
//! that enum has six variants (`Parse`, `NotFound`, `Ambiguous`, `UnknownDomain`, `NotMounted`,
//! `NoFacet`) and cannot carry `E_UNSUPPORTED_FORMAT`, `E_VALIDATION`, `E_ANCHOR_GONE`,
//! `E_TOO_LARGE` or `E_ENCODING`, and `crates/codex-proto/**` is outside T101's allowed paths —
//! so the adapter layer uses the payload type directly and records the decision in the order's
//! `## RESULT`. `E_UNSUPPORTED_OP` does not exist in §17.3 or in `ErrorCode`: refusals of `+=` /
//! `-=` on a target that is not a list or object carry `ErrorCode::Unsupported` (`E_UNSUPPORTED`)
//! with a message naming the op and the target kind.
//!
//! # The `validate` split (§24.4)
//!
//! [`Adapter::validate`] implements what the adapter can see from `old`, `new` and the `Patch`:
//!
//! * **W1 reparse** — `new` must parse; a failure is `E_VALIDATION`.
//! * **W2 semantic (type-strict)** — the value the replacement carries re-parses to the same
//!   typed [`DataValue`] as the anchored node in `new` (`"4"` is not `4`). The request-level W2
//!   (`resolve(new_doc, target) == requested value`) is asserted by [`Adapter::plan`] itself,
//!   because §7.3's `validate` signature does not receive the target or the requested value; the
//!   gate in `codex-write` re-asserts it on its own request record.
//! * **W3 untouched region** — `new` must equal `old` with the patch's replacement spliced into
//!   the range [`resolve_range`] finds for the patch anchor; any other difference is
//!   `E_VALIDATION`. Because the bytes outside the range are identical, a token-level diff of
//!   the untouched region is empty by construction.
//! * **W4 line endings** — line endings already in the file are untouched (W3); any line ending
//!   the replacement introduces must equal the ending of the line it is inserted into (a single-
//!   line file may not gain one). Mixed files keep their mix; nothing is normalised.
//! * **W5 encoding** — `old` and `new` must be UTF-8 and must agree on the leading byte-order mark.
//! * **W6 size** — the result may not exceed the adapter's parse cap (default 4 MB, [`PARSE_CAP`]).
//! * **W7** — path containment, managed-file and elevation refusals belong to `codex-write`
//!   (T104); adapters do no filesystem I/O at all.

#![forbid(unsafe_code)]

mod adapter;
mod anchor;
mod bytes;
mod caps;
mod document;
mod json;
mod op;
mod patch;
mod range;

pub use adapter::Adapter;
pub use anchor::{
    Anchor, AnchorKind, PathStep, SelectorStep, format_selector, parse_selector, path_steps,
};
pub use bytes::{content_hash, splice};
pub use caps::{Caps, Confidence};
pub use document::{Cst, Document, Node, NodeKind};
pub use json::{JSON_PARSE_CAP, JsonAdapter, PARSE_CAP};
pub use op::Op;
pub use patch::{ByteRange, Patch, Warning};
pub use range::resolve_range;

use codex_proto::{CodexError, ErrorCode, ErrorPayload, Span};

/// The result type of the adapter layer.
pub type Result<T> = std::result::Result<T, Error>;

/// The adapter-layer error: the §17.3 payload shape (`code` + `message` + optional detail).
pub type Error = ErrorPayload;

/// Build an error from a §17.3 code and a message.
pub fn error(code: ErrorCode, message: impl Into<String>) -> Error {
    ErrorPayload::new(code, message)
}

/// Build an error that carries a byte span (and its line:col) in the input.
pub fn error_at(code: ErrorCode, message: impl Into<String>, span: Span) -> Error {
    ErrorPayload::new(code, message).with_span(span)
}

/// The error code of a payload (convenience for tests and the gate).
pub fn error_code(err: &Error) -> ErrorCode {
    err.code
}

impl From<CodexError> for Error {
    fn from(err: CodexError) -> Self {
        err.to_payload(None)
    }
}
