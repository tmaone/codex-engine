//! Byte-level helpers shared by the adapters: splicing, hashing, BOM and line-ending checks.

use codex_proto::{ErrorCode, Span};

use crate::patch::ByteRange;
use crate::{Result, error, error_at};

/// The UTF-8 byte-order mark.
pub(crate) const UTF8_BOM: [u8; 3] = [0xEF, 0xBB, 0xBF];

/// Does `bytes` start with a UTF-8 byte-order mark?
pub(crate) fn has_bom(bytes: &[u8]) -> bool {
    bytes.starts_with(&UTF8_BOM)
}

/// The `blake3` content hash used for `Patch::base_hash` / `Patch::result_hash` (§24.3).
pub fn content_hash(bytes: &[u8]) -> [u8; 32] {
    *blake3::hash(bytes).as_bytes()
}

/// Splice `replacement` into `old` at `range`: `old[..start] + replacement + old[end..]`.
///
/// A range outside `old`, or with `start > end`, is `E_VALIDATION`.
pub fn splice(old: &[u8], range: ByteRange, replacement: &str) -> Result<Vec<u8>> {
    if range.start > range.end || range.end > old.len() {
        return Err(error(
            ErrorCode::Validation,
            format!(
                "splice range {}..{} is out of bounds for {} bytes",
                range.start,
                range.end,
                old.len()
            ),
        ));
    }
    let prefix = old.get(..range.start).unwrap_or(&[]);
    let suffix = old.get(range.end..).unwrap_or(&[]);
    let mut out = Vec::with_capacity(prefix.len() + replacement.len() + suffix.len());
    out.extend_from_slice(prefix);
    out.extend_from_slice(replacement.as_bytes());
    out.extend_from_slice(suffix);
    Ok(out)
}

/// One line ending found in a byte slice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LineEnding {
    Lf,
    Crlf,
}

impl LineEnding {
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            LineEnding::Lf => "\n",
            LineEnding::Crlf => "\r\n",
        }
    }
}

/// Every line ending inside `text`, in order (`\r\n` counts once, as CRLF).
pub(crate) fn endings_in(text: &str) -> Vec<LineEnding> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    for (i, byte) in bytes.iter().enumerate() {
        if *byte == b'\n' {
            if i > 0 && bytes.get(i - 1) == Some(&b'\r') {
                out.push(LineEnding::Crlf);
            } else {
                out.push(LineEnding::Lf);
            }
        }
    }
    out
}

/// The line ending of the line `offset` falls on: the next `\n` at or after `offset`, else the
/// last `\n` before it, else `None` for a file without a single line break.
pub(crate) fn line_ending_in_effect(old: &[u8], offset: usize) -> Option<LineEnding> {
    let classify = |index: usize| {
        if index > 0 && old.get(index - 1) == Some(&b'\r') {
            LineEnding::Crlf
        } else {
            LineEnding::Lf
        }
    };
    let from = offset.min(old.len());
    if let Some(rel) = old
        .get(from..)
        .and_then(|tail| tail.iter().position(|b| *b == b'\n'))
    {
        return Some(classify(from + rel));
    }
    let before = old.get(..from).unwrap_or(&[]);
    before.iter().rposition(|b| *b == b'\n').map(classify)
}

/// W4: any line ending the replacement introduces must equal the line ending in effect at the
/// insertion point; a single-line file may not gain one. Existing endings are untouched because
/// W3 pins every byte outside the range.
pub(crate) fn check_line_endings(
    old: &[u8],
    range: ByteRange,
    replacement: &str,
    allow_new_lines: bool,
) -> Result<()> {
    let introduced = endings_in(replacement);
    if introduced.is_empty() {
        return Ok(());
    }
    let mixed = introduced
        .iter()
        .any(|ending| Some(*ending) != introduced.first().copied());
    let expected = line_ending_in_effect(old, range.start);
    for ending in introduced {
        match expected {
            None => {
                if allow_new_lines {
                    // A line-oriented format (TOML) may introduce its first line break; the
                    // replacement must still use one ending throughout.
                    if mixed {
                        return Err(error(
                            ErrorCode::Validation,
                            "W4 line endings: the replacement mixes line endings and the file has \
                             no line break to copy",
                        ));
                    }
                    continue;
                }
                return Err(error(
                    ErrorCode::Validation,
                    "W4 line endings: the file has no line breaks and the replacement introduces \
                     one (refused, not normalised)",
                ));
            }
            Some(effective) if effective != ending => {
                return Err(error(
                    ErrorCode::Validation,
                    format!(
                        "W4 line endings: the replacement uses {:?} but the file uses {:?} here \
                         (mixed endings are preserved, never normalised)",
                        ending.as_str(),
                        effective.as_str()
                    ),
                ));
            }
            Some(_) => {}
        }
    }
    Ok(())
}

/// Build a [`Span`] for a byte offset in `text` (text after any BOM), shifting by `base` so that
/// spans carry absolute byte offsets.
pub(crate) fn span_at(text: &str, base: usize, start: usize, end: usize) -> Span {
    let clamped = start.min(text.len());
    let (line, col) = codex_proto::span::line_col(text, clamped);
    let start_abs = u32::try_from(base + start).unwrap_or(u32::MAX);
    let end_abs = u32::try_from(base + end).unwrap_or(u32::MAX);
    Span::new(start_abs, end_abs, line, col)
}

/// A validation error that carries a span copied from an inner error.
pub(crate) fn validation_with_span(message: impl Into<String>, span: Option<Span>) -> crate::Error {
    match span {
        Some(span) => error_at(ErrorCode::Validation, message, span),
        None => error(ErrorCode::Validation, message),
    }
}

// ---------------------------------------------------------------------------
// Line helpers shared by the adapters (TOML is line-oriented; JSON reuses them
// for indentation and multi-line arrays)
// ---------------------------------------------------------------------------

/// The indentation of the line `pos` falls on: the spaces/tabs between the previous line break
/// and `pos`, or empty when the token is not at the start of a line's whitespace run.
pub(crate) fn indent_before(bytes: &[u8], pos: usize) -> &str {
    let start = line_start_of(bytes, pos);
    if start == pos {
        ""
    } else {
        text_slice(bytes, ByteRange::new(start, pos)).unwrap_or("")
    }
}

/// The start of the whitespace run before `pos` when it begins a line (after a line break or at
/// the start of the file); otherwise `pos` itself.
pub(crate) fn line_start_of(bytes: &[u8], pos: usize) -> usize {
    let mut start = pos;
    while start > 0 && matches!(bytes.get(start - 1), Some(b' ' | b'\t')) {
        start -= 1;
    }
    if start == 0 || bytes.get(start - 1) == Some(&b'\n') {
        start
    } else {
        pos
    }
}

/// Where a line ends, starting at `from`: skip spaces/tabs, a trailing `#` comment, then the line
/// ending. Returns the position just after the line ending, whether there was one, and its text.
/// Without a line ending (end of file) the position is `bytes.len()`.
pub(crate) fn line_end_after(bytes: &[u8], from: usize) -> (usize, bool, &'static str) {
    let mut pos = from.min(bytes.len());
    while matches!(bytes.get(pos), Some(b' ' | b'\t')) {
        pos += 1;
    }
    if bytes.get(pos) == Some(&b'#') {
        while !matches!(bytes.get(pos), None | Some(b'\n' | b'\r')) {
            pos += 1;
        }
    }
    match (bytes.get(pos), bytes.get(pos + 1)) {
        (Some(b'\r'), Some(b'\n')) => (pos + 2, true, "\r\n"),
        (Some(b'\n'), _) => (pos + 1, true, "\n"),
        _ => (bytes.len(), false, "\n"),
    }
}

/// A slice of the document bytes as `&str` (documents are UTF-8 by construction).
pub(crate) fn text_slice(bytes: &[u8], range: ByteRange) -> Result<&str> {
    let slice = range.slice(bytes).ok_or_else(|| {
        error(
            ErrorCode::Validation,
            format!(
                "byte range {}..{} is out of bounds for {} bytes",
                range.start,
                range.end,
                bytes.len()
            ),
        )
    })?;
    std::str::from_utf8(slice).map_err(|_| {
        error(
            ErrorCode::Validation,
            format!("bytes {}..{} are not UTF-8", range.start, range.end),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splice_inserts_replaces_and_validates_bounds() {
        let old = b"abcdef";
        assert_eq!(
            splice(old, ByteRange::new(2, 2), "XY").unwrap(),
            b"abXYcdef"
        );
        assert_eq!(splice(old, ByteRange::new(1, 4), "Z").unwrap(), b"aZef");
        assert_eq!(splice(old, ByteRange::new(6, 6), "").unwrap(), old);
        let err = splice(old, ByteRange::new(4, 9), "").unwrap_err();
        assert_eq!(err.code(), ErrorCode::Validation);
        let err = splice(old, ByteRange::new(5, 4), "").unwrap_err();
        assert_eq!(err.code(), ErrorCode::Validation);
    }

    #[test]
    fn line_endings_classify_lf_and_crlf() {
        assert_eq!(endings_in("a\nb\n"), vec![LineEnding::Lf, LineEnding::Lf]);
        assert_eq!(
            endings_in("a\r\nb\n"),
            vec![LineEnding::Crlf, LineEnding::Lf]
        );
        assert!(endings_in("no breaks").is_empty());
    }

    #[test]
    fn line_ending_in_effect_prefers_the_line_at_the_offset() {
        assert_eq!(
            line_ending_in_effect(b"a\r\nb\r\n", 1),
            Some(LineEnding::Crlf)
        );
        assert_eq!(line_ending_in_effect(b"a\nb\r\n", 1), Some(LineEnding::Lf));
        assert_eq!(line_ending_in_effect(b"a\r\nb\n", 4), Some(LineEnding::Lf));
        assert_eq!(line_ending_in_effect(b"no breaks", 3), None);
    }

    #[test]
    fn w4_refuses_a_foreign_or_new_ending() {
        assert!(check_line_endings(b"{\r\n}", ByteRange::new(1, 1), "\r\n", false).is_ok());
        let err = check_line_endings(b"{\r\n}", ByteRange::new(1, 1), "\n", false).unwrap_err();
        assert_eq!(err.code(), ErrorCode::Validation);
        assert!(err.to_payload().message.contains("W4"));
        let err = check_line_endings(b"{}", ByteRange::new(1, 1), "\n", false).unwrap_err();
        assert!(err.to_payload().message.contains("W4"));
        assert!(check_line_endings(b"{}", ByteRange::new(1, 1), " ", false).is_ok());
    }
}
