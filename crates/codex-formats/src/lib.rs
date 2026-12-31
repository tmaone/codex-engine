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
//! Every fallible function returns [`Result`] = `Result<T, codex_proto::CodexError>`, the shared
//! error type (§17.3 catalogue in [`codex_proto::ErrorCode`]). `E_PARSE` is [`CodexError::Parse`];
//! every other §17.3 code is carried as its wire payload, `CodexError::Coded(ErrorPayload)`
//! (ORD-101 `## Answer` item 3). There is no `E_UNSUPPORTED_OP`: when an op does not apply to the
//! target, the code is [`codex_proto::ErrorCode::Unsupported`] (`E_UNSUPPORTED`) and the message
//! names the op and the target kind.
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
pub mod bash;
mod bytes;
mod caps;
mod document;
mod fish;
mod json;
pub mod nix;
mod op;
mod patch;
mod range;
mod resolve;
pub mod shell_adapter;
mod toml;
mod validate;
pub mod zsh;

pub use adapter::Adapter;
pub use anchor::{
    Anchor, AnchorKind, PathStep, SelectorStep, format_selector, parse_selector, path_steps,
};
pub use bash::{
    LoadFile, ShellAnchor, ShellDocument, ShellSplice, ShellStatement, StatementKind,
    bash_load_order, plan_alias as bash_plan_alias, plan_remove as bash_plan_remove,
    plan_set as bash_plan_set, resolve_range as bash_resolve_range, validate as bash_validate,
};
pub use bytes::{content_hash, splice};
pub use caps::{Caps, Confidence};
pub use document::{Cst, Document, Node, NodeKind};
pub use fish::{FISH_PARSE_CAP, FishAdapter};
pub use json::{JSON_PARSE_CAP, JsonAdapter, PARSE_CAP};
pub use nix::{NIX_PARSE_CAP, NixAdapter, NixOption, NixStructure};
pub use op::Op;
pub use patch::{ByteRange, Patch, Warning};
pub use range::resolve_range;
pub use shell_adapter::{
    AdapterPlan, EnvAdapter, adapter_for_path, commit_adapter_write, is_env_surface,
    plan_adapter_write, render_adapter_plan,
};
pub use toml::{TOML_PARSE_CAP, TomlAdapter};
pub use zsh::{BashAdapter, ZshAdapter, default_shells, env_config_surfaces, zsh_load_order};

use codex_proto::{CodexError, ErrorCode, ErrorPayload, ParseError, Span};

/// The result type of the adapter layer: the shared [`CodexError`].
pub type Result<T> = std::result::Result<T, Error>;

/// The adapter error type: `codex_proto::CodexError` (no private error enum).
pub type Error = CodexError;

/// A non-parse §17.3 error: `CodexError::Coded(ErrorPayload::new(code, message))`.
pub fn coded(code: ErrorCode, message: impl Into<String>) -> Error {
    CodexError::Coded(ErrorPayload::new(code, message))
}

/// A `Coded` error from an already-built payload.
pub fn coded_payload(payload: ErrorPayload) -> Error {
    CodexError::Coded(payload)
}

/// An `E_PARSE` error: the existing `CodexError::Parse(ParseError)`.
pub fn parse_error(message: impl Into<String>, span: Span) -> Error {
    CodexError::Parse(ParseError::new(message, span))
}

/// A non-parse §17.3 error that carries a byte span (and its `line:col`).
pub fn error_at(code: ErrorCode, message: impl Into<String>, span: Span) -> Error {
    CodexError::Coded(ErrorPayload::new(code, message).with_span(span))
}

/// Build a non-parse §17.3 error from a code and a message (short form of [`coded`]).
pub fn error(code: ErrorCode, message: impl Into<String>) -> Error {
    coded(code, message)
}

/// The wire payload of any [`CodexError`] (for records and the response envelope).
pub fn payload(err: &Error) -> ErrorPayload {
    err.to_payload()
}
