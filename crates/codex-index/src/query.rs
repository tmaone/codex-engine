//! Query-shape detection per §25.3 (D4).
//!
//! Precedence in [`classify`]:
//! 1. exact dictionary hit → [`QueryShape::LiteralPath`] (caller resolves, no search);
//! 2. flag lookup (`-…`/`--…`, or a quoted flag string) → [`QueryShape::FlagLookup`] (M2 falls
//!    through to lexical; the seed is M6);
//! 3. contains `.`, `/` or `[` → [`QueryShape::PathPrefix`] (fuzzy over the dictionary, filtered
//!    by prefix);
//! 4. whitespace (or empty/whitespace-only) → [`QueryShape::NaturalLanguage`];
//! 5. otherwise → [`QueryShape::NameIsh`] (lexical + fuzzy).
//!
//! [`QueryShape::PackageIntent`] exists for §25.3 completeness but **is never produced in M2**:
//! package detection needs the package-manager metadata/corpus that lands in M5; `classify`
//! records no heuristic for it.

use crate::dict::PathDictionary;

/// The query shapes the router recognises (§25.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum QueryShape {
    /// Exact dictionary hit: resolve, no search.
    LiteralPath,
    /// Path prefix/partial (contains `.`, `/` or `[` but is not an exact hit): fuzzy filtered by
    /// prefix.
    PathPrefix,
    /// One token, no spaces: lexical + fuzzy.
    NameIsh,
    /// Natural language: semantic + lexical (M3); in M2 lexical only.
    NaturalLanguage,
    /// Flag lookup (`--cask`, quoted flags, `-prune`): routed to the seed later; in M2 it falls
    /// through to lexical.
    FlagLookup,
    /// Package intent (`terminal file manager`): package search + semantic; **never produced in
    /// M2** (package catalogues and detection are M5).
    PackageIntent,
}

/// Whether `query` looks path-like: contains `.`, `/` or `[` (§25.2/§25.3).
pub fn is_path_like(query: &str) -> bool {
    query.contains('.') || query.contains('/') || query.contains('[')
}

/// Classify `query` using `dict` for the exact literal-path rule (§25.3).
pub fn classify(query: &str, dict: &PathDictionary) -> QueryShape {
    if dict.contains(query) {
        return QueryShape::LiteralPath;
    }
    let trimmed = query.trim();
    if is_flag_lookup(trimmed) {
        return QueryShape::FlagLookup;
    }
    if is_path_like(query) {
        return QueryShape::PathPrefix;
    }
    if trimmed.is_empty() || query.chars().any(char::is_whitespace) {
        return QueryShape::NaturalLanguage;
    }
    QueryShape::NameIsh
}

fn is_flag_lookup(query: &str) -> bool {
    if has_flag_prefix(query) {
        return true;
    }
    if query.starts_with('"') || query.starts_with('\'') {
        let quote = if query.starts_with('"') { '"' } else { '\'' };
        let inner = query.trim_matches(quote).trim_start();
        return has_flag_prefix(inner);
    }
    false
}

fn has_flag_prefix(text: &str) -> bool {
    if text.starts_with("--") {
        return true;
    }
    match text.strip_prefix('-') {
        Some(rest) => {
            rest.starts_with('-')
                || rest
                    .chars()
                    .next()
                    .is_some_and(|ch| ch.is_ascii_alphabetic())
        }
        None => false,
    }
}
