//! Value-shape patterns for the shared scrubber.
//!
//! The regex crate uses a finite-automaton engine, so every pattern here is linear in the input
//! length — no nested-quantifier backtracking. The only filtering is the long-base64
//! character-class check, which is O(n) over the matched run.

use regex::Regex;

/// The exact replacement literal for every scrubbed secret (§19.5, C87-5).
pub const REDACTED: &str = "<REDACTED:secret>";

/// A compiled value pattern and an optional character-class filter for its match text.
#[derive(Debug)]
pub(crate) struct ValuePattern {
    /// The compiled shape regex.
    pub(crate) regex: Regex,
    /// When present, a match is a secret only if this returns true.
    pub(crate) accept: Option<fn(&str) -> bool>,
}

impl ValuePattern {
    /// Whether `matched` is accepted as a secret by this pattern.
    pub(crate) fn accepts(&self, matched: &str) -> bool {
        match self.accept {
            Some(check) => check(matched),
            None => true,
        }
    }
}

/// Long-base64 character-class check: a candidate run is a secret only when it is ≥ 32
/// characters and contains at least one ASCII digit and one ASCII letter (the regex already
/// guarantees the base64 alphabet + optional `=` padding). This rejects long ordinary words,
/// all-letter runs and `=` runs; a 32+ hex run is a secret either way (the hex pattern also
/// matches it; all-hex is a subset of the base64 alphabet).
///
/// A candidate containing `/` is rejected unless it also contains `+` or `=` padding: the
/// base64 alphabet includes `/`, which makes ordinary absolute path runs (macOS runner
/// `$TMPDIR`, `/private/var/folders/...`) look like long base64. Path runs have no `+` or
/// `=`; padded or `+`-bearing base64 blobs still match. Tradeoff: an unpadded base64 blob
/// containing `/` and no `+` is not flagged, because `/` is overwhelmingly a path separator.
fn accept_long_base64(matched: &str) -> bool {
    if matched.len() < 32 {
        return false;
    }
    let mut has_digit = false;
    let mut has_letter = false;
    let mut has_slash = false;
    let mut has_plus_or_padding = false;
    for byte in matched.bytes() {
        if byte.is_ascii_digit() {
            has_digit = true;
        } else if byte.is_ascii_alphabetic() {
            has_letter = true;
        } else if byte == b'/' {
            has_slash = true;
        } else if byte == b'+' || byte == b'=' {
            has_plus_or_padding = true;
        }
    }
    has_digit && has_letter && (!has_slash || has_plus_or_padding)
}

/// Compile the value-shape table. The literals are fixed and valid; `Regex::new` cannot fail for
/// them, and a failure would simply leave the pattern out rather than panic (no `unwrap`/`expect`
/// in library code).
pub(crate) fn value_patterns() -> Vec<ValuePattern> {
    // Order matters only for overlapping shapes (Bearer before provider tokens; JWT before
    // hex/base64 so a JWT is replaced as one match). Everything is replaced by REDACTED anyway.
    type AcceptFn = fn(&str) -> bool;
    type PatternSpec = (&'static str, Option<AcceptFn>);
    const TABLE: &[PatternSpec] = &[
        // PEM private-key blocks, including PGP blocks; an unclosed header scrubs to end of text.
        (
            r"(?s)-----BEGIN [A-Z0-9 ]*PRIVATE KEY(?: BLOCK)?-----.*?(?:-----END [A-Z0-9 ]*PRIVATE KEY(?: BLOCK)?-----|\z)",
            None,
        ),
        // Authorization header bearer token.
        (r"(?i)\bBearer[ \t]+[A-Za-z0-9._~+/=-]{6,}", None),
        // OpenAI / Anthropic / Stripe-style `sk-…` and Stripe `sk_live_…` / `sk_test_…`.
        (r"\bsk[-_][A-Za-z0-9_-]{6,}", None),
        // GitHub tokens (classic and fine-grained).
        (
            r"\b(?:ghp_|gho_|ghu_|ghs_|ghr_|github_pat_)[A-Za-z0-9_]{6,}",
            None,
        ),
        // AWS access key id.
        (r"\bAKIA[0-9A-Z]{16}\b", None),
        // Slack tokens.
        (r"\bxox[baprs]-[A-Za-z0-9-]{6,}", None),
        // JSON Web Token (three base64url segments, first begins eyJ).
        (r"\beyJ[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+", None),
        // Long hex runs (32+ hex chars): includes 64-hex blake3 values in text by decision.
        (r"\b[0-9a-fA-F]{32,}\b", None),
        // Long base64/hex runs (32+ base64 chars, optional padding) with the character-class check.
        (
            r"\b[A-Za-z0-9+/]{32,}={0,2}",
            Some(accept_long_base64 as fn(&str) -> bool),
        ),
    ];
    TABLE
        .iter()
        .filter_map(|(pattern, accept)| {
            Regex::new(pattern).ok().map(|regex| ValuePattern {
                regex,
                accept: *accept,
            })
        })
        .collect()
}
