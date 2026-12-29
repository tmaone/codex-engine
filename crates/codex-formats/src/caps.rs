//! Adapter capabilities and sniff confidence (§7.3).

/// The capability flags of an adapter (§7.3 capability table).
///
/// For JSON the table reads: write **yes**, comment-preserving **n/a**, block granularity **key** —
/// so `writable: true`, `comment_preserving: false` (JSON has no comments; JSONC is refused as its
/// own format, V56), `block_granular: false` (the grain is one member or element value) and
/// `needs_cst: true` (a byte range for the anchored value comes from the CST-lite).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Caps {
    /// The adapter can plan writes for this format.
    pub writable: bool,
    /// A rewrite keeps every comment in place. `false` means "not applicable or not preserved".
    pub comment_preserving: bool,
    /// Granularity is a whole block (statement/table) rather than a single value.
    pub block_granular: bool,
    /// The adapter needs the CST-lite byte ranges to splice without reformatting.
    pub needs_cst: bool,
}

/// How strongly some bytes (and an optional extension hint) look like one format (§7.3 `sniff`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Confidence {
    /// Not this format.
    No,
    /// Plausible: the hint (file extension) says so, the bytes do not settle it.
    Weak,
    /// The bytes carry this format's signature.
    Strong,
}

impl Confidence {
    /// The label used in records and diagnostics.
    pub const fn as_str(self) -> &'static str {
        match self {
            Confidence::No => "no",
            Confidence::Weak => "weak",
            Confidence::Strong => "strong",
        }
    }
}
