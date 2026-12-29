//! Byte spans with 1-based line/column positions (§17.3: an error carries a byte span and
//! `line:col`).

use std::fmt;

use serde::{Deserialize, Serialize};

/// A half-open byte range `[start, end)` in some source, plus the 1-based line and column of
/// `start`. All four fields are byte/line positions into the parsed input; nothing is inferred.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Span {
    /// Byte offset of the first byte (inclusive).
    pub start: u32,
    /// Byte offset one past the last byte (exclusive).
    pub end: u32,
    /// 1-based line of `start` (a newline-counted line; 1 for the first line).
    pub line: u32,
    /// 1-based column of `start`, counted in characters from the start of `line`.
    pub col: u32,
}

impl Span {
    /// Build a span from explicit parts.
    pub const fn new(start: u32, end: u32, line: u32, col: u32) -> Self {
        Self {
            start,
            end,
            line,
            col,
        }
    }

    /// An empty span at byte 0 of line 1.
    pub const fn zero() -> Self {
        Self::new(0, 0, 1, 1)
    }

    /// Length of the span in bytes.
    pub const fn len(&self) -> u32 {
        self.end.saturating_sub(self.start)
    }

    /// Whether the span covers no bytes.
    pub const fn is_empty(&self) -> bool {
        self.end <= self.start
    }
}

impl fmt::Display for Span {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}:{} (bytes {}..{})",
            self.line, self.col, self.start, self.end
        )
    }
}

/// Compute the 1-based `(line, col)` of a byte offset in `src`.
///
/// `offset` is clamped to `src.len()` and to a character boundary by walking back to it, so the
/// function never panics on an offset that lands inside a multi-byte character.
pub fn line_col(src: &str, offset: usize) -> (u32, u32) {
    let mut end = offset.min(src.len());
    while end > 0 && !src.is_char_boundary(end) {
        end -= 1;
    }
    let mut line: u32 = 1;
    let mut line_start = 0usize;
    for (i, b) in src.as_bytes()[..end].iter().enumerate() {
        if *b == b'\n' {
            line += 1;
            line_start = i + 1;
        }
    }
    let col = src[line_start..end].chars().count() as u32 + 1;
    (line, col)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_col_first_line() {
        assert_eq!(line_col("env.PATH", 0), (1, 1));
        assert_eq!(line_col("env.PATH", 4), (1, 5));
        assert_eq!(line_col("env.PATH", 8), (1, 9));
    }

    #[test]
    fn line_col_multi_line() {
        let s = "env.PATH\nfoo.bar\nbaz";
        assert_eq!(line_col(s, 0), (1, 1));
        assert_eq!(line_col(s, 9), (2, 1));
        assert_eq!(line_col(s, 13), (2, 5));
        assert_eq!(line_col(s, 17), (3, 1));
    }

    #[test]
    fn line_col_counts_characters_not_bytes() {
        let s = "a.é.b";
        // 'é' occupies bytes 2..4; the '.' after it is byte 4 -> column 4 (three chars before).
        assert_eq!(line_col(s, 2), (1, 3));
        assert_eq!(line_col(s, 4), (1, 4));
        assert_eq!(line_col(s, 5), (1, 5));
        assert_eq!(line_col(s, 6), (1, 6));
    }

    #[test]
    fn line_col_clamps_out_of_range_and_mid_char() {
        let s = "a.é";
        assert_eq!(line_col(s, 99), (1, 4));
        // offset 3 is inside 'é' (bytes 2..4): walks back to 2 -> column 3.
        assert_eq!(line_col(s, 3), (1, 3));
    }

    #[test]
    fn span_len_and_display() {
        let s = Span::new(4, 9, 1, 5);
        assert_eq!(s.len(), 5);
        assert!(!s.is_empty());
        assert_eq!(s.to_string(), "1:5 (bytes 4..9)");
        assert!(Span::zero().is_empty());
    }
}
