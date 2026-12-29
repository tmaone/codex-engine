//! The shared write types: byte ranges, warnings and the anchored [`Patch`] (§24.3).

use std::fmt;
use std::path::PathBuf;

use crate::anchor::Anchor;

/// A half-open byte range `[start, end)` into a file's bytes (absolute offsets: a leading
/// byte-order mark, if any, occupies bytes `0..3`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ByteRange {
    /// First byte of the range.
    pub start: usize,
    /// One past the last byte of the range.
    pub end: usize,
}

impl ByteRange {
    /// Build a range.
    pub const fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }

    /// The number of bytes covered.
    pub const fn len(&self) -> usize {
        self.end.saturating_sub(self.start)
    }

    /// Is the range empty (an insertion point)?
    pub const fn is_empty(&self) -> bool {
        self.start >= self.end
    }

    /// The bytes of `bytes` covered by this range, if it is in bounds.
    pub fn slice<'a>(&self, bytes: &'a [u8]) -> Option<&'a [u8]> {
        if self.start <= self.end {
            bytes.get(self.start..self.end)
        } else {
            None
        }
    }
}

/// A non-fatal notice carried by a [`Patch`] (§24.3 `warnings`).
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Warning {
    /// More than one writer sets the same value; the patch picked the effective one and names
    /// the others (produced by domains that resolve several places, e.g. fish `PATH`).
    MultiWriter {
        /// The other locations that write the same value.
        others: Vec<String>,
    },
    /// The operation changes nothing: §24.1's "warning, no write" (duplicate append, element or
    /// key absent on remove). The patch's replacement is empty.
    NoOp {
        /// Why the plan is a no-op.
        reason: String,
    },
}

impl fmt::Display for Warning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Warning::MultiWriter { others } => {
                write!(f, "multiple writers; also set at: {}", others.join(", "))
            }
            Warning::NoOp { reason } => write!(f, "no write: {reason}"),
        }
    }
}

/// An anchored plan to change one region of one file (§24.3).
///
/// The patch stores no byte offsets: the committer resolves [`Patch::anchor`] against a fresh
/// parse with [`crate::resolve_range`] and splices [`Patch::replacement`] there (§24.3 "replacement
/// bytes are derived at commit from a fresh parse"). `base_hash` and `result_hash` are `blake3`
/// of the file bytes before the change and of the expected result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Patch {
    /// The file the patch applies to (`Document::file`; empty when the document was parsed
    /// without a path).
    pub file: PathBuf,
    /// `blake3` of the bytes the plan was made against.
    pub base_hash: [u8; 32],
    /// The structural anchor the range is resolved from at commit time.
    pub anchor: Anchor,
    /// The exact bytes spliced in at the resolved range. Empty for a no-op patch.
    pub replacement: String,
    /// Non-fatal notices (multi-writer, no-op).
    pub warnings: Vec<Warning>,
    /// `blake3` of the expected result bytes (old bytes with the replacement spliced in).
    pub result_hash: [u8; 32],
}

impl Patch {
    /// A patch with an empty replacement changes nothing (§24.1 no-op).
    pub fn is_noop(&self) -> bool {
        self.replacement.is_empty()
    }
}
