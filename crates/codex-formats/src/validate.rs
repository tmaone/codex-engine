//! The shared W1–W6 validation driver of §24.4.
//!
//! [`validate_common`] runs the format-independent checks on the bytes a committer is about to
//! write, for any adapter that implements [`Adapter`](crate::Adapter):
//!
//! * **W5 encoding** — `old` and `new` are UTF-8 and agree on a leading byte-order mark.
//! * **W6 size** — neither side exceeds the adapter's parse cap.
//! * **W1 reparse** — `old` parses and `new` parses; a failure on the new side is `E_VALIDATION`.
//! * **W3 untouched region** — `new` equals `old` with `patch.replacement` spliced into the range
//!   [`resolve_range`](crate::resolve_range) finds for the patch anchor on a fresh parse of `old`.
//! * **W4 line endings** — any line ending the replacement introduces equals the ending of the
//!   line it lands on, and a single-line file may not gain one.
//! * the result hash is `blake3` of `new`.
//!
//! The adapter then supplies its own **W2** check as `semantic`, reading the anchored value back
//! from the freshly parsed `new` document. W7 belongs to `codex-write`.

use crate::Result;
use crate::bytes::{check_line_endings, content_hash, has_bom, splice, validation_with_span};
use crate::document::{Document, validation};
use crate::error;
use crate::patch::Patch;
use crate::range::resolve_range;

use codex_proto::ErrorCode;

/// Run W1, W3, W4, W5, W6 and the result-hash check, then the adapter's W2 `semantic` check on the
/// freshly parsed `new` document.
pub(crate) fn validate_common(
    parse: &dyn Fn(&[u8]) -> Result<Document>,
    cap: usize,
    old: &[u8],
    new: &[u8],
    patch: &Patch,
    allow_new_lines: bool,
    semantic: impl FnOnce(&Document) -> Result<()>,
) -> Result<()> {
    // W5: UTF-8 and the BOM must be preserved.
    if has_bom(old) != has_bom(new) {
        return Err(error(
            ErrorCode::Encoding,
            "W5 BOM: the leading byte-order mark must be preserved",
        ));
    }
    for (label, bytes) in [("old", old), ("new", new)] {
        let base = if has_bom(bytes) { 3 } else { 0 };
        let body = bytes.get(base..).unwrap_or(&[]);
        if std::str::from_utf8(body).is_err() {
            return Err(error(
                ErrorCode::Encoding,
                format!(
                    "W5 encoding: the `{label}` bytes are not valid UTF-8; the file is refused, \
                     not transcoded"
                ),
            ));
        }
    }
    // W6: the cap.
    if old.len() > cap {
        return Err(error(
            ErrorCode::TooLarge,
            format!(
                "W6 size: the input is {} bytes; the parse cap is {cap} bytes",
                old.len()
            ),
        ));
    }
    if new.len() > cap {
        return Err(error(
            ErrorCode::TooLarge,
            format!(
                "W6 size: the result is {} bytes; the parse cap is {cap} bytes",
                new.len()
            ),
        ));
    }
    // W1: both sides parse; a failure on the new side is a validation failure.
    let old_doc = parse(old).map_err(|e| {
        validation_with_span(
            format!("W1: the old bytes do not parse: {}", e.to_payload().message),
            e.to_payload().span,
        )
    })?;
    let new_doc = match parse(new) {
        Ok(doc) => doc,
        Err(e) => {
            return Err(validation_with_span(
                format!("W1 reparse: {}", e.to_payload().message),
                e.to_payload().span,
            ));
        }
    };
    // W3: every byte outside the anchored range is untouched.
    let range = resolve_range(&old_doc, &patch.anchor)?;
    let expected = splice(old, range, &patch.replacement)?;
    if expected != new {
        return Err(validation(
            "W3 untouched region: the new bytes differ from old + the replacement at the anchor \
             (bytes outside the anchored range must not change)",
        ));
    }
    // W4: line endings the replacement introduces match the line it lands on.
    check_line_endings(old, range, &patch.replacement, allow_new_lines)?;
    if content_hash(new) != patch.result_hash {
        return Err(validation(
            "the result hash does not match the new bytes (result_hash must be blake3 of the \
             result)",
        ));
    }
    // W2: the adapter's type-strict read-back of the anchored value in `new`.
    semantic(&new_doc)
}
